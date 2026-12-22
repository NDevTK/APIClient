//! Chromium net/http/http_auth_controller.cc at 159.0.8154.112: one request's authentication with one target (a
//! proxy or the origin server). It sends cached credentials before a challenge where the cache's protection
//! space covers the request, picks the challenge to answer from a 401 or 407, chooses the identity to try (the
//! URL's, the cache's, the platform's default, or the person's from a prompt), and computes the credentials field
//! each attempt sends.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;

use super::http_auth::{
    AuthorizationResult, Identity, IdentitySource, Scheme, Target, choose_best_challenge,
    get_authorization_header_name, handle_challenge_response, scheme_to_string,
};
use super::http_auth_cache::HttpAuthCache;
use super::http_auth_handler::HttpAuthHandler;
use super::http_auth_handler_factory::HttpAuthHandlerFactory;
use super::http_request_headers::HttpRequestHeaders;
use super::http_request_info::HttpRequestInfo;
use super::http_response_headers::HttpResponseHeaders;
use crate::base::auth::{AuthChallengeInfo, AuthCredentials};
use crate::base::net_errors::*;
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::base::url_util::get_identity_from_url;
use crate::cert::x509_certificate::X509Certificate;
use crate::ssl::ssl_info::SslInfo;
use crate::url::gurl::Gurl;
use crate::url::scheme_host_port::SchemeHostPort;

/// ServerCertMatches: the same leaf, or both absent.
fn server_cert_matches(
    handler_cert: Option<&Arc<X509Certificate>>,
    challenge_cert: Option<&Arc<X509Certificate>>,
) -> bool {
    match (handler_cert, challenge_cert) {
        (None, None) => true,
        (Some(a), Some(b)) => Arc::ptr_eq(a, b) || a.equals_excluding_chain(b),
        _ => false,
    }
}

/// InvalidateHandlerAction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InvalidateHandlerAction {
    /// The identity was rejected, so it leaves the cache too.
    HandlerAndCachedCredentials,
    /// The scheme cannot succeed, so it is not chosen again.
    HandlerAndDisableScheme,
    /// The handler is done with, and its identity may be tried again.
    Handler,
}

/// HttpAuthController. The cache and the handler factory are the profile's, shared with every other controller.
///
/// A token that the handler computes asynchronously completes through the owner: `has_posted_tasks` says one
/// waits, and `run_posted_tasks` runs it and returns the result MaybeGenerateAuthToken's callback would carry.
pub struct HttpAuthController {
    target: Target,
    auth_url: Gurl,
    auth_scheme_host_port: SchemeHostPort,
    auth_path: String,
    network_anonymization_key: NetworkAnonymizationKey,
    handler: Option<Box<dyn HttpAuthHandler>>,
    /// The certificate of the TLS connection the handler's challenge came over.
    handler_server_cert: Option<Arc<X509Certificate>>,
    identity: Identity,
    /// The token for the next request; cleared once AddAuthorizationHeader sends it.
    auth_token: String,
    /// The challenge to show the person, once no identity is left to try.
    auth_info: Option<AuthChallengeInfo>,
    /// The URL's identity was tried.
    embedded_identity_used: bool,
    /// The platform's default credentials were tried.
    default_credentials_used: bool,
    http_auth_cache: Rc<RefCell<HttpAuthCache>>,
    http_auth_handler_factory: Rc<RefCell<dyn HttpAuthHandlerFactory>>,
    disabled_schemes: BTreeSet<Scheme>,
    /// callback_: MaybeGenerateAuthToken answered ERR_IO_PENDING.
    callback_pending: bool,
}

impl HttpAuthController {
    /// A controller for `target` at `auth_url`, the challenger's origin; a proxy's has the path `/`.
    pub fn new(
        target: Target,
        auth_url: &Gurl,
        network_anonymization_key: &NetworkAnonymizationKey,
        http_auth_cache: Rc<RefCell<HttpAuthCache>>,
        http_auth_handler_factory: Rc<RefCell<dyn HttpAuthHandlerFactory>>,
    ) -> Self {
        let auth_path = auth_url.path().to_owned();
        let auth_scheme_host_port = SchemeHostPort::from_url(auth_url);
        debug_assert!(
            target != Target::Proxy || auth_path == "/",
            "a proxy's auth URL {} has the path /",
            auth_url.spec()
        );
        debug_assert!(auth_scheme_host_port.is_valid());
        Self {
            target,
            auth_url: auth_url.clone(),
            auth_scheme_host_port,
            auth_path,
            network_anonymization_key: network_anonymization_key.clone(),
            handler: None,
            handler_server_cert: None,
            identity: Identity::default(),
            auth_token: String::new(),
            auth_info: None,
            embedded_identity_used: false,
            default_credentials_used: false,
            http_auth_cache,
            http_auth_handler_factory,
            disabled_schemes: BTreeSet::new(),
            callback_pending: false,
        }
    }

    fn handler(&self) -> &dyn HttpAuthHandler {
        self.handler.as_deref().expect("a handler was chosen")
    }

    /// MaybeGenerateAuthToken: the token for `request`, when an identity is chosen or the cache holds one for
    /// the request's path. OK with no token to send; ERR_IO_PENDING until `run_posted_tasks` finishes it.
    ///
    /// `ssl_info` is the connection's the token goes over, as `handle_auth_challenge` is given for its replies;
    /// empty for a proxy's and an http origin's. A connection-based handler made over another certificate is
    /// dropped rather than asked for a token, and the next challenge starts the scheme over.
    pub fn maybe_generate_auth_token(
        &mut self,
        request: &HttpRequestInfo,
        ssl_info: &SslInfo,
    ) -> NetError {
        debug_assert!(self.auth_info.is_none(), "no prompt is pending");
        self.invalidate_if_server_cert_changed(ssl_info.cert.as_ref());
        let needs_auth = self.have_auth() || self.select_preemptive_auth();
        if !needs_auth {
            return OK;
        }
        let credentials = (self.identity.source != IdentitySource::DefaultCredentials)
            .then(|| self.identity.credentials.clone());
        debug_assert!(self.auth_token.is_empty());
        debug_assert!(!self.callback_pending);
        let handler = self.handler.as_deref_mut().expect("a handler was chosen");
        let rv = handler.generate_auth_token(credentials.as_ref(), request, &mut self.auth_token);
        if rv == ERR_IO_PENDING {
            self.callback_pending = true;
            return rv;
        }
        self.handle_generate_token_result(rv)
    }

    /// Whether a handler's posted task waits to finish a token.
    pub fn has_posted_tasks(&self) -> bool {
        self.handler.as_deref().is_some_and(|h| h.has_posted_task())
    }

    /// Runs the handler's posted task (OnGenerateAuthTokenDone): the result MaybeGenerateAuthToken's callback
    /// carries, or None when no call waits for it.
    pub fn run_posted_tasks(&mut self) -> Option<NetError> {
        let handler = self
            .handler
            .as_deref_mut()
            .expect("a posted task has its handler");
        let rv = handler.run_posted_task(&mut self.auth_token);
        let result = self.handle_generate_token_result(rv);
        std::mem::take(&mut self.callback_pending).then_some(result)
    }

    /// SelectPreemptiveAuth: a handler and identity from the cache entry whose protection space holds the
    /// request's path. Never with an identity in the URL, which is tried only once challenged.
    fn select_preemptive_auth(&mut self) -> bool {
        debug_assert!(!self.have_auth());
        debug_assert!(self.identity.invalid);
        if self.auth_url.has_username() {
            return false;
        }
        let mut cache = self.http_auth_cache.borrow_mut();
        let Some(entry) = cache.lookup_by_path(
            &self.auth_scheme_host_port,
            self.target,
            &self.network_anonymization_key,
            &self.auth_path,
        ) else {
            return false;
        };
        let nonce_count = entry.increment_nonce_count();
        let mut handler_preemptive = None;
        let rv_create = self
            .http_auth_handler_factory
            .borrow_mut()
            .create_preemptive_auth_handler_from_string(
                entry.auth_challenge(),
                self.target,
                &self.network_anonymization_key,
                &self.auth_scheme_host_port,
                nonce_count,
                &mut handler_preemptive,
            );
        if rv_create != OK {
            return false;
        }
        self.identity.source = IdentitySource::PathLookup;
        self.identity.invalid = false;
        self.identity.credentials = entry.credentials().clone();
        self.handler = handler_preemptive;
        self.handler_server_cert = None;
        true
    }

    /// AddAuthorizationHeader: the token, once, as the target's credentials field.
    pub fn add_authorization_header(&mut self, authorization_headers: &mut HttpRequestHeaders) {
        debug_assert!(self.have_auth());
        if !self.auth_token.is_empty() {
            authorization_headers.set_header(
                get_authorization_header_name(self.target),
                self.auth_token.as_bytes(),
            );
            self.auth_token.clear();
        }
    }

    /// InvalidateIfServerCertChanged: a connection-based scheme's rounds must stay with one server certificate, so
    /// its handler goes when `cert` is not the one it was made over.
    fn invalidate_if_server_cert_changed(&mut self, cert: Option<&Arc<X509Certificate>>) {
        if self
            .handler
            .as_deref()
            .is_some_and(|h| h.is_connection_based())
            && !server_cert_matches(self.handler_server_cert.as_ref(), cert)
        {
            self.invalidate_current_handler(InvalidateHandlerAction::Handler);
        }
    }

    /// HandleAuthChallenge: reads the target's challenges in `headers`. The attempt in progress is judged first;
    /// then, while no handler stands, the best challenge's handler is made and an identity chosen. With no
    /// identity left, the challenge to prompt for is kept for TakeAuthInfo. OK, or for a tunnel's 407 with no
    /// usable challenge ERR_PROXY_AUTH_UNSUPPORTED.
    pub fn handle_auth_challenge(
        &mut self,
        headers: &HttpResponseHeaders,
        ssl_info: &SslInfo,
        do_not_send_server_auth: bool,
        establishing_tunnel: bool,
    ) -> NetError {
        debug_assert!(self.auth_scheme_host_port.is_valid());
        debug_assert!(self.auth_info.is_none(), "no prompt is pending");

        self.invalidate_if_server_cert_changed(ssl_info.cert.as_ref());

        if self.have_auth() {
            let mut challenge_used = Vec::new();
            let handler = self.handler.as_deref_mut().expect("HaveAuth has a handler");
            let result = handle_challenge_response(
                handler,
                headers,
                self.target,
                &self.disabled_schemes,
                &mut challenge_used,
            );
            match result {
                AuthorizationResult::Accept => {}
                AuthorizationResult::Invalid | AuthorizationResult::Reject => {
                    self.invalidate_current_handler(
                        InvalidateHandlerAction::HandlerAndCachedCredentials,
                    );
                }
                AuthorizationResult::Stale => {
                    let handler = self.handler();
                    let updated = self.http_auth_cache.borrow_mut().update_stale_challenge(
                        &self.auth_scheme_host_port,
                        self.target,
                        handler.realm(),
                        handler.auth_scheme(),
                        &self.network_anonymization_key,
                        &challenge_used,
                    );
                    // A cached identity can be tried again with the fresh nonce.
                    self.invalidate_current_handler(if updated {
                        InvalidateHandlerAction::Handler
                    } else {
                        InvalidateHandlerAction::HandlerAndCachedCredentials
                    });
                }
                AuthorizationResult::DifferentRealm => {
                    // The cache's identity was for another realm, so it is not wrong for its own.
                    self.invalidate_current_handler(
                        if self.identity.source == IdentitySource::PathLookup {
                            InvalidateHandlerAction::Handler
                        } else {
                            InvalidateHandlerAction::HandlerAndCachedCredentials
                        },
                    );
                }
            }
        }

        self.identity.invalid = true;
        let can_send_auth = self.target != Target::Server || !do_not_send_server_auth;

        loop {
            if self.handler.is_none() && can_send_auth {
                self.handler = choose_best_challenge(
                    &mut *self.http_auth_handler_factory.borrow_mut(),
                    headers,
                    ssl_info,
                    &self.network_anonymization_key,
                    self.target,
                    &self.auth_scheme_host_port,
                    &self.disabled_schemes,
                );
                if self.handler.is_some() {
                    self.handler_server_cert = ssl_info.cert.clone();
                }
            }

            if self.handler.is_none() {
                if establishing_tunnel {
                    debug_assert_eq!(self.target, Target::Proxy);
                    // A tunnel cannot carry the proxy's 407 body to the page, so a challenge this client cannot
                    // answer fails the connection.
                    return ERR_PROXY_AUTH_UNSUPPORTED;
                }
                // The 401 or 407 is the response.
                return OK;
            }

            // A connection-based scheme's later rounds need no identity.
            if self.handler().needs_identity() {
                self.select_next_auth_identity_to_try();
            } else {
                self.identity.invalid = false;
            }

            if self.identity.invalid {
                if !self.handler().allows_explicit_credentials() {
                    // No identity is left and none may be asked for, so the scheme cannot succeed.
                    self.invalidate_current_handler(
                        InvalidateHandlerAction::HandlerAndDisableScheme,
                    );
                } else {
                    self.populate_auth_challenge();
                }
            }

            if self.handler.is_some() {
                return OK;
            }
        }
    }

    /// ResetAuth: the person's `credentials` answer the prompt, or with an identity chosen the empty ones keep
    /// it. A tried identity is stored in the cache for the realm.
    pub fn reset_auth(&mut self, credentials: &AuthCredentials) {
        debug_assert!(self.identity.invalid || credentials.is_empty());
        if self.identity.invalid {
            self.identity.source = IdentitySource::External;
            self.identity.invalid = false;
            self.identity.credentials = credentials.clone();
            self.auth_info = None;
        }
        debug_assert_ne!(self.identity.source, IdentitySource::PathLookup);

        match self.identity.source {
            IdentitySource::None | IdentitySource::DefaultCredentials => {}
            _ => {
                let handler = self.handler();
                self.http_auth_cache.borrow_mut().add(
                    &self.auth_scheme_host_port,
                    self.target,
                    handler.realm(),
                    handler.auth_scheme(),
                    &self.network_anonymization_key,
                    handler.challenge(),
                    &self.identity.credentials,
                    &self.auth_path,
                );
            }
        }
    }

    /// The source of the identity in use, which a send's record states in place of the field it made.
    pub fn identity_source(&self) -> IdentitySource {
        self.identity.source
    }

    pub fn have_auth_handler(&self) -> bool {
        self.handler.is_some()
    }

    /// HaveAuth: a handler with an identity to try.
    pub fn have_auth(&self) -> bool {
        self.handler.is_some() && !self.identity.invalid
    }

    /// MatchesSchemeHostPort: whether the controller is for that challenger.
    pub fn matches_scheme_host_port(&self, scheme_host_port: &SchemeHostPort) -> bool {
        *scheme_host_port == self.auth_scheme_host_port
    }

    /// NeedsHTTP11: a connection-based scheme's rounds need one HTTP/1.1 connection.
    pub fn needs_http11(&self) -> bool {
        self.handler
            .as_deref()
            .is_some_and(|h| h.is_connection_based())
    }

    /// TakeAuthInfo: the challenge to prompt for, swapped with `other`.
    pub fn take_auth_info(&mut self, other: &mut Option<AuthChallengeInfo>) {
        std::mem::swap(&mut self.auth_info, other);
    }

    pub fn is_auth_scheme_disabled(&self, scheme: Scheme) -> bool {
        self.disabled_schemes.contains(&scheme)
    }

    pub fn disable_auth_scheme(&mut self, scheme: Scheme) {
        self.disabled_schemes.insert(scheme);
    }

    /// DisableEmbeddedIdentity: the URL's identity is not tried.
    pub fn disable_embedded_identity(&mut self) {
        self.embedded_identity_used = true;
    }

    /// OnConnectionClosed: a connection-based handler's state went with the connection.
    pub fn on_connection_closed(&mut self) {
        self.invalidate_current_handler(InvalidateHandlerAction::Handler);
    }

    fn invalidate_current_handler(&mut self, action: InvalidateHandlerAction) {
        debug_assert!(self.handler.is_some());
        match action {
            InvalidateHandlerAction::HandlerAndCachedCredentials => {
                self.invalidate_rejected_auth_from_cache()
            }
            InvalidateHandlerAction::HandlerAndDisableScheme => {
                let scheme = self.handler().auth_scheme();
                self.disable_auth_scheme(scheme);
            }
            InvalidateHandlerAction::Handler => self.prepare_identity_for_reuse(),
        }
        self.handler = None;
        self.handler_server_cert = None;
        self.identity = Identity::default();
    }

    /// InvalidateRejectedAuthFromCache: the rejected identity leaves the cache.
    fn invalidate_rejected_auth_from_cache(&mut self) {
        debug_assert!(self.have_auth());
        let handler = self.handler();
        self.http_auth_cache.borrow_mut().remove(
            &self.auth_scheme_host_port,
            self.target,
            handler.realm(),
            handler.auth_scheme(),
            &self.network_anonymization_key,
            &self.identity.credentials,
        );
    }

    /// PrepareIdentityForReuse: the identity in use may be chosen again by the next handler.
    fn prepare_identity_for_reuse(&mut self) {
        if self.identity.invalid {
            return;
        }
        match self.identity.source {
            IdentitySource::DefaultCredentials => {
                debug_assert!(self.default_credentials_used);
                self.default_credentials_used = false;
            }
            IdentitySource::Url => {
                debug_assert!(self.embedded_identity_used);
                self.embedded_identity_used = false;
            }
            IdentitySource::None
            | IdentitySource::PathLookup
            | IdentitySource::RealmLookup
            | IdentitySource::External => {}
        }
    }

    /// SelectNextAuthIdentityToTry: for a server, the URL's identity once; then the cache's for the realm; then
    /// the platform's default credentials once, where the scheme allows them. False with none left.
    fn select_next_auth_identity_to_try(&mut self) -> bool {
        debug_assert!(self.handler.is_some());
        debug_assert!(self.identity.invalid);

        if self.target == Target::Server
            && self.auth_url.has_username()
            && !self.embedded_identity_used
        {
            self.identity.source = IdentitySource::Url;
            self.identity.invalid = false;
            let (username, password) = get_identity_from_url(&self.auth_url);
            self.identity.credentials.set(&username, &password);
            self.embedded_identity_used = true;
            return true;
        }

        let handler = self.handler();
        let cached = self
            .http_auth_cache
            .borrow_mut()
            .lookup(
                &self.auth_scheme_host_port,
                self.target,
                handler.realm(),
                handler.auth_scheme(),
                &self.network_anonymization_key,
            )
            .map(|entry| entry.credentials().clone());
        if let Some(credentials) = cached {
            self.identity.source = IdentitySource::RealmLookup;
            self.identity.invalid = false;
            self.identity.credentials = credentials;
            return true;
        }

        if !self.default_credentials_used && self.handler().allows_default_credentials() {
            self.identity.source = IdentitySource::DefaultCredentials;
            self.identity.invalid = false;
            self.default_credentials_used = true;
            return true;
        }
        false
    }

    /// PopulateAuthChallenge: the challenge the person is to be asked about.
    fn populate_auth_challenge(&mut self) {
        let handler = self.handler();
        self.auth_info = Some(AuthChallengeInfo {
            is_proxy: self.target == Target::Proxy,
            challenger: self.auth_scheme_host_port.clone(),
            scheme: scheme_to_string(handler.auth_scheme()).to_owned(),
            realm: handler.realm().to_owned(),
            path: self.auth_path.clone(),
            challenge: handler.challenge().to_vec(),
        });
    }

    /// HandleGenerateTokenResult: a failed token invalidates the identity or the scheme without failing the
    /// request where another identity or scheme may succeed.
    fn handle_generate_token_result(&mut self, result: NetError) -> NetError {
        match result {
            // The credential handle went bad, or the handler can no longer be used; the scheme may still be.
            ERR_INVALID_HANDLE | ERR_INVALID_AUTH_CREDENTIALS => {
                self.invalidate_current_handler(
                    InvalidateHandlerAction::HandlerAndCachedCredentials,
                );
                self.auth_token.clear();
                OK
            }
            // GSSAPI with no one logged in: only a scheme that may ask for an identity stays usable.
            ERR_MISSING_AUTH_CREDENTIALS => {
                let action = if self.handler().allows_explicit_credentials() {
                    InvalidateHandlerAction::HandlerAndCachedCredentials
                } else {
                    InvalidateHandlerAction::HandlerAndDisableScheme
                };
                self.invalidate_current_handler(action);
                self.auth_token.clear();
                OK
            }
            // Permanent failures of the scheme.
            ERR_UNSUPPORTED_AUTH_SCHEME
            | ERR_UNEXPECTED_SECURITY_LIBRARY_STATUS
            | ERR_UNDOCUMENTED_SECURITY_LIBRARY_STATUS
            | ERR_MISCONFIGURED_AUTH_ENVIRONMENT => {
                self.invalidate_current_handler(InvalidateHandlerAction::HandlerAndDisableScheme);
                self.auth_token.clear();
                OK
            }
            _ => result,
        }
    }
}
