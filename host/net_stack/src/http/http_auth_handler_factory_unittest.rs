//! net/http/http_auth_handler_factory_unittest.cc at 159.0.8154.112, case for case. The rows that need the
//! Digest, NTLM or Negotiate handler are not ported, since the registry holds Basic alone (its named residual);
//! LogCreateAuthHandlerResults reads the NetLog, which is not ported.

use std::rc::Rc;

use super::http_auth::{Scheme, Target};
use super::http_auth_challenge_tokenizer::HttpAuthChallengeTokenizer;
use super::http_auth_handler::HttpAuthHandler;
use super::http_auth_handler_factory::*;
use super::http_auth_preferences::HttpAuthPreferences;
use crate::base::net_errors::{ERR_UNSUPPORTED_AUTH_SCHEME, NetError, OK};
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::base::scheme_host_port::SchemeHostPort;
use crate::ssl::ssl_info::SslInfo;
use url::Url;

/// A factory that makes no handler and answers a fixed code.
struct MockHttpAuthHandlerFactory {
    return_code: NetError,
    http_auth_preferences: Option<Rc<HttpAuthPreferences>>,
}

impl MockHttpAuthHandlerFactory {
    fn new(return_code: NetError) -> Box<Self> {
        Box::new(Self {
            return_code,
            http_auth_preferences: None,
        })
    }
}

impl HttpAuthHandlerFactory for MockHttpAuthHandlerFactory {
    fn create_auth_handler(
        &mut self,
        _challenge: &HttpAuthChallengeTokenizer<'_>,
        _target: Target,
        _ssl_info: &SslInfo,
        _network_anonymization_key: &NetworkAnonymizationKey,
        _scheme_host_port: &SchemeHostPort,
        _reason: CreateReason,
        _nonce_count: i32,
        handler: &mut Option<Box<dyn HttpAuthHandler>>,
    ) -> NetError {
        *handler = None;
        self.return_code
    }

    fn http_auth_preferences(&self) -> Option<&Rc<HttpAuthPreferences>> {
        self.http_auth_preferences.as_ref()
    }

    fn set_http_auth_preferences(&mut self, prefs: Option<Rc<HttpAuthPreferences>>) {
        self.http_auth_preferences = prefs;
    }
}

fn origin(url: &str) -> SchemeHostPort {
    SchemeHostPort::from_url(&Url::parse(url, None).expect("an address"))
}

fn create(
    factory: &mut dyn HttpAuthHandlerFactory,
    challenge: &str,
    target: Target,
    scheme_host_port: &SchemeHostPort,
) -> (NetError, Option<Box<dyn HttpAuthHandler>>) {
    let mut handler = None;
    let rv = factory.create_auth_handler_from_string(
        challenge.as_bytes(),
        target,
        &SslInfo::default(),
        &NetworkAnonymizationKey::default(),
        scheme_host_port,
        &mut handler,
    );
    (rv, handler)
}

#[test]
fn registry_factory() {
    let mut registry_factory = HttpAuthHandlerRegistryFactory::new(None);
    let scheme_host_port = origin("https://www.google.com");
    const K_BASIC_RETURN_CODE: NetError = -1;
    const K_DIGEST_RETURN_CODE: NetError = -2;
    const K_DIGEST_RETURN_CODE_REPLACE: NetError = -3;
    let rv = |f: &mut HttpAuthHandlerRegistryFactory, c| {
        create(f, c, Target::Server, &scheme_host_port).0
    };

    // No scheme is supported at first.
    assert_eq!(
        rv(&mut registry_factory, "Basic"),
        ERR_UNSUPPORTED_AUTH_SCHEME
    );

    // One scheme.
    registry_factory.register_scheme_factory(
        "Basic",
        Some(MockHttpAuthHandlerFactory::new(K_BASIC_RETURN_CODE)),
    );
    assert_eq!(rv(&mut registry_factory, "Basic"), K_BASIC_RETURN_CODE);
    assert_eq!(
        rv(&mut registry_factory, "Digest"),
        ERR_UNSUPPORTED_AUTH_SCHEME
    );

    // Several schemes.
    registry_factory.register_scheme_factory(
        "Digest",
        Some(MockHttpAuthHandlerFactory::new(K_DIGEST_RETURN_CODE)),
    );
    assert_eq!(rv(&mut registry_factory, "Basic"), K_BASIC_RETURN_CODE);
    assert_eq!(rv(&mut registry_factory, "Digest"), K_DIGEST_RETURN_CODE);

    // Scheme names are case-insensitive.
    assert_eq!(rv(&mut registry_factory, "basic"), K_BASIC_RETURN_CODE);

    // Replacing a scheme's factory.
    registry_factory.register_scheme_factory(
        "Digest",
        Some(MockHttpAuthHandlerFactory::new(
            K_DIGEST_RETURN_CODE_REPLACE,
        )),
    );
    assert_eq!(rv(&mut registry_factory, "Basic"), K_BASIC_RETURN_CODE);
    assert_eq!(
        rv(&mut registry_factory, "Digest"),
        K_DIGEST_RETURN_CODE_REPLACE
    );
}

#[test]
fn default_factory() {
    let mut factory = HttpAuthHandlerRegistryFactory::create_default(None);
    let server_scheme_host_port = origin("http://www.example.com");
    {
        let (rv, handler) = create(
            &mut factory,
            "Basic realm=\"FooBar\"",
            Target::Server,
            &server_scheme_host_port,
        );
        assert_eq!(rv, OK);
        let handler = handler.unwrap();
        assert_eq!(handler.auth_scheme(), Scheme::Basic);
        assert_eq!(handler.realm(), "FooBar");
        assert_eq!(handler.target(), Target::Server);
        assert!(!handler.encrypts_identity());
        assert!(!handler.is_connection_based());
    }
    {
        let (rv, handler) = create(
            &mut factory,
            "UNSUPPORTED realm=\"FooBar\"",
            Target::Server,
            &server_scheme_host_port,
        );
        assert_eq!(rv, ERR_UNSUPPORTED_AUTH_SCHEME);
        assert!(handler.is_none());
    }
}

/// With Basic forbidden over HTTP and a filter letting only https://www.example.com use every scheme, a
/// cleartext challenger's Basic challenge is refused.
#[test]
fn http_auth_url_filter() {
    let mut http_auth_preferences = HttpAuthPreferences::default();
    http_auth_preferences.set_basic_over_http_enabled(false);
    let allowed = origin("https://www.example.com");
    http_auth_preferences.set_http_auth_scheme_filter(Box::new(move |shp| *shp == allowed));
    let mut factory =
        HttpAuthHandlerRegistryFactory::create_default(Some(Rc::new(http_auth_preferences)));
    let nonsecure_origin = origin("http://www.example.com");
    let secure_origin = origin("https://www.example.com");
    for target in [Target::Server, Target::Proxy] {
        for (expected_net_error, origin, challenge) in [
            (OK, &secure_origin, "Basic realm=\"FooBar\""),
            (
                ERR_UNSUPPORTED_AUTH_SCHEME,
                &nonsecure_origin,
                "Basic realm=\"FooBar\"",
            ),
        ] {
            assert_eq!(
                create(&mut factory, challenge, target, origin).0,
                expected_net_error
            );
        }
    }
}

#[test]
fn basic_factory_respects_http_enabled_pref() {
    let mut factory = HttpAuthHandlerRegistryFactory::create_default(None);
    let mut http_auth_preferences = HttpAuthPreferences::default();
    http_auth_preferences.set_basic_over_http_enabled(false);
    let http_auth_preferences = Rc::new(http_auth_preferences);
    for scheme in [
        K_BASIC_AUTH_SCHEME,
        K_DIGEST_AUTH_SCHEME,
        K_NTLM_AUTH_SCHEME,
        K_NEGOTIATE_AUTH_SCHEME,
    ] {
        factory.set_scheme_http_auth_preferences(scheme, Some(http_auth_preferences.clone()));
    }
    let nonsecure_scheme_host_port = origin("http://www.example.com");
    let secure_scheme_host_port = origin("https://www.example.com");
    for target in [Target::Server, Target::Proxy] {
        for (expected_net_error, scheme_host_port, challenge) in [
            (OK, &secure_scheme_host_port, "Basic realm=\"FooBar\""),
            (
                ERR_UNSUPPORTED_AUTH_SCHEME,
                &nonsecure_scheme_host_port,
                "Basic realm=\"FooBar\"",
            ),
        ] {
            assert_eq!(
                create(&mut factory, challenge, target, scheme_host_port).0,
                expected_net_error
            );
        }
    }
}
