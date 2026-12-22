//! net/dns/nsswitch_reader_unittest.cc at 159.0.8154.112, case for case. ActualReadAndParseHosts reads the
//! machine's file, so it is ported beside the zone's ReadNsswitch.

use super::nsswitch_reader::{
    Action, Service, ServiceAction, ServiceSpecification, Status, parse_hosts,
};

fn spec(service: Service, actions: &[(bool, Status, Action)]) -> ServiceSpecification {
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

#[test]
fn file_read_error_results_in_default() {
    assert_eq!(
        parse_hosts("".as_bytes()),
        [spec(Service::Files, &[]), spec(Service::Dns, &[])]
    );
}

#[test]
fn missing_hosts_results_in_default() {
    assert_eq!(
        parse_hosts("passwd: files ldap\nshadow: files\ngroup: files ldap\n".as_bytes()),
        [spec(Service::Files, &[]), spec(Service::Dns, &[])]
    );
}

#[test]
fn parses_all_known_services() {
    assert_eq!(
        parse_hosts("hosts: files dns mdns mdns4 mdns6 mdns_minimal mdns4_minimal mdns6_minimal myhostname resolve nis".as_bytes()),
        [spec(Service::Files, &[]), spec(Service::Dns, &[]), spec(Service::Mdns, &[]), spec(Service::Mdns4, &[]), spec(Service::Mdns6, &[]), spec(Service::MdnsMinimal, &[]), spec(Service::Mdns4Minimal, &[]), spec(Service::Mdns6Minimal, &[]), spec(Service::MyHostname, &[]), spec(Service::Resolve, &[]), spec(Service::Nis, &[])]
    );
}

#[test]
fn parses_repeated_services() {
    assert_eq!(
        parse_hosts("hosts: mdns4 mdns6 mdns6 myhostname".as_bytes()),
        [
            spec(Service::Mdns4, &[]),
            spec(Service::Mdns6, &[]),
            spec(Service::Mdns6, &[]),
            spec(Service::MyHostname, &[])
        ]
    );
}

#[test]
fn parses_all_known_actions() {
    assert_eq!(
        parse_hosts("hosts: files [UNAVAIL=RETURN] [UNAVAIL=CONTINUE] [UNAVAIL=MERGE]".as_bytes()),
        [spec(
            Service::Files,
            &[
                (false, Status::Unavailable, Action::Return),
                (false, Status::Unavailable, Action::Continue),
                (false, Status::Unavailable, Action::Merge)
            ]
        )]
    );
}

#[test]
fn parses_all_known_statuses() {
    assert_eq!(
        parse_hosts(
            "hosts: dns [SUCCESS=RETURN] [NOTFOUND=RETURN] [UNAVAIL=RETURN] [TRYAGAIN=RETURN]"
                .as_bytes()
        ),
        [spec(
            Service::Dns,
            &[
                (false, Status::Success, Action::Return),
                (false, Status::NotFound, Action::Return),
                (false, Status::Unavailable, Action::Return),
                (false, Status::TryAgain, Action::Return)
            ]
        )]
    );
}

#[test]
fn parses_repeated_actions() {
    assert_eq!(
        parse_hosts(
            "hosts: nis [!SUCCESS=RETURN] [NOTFOUND=RETURN] [NOTFOUND=RETURN] [!UNAVAIL=RETURN]"
                .as_bytes()
        ),
        [spec(
            Service::Nis,
            &[
                (true, Status::Success, Action::Return),
                (false, Status::NotFound, Action::Return),
                (false, Status::NotFound, Action::Return),
                (true, Status::Unavailable, Action::Return)
            ]
        )]
    );
}

#[test]
fn parses_combined_action_lists() {
    assert_eq!(
        parse_hosts("hosts: dns [SUCCESS=RETURN !NOTFOUND=RETURN UNAVAIL=RETURN] files".as_bytes()),
        [
            spec(
                Service::Dns,
                &[
                    (false, Status::Success, Action::Return),
                    (true, Status::NotFound, Action::Return),
                    (false, Status::Unavailable, Action::Return)
                ]
            ),
            spec(Service::Files, &[])
        ]
    );
}

#[test]
fn handles_atypical_whitespace() {
    assert_eq!(
        parse_hosts(
            " database:  service   \n\n   hosts: files\tdns   mdns4 \t mdns6    \t  \t\n\t\n"
                .as_bytes()
        ),
        [
            spec(Service::Files, &[]),
            spec(Service::Dns, &[]),
            spec(Service::Mdns4, &[]),
            spec(Service::Mdns6, &[])
        ]
    );
}

#[test]
fn handles_atypical_whitespace_in_actions() {
    assert_eq!(
        parse_hosts(
            "hosts: dns [ !UNAVAIL=MERGE \t NOTFOUND=RETURN\t][ UNAVAIL=CONTINUE]".as_bytes()
        ),
        [spec(
            Service::Dns,
            &[
                (true, Status::Unavailable, Action::Merge),
                (false, Status::NotFound, Action::Return),
                (false, Status::Unavailable, Action::Continue)
            ]
        )]
    );
}

#[test]
fn parses_actions_without_service() {
    assert_eq!(
        parse_hosts("hosts: [SUCCESS=RETURN]".as_bytes()),
        [spec(
            Service::Unknown,
            &[(false, Status::Success, Action::Return)]
        )]
    );
}

#[test]
fn parses_negated_actions() {
    assert_eq!(
        parse_hosts(
            "hosts: mdns_minimal [!UNAVAIL=RETURN] [NOTFOUND=CONTINUE] [!TRYAGAIN=CONTINUE]"
                .as_bytes()
        ),
        [spec(
            Service::MdnsMinimal,
            &[
                (true, Status::Unavailable, Action::Return),
                (false, Status::NotFound, Action::Continue),
                (true, Status::TryAgain, Action::Continue)
            ]
        )]
    );
}

#[test]
fn parses_unrecognized_service_as_unknown() {
    assert_eq!(
        parse_hosts("passwd: files\nhosts: files super_awesome_service myhostname".as_bytes()),
        [
            spec(Service::Files, &[]),
            spec(Service::Unknown, &[]),
            spec(Service::MyHostname, &[])
        ]
    );
}

#[test]
fn parses_unrecognized_status_as_unknown() {
    assert_eq!(
        parse_hosts("hosts: nis [HELLO=CONTINUE]\nshadow: service\ndatabase: cheese".as_bytes()),
        [spec(
            Service::Nis,
            &[(false, Status::Unknown, Action::Continue)]
        )]
    );
}

#[test]
fn parses_unrecognized_action_as_unknown() {
    assert_eq!(
        parse_hosts("more: service\nhosts: mdns6 [!UNAVAIL=HI]\nshadow: service".as_bytes()),
        [spec(
            Service::Mdns6,
            &[(true, Status::Unavailable, Action::Unknown)]
        )]
    );
}

#[test]
fn parses_invalid_actions_as_unknown() {
    assert_eq!(
        parse_hosts("hosts: mdns_minimal [a=b=c] nis".as_bytes()),
        [
            spec(
                Service::MdnsMinimal,
                &[(false, Status::Unknown, Action::Unknown)]
            ),
            spec(Service::Nis, &[])
        ]
    );
}

#[test]
fn ignores_invalidly_closed_actions() {
    assert_eq!(
        parse_hosts("hosts: myhostname [SUCCESS=MERGE".as_bytes()),
        [spec(
            Service::MyHostname,
            &[(false, Status::Success, Action::Merge)]
        )]
    );
}

#[test]
fn parses_services_after_invalidly_closed_actions_as_unknown() {
    assert_eq!(
        parse_hosts("hosts: resolve [SUCCESS=CONTINUE dns".as_bytes()),
        [spec(
            Service::Resolve,
            &[
                (false, Status::Success, Action::Continue),
                (false, Status::Unknown, Action::Unknown)
            ]
        )]
    );
}

#[test]
fn ignores_comments() {
    assert_eq!(
        parse_hosts("#hosts: files super_awesome_service myhostname\nnetmask: service".as_bytes()),
        [spec(Service::Files, &[]), spec(Service::Dns, &[])]
    );
}

#[test]
fn ignores_end_of_line_comments() {
    assert_eq!(
        parse_hosts("hosts: files super_awesome_service myhostname # dns".as_bytes()),
        [
            spec(Service::Files, &[]),
            spec(Service::Unknown, &[]),
            spec(Service::MyHostname, &[])
        ]
    );
}

#[test]
fn ignores_capitalization() {
    assert_eq!(
        parse_hosts("HoStS: mDNS6 [!uNaVaIl=MeRgE]".as_bytes()),
        [spec(
            Service::Mdns6,
            &[(true, Status::Unavailable, Action::Merge)]
        )]
    );
}

#[test]
fn ignores_empty_actions() {
    assert_eq!(
        parse_hosts("hosts: mdns_minimal [ \t ][] [ ]".as_bytes()),
        [spec(Service::MdnsMinimal, &[])]
    );
}

#[test]
fn ignores_repeated_action_brackets() {
    assert_eq!(
        parse_hosts("hosts: mdns [[SUCCESS=RETURN]]]dns".as_bytes()),
        [
            spec(Service::Mdns, &[(false, Status::Success, Action::Return)]),
            spec(Service::Dns, &[])
        ]
    );
}

#[test]
fn ignores_repeated_action_brackets_with_whitespace() {
    assert_eq!(
        parse_hosts("hosts: mdns [ [ SUCCESS=RETURN ]\t] ]\t  mdns6".as_bytes()),
        [
            spec(Service::Mdns, &[(false, Status::Success, Action::Return)]),
            spec(Service::Mdns6, &[])
        ]
    );
}

#[test]
fn rejects_non_sensical_action_brackets() {
    assert_eq!(
        parse_hosts("hosts: mdns4 [UNAVAIL[=MERGE]]".as_bytes()),
        [spec(
            Service::Mdns4,
            &[(false, Status::Unknown, Action::Merge)]
        )]
    );
}

#[test]
fn rejects_services_with_brackets() {
    assert_eq!(
        parse_hosts("hosts: se]r[vice[name".as_bytes()),
        [spec(Service::Unknown, &[])]
    );
}

#[test]
fn rejects_nested_action_brackets() {
    assert_eq!(
        parse_hosts("hosts: nis [SUCCESS=RETURN [NOTFOUND=CONTINUE] UNAVAIL=MERGE]".as_bytes()),
        [
            spec(
                Service::Nis,
                &[
                    (false, Status::Success, Action::Return),
                    (false, Status::Unknown, Action::Continue)
                ]
            ),
            spec(Service::Unknown, &[])
        ]
    );
}

#[test]
fn ignores_empty_action_with_repeated_brackets() {
    assert_eq!(
        parse_hosts("hosts: files [[[]]]] mdns".as_bytes()),
        [spec(Service::Files, &[]), spec(Service::Mdns, &[])]
    );
}

#[test]
fn ignores_empty_action_at_end_of_string() {
    assert_eq!(
        parse_hosts("hosts: dns [[".as_bytes()),
        [spec(Service::Dns, &[])]
    );
}
