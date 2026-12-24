//! net/http/http_auth_controller_unittest.cc at 159.0.8154.112, case for case. Logging reads the NetLog, which is
//! not ported. ConnectionBasedHandlerDroppedOnCertificateChange's second certificate is ok_cert_by_intermediate.pem
//! where Chrome's is wildcard.pem, which is not checked in; any leaf other than ok_cert.pem's serves.

use std::cell::RefCell;
use std::rc::Rc;

use super::http_auth::{Scheme, Target};
use super::http_auth_cache::HttpAuthCache;
use super::http_auth_challenge_tokenizer::HttpAuthChallengeTokenizer;
use super::http_auth_controller::HttpAuthController;
use super::http_auth_handler::HttpAuthHandler;
use super::http_auth_handler_mock::{HttpAuthHandlerMock, MockFactory, State};
use super::http_request_headers::{HttpRequestHeaders, K_AUTHORIZATION};
use super::http_request_info::HttpRequestInfo;
use super::http_response_headers::HttpResponseHeaders;
use super::http_util::assemble_raw_headers;
use crate::base::auth::AuthCredentials;
use crate::base::net_errors::*;
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::base::scheme_host_port::SchemeHostPort;
use crate::base::time::{Clock, Time, TimeTicks};
use crate::ssl::ssl_info::SslInfo;
use crate::test::cert_test_util::create_certificate_list_from_file;
use url::Url;

/// A tick clock that stays at zero; none of these cases reads the cache's LRU order.
struct ZeroClock;

impl Clock for ZeroClock {
    fn now(&mut self) -> Time {
        unreachable!("the cache reads no wall clock")
    }
    fn now_ticks(&mut self) -> TimeTicks {
        TimeTicks::default()
    }
}

fn dummy_auth_cache() -> Rc<RefCell<HttpAuthCache>> {
    Rc::new(RefCell::new(HttpAuthCache::new(false, Box::new(ZeroClock))))
}

fn headers_from_string(string: &str) -> HttpResponseHeaders {
    HttpResponseHeaders::new(&assemble_raw_headers(string.as_bytes()))
}

fn request(url: &str) -> HttpRequestInfo {
    HttpRequestInfo {
        method: b"GET".to_vec(),
        ..HttpRequestInfo::new(Url::parse(url, None).expect("an address"))
    }
}

fn controller(
    target: Target,
    url: &str,
    cache: Rc<RefCell<HttpAuthCache>>,
    factory: Rc<RefCell<MockFactory>>,
) -> HttpAuthController {
    HttpAuthController::new(
        target,
        &Url::parse(url, None).expect("an address"),
        &NetworkAnonymizationKey::default(),
        cache,
        factory,
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HandlerRunMode {
    Sync,
    Async,
}

/// RunSingleRoundAuthTest: one round with a handler whose token answers `handler_rv`, which the controller
/// turns into `expected_controller_rv`, disabling the scheme or not.
fn run_single_round_auth_test(
    run_mode: HandlerRunMode,
    handler_rv: NetError,
    expected_controller_rv: NetError,
    scheme_disabled: bool,
) {
    let request = request("http://example.com");
    let headers = headers_from_string("HTTP/1.1 407\r\nProxy-Authenticate: MOCK foo\r\n\r\n");
    let mut auth_handler = HttpAuthHandlerMock::default();
    auth_handler.set_generate_expectation(run_mode == HandlerRunMode::Async, handler_rv);
    let factory = Rc::new(RefCell::new(MockFactory::default()));
    factory
        .borrow_mut()
        .add_mock_handler(Box::new(auth_handler), Target::Proxy);
    factory.borrow_mut().set_do_init_from_challenge(true);

    let mut controller = controller(
        Target::Proxy,
        "http://example.com",
        dummy_auth_cache(),
        factory,
    );
    assert_eq!(
        controller.handle_auth_challenge(&headers, &SslInfo::default(), false, false),
        OK
    );
    assert!(controller.have_auth_handler());
    controller.reset_auth(&AuthCredentials::default());
    assert!(controller.have_auth());

    let rv = controller.maybe_generate_auth_token(&request, &SslInfo::default());
    if run_mode == HandlerRunMode::Async {
        assert_eq!(rv, ERR_IO_PENDING);
        assert!(controller.has_posted_tasks());
        assert_eq!(controller.run_posted_tasks(), Some(expected_controller_rv));
    } else {
        assert_eq!(rv, expected_controller_rv);
    }
    assert_eq!(
        controller.is_auth_scheme_disabled(Scheme::Mock),
        scheme_disabled
    );
}

/// A token that fails permanently disables the scheme; one that fails for the identity does not; any other
/// failure is the request's.
#[test]
fn permanent_errors() {
    // A library error the controller does not handle disables the scheme.
    run_single_round_auth_test(
        HandlerRunMode::Sync,
        ERR_UNEXPECTED_SECURITY_LIBRARY_STATUS,
        OK,
        true,
    );
    // ERR_MISSING_AUTH_CREDENTIALS with explicit credentials allowed leaves the scheme usable.
    run_single_round_auth_test(
        HandlerRunMode::Async,
        ERR_MISSING_AUTH_CREDENTIALS,
        OK,
        false,
    );
    // An unexpected error is the request's.
    run_single_round_auth_test(HandlerRunMode::Async, ERR_UNEXPECTED, ERR_UNEXPECTED, false);
    // ERR_INVALID_AUTH_CREDENTIALS invalidates the handler and the identity, not the scheme.
    run_single_round_auth_test(
        HandlerRunMode::Async,
        ERR_INVALID_AUTH_CREDENTIALS,
        OK,
        false,
    );
}

/// A mock that allows only default credentials, unless its challenge is Basic, which allows explicit ones and
/// ranks below Mock. As in Chrome's, set_connection_based after Init leaves the properties Init set.
fn no_explicit_credentials_handler(
    expected_rv: NetError,
    scheme: Scheme,
) -> Box<HttpAuthHandlerMock> {
    let mut handler = HttpAuthHandlerMock::default();
    handler.set_generate_expectation(false, expected_rv);
    handler.set_on_init(Box::new(
        move |h: &mut HttpAuthHandlerMock, challenge: &HttpAuthChallengeTokenizer<'_>| {
            h.set_allows_default_credentials(true);
            h.set_allows_explicit_credentials(false);
            h.set_connection_based(true);
            if challenge.auth_scheme() == "basic" {
                h.fields_mut().auth_scheme = Some(Scheme::Basic);
                h.fields_mut().score -= 1;
                h.set_allows_explicit_credentials(true);
            }
            assert_eq!(h.fields().auth_scheme, Some(scheme));
        },
    ));
    Box::new(handler)
}

/// A scheme that allows no explicit credentials is disabled once its default credentials fail, and the next
/// challenge falls back to one that does.
#[test]
fn no_explicit_credentials_allowed() {
    let request = request("http://example.com");
    let mut request_headers = HttpRequestHeaders::new();
    let headers = headers_from_string(
        "HTTP/1.1 401\r\nWWW-Authenticate: Mock\r\nWWW-Authenticate: Basic\r\n\r\n",
    );

    let factory = Rc::new(RefCell::new(MockFactory::default()));
    {
        let mut f = factory.borrow_mut();
        // Handlers for the first attempt at authentication: Mock allows only default credentials, which
        // succeed.
        f.add_mock_handler(
            no_explicit_credentials_handler(OK, Scheme::Mock),
            Target::Server,
        );
        f.add_mock_handler(
            no_explicit_credentials_handler(ERR_UNEXPECTED, Scheme::Basic),
            Target::Server,
        );
        // Handlers for the second attempt: Mock is rejected, and is disabled once its default credentials are
        // used up, so Basic is chosen.
        f.add_mock_handler(
            no_explicit_credentials_handler(ERR_UNEXPECTED, Scheme::Mock),
            Target::Server,
        );
        f.add_mock_handler(
            no_explicit_credentials_handler(ERR_UNEXPECTED, Scheme::Basic),
            Target::Server,
        );
        // Handlers for the third attempt, with Basic.
        f.add_mock_handler(
            no_explicit_credentials_handler(ERR_UNEXPECTED, Scheme::Mock),
            Target::Server,
        );
        f.add_mock_handler(
            no_explicit_credentials_handler(OK, Scheme::Basic),
            Target::Server,
        );
        f.set_do_init_from_challenge(true);
    }

    let mut controller = controller(
        Target::Server,
        "http://example.com",
        dummy_auth_cache(),
        factory,
    );
    assert_eq!(
        controller.handle_auth_challenge(&headers, &SslInfo::default(), false, false),
        OK
    );
    assert!(controller.have_auth_handler());
    controller.reset_auth(&AuthCredentials::default());
    assert!(controller.have_auth());

    // The default credentials are used.
    assert_eq!(
        controller.maybe_generate_auth_token(&request, &SslInfo::default()),
        OK
    );
    controller.add_authorization_header(&mut request_headers);

    // The challenge rejects them; Mock is disabled and Basic asks for explicit credentials.
    assert_eq!(
        controller.handle_auth_challenge(&headers, &SslInfo::default(), false, false),
        OK
    );
    assert!(controller.have_auth_handler());
    controller.reset_auth(&AuthCredentials::new("Hello", ""));
    assert!(controller.have_auth());
    assert!(controller.is_auth_scheme_disabled(Scheme::Mock));
    assert!(!controller.is_auth_scheme_disabled(Scheme::Basic));

    // The explicit credentials are used.
    assert_eq!(
        controller.maybe_generate_auth_token(&request, &SslInfo::default()),
        OK
    );
}

/// The first certificate of `file`, as SSLInfo's.
fn ssl_info_with(file: &str) -> SslInfo {
    SslInfo {
        cert: Some(create_certificate_list_from_file(file).remove(0)),
        ..SslInfo::default()
    }
}

/// Two rounds of a connection-based handler over a challenger certificate that is or is not unchanged: whether
/// the second queued handler was made.
fn connection_based_second_round(ssl_info1: &SslInfo, ssl_info2: &SslInfo) -> State {
    let request = request("https://example.com");
    let initial_headers = headers_from_string("HTTP/1.1 401\r\nWWW-Authenticate: Mock\r\n\r\n");
    let continuation_headers =
        headers_from_string("HTTP/1.1 401\r\nWWW-Authenticate: Mock token\r\n\r\n");

    let factory = Rc::new(RefCell::new(MockFactory::default()));
    factory.borrow_mut().set_do_init_from_challenge(true);
    let mut first_handler = HttpAuthHandlerMock::default();
    first_handler.set_connection_based(true);
    factory
        .borrow_mut()
        .add_mock_handler(Box::new(first_handler), Target::Server);
    let mut second_handler = HttpAuthHandlerMock::default();
    second_handler.set_connection_based(true);
    let second_handler_observations = second_handler.observations();
    factory
        .borrow_mut()
        .add_mock_handler(Box::new(second_handler), Target::Server);

    let mut controller = controller(
        Target::Server,
        "https://example.com",
        dummy_auth_cache(),
        factory,
    );
    assert_eq!(
        controller.handle_auth_challenge(&initial_headers, ssl_info1, false, false),
        OK
    );
    assert!(controller.have_auth_handler());
    controller.reset_auth(&AuthCredentials::new("user", "pass"));
    assert!(controller.have_auth());
    assert_eq!(
        controller.maybe_generate_auth_token(&request, ssl_info1),
        OK
    );

    assert_eq!(
        controller.handle_auth_challenge(&continuation_headers, ssl_info2, false, false),
        OK
    );
    assert!(controller.have_auth_handler());
    second_handler_observations.borrow().state
}

/// With the certificate unchanged, the connection-based handler continues and the second is never made.
#[test]
fn connection_based_handler_reused_when_certificate_unchanged() {
    let ssl_info = ssl_info_with("ok_cert.pem");
    assert_eq!(
        connection_based_second_round(&ssl_info, &ssl_info),
        State::WaitForInit
    );
}

/// With another certificate, the connection-based handler is dropped and the second is made.
#[test]
fn connection_based_handler_dropped_on_certificate_change() {
    let ssl_info1 = ssl_info_with("ok_cert.pem");
    let ssl_info2 = ssl_info_with("ok_cert_by_intermediate.pem");
    assert!(
        !ssl_info1
            .cert
            .as_ref()
            .unwrap()
            .equals_excluding_chain(ssl_info2.cert.as_ref().unwrap())
    );
    assert_ne!(
        connection_based_second_round(&ssl_info1, &ssl_info2),
        State::WaitForInit
    );
}

#[test]
fn matches_scheme_host_port() {
    let controller = controller(
        Target::Proxy,
        "http://proxy.example.com:8080/",
        dummy_auth_cache(),
        Rc::new(RefCell::new(MockFactory::default())),
    );
    let shp = |url: &str| SchemeHostPort::from_url(&Url::parse(url, None).expect("an address"));
    assert!(controller.matches_scheme_host_port(&shp("http://proxy.example.com:8080")));
    assert!(!controller.matches_scheme_host_port(&shp("http://proxy.example.com:80")));
    assert!(!controller.matches_scheme_host_port(&shp("http://other.example.com:8080")));
    assert!(!controller.matches_scheme_host_port(&shp("https://proxy.example.com:8080")));
}

/// A controller with an identity for a handler made over one certificate, then asked for a token over another.
fn token_after_certificate_change(connection_based: bool) -> HttpAuthController {
    let ssl_info1 = ssl_info_with("ok_cert.pem");
    let ssl_info2 = ssl_info_with("ok_cert_by_intermediate.pem");
    let factory = Rc::new(RefCell::new(MockFactory::default()));
    factory.borrow_mut().set_do_init_from_challenge(true);
    let mut handler = HttpAuthHandlerMock::default();
    handler.set_connection_based(connection_based);
    factory
        .borrow_mut()
        .add_mock_handler(Box::new(handler), Target::Server);
    let mut controller = controller(
        Target::Server,
        "https://example.com",
        dummy_auth_cache(),
        factory,
    );
    let headers = headers_from_string("HTTP/1.1 401\r\nWWW-Authenticate: Mock\r\n\r\n");
    assert_eq!(
        controller.handle_auth_challenge(&headers, &ssl_info1, false, false),
        OK
    );
    assert!(controller.have_auth_handler());
    controller.reset_auth(&AuthCredentials::new("user", "pass"));
    assert!(controller.have_auth());
    assert_eq!(
        controller.maybe_generate_auth_token(&request("https://example.com"), &ssl_info2),
        OK
    );
    controller
}

/// ConnectionBasedHandlerDroppedOnCertificateChangeBeforeGenerate: no token comes from the first connection's
/// handler.
#[test]
fn connection_based_handler_dropped_on_certificate_change_before_generate() {
    let controller = token_after_certificate_change(true);
    assert!(!controller.have_auth_handler());
    assert!(!controller.have_auth());
}

/// NonConnectionBasedHandlerKeptOnCertificateChangeBeforeGenerate.
#[test]
fn non_connection_based_handler_kept_on_certificate_change_before_generate() {
    let mut controller = token_after_certificate_change(false);
    assert!(controller.have_auth_handler());
    assert!(controller.have_auth());
    let mut request_headers = HttpRequestHeaders::new();
    controller.add_authorization_header(&mut request_headers);
    assert!(request_headers.get_header(K_AUTHORIZATION).is_some());
}
