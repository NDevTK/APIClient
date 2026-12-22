//! net/dns/dns_config_service_linux.cc at 159.0.8154.112: the DnsConfig read from resolv.conf and nsswitch.conf
//! (ConvertResStateToDnsConfig, IsNsswitchConfigCompatible and the ConfigReader's work). Reading the files and
//! watching them are the zone's: this crate does no I/O.

use std::collections::BTreeMap;

use super::dns_config::{DNS_DEFAULT_FALLBACK_PERIOD, DnsConfig};
use super::nsswitch_reader::{Action, Service, ServiceAction, ServiceSpecification, Status};
use super::public::res_state::{
    RES_DEFNAMES, RES_DNSRCH, RES_IGNTC, RES_INIT, RES_RECURSE, RES_ROTATE, RES_USE_DNSSEC,
    RES_USEVC, ResNinit, ResState,
};
use super::public::resolv_reader::{ResolvReader, get_nameservers};
use crate::base::time::TimeDelta;

/// ConvertResStateToDnsConfig: the configuration a resolver state gives, with unhandled_options set where it
/// asks for behaviour DnsClient does not have; None where it names no usable nameserver.
pub fn convert_res_state_to_dns_config(res: &ResState) -> Option<DnsConfig> {
    let nameservers = get_nameservers(res)?;
    debug_assert!(res.options & RES_INIT != 0);

    let mut dns_config = DnsConfig::new(nameservers);
    dns_config.search = res.dnsrch.clone();
    dns_config.ndots = i32::from(res.ndots);
    dns_config.fallback_period = TimeDelta::from_seconds(i64::from(res.retrans));
    dns_config.attempts = res.retry;
    dns_config.rotate = res.options & RES_ROTATE != 0;

    // DnsClient assumes these, which resolv.conf cannot normally clear.
    const REQUIRED_OPTIONS: u64 = RES_RECURSE | RES_DEFNAMES | RES_DNSRCH;
    if res.options & REQUIRED_OPTIONS != REQUIRED_OPTIONS {
        dns_config.unhandled_options = true;
        return Some(dns_config);
    }

    const UNHANDLED_OPTIONS: u64 = RES_USEVC | RES_IGNTC | RES_USE_DNSSEC;
    if res.options & UNHANDLED_OPTIONS != 0 {
        dns_config.unhandled_options = true;
        return Some(dns_config);
    }

    if dns_config.nameservers.is_empty() {
        return None;
    }

    // A nameserver of 0.0.0.0 makes the configuration invalid.
    if dns_config
        .nameservers
        .iter()
        .any(|nameserver| nameserver.address().is_zero())
    {
        return None;
    }
    Some(dns_config)
}

/// SetActionBehavior: adds `action`'s effect to `parsed_behavior`, a negated action setting every other status;
/// false where a status already has a different action.
fn set_action_behavior(
    action: &ServiceAction,
    parsed_behavior: &mut BTreeMap<Status, Action>,
) -> bool {
    if action.negated {
        for status in [
            Status::Success,
            Status::NotFound,
            Status::Unavailable,
            Status::TryAgain,
        ] {
            if status != action.status {
                let effective_action = ServiceAction {
                    negated: false,
                    status,
                    action: action.action,
                };
                if !set_action_behavior(&effective_action, parsed_behavior) {
                    return false;
                }
            }
        }
    } else if let Some(&existing) = parsed_behavior.get(&action.status) {
        if existing != action.action {
            return false;
        }
    } else {
        parsed_behavior.insert(action.status, action.action);
    }
    true
}

/// AreActionsCompatible: `actions` hold no unknown status or action, and their effect, with nsswitch's
/// defaults for the statuses they leave unset, matches every one of `expected_actions`.
fn are_actions_compatible(
    actions: &[ServiceAction],
    expected_actions: &[(Status, Action)],
) -> bool {
    let mut parsed_behavior = BTreeMap::new();

    for action in actions {
        if action.status == Status::Unknown || action.action == Action::Unknown {
            return false;
        }
        if !set_action_behavior(action, &mut parsed_behavior) {
            return false;
        }
    }

    parsed_behavior
        .entry(Status::Success)
        .or_insert(Action::Return);
    for status in [Status::NotFound, Status::Unavailable, Status::TryAgain] {
        parsed_behavior.entry(status).or_insert(Action::Continue);
    }

    expected_actions
        .iter()
        .all(|(status, action)| parsed_behavior.get(status) == Some(action))
}

/// IsNsswitchConfigCompatible: whether the hosts database resolves as Chrome's own client does (the hosts file,
/// then DNS, with the system resolver as the fallback), so the system's answer does not differ. None where
/// IsLikelySystemdResolved's read never returns.
pub fn is_nsswitch_config_compatible(
    nsswitch_hosts: &[ServiceSpecification],
    resolv_reader: &mut dyn ResolvReader,
) -> Option<bool> {
    let mut files_found = false;
    for specification in nsswitch_hosts {
        match specification.service {
            Service::Unknown => return Some(false),

            Service::Files => {
                if files_found {
                    return Some(false);
                }
                files_found = true;
                // Chrome uses the hosts file's hit and otherwise continues to DNS.
                if !are_actions_compatible(
                    &specification.actions,
                    &[
                        (Status::Success, Action::Return),
                        (Status::NotFound, Action::Continue),
                        (Status::Unavailable, Action::Continue),
                        (Status::TryAgain, Action::Continue),
                    ],
                ) {
                    return Some(false);
                }
            }

            Service::Resolve | Service::Dns => {
                if specification.service == Service::Resolve {
                    // nss-resolve counts as nss-dns where resolv.conf points at systemd-resolved, which also
                    // answers from the hosts file.
                    if !resolv_reader.is_likely_systemd_resolved()? {
                        return Some(false);
                    }
                    files_found = true;
                }
                if !files_found {
                    return Some(false);
                }
                // Chrome stops on a DNS result and otherwise falls back to the system resolver, so DNS need
                // only return on success, and later services do not matter.
                return Some(are_actions_compatible(
                    &specification.actions,
                    &[(Status::Success, Action::Return)],
                ));
            }

            Service::Mdns | Service::Mdns4 | Service::Mdns6 | Service::Nis => return Some(false),

            Service::MdnsMinimal | Service::Mdns4Minimal | Service::Mdns6Minimal => {
                // These answer UNAVAIL for every name Chrome resolves itself, since it hands *.local names to
                // the system resolver.
                if !are_actions_compatible(
                    &specification.actions,
                    &[(Status::Unavailable, Action::Continue)],
                ) {
                    return Some(false);
                }
            }

            Service::MyHostname => {
                if !are_actions_compatible(
                    &specification.actions,
                    &[
                        (Status::NotFound, Action::Continue),
                        (Status::Unavailable, Action::Continue),
                        (Status::TryAgain, Action::Continue),
                    ],
                ) {
                    return Some(false);
                }
            }
        }
    }
    Some(false)
}

/// What a ConfigReader's work gives: a configuration or none, or no answer ever.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigRead {
    Read(Option<DnsConfig>),
    NeverCompletes,
}

/// ConfigReader's WorkItem::DoWork: the resolver state's configuration, its fallback period set to Chrome's
/// default, unhandled where nsswitch.conf's hosts database is incompatible. `read_and_parse_hosts` is
/// NsswitchReader::ReadAndParseHosts: parse_hosts over the file ReadNsswitch read.
pub fn read_dns_config(
    resolv_reader: &mut dyn ResolvReader,
    read_and_parse_hosts: &mut dyn FnMut() -> Vec<ServiceSpecification>,
) -> ConfigRead {
    let mut dns_config = match resolv_reader.get_res_state() {
        ResNinit::NeverReturns => return ConfigRead::NeverCompletes,
        ResNinit::Failed => None,
        ResNinit::Initialized(res) => convert_res_state_to_dns_config(&res),
    };
    let Some(config) = dns_config.as_mut() else {
        return ConfigRead::Read(None);
    };

    config.fallback_period = DNS_DEFAULT_FALLBACK_PERIOD;

    if !config.unhandled_options {
        let nsswitch_hosts = read_and_parse_hosts();
        match is_nsswitch_config_compatible(&nsswitch_hosts, resolv_reader) {
            None => return ConfigRead::NeverCompletes,
            Some(compatible) => config.unhandled_options = !compatible,
        }
    }
    ConfigRead::Read(dns_config)
}
