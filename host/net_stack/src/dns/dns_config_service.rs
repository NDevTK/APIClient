//! net/dns/dns_config_service.cc at 159.0.8154.112: the system's DNS configuration, read on demand or when a
//! watcher signals a change, combined with the hosts file and handed to the client once both are read.
//!
//! The configuration is the zone's live-network state: it decides where the zone's queries go, and no flow reads
//! it (a re-execution answers each send from its record). So the invalidation timer runs on the task runner's
//! clock, which the zone's loop moves with the real one, as the network process's LoopClock does.
//!
//! Chrome's subclass virtuals (ReadConfigNow, ReadHostsNow, StartWatching, RefreshConfig) are a
//! DnsConfigServicePlatform the service owns and calls with itself.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use super::dns_config::DnsConfig;
use super::dns_hosts::{DnsHosts, DnsHostsParser};
use super::serial_worker::{SerialWorker, SerialWorkerClient, WorkItem};
use crate::base::thread_pool::ThreadPool;
use crate::base::time::TimeDelta;
use crate::base::timer::OneShotTimer;
use crate::from_here;

/// kInvalidationTimeout: how long after an invalidation the service waits for a complete configuration before
/// it withdraws the one it sent. DHCP and user changes take seconds, and readers finish well within it.
pub const INVALIDATION_TIMEOUT: TimeDelta = TimeDelta::from_milliseconds(150);

/// CallbackType: the client's, run on the service's runner with each configuration it is sent.
pub type CallbackType = Rc<dyn Fn(&DnsConfig)>;

/// What makes the hosts parser each HostsReader run uses: DnsHostsFileParser over the hosts file's path, in the
/// zone.
pub type HostsParserFactory = Rc<dyn Fn() -> Box<dyn DnsHostsParser>>;

/// DnsConfigService's virtual methods, for one platform.
pub trait DnsConfigServicePlatform: 'static {
    /// ReadConfigNow: starts reading the configuration, which reaches OnConfigRead.
    fn read_config_now(&self, service: &DnsConfigService);
    /// ReadHostsNow: starts reading the hosts, which reach OnHostsRead.
    fn read_hosts_now(&self, service: &DnsConfigService) {
        service.read_hosts_now_with_hosts_reader();
    }
    /// StartWatching: registers the system's watchers; true when all started.
    fn start_watching(&self, service: &DnsConfigService) -> bool;
    /// RefreshConfig: invalidation and re-read, on a platform told of changes from outside the stack.
    fn refresh_config(&self, _service: &DnsConfigService) {
        panic!("RefreshConfig on a platform whose own watchers see every change");
    }
}

struct State {
    callback: Option<CallbackType>,
    dns_config: DnsConfig,
    /// A watcher failed: changes are still signalled by the timer, but only an empty configuration is sent.
    watch_failed: bool,
    /// Set by On*Read, cleared by Invalidate*: whether the configuration is complete.
    have_config: bool,
    have_hosts: bool,
    /// The client is sent the configuration once it is complete.
    need_update: bool,
    /// The last configuration sent was the empty one, which the timer sends.
    last_sent_empty: bool,
}

pub struct DnsConfigService {
    pool: Rc<ThreadPool>,
    platform: Box<dyn DnsConfigServicePlatform>,
    /// How long a change signal waits before the re-read, so a burst of signals reads once; None reads at once.
    config_change_delay: Option<TimeDelta>,
    hosts_parser_factory: Option<HostsParserFactory>,
    /// Made by the first ReadHostsNow that uses it.
    hosts_reader: RefCell<Option<Rc<SerialWorker<HostsReader>>>>,
    state: RefCell<State>,
    /// Started by Invalidate*, stopped once the configuration is complete.
    timer: OneShotTimer,
    weak_self: Weak<DnsConfigService>,
}

impl DnsConfigService {
    /// A service on `pool`'s runner whose readers run on `pool`. `hosts_parser_factory` is the hosts file's
    /// parser, which the base ReadHostsNow needs.
    pub fn new(
        pool: Rc<ThreadPool>,
        platform: Box<dyn DnsConfigServicePlatform>,
        hosts_parser_factory: Option<HostsParserFactory>,
        config_change_delay: Option<TimeDelta>,
    ) -> Rc<Self> {
        let timer = OneShotTimer::new(pool.task_runner());
        Rc::new_cyclic(|weak_self| Self {
            pool,
            platform,
            config_change_delay,
            hosts_parser_factory,
            hosts_reader: RefCell::new(None),
            state: RefCell::new(State {
                callback: None,
                dns_config: DnsConfig::default(),
                watch_failed: false,
                have_config: false,
                have_hosts: false,
                need_update: false,
                last_sent_empty: true,
            }),
            timer,
            weak_self: weak_self.clone(),
        })
    }

    pub fn pool(&self) -> &Rc<ThreadPool> {
        &self.pool
    }

    pub fn platform(&self) -> &dyn DnsConfigServicePlatform {
        self.platform.as_ref()
    }

    /// The hooks a platform's Watcher calls.
    pub fn watcher_hooks(&self) -> WatcherHooks {
        WatcherHooks {
            service: self.weak_self.clone(),
        }
    }

    /// The service as its platform's readers reach it.
    pub fn weak(&self) -> Weak<DnsConfigService> {
        self.weak_self.clone()
    }

    fn set_callback(&self, callback: CallbackType) {
        let mut state = self.state.borrow_mut();
        assert!(state.callback.is_none(), "a service reads or watches once");
        state.callback = Some(callback);
    }

    /// ReadConfig: reads the configuration once, running `callback` when it is complete. Called at most once.
    pub fn read_config(&self, callback: CallbackType) {
        self.set_callback(callback);
        self.platform.read_config_now(self);
        self.platform.read_hosts_now(self);
    }

    /// WatchConfig: registers the watchers and reads; `callback` runs whenever the configuration changes or is
    /// withdrawn. Called at most once.
    pub fn watch_config(&self, callback: CallbackType) {
        self.set_callback(callback);
        let watching = self.platform.start_watching(self);
        self.state.borrow_mut().watch_failed = !watching;
        self.platform.read_config_now(self);
        self.platform.read_hosts_now(self);
    }

    pub fn refresh_config(&self) {
        self.platform.refresh_config(self);
    }

    pub fn set_watch_failed_for_testing(&self, watch_failed: bool) {
        self.state.borrow_mut().watch_failed = watch_failed;
    }

    /// TriggerOnConfigChangedForTesting: a watcher's signal, past the delay.
    pub fn trigger_on_config_changed_for_testing(&self, succeeded: bool) {
        self.on_config_changed_delayed(succeeded);
    }

    /// The base ReadHostsNow: the hosts file through a HostsReader.
    pub fn read_hosts_now_with_hosts_reader(&self) {
        let hosts_reader = self
            .hosts_reader
            .borrow_mut()
            .get_or_insert_with(|| {
                let factory = self.hosts_parser_factory.clone().expect(
                    "a service that reads hosts through HostsReader has a hosts file's parser",
                );
                SerialWorker::new(
                    HostsReader {
                        service: self.weak_self.clone(),
                        hosts_parser_factory: factory,
                    },
                    self.pool.clone(),
                    0,
                    None,
                )
            })
            .clone();
        hosts_reader.work_now();
    }

    /// InvalidateConfig: the configuration (but its hosts) changed.
    pub fn invalidate_config(&self) {
        {
            let mut state = self.state.borrow_mut();
            if !state.have_config {
                return;
            }
            state.have_config = false;
        }
        self.start_timer();
    }

    /// InvalidateHosts: the hosts changed.
    pub fn invalidate_hosts(&self) {
        {
            let mut state = self.state.borrow_mut();
            if !state.have_hosts {
                return;
            }
            state.have_hosts = false;
        }
        self.start_timer();
    }

    /// OnConfigRead: a new configuration; its hosts are ignored.
    pub fn on_config_read(&self, config: DnsConfig) {
        let complete = {
            let mut state = self.state.borrow_mut();
            if !config.equals_ignore_hosts(&state.dns_config) {
                state.dns_config.copy_ignore_hosts(&config);
                state.need_update = true;
            }
            state.have_config = true;
            state.have_hosts || state.watch_failed
        };
        if complete {
            self.on_complete_config();
        }
    }

    /// OnHostsRead: new hosts; the rest of the configuration is unchanged.
    pub fn on_hosts_read(&self, hosts: DnsHosts) {
        let complete = {
            let mut state = self.state.borrow_mut();
            if hosts != state.dns_config.hosts {
                state.dns_config.hosts = hosts;
                state.need_update = true;
            }
            state.have_hosts = true;
            state.have_config || state.watch_failed
        };
        if complete {
            self.on_complete_config();
        }
    }

    /// StartTimer: a short wait for a valid configuration before the sent one is withdrawn, so a change neither
    /// leaves a wrong configuration in use nor aborts the resolver's jobs for each of its several signals.
    fn start_timer(&self) {
        if self.state.borrow().last_sent_empty {
            assert!(
                !self.timer.is_running(),
                "no timer runs once the empty configuration is sent"
            );
            return;
        }
        self.timer.stop();
        let weak = self.weak_self.clone();
        self.timer.start(
            from_here!(),
            INVALIDATION_TIMEOUT,
            Box::new(move || {
                if let Some(service) = weak.upgrade() {
                    service.on_timeout();
                }
            }),
        );
    }

    /// OnTimeout: withdraws the configuration by sending the empty one, which is invalid; the next complete one
    /// is sent even if unchanged.
    fn on_timeout(&self) {
        let callback = {
            let mut state = self.state.borrow_mut();
            assert!(
                !state.last_sent_empty,
                "the timer runs only after a configuration was sent"
            );
            state.need_update = true;
            state.last_sent_empty = true;
            state
                .callback
                .clone()
                .expect("a service with a timer has a client")
        };
        callback(&DnsConfig::default());
    }

    /// OnCompleteConfig: stops the timer and, where something changed, sends the configuration, or the empty
    /// one while a watch has failed, since the configuration may then be stale.
    fn on_complete_config(&self) {
        self.timer.stop();
        let (callback, config) = {
            let mut state = self.state.borrow_mut();
            if !state.need_update {
                return;
            }
            state.need_update = false;
            state.last_sent_empty = false;
            let config = if state.watch_failed {
                DnsConfig::default()
            } else {
                state.dns_config.clone()
            };
            (
                state
                    .callback
                    .clone()
                    .expect("a complete configuration has a client"),
                config,
            )
        };
        callback(&config);
    }

    /// OnConfigChanged: a watcher's signal for the configuration, after config_change_delay where there is one.
    fn on_config_changed(&self, succeeded: bool) {
        match self.config_change_delay {
            Some(delay) => {
                let weak = self.weak_self.clone();
                self.pool.task_runner().post_delayed_task(
                    from_here!(),
                    Box::new(move || {
                        if let Some(service) = weak.upgrade() {
                            service.on_config_changed_delayed(succeeded);
                        }
                    }),
                    delay,
                );
            }
            None => self.on_config_changed_delayed(succeeded),
        }
    }

    /// OnHostsChanged: a watcher's signal for the hosts; a failed watch stops reading and leaves the timer to
    /// withdraw the configuration.
    fn on_hosts_changed(&self, succeeded: bool) {
        self.invalidate_hosts();
        if succeeded {
            self.platform.read_hosts_now(self);
        } else {
            self.state.borrow_mut().watch_failed = true;
        }
    }

    fn on_config_changed_delayed(&self, succeeded: bool) {
        self.invalidate_config();
        if succeeded {
            self.platform.read_config_now(self);
        } else {
            self.state.borrow_mut().watch_failed = true;
        }
    }
}

impl Drop for DnsConfigService {
    fn drop(&mut self) {
        if let Some(hosts_reader) = self.hosts_reader.borrow().as_ref() {
            hosts_reader.cancel();
        }
    }
}

/// DnsConfigService::Watcher's hooks: a platform's watcher signals the service it belongs to through them.
#[derive(Clone)]
pub struct WatcherHooks {
    service: Weak<DnsConfigService>,
}

impl WatcherHooks {
    fn service(&self) -> Rc<DnsConfigService> {
        self.service
            .upgrade()
            .expect("a watcher signals only while its service owns it")
    }

    /// OnConfigChanged: `succeeded` is false where watching for the change failed.
    pub fn on_config_changed(&self, succeeded: bool) {
        self.service().on_config_changed(succeeded);
    }

    /// OnHostsChanged.
    pub fn on_hosts_changed(&self, succeeded: bool) {
        self.service().on_hosts_changed(succeeded);
    }
}

/// DnsConfigService::HostsReader: reads the hosts on the pool with a parser from the factory.
pub struct HostsReader {
    service: Weak<DnsConfigService>,
    hosts_parser_factory: HostsParserFactory,
}

/// HostsReader::WorkItem.
pub struct HostsReaderWorkItem {
    dns_hosts_parser: Box<dyn DnsHostsParser>,
    hosts: Option<DnsHosts>,
}

impl HostsReaderWorkItem {
    /// ReadHosts: the parser's hosts, or None where it failed.
    fn read_hosts(&self) -> Option<DnsHosts> {
        let mut dns_hosts = DnsHosts::new();
        self.dns_hosts_parser
            .parse_hosts(&mut dns_hosts)
            .then_some(dns_hosts)
    }
}

impl WorkItem for HostsReaderWorkItem {
    /// DoWork: ReadHosts, then AddAdditionalHostsTo, which adds nothing on this platform.
    fn do_work(&mut self) {
        self.hosts = self.read_hosts();
    }
}

impl SerialWorkerClient for HostsReader {
    type Item = HostsReaderWorkItem;

    fn create_work_item(&self) -> Box<HostsReaderWorkItem> {
        Box::new(HostsReaderWorkItem {
            dns_hosts_parser: (self.hosts_parser_factory)(),
            hosts: None,
        })
    }

    fn on_work_finished(&self, work_item: Box<HostsReaderWorkItem>) -> bool {
        let Some(hosts) = work_item.hosts else {
            return false;
        };
        self.service
            .upgrade()
            .expect("a reader's work finishes only while its service owns it")
            .on_hosts_read(hosts);
        true
    }
}
