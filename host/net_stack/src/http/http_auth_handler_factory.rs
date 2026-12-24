//! Chromium net/http/http_auth_handler_factory.cc at 159.0.8154.112: making a scheme's handler from a challenge,
//! and the registry that dispatches a challenge to the factory registered for its scheme.
//!
//! Named residual. Not covered: the Digest, NTLM and Negotiate factories CreateDefault registers beside Basic
//! (and so a handler whose token is computed asynchronously, which only Negotiate is). Next diff: Digest's
//! handler (http_auth_handler_digest.cc), then NTLM's portable handler, then Negotiate. Absence shows as a
//! challenger offering only those schemes failing with ERR_UNSUPPORTED_AUTH_SCHEME, or a proxy's with
//! ERR_PROXY_AUTH_UNSUPPORTED, where Chrome authenticates.

use std::collections::BTreeMap;
use std::rc::Rc;

use super::http_auth::Target;
use super::http_auth_challenge_tokenizer::HttpAuthChallengeTokenizer;
use super::http_auth_handler::HttpAuthHandler;
use super::http_auth_handler_basic;
use super::http_auth_preferences::HttpAuthPreferences;
use crate::base::net_errors::{ERR_INVALID_RESPONSE, ERR_UNSUPPORTED_AUTH_SCHEME, NetError};
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::base::scheme_host_port::SchemeHostPort;
use crate::ssl::ssl_info::SslInfo;

/// The lower-case names of the schemes (http_auth_scheme.h).
pub const K_BASIC_AUTH_SCHEME: &str = "basic";
pub const K_DIGEST_AUTH_SCHEME: &str = "digest";
pub const K_NTLM_AUTH_SCHEME: &str = "ntlm";
pub const K_NEGOTIATE_AUTH_SCHEME: &str = "negotiate";
pub const K_MOCK_AUTH_SCHEME: &str = "mock";

/// kDefaultAuthSchemes on a desktop build with Kerberos: the schemes allowed when the preferences name none.
const K_DEFAULT_AUTH_SCHEMES: [&str; 4] = [
    K_BASIC_AUTH_SCHEME,
    K_DIGEST_AUTH_SCHEME,
    K_NEGOTIATE_AUTH_SCHEME,
    K_NTLM_AUTH_SCHEME,
];

/// CreateReason: a handler for a challenge just received, or one made from a cached challenge to send
/// credentials before any challenge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreateReason {
    Challenge,
    Preemptive,
}

/// HttpAuthHandlerFactory.
pub trait HttpAuthHandlerFactory {
    /// CreateAuthHandler: a handler for `challenge` into `handler`, or an error with `handler` None.
    /// `digest_nonce_count` is the nonce count a preemptive Digest handler resumes from.
    #[allow(clippy::too_many_arguments)]
    fn create_auth_handler(
        &mut self,
        challenge: &HttpAuthChallengeTokenizer<'_>,
        target: Target,
        ssl_info: &SslInfo,
        network_anonymization_key: &NetworkAnonymizationKey,
        scheme_host_port: &SchemeHostPort,
        reason: CreateReason,
        digest_nonce_count: i32,
        handler: &mut Option<Box<dyn HttpAuthHandler>>,
    ) -> NetError;

    fn http_auth_preferences(&self) -> Option<&Rc<HttpAuthPreferences>>;

    fn set_http_auth_preferences(&mut self, prefs: Option<Rc<HttpAuthPreferences>>);

    /// CreateAuthHandlerFromString: a handler for a challenge just received.
    fn create_auth_handler_from_string(
        &mut self,
        challenge: &[u8],
        target: Target,
        ssl_info: &SslInfo,
        network_anonymization_key: &NetworkAnonymizationKey,
        scheme_host_port: &SchemeHostPort,
        handler: &mut Option<Box<dyn HttpAuthHandler>>,
    ) -> NetError {
        let props = HttpAuthChallengeTokenizer::new(challenge);
        self.create_auth_handler(
            &props,
            target,
            ssl_info,
            network_anonymization_key,
            scheme_host_port,
            CreateReason::Challenge,
            1,
            handler,
        )
    }

    /// CreatePreemptiveAuthHandlerFromString: a handler made from a cached challenge, with no TLS state.
    fn create_preemptive_auth_handler_from_string(
        &mut self,
        challenge: &[u8],
        target: Target,
        network_anonymization_key: &NetworkAnonymizationKey,
        scheme_host_port: &SchemeHostPort,
        digest_nonce_count: i32,
        handler: &mut Option<Box<dyn HttpAuthHandler>>,
    ) -> NetError {
        let props = HttpAuthChallengeTokenizer::new(challenge);
        self.create_auth_handler(
            &props,
            target,
            &SslInfo::default(),
            network_anonymization_key,
            scheme_host_port,
            CreateReason::Preemptive,
            digest_nonce_count,
            handler,
        )
    }
}

/// HttpAuthHandlerRegistryFactory: a factory per lower-case scheme name.
#[derive(Default)]
pub struct HttpAuthHandlerRegistryFactory {
    http_auth_preferences: Option<Rc<HttpAuthPreferences>>,
    factory_map: BTreeMap<String, Box<dyn HttpAuthHandlerFactory>>,
}

impl HttpAuthHandlerRegistryFactory {
    pub fn new(http_auth_preferences: Option<Rc<HttpAuthPreferences>>) -> Self {
        Self {
            http_auth_preferences,
            factory_map: BTreeMap::new(),
        }
    }

    /// Create (HttpAuthHandlerFactory::CreateDefault): the registry with each scheme's factory, all reading
    /// `prefs`.
    pub fn create_default(prefs: Option<Rc<HttpAuthPreferences>>) -> Self {
        let mut registry_factory = Self::new(prefs);
        registry_factory.register_scheme_factory(
            K_BASIC_AUTH_SCHEME,
            Some(Box::new(http_auth_handler_basic::Factory::default())),
        );
        registry_factory
    }

    /// SetHttpAuthPreferences: `prefs` for the factory of `scheme`, if one is registered.
    pub fn set_scheme_http_auth_preferences(
        &mut self,
        scheme: &str,
        prefs: Option<Rc<HttpAuthPreferences>>,
    ) {
        if let Some(factory) = self.factory_map.get_mut(&scheme.to_ascii_lowercase()) {
            factory.set_http_auth_preferences(prefs);
        }
    }

    /// RegisterSchemeFactory: `factory` for `scheme`, reading the registry's preferences; None unregisters it.
    pub fn register_scheme_factory(
        &mut self,
        scheme: &str,
        factory: Option<Box<dyn HttpAuthHandlerFactory>>,
    ) {
        let lower_scheme = scheme.to_ascii_lowercase();
        match factory {
            Some(mut factory) => {
                factory.set_http_auth_preferences(self.http_auth_preferences.clone());
                self.factory_map.insert(lower_scheme, factory);
            }
            None => {
                self.factory_map.remove(&lower_scheme);
            }
        }
    }

    /// IsSchemeAllowed: in the preferences' allowed schemes, or in kDefaultAuthSchemes where they name none.
    fn is_scheme_allowed(&self, scheme: &str) -> bool {
        match self
            .http_auth_preferences
            .as_ref()
            .and_then(|p| p.allowed_schemes())
        {
            Some(allowed) => allowed.contains(scheme),
            None => K_DEFAULT_AUTH_SCHEMES.contains(&scheme),
        }
    }
}

impl HttpAuthHandlerFactory for HttpAuthHandlerRegistryFactory {
    /// The factory registered for the challenge's scheme makes the handler, if the scheme is allowed for this
    /// challenger.
    fn create_auth_handler(
        &mut self,
        challenge: &HttpAuthChallengeTokenizer<'_>,
        target: Target,
        ssl_info: &SslInfo,
        network_anonymization_key: &NetworkAnonymizationKey,
        scheme_host_port: &SchemeHostPort,
        reason: CreateReason,
        digest_nonce_count: i32,
        handler: &mut Option<Box<dyn HttpAuthHandler>>,
    ) -> NetError {
        let scheme = challenge.auth_scheme();
        if scheme.is_empty() {
            *handler = None;
            return ERR_INVALID_RESPONSE;
        }
        let all_schemes_allowed_for_origin = self
            .http_auth_preferences
            .as_ref()
            .is_some_and(|p| p.is_allowed_to_use_all_http_auth_schemes(scheme_host_port));
        let allowed = all_schemes_allowed_for_origin || self.is_scheme_allowed(scheme);
        let factory = if allowed {
            self.factory_map.get_mut(scheme)
        } else {
            None
        };
        let Some(factory) = factory else {
            *handler = None;
            return ERR_UNSUPPORTED_AUTH_SCHEME;
        };
        factory.create_auth_handler(
            challenge,
            target,
            ssl_info,
            network_anonymization_key,
            scheme_host_port,
            reason,
            digest_nonce_count,
            handler,
        )
    }

    fn http_auth_preferences(&self) -> Option<&Rc<HttpAuthPreferences>> {
        self.http_auth_preferences.as_ref()
    }

    fn set_http_auth_preferences(&mut self, prefs: Option<Rc<HttpAuthPreferences>>) {
        self.http_auth_preferences = prefs;
    }
}
