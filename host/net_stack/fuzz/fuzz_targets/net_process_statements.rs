//! The zone's reading of what the network process states (host/net's protocol.rs and tls_sessions.rs): the
//! process parses every server's bytes and may be compromised, so its messages are input to the zone. The input
//! is one message payload; one that decodes encodes to the same message again, and a Sessions or Released
//! statement goes to a TlsSessions that handed connection 0, which must refuse a malformed one rather than panic,
//! and a ProxyAuthChallenge's head is parsed as the zone parses it.

#![no_main]

use apiclient_net::protocol::FromProcess;
use apiclient_net::tls_sessions::TlsSessions;
use apiclient_net_stack::base::host_port_pair::HostPortPair;
use apiclient_net_stack::base::ip_address::IpAddress;
use apiclient_net_stack::base::privacy_mode::PrivacyMode;
use apiclient_net_stack::base::proxy_chain::ProxyChain;
use apiclient_net_stack::http::http_response_headers::HttpResponseHeaders;

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(message) = FromProcess::decode(data) else {
        return;
    };
    // One frame: the u32 length and the continuation byte precede the payload.
    let encoded = message.encode();
    assert_eq!(FromProcess::decode(&encoded[5..]).as_ref(), Ok(&message));
    let mut sessions = TlsSessions::default();
    let (connection, _) = sessions.offer(
        HostPortPair::new("example.test", 443),
        "https://example.test",
        PrivacyMode::Disabled,
        &ProxyChain::direct(),
        IpAddress::from_bytes(&[127, 0, 0, 1]),
    );
    assert_eq!(connection, 0);
    match message {
        FromProcess::Sessions {
            connection,
            sessions: s,
        } => {
            let learnt = sessions.learn(connection, &s);
            if connection != 0 {
                assert!(
                    learnt.is_err(),
                    "a connection the zone did not hand states nothing"
                );
            }
        }
        FromProcess::Released { connection } => {
            assert_eq!(sessions.release(connection).is_ok(), connection == 0);
        }
        // The zone reads a challenge's head as HttpResponseHeaders, which must take any bytes the process states.
        FromProcess::ProxyAuthChallenge { head, .. } => {
            let _ = HttpResponseHeaders::new(&head).response_code();
        }
        // Each answers or asks for a send, which the zone checks against the sends it has out.
        FromProcess::Reply { .. }
        | FromProcess::Error { .. }
        | FromProcess::Connect { .. }
        | FromProcess::JobEnded { .. }
        | FromProcess::Written { .. } => {}
    }
});
