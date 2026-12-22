//! net/dns/dns_config_service_linux_unittest.cc at 159.0.8154.112, the cases over the ConfigReader's work, case
//! for case through read_dns_config. CreateAndDestroy, DestroyWhileJobsWorking, DestroyOnDifferentThread and
//! FreshReadsAfterAdditionalTriggers drive the service's threads and watcher, so they are ported beside the
//! zone's DnsConfigServiceLinux.

use super::dns_config::{DNS_DEFAULT_FALLBACK_PERIOD, DnsConfig};
use super::dns_config_service_linux::{ConfigRead, read_dns_config};
use super::nsswitch_reader::{Action, Service, ServiceAction, ServiceSpecification, Status};
use super::public::res_state::{
    MAXNS, NAMESERVER_PORT, Nameserver, RES_DEFNAMES, RES_DNSRCH, RES_INIT, RES_RECURSE,
    RES_ROTATE, RES_USE_DNSSEC, ResNinit, ResState,
};
use super::public::resolv_reader::ResolvReader;
use crate::base::ip_address::IpAddress;
use crate::base::ip_endpoint::IpEndPoint;

/// kNameserversIPv4 and kNameserversIPv6: MAXNS is 3, and the fourth tests a fourth where it fits.
const NAMESERVERS_IPV4: [[u8; 4]; 4] =
    [[8, 8, 8, 8], [192, 168, 1, 1], [63, 1, 2, 4], [1, 0, 0, 1]];
const NAMESERVERS_IPV6: [Option<&str>; 4] = [
    None,
    Some("2001:db8::42"),
    None,
    Some("::FFFF:129.144.52.38"),
];

fn ipv6(literal: &str) -> IpAddress {
    IpAddress::from_ip_literal(literal.as_bytes()).expect("an IPv6 literal")
}

/// InitializeResState: a sane state, the IPv6 nameservers replacing the IPv4 ones at their index.
fn initialize_res_state() -> ResState {
    let nameservers = (0..MAXNS)
        .map(|i| match NAMESERVERS_IPV6[i] {
            Some(literal) => Nameserver::V6 {
                address: ipv6(literal).bytes().try_into().expect("sixteen bytes"),
                port: NAMESERVER_PORT - i as u16,
                scope_id: 0,
            },
            None => Nameserver::V4 {
                address: NAMESERVERS_IPV4[i],
                port: NAMESERVER_PORT + i as u16,
            },
        })
        .collect();
    ResState {
        options: RES_INIT | RES_RECURSE | RES_DEFNAMES | RES_DNSRCH | RES_ROTATE,
        nameservers,
        dnsrch: vec![b"chromium.org".to_vec(), b"example.com".to_vec()],
        ndots: 2,
        retrans: 4,
        retry: 7,
    }
}

/// InitializeExpectedConfig.
fn initialize_expected_config(config: &mut DnsConfig) {
    config.ndots = 2;
    config.fallback_period = DNS_DEFAULT_FALLBACK_PERIOD;
    config.attempts = 7;
    config.rotate = true;
    config.append_to_multi_label_name = true;
    config.search = vec![b"chromium.org".to_vec(), b"example.com".to_vec()];
    config.nameservers = (0..MAXNS)
        .map(|i| match NAMESERVERS_IPV6[i] {
            Some(literal) => IpEndPoint::new(ipv6(literal), NAMESERVER_PORT - i as u16),
            None => IpEndPoint::new(
                IpAddress::from_bytes(&NAMESERVERS_IPV4[i]),
                NAMESERVER_PORT + i as u16,
            ),
        })
        .collect();
}

/// TestResolvReader: answers its state once.
#[derive(Default)]
struct TestResolvReader {
    value: Option<ResState>,
    is_likely_systemd_resolved: bool,
}

impl TestResolvReader {
    fn closed(&self) -> bool {
        self.value.is_none()
    }
}

impl ResolvReader for TestResolvReader {
    fn get_res_state(&mut self) -> ResNinit {
        ResNinit::Initialized(self.value.take().expect("a state set once"))
    }

    fn is_likely_systemd_resolved(&mut self) -> Option<bool> {
        Some(self.is_likely_systemd_resolved)
    }
}

fn spec(service: Service) -> ServiceSpecification {
    ServiceSpecification::new(service, Vec::new())
}

fn spec_with(service: Service, actions: &[(bool, Status, Action)]) -> ServiceSpecification {
    ServiceSpecification::new(
        service,
        actions
            .iter()
            .map(|&(negated, status, action)| ServiceAction {
                negated,
                status,
                action,
            })
            .collect(),
    )
}

fn basic_nsswitch_config() -> Vec<ServiceSpecification> {
    vec![spec(Service::Files), spec(Service::Dns)]
}

/// ReadConfig over `res` and `nsswitch`, the reader closed after it; None where no configuration was read.
fn read(
    res: ResState,
    nsswitch: Vec<ServiceSpecification>,
    systemd_resolved: bool,
) -> Option<DnsConfig> {
    let mut resolv_reader = TestResolvReader {
        value: Some(res),
        is_likely_systemd_resolved: systemd_resolved,
    };
    let result = read_dns_config(&mut resolv_reader, &mut || nsswitch.clone());
    assert!(resolv_reader.closed());
    match result {
        ConfigRead::Read(config) => config,
        ConfigRead::NeverCompletes => panic!("a test state always answers"),
    }
}

/// The unhandled_options of the configuration the basic state and `nsswitch` give.
fn unhandled_with(nsswitch: Vec<ServiceSpecification>, systemd_resolved: bool) -> bool {
    let config = read(initialize_res_state(), nsswitch, systemd_resolved).expect("a configuration");
    assert!(!config.nameservers.is_empty());
    config.unhandled_options
}

#[test]
fn convert_res_state_to_dns_config() {
    let config =
        read(initialize_res_state(), basic_nsswitch_config(), false).expect("a configuration");
    assert!(!config.nameservers.is_empty());

    let mut expected_config = DnsConfig::default();
    assert!(!expected_config.equals_ignore_hosts(&config));
    initialize_expected_config(&mut expected_config);
    assert!(expected_config.equals_ignore_hosts(&config));
}

fn single_search_state(nameservers: [[u8; 4]; 2]) -> ResState {
    ResState {
        options: RES_INIT | RES_RECURSE | RES_DEFNAMES | RES_DNSRCH,
        nameservers: nameservers
            .iter()
            .map(|&address| Nameserver::V4 {
                address,
                port: NAMESERVER_PORT,
            })
            .collect(),
        dnsrch: vec![b"chromium.org".to_vec()],
        ndots: 0,
        retrans: 0,
        retry: 0,
    }
}

#[test]
fn reject_empty_nameserver() {
    let res = single_search_state([[0, 0, 0, 0], 0xCAFE1337u32.to_ne_bytes()]);
    assert_eq!(read(res, basic_nsswitch_config(), false), None);
}

#[test]
fn accept_non_empty_nameserver() {
    let res = single_search_state([0xDEADBEEFu32.to_ne_bytes(), 0xCAFE1337u32.to_ne_bytes()]);
    assert!(read(res, basic_nsswitch_config(), false).is_some());
}

#[test]
fn accepts_basic_nsswitch_config() {
    assert!(!unhandled_with(basic_nsswitch_config(), false));
}

#[test]
fn ignores_basic_nsswitch_config_if_resolv_config_unhandled() {
    let mut res = initialize_res_state();
    res.options |= RES_USE_DNSSEC;
    let config = read(res, basic_nsswitch_config(), false).expect("a configuration");
    assert!(!config.nameservers.is_empty());
    assert!(config.unhandled_options);
}

#[test]
fn rejects_nsswitch_without_files() {
    assert!(unhandled_with(vec![spec(Service::Dns)], false));
}

#[test]
fn rejects_with_extra_files() {
    assert!(unhandled_with(
        vec![
            spec(Service::Files),
            spec(Service::Files),
            spec(Service::Dns)
        ],
        false
    ));
}

#[test]
fn ignores_redundant_actions() {
    let actions = [
        (false, Status::Success, Action::Return),
        (true, Status::Success, Action::Continue),
    ];
    assert!(!unhandled_with(
        vec![
            spec_with(Service::Files, &actions),
            spec_with(Service::Dns, &actions)
        ],
        false
    ));
}

#[test]
fn rejects_inconsistent_actions() {
    assert!(unhandled_with(
        vec![
            spec(Service::Files),
            spec_with(
                Service::Dns,
                &[
                    (false, Status::Unavailable, Action::Return),
                    (true, Status::Success, Action::Continue),
                ],
            ),
        ],
        false
    ));
}

#[test]
fn rejects_with_bad_files_success_action() {
    assert!(unhandled_with(
        vec![
            spec_with(
                Service::Files,
                &[(false, Status::Success, Action::Continue)]
            ),
            spec(Service::Dns),
        ],
        false
    ));
}

#[test]
fn rejects_with_bad_files_not_found_action() {
    assert!(unhandled_with(
        vec![
            spec_with(Service::Files, &[(false, Status::NotFound, Action::Return)]),
            spec(Service::Dns),
        ],
        false
    ));
}

#[test]
fn rejects_nsswitch_without_dns() {
    assert!(unhandled_with(vec![spec(Service::Files)], false));
}

#[test]
fn rejects_with_bad_dns_success_action() {
    assert!(unhandled_with(
        vec![
            spec(Service::Files),
            spec_with(Service::Dns, &[(false, Status::Success, Action::Continue)]),
        ],
        false
    ));
}

#[test]
fn rejects_nsswitch_with_misordered_services() {
    assert!(unhandled_with(
        vec![spec(Service::Dns), spec(Service::Files)],
        false
    ));
}

#[test]
fn accepts_incompatible_nsswitch_services_after_dns() {
    assert!(!unhandled_with(
        vec![
            spec(Service::Files),
            spec(Service::Dns),
            spec(Service::Mdns)
        ],
        false
    ));
}

#[test]
fn rejects_nsswitch_mdns() {
    assert!(unhandled_with(
        vec![
            spec(Service::Files),
            spec(Service::Mdns),
            spec(Service::Dns)
        ],
        false
    ));
}

#[test]
fn rejects_nsswitch_mdns4() {
    assert!(unhandled_with(
        vec![
            spec(Service::Files),
            spec(Service::Mdns4),
            spec(Service::Dns)
        ],
        false
    ));
}

#[test]
fn rejects_nsswitch_mdns6() {
    assert!(unhandled_with(
        vec![
            spec(Service::Files),
            spec(Service::Mdns6),
            spec(Service::Dns)
        ],
        false
    ));
}

#[test]
fn accepts_nsswitch_mdns_minimal() {
    assert!(!unhandled_with(
        vec![
            spec(Service::Files),
            spec(Service::MdnsMinimal),
            spec(Service::Mdns4Minimal),
            spec(Service::Mdns6Minimal),
            spec(Service::Dns),
        ],
        false
    ));
}

/// mdns*_minimal is often paired with [!UNAVAIL=RETURN] or [NOTFOUND=RETURN].
#[test]
fn accepts_nsswitch_mdns_minimal_with_common_actions() {
    assert!(!unhandled_with(
        vec![
            spec(Service::Files),
            spec_with(
                Service::MdnsMinimal,
                &[(true, Status::Unavailable, Action::Return)]
            ),
            spec_with(
                Service::Mdns4Minimal,
                &[(false, Status::NotFound, Action::Return)]
            ),
            spec_with(
                Service::Mdns6Minimal,
                &[(true, Status::Unavailable, Action::Return)]
            ),
            spec(Service::Dns),
        ],
        false
    ));
}

#[test]
fn rejects_with_bad_mdns_minimal_unavailable_action() {
    assert!(unhandled_with(
        vec![
            spec(Service::Files),
            spec_with(
                Service::MdnsMinimal,
                &[(false, Status::Unavailable, Action::Return)]
            ),
            spec(Service::Dns),
        ],
        false
    ));
}

#[test]
fn accepts_nsswitch_my_hostname() {
    assert!(!unhandled_with(
        vec![
            spec(Service::Files),
            spec(Service::MyHostname),
            spec(Service::Dns)
        ],
        false
    ));
}

#[test]
fn rejects_with_bad_my_hostname_not_found_action() {
    assert!(unhandled_with(
        vec![
            spec(Service::Files),
            spec_with(
                Service::MyHostname,
                &[(false, Status::NotFound, Action::Return)]
            ),
            spec(Service::Dns),
        ],
        false
    ));
}

#[test]
fn rejects_nsswitch_resolve() {
    assert!(unhandled_with(
        vec![
            spec(Service::Files),
            spec(Service::Resolve),
            spec(Service::Dns)
        ],
        false
    ));
}

#[test]
fn accepts_nsswitch_resolve_with_resolv_conf_redirect() {
    assert!(!unhandled_with(
        vec![spec(Service::Files), spec(Service::Resolve)],
        true
    ));
}

#[test]
fn accepts_nsswitch_resolve_with_resolv_conf_redirect_no_files() {
    assert!(!unhandled_with(vec![spec(Service::Resolve)], true));
}

#[test]
fn rejects_nsswitch_nis() {
    assert!(unhandled_with(
        vec![spec(Service::Files), spec(Service::Nis), spec(Service::Dns)],
        false
    ));
}

#[test]
fn rejects_with_bad_nis_not_found_action() {
    assert!(unhandled_with(
        vec![
            spec(Service::Files),
            spec_with(Service::Nis, &[(false, Status::NotFound, Action::Return)]),
            spec(Service::Dns),
        ],
        false
    ));
}

#[test]
fn rejects_nsswitch_unknown() {
    assert!(unhandled_with(
        vec![
            spec(Service::Files),
            spec(Service::Unknown),
            spec(Service::Dns)
        ],
        false
    ));
}

/// This port's own: a read that never returns, first or inside IsLikelySystemdResolved, never completes.
#[test]
fn never_returning_read_never_completes() {
    struct Spinning;
    impl ResolvReader for Spinning {
        fn get_res_state(&mut self) -> ResNinit {
            ResNinit::NeverReturns
        }
    }
    assert_eq!(
        read_dns_config(&mut Spinning, &mut basic_nsswitch_config),
        ConfigRead::NeverCompletes
    );

    struct SpinsOnSecondRead(Option<ResState>);
    impl ResolvReader for SpinsOnSecondRead {
        fn get_res_state(&mut self) -> ResNinit {
            self.0
                .take()
                .map_or(ResNinit::NeverReturns, ResNinit::Initialized)
        }
    }
    let mut reader = SpinsOnSecondRead(Some(initialize_res_state()));
    assert_eq!(
        read_dns_config(&mut reader, &mut || vec![
            spec(Service::Files),
            spec(Service::Resolve)
        ]),
        ConfigRead::NeverCompletes
    );
}
