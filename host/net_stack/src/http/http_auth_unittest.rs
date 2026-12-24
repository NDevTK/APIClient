//! net/http/http_auth_unittest.cc at 159.0.8154.112, case for case. ChooseBestChallenge's rows that need the
//! Digest, NTLM or Negotiate handler are not ported: the factory registers Basic alone (its named residual).

use std::collections::BTreeSet;

use super::http_auth::*;
use super::http_auth_challenge_tokenizer::HttpAuthChallengeTokenizer;
use super::http_auth_handler::HttpAuthHandler;
use super::http_auth_handler_factory::HttpAuthHandlerRegistryFactory;
use super::http_auth_handler_mock::HttpAuthHandlerMock;
use super::http_response_headers::HttpResponseHeaders;
use super::http_util::assemble_raw_headers;
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::base::scheme_host_port::SchemeHostPort;
use crate::ssl::ssl_info::SslInfo;
use url::Url;

fn create_mock_handler(connection_based: bool) -> HttpAuthHandlerMock {
    let mut auth_handler = HttpAuthHandlerMock::default();
    auth_handler.set_connection_based(connection_based);
    let challenge = HttpAuthChallengeTokenizer::new(b"Basic");
    let scheme_host_port =
        SchemeHostPort::from_url(&Url::parse("https://www.example.com", None).expect("an address"));
    assert!(auth_handler.init_from_challenge(
        &challenge,
        Target::Server,
        &SslInfo::default(),
        &NetworkAnonymizationKey::default(),
        &scheme_host_port,
    ));
    auth_handler
}

fn headers_from_response_text(response: &str) -> HttpResponseHeaders {
    HttpResponseHeaders::new(&assemble_raw_headers(response.as_bytes()))
}

fn handle(
    connection_based: bool,
    headers_text: &str,
    challenge_used: &mut Vec<u8>,
) -> AuthorizationResult {
    let mut mock_handler = create_mock_handler(connection_based);
    let headers = headers_from_response_text(headers_text);
    handle_challenge_response(
        &mut mock_handler,
        &headers,
        Target::Server,
        &BTreeSet::new(),
        challenge_used,
    )
}

#[test]
fn choose_best_challenge_cases() {
    // (headers, the chosen scheme (None for AUTH_SCHEME_MAX), its realm)
    let tests: [(&str, Option<Scheme>, &str); 3] = [
        // Basic is the only challenge type, pick it.
        (
            "Y: Digest realm=\"X\", nonce=\"aaaaaaaaaa\"\nwww-authenticate: Basic realm=\"BasicRealm\"\n",
            Some(Scheme::Basic),
            "BasicRealm",
        ),
        // Fake is the only challenge type, but it is unsupported.
        (
            "Y: Digest realm=\"FooBar\", nonce=\"aaaaaaaaaa\"\nwww-authenticate: Fake realm=\"FooBar\"\n",
            None,
            "",
        ),
        // An empty header.
        (
            "Y: Digest realm=\"X\", nonce=\"aaaaaaaaaa\"\nwww-authenticate:\n",
            None,
            "",
        ),
    ];
    let scheme_host_port =
        SchemeHostPort::from_url(&Url::parse("http://www.example.com", None).expect("an address"));
    let mut factory = HttpAuthHandlerRegistryFactory::create_default(None);
    for (headers, challenge_scheme, challenge_realm) in tests {
        let headers = headers_from_response_text(&format!("HTTP/1.1 401 Unauthorized\n{headers}"));
        let handler = choose_best_challenge(
            &mut factory,
            &headers,
            &SslInfo::default(),
            &NetworkAnonymizationKey::default(),
            Target::Server,
            &scheme_host_port,
            &BTreeSet::new(),
        );
        match handler {
            Some(handler) => {
                assert_eq!(Some(handler.auth_scheme()), challenge_scheme);
                assert_eq!(handler.realm(), challenge_realm);
            }
            None => {
                assert_eq!(challenge_scheme, None);
                assert_eq!(challenge_realm, "");
            }
        }
    }
}

#[test]
fn handle_challenge_response_cases() {
    let mut challenge_used = Vec::new();
    let mock_challenge = "HTTP/1.1 401 Unauthorized\nWWW-Authenticate: Mock token_here\n";
    let basic_challenge = "HTTP/1.1 401 Unauthorized\nWWW-Authenticate: Basic realm=\"happy\"\n";
    let missing_challenge = "HTTP/1.1 401 Unauthorized\n";
    let empty_challenge = "HTTP/1.1 401 Unauthorized\nWWW-Authenticate: \n";
    let basic_and_mock_challenges = "HTTP/1.1 401 Unauthorized\nWWW-Authenticate: Basic realm=\"happy\"\nWWW-Authenticate: Mock token_here\n";
    let two_mock_challenges = "HTTP/1.1 401 Unauthorized\nWWW-Authenticate: Mock token_a\nWWW-Authenticate: Mock token_b\n";

    // A request-based scheme reads any new challenge as a rejection of the attempt.
    for (headers, used) in [
        (mock_challenge, "Mock token_here"),
        (basic_challenge, ""),
        (missing_challenge, ""),
        (empty_challenge, ""),
        (basic_and_mock_challenges, "Mock token_here"),
        (two_mock_challenges, "Mock token_a"),
    ] {
        assert_eq!(
            handle(false, headers, &mut challenge_used),
            AuthorizationResult::Reject
        );
        assert_eq!(challenge_used, used.as_bytes());
    }

    // A connection-based scheme reads a new challenge of its own scheme as the attempt continuing, and none as
    // a rejection.
    for (headers, result, used) in [
        (
            mock_challenge,
            AuthorizationResult::Accept,
            "Mock token_here",
        ),
        (basic_challenge, AuthorizationResult::Reject, ""),
        (missing_challenge, AuthorizationResult::Reject, ""),
        (empty_challenge, AuthorizationResult::Reject, ""),
        (
            basic_and_mock_challenges,
            AuthorizationResult::Accept,
            "Mock token_here",
        ),
        (
            two_mock_challenges,
            AuthorizationResult::Accept,
            "Mock token_a",
        ),
    ] {
        assert_eq!(handle(true, headers, &mut challenge_used), result);
        assert_eq!(challenge_used, used.as_bytes());
    }
}

#[test]
fn get_challenge_header_name_cases() {
    assert_eq!(
        get_challenge_header_name(Target::Server),
        b"WWW-Authenticate"
    );
    assert_eq!(
        get_challenge_header_name(Target::Proxy),
        b"Proxy-Authenticate"
    );
}

#[test]
fn get_authorization_header_name_cases() {
    assert_eq!(
        get_authorization_header_name(Target::Server),
        b"Authorization"
    );
    assert_eq!(
        get_authorization_header_name(Target::Proxy),
        b"Proxy-Authorization"
    );
}
