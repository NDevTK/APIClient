//! net/dns/dns_config_service_unittest.cc at 159.0.8154.112, case for case. ThreadPoolInstance::FlushForTesting
//! is TaskEnvironment::run_until_idle's wait for pool tasks. The mock parser counts calls past its expectations,
//! which gmock reports at the mock's destruction, and the fixture asserts none.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use super::dns_config::DnsConfig;
use super::dns_config_service::{
    CallbackType, DnsConfigService, HostsParserFactory, INVALIDATION_TIMEOUT,
};
use super::dns_hosts::{DnsHosts, DnsHostsParser, parse_hosts};
use super::test_dns_config_service::{
    HostsReadingWatcher, hosts_reading_test_dns_config_service, test_dns_config_service,
};
use crate::base::address_family::AddressFamily;
use crate::base::ip_address::IpAddress;
use crate::base::ip_endpoint::IpEndPoint;
use crate::test::task_environment::TaskEnvironment;

/// The fixture's client: the last configuration, and a RunLoop's quit closure armed by a wait.
#[derive(Default)]
struct Client {
    last_config: RefCell<DnsConfig>,
    quit_armed: Cell<bool>,
    any_quit_called: Cell<bool>,
}

struct DnsConfigServiceTest {
    env: TaskEnvironment,
    client: Rc<Client>,
    service: Rc<DnsConfigService>,
}

impl DnsConfigServiceTest {
    /// SetUp.
    fn new() -> Self {
        let env = TaskEnvironment::default();
        let service = test_dns_config_service(env.pool.clone());
        let t = Self {
            env,
            client: Rc::default(),
            service,
        };
        t.set_up_service(&t.service);
        assert_eq!(*t.last_config(), DnsConfig::default());
        t
    }

    fn callback(&self) -> CallbackType {
        let client = self.client.clone();
        Rc::new(move |config: &DnsConfig| {
            *client.last_config.borrow_mut() = config.clone();
            if client.quit_armed.replace(false) {
                client.any_quit_called.set(true);
            }
        })
    }

    fn last_config(&self) -> std::cell::Ref<'_, DnsConfig> {
        self.client.last_config.borrow()
    }

    fn set_last_config(&self, config: DnsConfig) {
        *self.client.last_config.borrow_mut() = config;
    }

    /// A new RunLoop's QuitClosure as quit_on_config_.
    fn arm(&self) {
        self.client.quit_armed.set(true);
        self.client.any_quit_called.set(false);
    }

    fn wait_for_config(&self) {
        self.arm();
        self.env.run_until_idle();
        if !self.client.any_quit_called.get() {
            self.env.run_until_idle();
        }
        assert!(self.client.any_quit_called.get());
    }

    fn wait_for_invalidation_timeout(&self) {
        self.arm();
        self.env.fast_forward_by(INVALIDATION_TIMEOUT);
        assert!(self.client.any_quit_called.get());
        assert_eq!(*self.last_config(), DnsConfig::default());
    }

    fn validate_no_notification(&self) {
        self.arm();
        self.env.run_until_idle();
        if !self.client.any_quit_called.get() {
            self.env.run_until_idle();
        }
        self.env.fast_forward_by(INVALIDATION_TIMEOUT);
        assert!(!self.client.any_quit_called.get());
        self.client.quit_armed.set(false);
    }

    fn set_up_service(&self, service: &DnsConfigService) {
        service.watch_config(self.callback());
        self.arm();
        self.env.run_until_idle();
        self.env.run_until_idle();
        self.env.fast_forward_by(INVALIDATION_TIMEOUT);
        self.client.quit_armed.set(false);
    }
}

impl Drop for DnsConfigServiceTest {
    /// TearDown.
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.validate_no_notification();
        }
    }
}

fn make_config(seed: u32) -> DnsConfig {
    let mut config = DnsConfig::default();
    config.nameservers.push(IpEndPoint::new(
        IpAddress::from_bytes(&[1, 2, 3, 4]),
        (seed & 0xFFFF) as u16,
    ));
    assert!(!config.nameservers.is_empty());
    config
}

fn make_hosts(seed: usize) -> DnsHosts {
    let mut hosts = DnsHosts::new();
    let mut hosts_content = b"127.0.0.1 localhost".to_vec();
    hosts_content.extend(std::iter::repeat_n(b'1', seed));
    parse_hosts(&hosts_content, &mut hosts);
    assert!(!hosts.is_empty());
    hosts
}

fn create_hosts_entry(
    name: &str,
    family: AddressFamily,
    address: &[u8],
) -> ((Vec<u8>, AddressFamily), IpAddress) {
    (
        (name.as_bytes().to_vec(), family),
        IpAddress::from_bytes(address),
    )
}

/// MockHostsParserFactory: every parser it makes answers from one script, WillRepeatedly or a WillOnce list.
#[derive(Clone)]
struct MockHostsParserFactory(Arc<Mutex<Script>>);

struct Script {
    once: VecDeque<(DnsHosts, bool)>,
    repeatedly: Option<(DnsHosts, bool)>,
    unexpected_calls: usize,
}

impl MockHostsParserFactory {
    fn will_repeatedly(hosts: DnsHosts, result: bool) -> Self {
        Self(Arc::new(Mutex::new(Script {
            once: VecDeque::new(),
            repeatedly: Some((hosts, result)),
            unexpected_calls: 0,
        })))
    }

    fn will_once(answers: Vec<(DnsHosts, bool)>) -> Self {
        Self(Arc::new(Mutex::new(Script {
            once: answers.into(),
            repeatedly: None,
            unexpected_calls: 0,
        })))
    }

    fn get_factory(&self) -> HostsParserFactory {
        let mock = self.clone();
        Rc::new(move || Box::new(mock.clone()) as Box<dyn DnsHostsParser>)
    }
}

impl DnsHostsParser for MockHostsParserFactory {
    fn parse_hosts(&self, dns_hosts: &mut DnsHosts) -> bool {
        let mut script = self.0.lock().unwrap();
        let answer = match script.once.pop_front() {
            Some(answer) => answer,
            None => match script.repeatedly.clone() {
                Some(answer) => answer,
                None => {
                    script.unexpected_calls += 1;
                    return false;
                }
            },
        };
        *dns_hosts = answer.0;
        answer.1
    }
}

impl Drop for MockHostsParserFactory {
    fn drop(&mut self) {
        if Arc::strong_count(&self.0) == 1 && !std::thread::panicking() {
            assert_eq!(
                self.0.lock().unwrap().unexpected_calls,
                0,
                "ParseHosts called more often than expected"
            );
        }
    }
}

fn hosts_reading_service(
    t: &DnsConfigServiceTest,
    parser: &MockHostsParserFactory,
) -> (Rc<DnsConfigService>, Rc<HostsReadingWatcher>) {
    let (service, watcher) =
        hosts_reading_test_dns_config_service(t.env.pool.clone(), parser.get_factory());
    t.set_up_service(&service);
    (service, watcher)
}

#[test]
fn first_config() {
    let t = DnsConfigServiceTest::new();
    let config = make_config(1);

    t.service.on_config_read(config.clone());
    assert_eq!(*t.last_config(), DnsConfig::default());

    t.service.on_hosts_read(config.hosts.clone());
    assert_eq!(*t.last_config(), config);
}

#[test]
fn timeout() {
    let t = DnsConfigServiceTest::new();
    let mut config = make_config(1);
    config.hosts = make_hosts(1);
    assert!(!config.nameservers.is_empty());

    t.service.on_config_read(config.clone());
    t.service.on_hosts_read(config.hosts.clone());
    assert_ne!(*t.last_config(), DnsConfig::default());
    assert_eq!(*t.last_config(), config);

    t.service.invalidate_config();
    t.wait_for_invalidation_timeout();
    assert_ne!(*t.last_config(), config);
    assert_eq!(*t.last_config(), DnsConfig::default());

    t.service.on_config_read(config.clone());
    assert_ne!(*t.last_config(), DnsConfig::default());
    assert_eq!(*t.last_config(), config);

    t.service.invalidate_hosts();
    t.wait_for_invalidation_timeout();
    assert_ne!(*t.last_config(), config);
    assert_eq!(*t.last_config(), DnsConfig::default());

    let bad_config = make_config(0xBAD);
    t.set_last_config(bad_config.clone());
    t.service.invalidate_config();
    t.validate_no_notification();
    assert_eq!(*t.last_config(), bad_config, "Unexpected change");

    t.set_last_config(DnsConfig::default());
    t.service.on_config_read(config.clone());
    t.service.on_hosts_read(config.hosts.clone());
    assert_ne!(*t.last_config(), DnsConfig::default());
    assert_eq!(*t.last_config(), config);
}

#[test]
fn same_config() {
    let t = DnsConfigServiceTest::new();
    let mut config = make_config(1);
    config.hosts = make_hosts(1);

    t.service.on_config_read(config.clone());
    t.service.on_hosts_read(config.hosts.clone());
    assert_ne!(*t.last_config(), DnsConfig::default());
    assert_eq!(*t.last_config(), config);

    t.set_last_config(DnsConfig::default());
    t.service.on_config_read(config.clone());
    assert_eq!(*t.last_config(), DnsConfig::default(), "Unexpected change");

    t.service.on_hosts_read(config.hosts.clone());
    assert_eq!(*t.last_config(), DnsConfig::default(), "Unexpected change");
}

#[test]
fn different_config() {
    let t = DnsConfigServiceTest::new();
    let mut config1 = make_config(1);
    let mut config2 = make_config(2);
    let mut config3 = make_config(1);
    config1.hosts = make_hosts(1);
    config2.hosts = make_hosts(1);
    config3.hosts = make_hosts(2);
    assert!(config1.equals_ignore_hosts(&config3));
    assert_ne!(config1, config2);
    assert_ne!(config1, config3);
    assert_ne!(config2, config3);

    t.service.on_config_read(config1.clone());
    t.service.on_hosts_read(config1.hosts.clone());
    assert_ne!(*t.last_config(), DnsConfig::default());
    assert_eq!(*t.last_config(), config1);

    t.service.invalidate_config();
    t.service.invalidate_hosts();

    t.service.on_config_read(config2.clone());
    assert_eq!(*t.last_config(), config1, "Unexpected change");
    t.service.on_hosts_read(config2.hosts.clone());
    assert_ne!(*t.last_config(), config1);
    assert_eq!(*t.last_config(), config2);

    t.service.on_config_read(config3.clone());
    assert!(t.last_config().equals_ignore_hosts(&config3));
    t.service.on_hosts_read(config3.hosts.clone());
    assert_ne!(*t.last_config(), config2);
    assert_eq!(*t.last_config(), config3);
}

#[test]
fn watch_failure() {
    let t = DnsConfigServiceTest::new();
    let mut config1 = make_config(1);
    let mut config2 = make_config(2);
    config1.hosts = make_hosts(1);
    config2.hosts = make_hosts(2);

    t.service.on_config_read(config1.clone());
    t.service.on_hosts_read(config1.hosts.clone());
    assert_ne!(*t.last_config(), DnsConfig::default());
    assert_eq!(*t.last_config(), config1);

    t.service.set_watch_failed_for_testing(true);
    t.service.invalidate_config();
    t.wait_for_invalidation_timeout();
    assert_ne!(*t.last_config(), config1);
    assert_eq!(*t.last_config(), DnsConfig::default());

    let bad_config = make_config(0xBAD);
    t.set_last_config(bad_config.clone());
    t.service.on_config_read(config1.clone());
    assert_ne!(*t.last_config(), bad_config);
    assert_eq!(*t.last_config(), DnsConfig::default());

    t.set_last_config(bad_config.clone());
    t.service.invalidate_config();
    t.service.on_config_read(config2.clone());
    assert_ne!(*t.last_config(), bad_config);
    assert_eq!(*t.last_config(), DnsConfig::default());

    t.set_last_config(bad_config.clone());
    t.service.invalidate_config();
    t.service.on_config_read(config2.clone());
    assert_eq!(*t.last_config(), bad_config);
}

#[test]
fn hosts_read_failure() {
    let t = DnsConfigServiceTest::new();
    let parser = MockHostsParserFactory::will_repeatedly(DnsHosts::new(), false);
    let (service, watcher) = hosts_reading_service(&t, &parser);

    service.on_config_read(make_config(1));
    assert_eq!(*t.last_config(), DnsConfig::default());

    watcher.trigger_hosts_change_notification(true);
    t.validate_no_notification();
    assert_eq!(*t.last_config(), DnsConfig::default());
}

#[test]
fn read_empty_hosts() {
    let t = DnsConfigServiceTest::new();
    let parser = MockHostsParserFactory::will_repeatedly(DnsHosts::new(), true);
    let (service, watcher) = hosts_reading_service(&t, &parser);

    let config = make_config(1);
    service.on_config_read(config.clone());
    assert!(t.last_config().equals_ignore_hosts(&config));
    assert_eq!(t.last_config().hosts, DnsHosts::new());

    watcher.trigger_hosts_change_notification(true);
    t.validate_no_notification();
    assert!(t.last_config().equals_ignore_hosts(&config));
    assert_eq!(t.last_config().hosts, DnsHosts::new());
}

#[test]
fn read_single_hosts() {
    let t = DnsConfigServiceTest::new();
    let hosts: DnsHosts = [create_hosts_entry(
        "name",
        AddressFamily::Ipv4,
        &[1, 2, 3, 4],
    )]
    .into();
    let parser = MockHostsParserFactory::will_repeatedly(hosts.clone(), true);
    let (service, watcher) = hosts_reading_service(&t, &parser);

    let config = make_config(1);
    service.on_config_read(config.clone());
    assert!(t.last_config().equals_ignore_hosts(&config));
    assert_eq!(t.last_config().hosts, hosts);

    watcher.trigger_hosts_change_notification(true);
    t.validate_no_notification();
    assert!(t.last_config().equals_ignore_hosts(&config));
    assert_eq!(t.last_config().hosts, hosts);
}

#[test]
fn read_multiple_hosts() {
    let t = DnsConfigServiceTest::new();
    let hosts: DnsHosts = [
        create_hosts_entry("name1", AddressFamily::Ipv4, &[1, 2, 3, 4]),
        create_hosts_entry("name2", AddressFamily::Ipv4, &[1, 2, 3, 5]),
        create_hosts_entry(
            "name1",
            AddressFamily::Ipv6,
            &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 15],
        ),
    ]
    .into();
    let parser = MockHostsParserFactory::will_repeatedly(hosts.clone(), true);
    let (service, watcher) = hosts_reading_service(&t, &parser);

    let config = make_config(1);
    service.on_config_read(config.clone());
    assert!(t.last_config().equals_ignore_hosts(&config));
    assert_eq!(t.last_config().hosts, hosts);

    watcher.trigger_hosts_change_notification(true);
    t.validate_no_notification();
    assert!(t.last_config().equals_ignore_hosts(&config));
    assert_eq!(t.last_config().hosts, hosts);
}

#[test]
fn hosts_read_subsequent_failure() {
    let t = DnsConfigServiceTest::new();
    let hosts: DnsHosts = [create_hosts_entry(
        "name",
        AddressFamily::Ipv4,
        &[1, 2, 3, 4],
    )]
    .into();
    let parser =
        MockHostsParserFactory::will_once(vec![(hosts.clone(), true), (DnsHosts::new(), false)]);
    let (service, watcher) = hosts_reading_service(&t, &parser);

    let config = make_config(1);
    service.on_config_read(config.clone());
    assert!(t.last_config().equals_ignore_hosts(&config));
    assert_eq!(t.last_config().hosts, hosts);

    watcher.trigger_hosts_change_notification(true);
    t.wait_for_invalidation_timeout();
    assert_eq!(*t.last_config(), DnsConfig::default());
}

#[test]
fn hosts_read_subsequent_success() {
    let t = DnsConfigServiceTest::new();
    let hosts: DnsHosts = [create_hosts_entry(
        "name",
        AddressFamily::Ipv4,
        &[1, 2, 3, 4],
    )]
    .into();
    let parser =
        MockHostsParserFactory::will_once(vec![(DnsHosts::new(), false), (hosts.clone(), true)]);
    let (service, watcher) = hosts_reading_service(&t, &parser);

    let config = make_config(1);
    service.on_config_read(config.clone());
    assert_eq!(*t.last_config(), DnsConfig::default());

    watcher.trigger_hosts_change_notification(true);
    t.wait_for_config();
    assert!(t.last_config().equals_ignore_hosts(&config));
    assert_eq!(t.last_config().hosts, hosts);
}

#[test]
fn config_read_during_hosts_re_read() {
    let t = DnsConfigServiceTest::new();
    let hosts: DnsHosts = [create_hosts_entry(
        "name",
        AddressFamily::Ipv4,
        &[1, 2, 3, 4],
    )]
    .into();
    let parser = MockHostsParserFactory::will_repeatedly(hosts.clone(), true);
    let (service, watcher) = hosts_reading_service(&t, &parser);

    let config1 = make_config(1);
    service.on_config_read(config1.clone());
    assert!(t.last_config().equals_ignore_hosts(&config1));
    assert_eq!(t.last_config().hosts, hosts);

    watcher.trigger_hosts_change_notification(true);
    assert!(t.last_config().equals_ignore_hosts(&config1));
    assert_eq!(t.last_config().hosts, hosts);

    let config2 = make_config(2);
    service.on_config_read(config2.clone());
    assert!(t.last_config().equals_ignore_hosts(&config1));
    assert_eq!(t.last_config().hosts, hosts);

    t.wait_for_config();
    assert!(t.last_config().equals_ignore_hosts(&config2));
    assert_eq!(t.last_config().hosts, hosts);
}

#[test]
fn hosts_watcher_failure() {
    let t = DnsConfigServiceTest::new();
    let hosts: DnsHosts = [create_hosts_entry(
        "name",
        AddressFamily::Ipv4,
        &[1, 2, 3, 4],
    )]
    .into();
    let parser = MockHostsParserFactory::will_once(vec![(hosts.clone(), true)]);
    let (service, watcher) = hosts_reading_service(&t, &parser);

    let config = make_config(1);
    service.on_config_read(config.clone());
    assert!(t.last_config().equals_ignore_hosts(&config));
    assert_eq!(t.last_config().hosts, hosts);

    watcher.trigger_hosts_change_notification(false);
    t.wait_for_invalidation_timeout();
    assert_eq!(*t.last_config(), DnsConfig::default());
}
