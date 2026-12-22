//! net/dns/test_dns_config_service.cc at 159.0.8154.112: TestDnsConfigService, which sends what its On*Read
//! calls hand it, and HostsReadingTestDnsConfigService, which reads hosts through the base HostsReader with an
//! injected parser and signals hosts changes through a test watcher.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::dns_config_service::{
    DnsConfigService, DnsConfigServicePlatform, HostsParserFactory, WatcherHooks,
};
use crate::base::thread_pool::ThreadPool;

/// TestDnsConfigService's platform: reads nothing and watches successfully. Not ported: RefreshConfig and
/// SetConfigForRefresh, which only HostResolverManager's tests call.
#[derive(Default)]
pub struct TestPlatform;

impl DnsConfigServicePlatform for TestPlatform {
    fn read_config_now(&self, _service: &DnsConfigService) {}

    fn read_hosts_now(&self, _service: &DnsConfigService) {}

    fn start_watching(&self, _service: &DnsConfigService) -> bool {
        true
    }
}

/// TestDnsConfigService: no hosts file and no change delay.
pub fn test_dns_config_service(pool: Rc<ThreadPool>) -> Rc<DnsConfigService> {
    DnsConfigService::new(pool, Box::new(TestPlatform), None, None)
}

/// HostsReadingTestDnsConfigService's Watcher.
#[derive(Default)]
pub struct HostsReadingWatcher {
    hooks: RefCell<Option<WatcherHooks>>,
    watch_started: Cell<bool>,
}

impl HostsReadingWatcher {
    /// TriggerHostsChangeNotification.
    pub fn trigger_hosts_change_notification(&self, success: bool) {
        assert!(self.watch_started.get(), "the watch started");
        let hooks = self
            .hooks
            .borrow()
            .clone()
            .expect("a started watch has its service's hooks");
        hooks.on_hosts_changed(success);
    }
}

struct HostsReadingPlatform {
    watcher: Rc<HostsReadingWatcher>,
}

impl DnsConfigServicePlatform for HostsReadingPlatform {
    fn read_config_now(&self, _service: &DnsConfigService) {}

    fn start_watching(&self, service: &DnsConfigService) -> bool {
        *self.watcher.hooks.borrow_mut() = Some(service.watcher_hooks());
        self.watcher.watch_started.set(true);
        true
    }
}

/// HostsReadingTestDnsConfigService: the service, and its watcher for TriggerHostsChangeNotification.
pub fn hosts_reading_test_dns_config_service(
    pool: Rc<ThreadPool>,
    hosts_parser_factory: HostsParserFactory,
) -> (Rc<DnsConfigService>, Rc<HostsReadingWatcher>) {
    let watcher = Rc::new(HostsReadingWatcher::default());
    let service = DnsConfigService::new(
        pool,
        Box::new(HostsReadingPlatform {
            watcher: watcher.clone(),
        }),
        Some(hosts_parser_factory),
        None,
    );
    (service, watcher)
}
