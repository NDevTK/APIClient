//! Chromium net/http/http_auth_handler_basic.cc at 159.0.8154.112: the Basic scheme (RFC 7617 The 'Basic' HTTP
//! Authentication Scheme): one round, whose credentials field is `Basic` and the base64 of `user:password` in
//! UTF-8.

use std::rc::Rc;
use unicode::normal::{Form, normalized};

use super::http_auth::{AuthorizationResult, Scheme, Target};
use super::http_auth_challenge_tokenizer::HttpAuthChallengeTokenizer;
use super::http_auth_handler::{HttpAuthHandler, HttpAuthHandlerFields};
use super::http_auth_handler_factory::{CreateReason, HttpAuthHandlerFactory, K_BASIC_AUTH_SCHEME};
use super::http_auth_preferences::HttpAuthPreferences;
use super::http_request_info::HttpRequestInfo;
use crate::base::auth::AuthCredentials;
use crate::base::base64::base64_encode;
use crate::base::net_errors::{ERR_INVALID_RESPONSE, ERR_UNSUPPORTED_AUTH_SCHEME, NetError, OK};
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::base::scheme_host_port::SchemeHostPort;
use crate::ssl::ssl_info::SslInfo;

/// ParseRealm: the last `realm` parameter, read as ISO-8859-1 and normalized to NFC as
/// ConvertToUtf8AndNormalize does; "" with none. None when the parameters do not parse.
fn parse_realm(tokenizer: &HttpAuthChallengeTokenizer<'_>) -> Option<String> {
    let mut realm = String::new();
    let mut parameters = tokenizer.param_pairs();
    while parameters.get_next() {
        if !parameters.name().eq_ignore_ascii_case(b"realm") {
            continue;
        }
        let latin1 = parameters.value().iter().map(|&b| u32::from(b));
        let composed = normalized(latin1, Form::Nfc).into_iter();
        realm = composed
            .map(|c| char::from_u32(c).expect("NFC of characters is characters"))
            .collect();
    }
    parameters.valid().then_some(realm)
}

/// HttpAuthHandlerBasic.
#[derive(Default)]
pub struct HttpAuthHandlerBasic {
    fields: HttpAuthHandlerFields,
}

impl HttpAuthHandlerBasic {
    /// ParseChallenge: a Basic challenge whose parameters parse; its realm becomes the handler's.
    fn parse_challenge(&mut self, challenge: &HttpAuthChallengeTokenizer<'_>) -> bool {
        if challenge.auth_scheme() != K_BASIC_AUTH_SCHEME {
            return false;
        }
        match parse_realm(challenge) {
            Some(realm) => {
                self.fields.realm = realm;
                true
            }
            None => false,
        }
    }
}

impl HttpAuthHandler for HttpAuthHandlerBasic {
    fn fields(&self) -> &HttpAuthHandlerFields {
        &self.fields
    }

    fn fields_mut(&mut self) -> &mut HttpAuthHandlerFields {
        &mut self.fields
    }

    fn init(
        &mut self,
        challenge: &HttpAuthChallengeTokenizer<'_>,
        _ssl_info: &SslInfo,
        _network_anonymization_key: &NetworkAnonymizationKey,
    ) -> bool {
        self.fields.auth_scheme = Some(Scheme::Basic);
        self.fields.score = 1;
        self.fields.properties = 0;
        self.parse_challenge(challenge)
    }

    /// `Basic ` and the base64 of `username:password` in UTF-8, the charset RFC 7617 §2.1 allows.
    fn generate_auth_token_impl(
        &mut self,
        credentials: Option<&AuthCredentials>,
        _request: &HttpRequestInfo,
        auth_token: &mut String,
    ) -> NetError {
        let credentials = credentials.expect("Basic allows no default credentials");
        let user_pass = format!("{}:{}", credentials.username(), credentials.password());
        *auth_token = format!("Basic {}", base64_encode(user_pass.as_bytes()));
        OK
    }

    /// Basic has one round, so a challenge answering it rejects it, unless it names another realm.
    fn handle_another_challenge_impl(
        &mut self,
        challenge: &HttpAuthChallengeTokenizer<'_>,
    ) -> AuthorizationResult {
        match parse_realm(challenge) {
            None => AuthorizationResult::Invalid,
            Some(realm) if realm != self.fields.realm => AuthorizationResult::DifferentRealm,
            Some(_) => AuthorizationResult::Reject,
        }
    }
}

/// HttpAuthHandlerBasic::Factory.
#[derive(Default)]
pub struct Factory {
    http_auth_preferences: Option<Rc<HttpAuthPreferences>>,
}

impl HttpAuthHandlerFactory for Factory {
    /// ERR_UNSUPPORTED_AUTH_SCHEME for a cleartext HTTP challenger when the preferences forbid Basic over HTTP.
    fn create_auth_handler(
        &mut self,
        challenge: &HttpAuthChallengeTokenizer<'_>,
        target: Target,
        ssl_info: &SslInfo,
        network_anonymization_key: &NetworkAnonymizationKey,
        scheme_host_port: &SchemeHostPort,
        _reason: CreateReason,
        _digest_nonce_count: i32,
        handler: &mut Option<Box<dyn HttpAuthHandler>>,
    ) -> NetError {
        if self
            .http_auth_preferences
            .as_ref()
            .is_some_and(|p| !p.basic_over_http_enabled())
            && scheme_host_port.scheme() == "http"
        {
            return ERR_UNSUPPORTED_AUTH_SCHEME;
        }
        let mut tmp_handler = Box::new(HttpAuthHandlerBasic::default());
        if !tmp_handler.init_from_challenge(
            challenge,
            target,
            ssl_info,
            network_anonymization_key,
            scheme_host_port,
        ) {
            return ERR_INVALID_RESPONSE;
        }
        *handler = Some(tmp_handler);
        OK
    }

    fn http_auth_preferences(&self) -> Option<&Rc<HttpAuthPreferences>> {
        self.http_auth_preferences.as_ref()
    }

    fn set_http_auth_preferences(&mut self, prefs: Option<Rc<HttpAuthPreferences>>) {
        self.http_auth_preferences = prefs;
    }
}

/// net/http/http_auth_handler_basic_unittest.cc at 159.0.8154.112, case for case.
#[cfg(test)]
mod tests {
    use super::*;
    use url::Url;

    fn origin(url: &str) -> SchemeHostPort {
        SchemeHostPort::from_url(&Url::parse(url, None).expect("an address"))
    }

    fn create(
        factory: &mut Factory,
        challenge: &str,
        scheme_host_port: &SchemeHostPort,
    ) -> (NetError, Option<Box<dyn HttpAuthHandler>>) {
        let mut basic = None;
        let rv = factory.create_auth_handler_from_string(
            challenge.as_bytes(),
            Target::Server,
            &SslInfo::default(),
            &NetworkAnonymizationKey::default(),
            scheme_host_port,
            &mut basic,
        );
        (rv, basic)
    }

    #[test]
    fn generate_auth_token() {
        let tests = [
            ("foo", "bar", "Basic Zm9vOmJhcg=="),
            // Empty username.
            ("", "foobar", "Basic OmZvb2Jhcg=="),
            // Empty password.
            ("anon", "", "Basic YW5vbjo="),
            // Empty username and empty password.
            ("", "", "Basic Og=="),
        ];
        let scheme_host_port = origin("http://www.example.com");
        let mut factory = Factory::default();
        for (username, password, expected_credentials) in tests {
            let (rv, basic) = create(&mut factory, "Basic realm=\"Atlantis\"", &scheme_host_port);
            assert_eq!(rv, OK);
            let credentials = AuthCredentials::new(username, password);
            let mut auth_token = String::new();
            let rv = basic.unwrap().generate_auth_token(
                Some(&credentials),
                &HttpRequestInfo::new(
                    Url::parse("https://example.com/", None).expect("an address"),
                ),
                &mut auth_token,
            );
            assert_eq!(rv, OK);
            assert_eq!(auth_token, expected_credentials);
        }
    }

    #[test]
    fn handle_another_challenge() {
        let tests = [
            // The handler is made from this challenge, so the same realm again is a rejection.
            ("Basic realm=\"First\"", AuthorizationResult::Reject),
            // A challenge for another realm.
            (
                "Basic realm=\"Second\"",
                AuthorizationResult::DifferentRealm,
            ),
            // With more than one realm directive the last counts, so this is for "First".
            (
                "Basic realm=\"Second\",realm=\"First\"",
                AuthorizationResult::Reject,
            ),
            // And this for "Second".
            (
                "basic realm=\"First\",realm=\"Second\"",
                AuthorizationResult::DifferentRealm,
            ),
        ];
        let scheme_host_port = origin("http://www.example.com");
        let mut factory = Factory::default();
        let (rv, basic) = create(&mut factory, tests[0].0, &scheme_host_port);
        assert_eq!(rv, OK);
        let mut basic = basic.unwrap();
        for (challenge, expected_rv) in tests {
            let tok = HttpAuthChallengeTokenizer::new(challenge.as_bytes());
            assert_eq!(basic.handle_another_challenge(&tok), expected_rv);
        }
    }

    #[test]
    fn init_from_challenge() {
        let tests: [(&[u8], NetError, &str); 8] = [
            // No realm, which is allowed though RFC 2617 requires one.
            (b"Basic", OK, ""),
            // An empty realm.
            (b"Basic realm=\"\"", OK, ""),
            (b"Basic realm=\"test_realm\"", OK, "test_realm"),
            // Unknown parameters are ignored.
            (
                b"Basic realm=\"test_realm\",unknown_token=foobar",
                OK,
                "test_realm",
            ),
            (
                b"Basic unknown_token=foobar,realm=\"test_realm\"",
                OK,
                "test_realm",
            ),
            // A challenge whose scheme is not Basic.
            (b"Negotiate", ERR_INVALID_RESPONSE, ""),
            // With more than one realm directive the last counts.
            (b"Basic realm=\"foo\",realm=\"bar\"", OK, "bar"),
            // An ISO-8859-1 character in the realm is converted to UTF-8.
            (b"Basic realm=\"foo-\xE5\"", OK, "foo-\u{e5}"),
        ];
        let mut factory = Factory::default();
        let scheme_host_port = origin("http://www.example.com");
        for (challenge, expected_rv, expected_realm) in tests {
            let mut basic = None;
            let rv = factory.create_auth_handler_from_string(
                challenge,
                Target::Server,
                &SslInfo::default(),
                &NetworkAnonymizationKey::default(),
                &scheme_host_port,
                &mut basic,
            );
            assert_eq!(rv, expected_rv);
            if rv == OK {
                assert_eq!(basic.unwrap().realm(), expected_realm);
            }
        }
    }

    /// With Basic forbidden over HTTP, a cleartext challenger's handler is refused and a secure one's made.
    #[test]
    fn basic_auth_requires_https() {
        let mut http_auth_preferences = HttpAuthPreferences::default();
        http_auth_preferences.set_basic_over_http_enabled(false);
        let mut factory = Factory::default();
        factory.set_http_auth_preferences(Some(Rc::new(http_auth_preferences)));
        let challenge = "Basic realm=\"Atlantis\"";
        let (rv, _) = create(&mut factory, challenge, &origin("http://www.example.com"));
        assert_eq!(rv, ERR_UNSUPPORTED_AUTH_SCHEME);
        let (rv, _) = create(&mut factory, challenge, &origin("https://www.example.com"));
        assert_eq!(rv, OK);
    }
}
