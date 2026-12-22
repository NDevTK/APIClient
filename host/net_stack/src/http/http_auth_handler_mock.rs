//! Chromium net/http/http_auth_handler_mock.cc at 159.0.8154.112: a handler for the `mock` scheme whose rounds and
//! token results a test scripts, and a factory that hands out queued handlers. A test keeps the handler's
//! observable state through `MockObservations` once the factory has handed the handler away.

use std::cell::RefCell;
use std::rc::Rc;

use super::http_auth::{AUTH_NUM_TARGETS, AuthorizationResult, Scheme, Target};
use super::http_auth_challenge_tokenizer::HttpAuthChallengeTokenizer;
use super::http_auth_handler::{HttpAuthHandler, HttpAuthHandlerFields, IS_CONNECTION_BASED};
use super::http_auth_handler_factory::{CreateReason, HttpAuthHandlerFactory};
use super::http_auth_preferences::HttpAuthPreferences;
use super::http_request_info::HttpRequestInfo;
use crate::base::auth::AuthCredentials;
use crate::base::net_errors::{ERR_INVALID_RESPONSE, ERR_IO_PENDING, ERR_UNEXPECTED, NetError, OK};
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::ssl::ssl_info::SslInfo;
use crate::url::gurl::Gurl;
use crate::url::scheme_host_port::SchemeHostPort;

/// HttpAuthHandlerMock::State.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    WaitForInit,
    WaitForChallenge,
    WaitForGenerateAuthToken,
    TokenPending,
    Done,
}

/// What a test reads of a handler it no longer holds.
#[derive(Debug, Default)]
pub struct MockObservations {
    pub state: State,
    pub request_url: Option<Gurl>,
}

/// What a test's subclass adds to Init.
pub type OnInit = Box<dyn Fn(&mut HttpAuthHandlerMock, &HttpAuthChallengeTokenizer<'_>)>;

/// HttpAuthHandlerMock.
pub struct HttpAuthHandlerMock {
    fields: HttpAuthHandlerFields,
    observations: Rc<RefCell<MockObservations>>,
    generate_async: bool,
    generate_rv: NetError,
    first_round: bool,
    connection_based: bool,
    allows_default_credentials: bool,
    allows_explicit_credentials: bool,
    /// Run in Init after the mock's own Init, as a test's subclass overrides it.
    on_init: Option<OnInit>,
}

impl Default for HttpAuthHandlerMock {
    fn default() -> Self {
        Self {
            fields: HttpAuthHandlerFields::default(),
            observations: Rc::default(),
            generate_async: false,
            generate_rv: OK,
            first_round: true,
            connection_based: false,
            allows_default_credentials: false,
            allows_explicit_credentials: true,
            on_init: None,
        }
    }
}

impl HttpAuthHandlerMock {
    /// SetGenerateExpectation.
    pub fn set_generate_expectation(&mut self, generate_async: bool, rv: NetError) {
        self.generate_async = generate_async;
        self.generate_rv = rv;
    }

    pub fn set_connection_based(&mut self, connection_based: bool) {
        self.connection_based = connection_based;
    }

    pub fn set_allows_default_credentials(&mut self, allows: bool) {
        self.allows_default_credentials = allows;
    }

    pub fn set_allows_explicit_credentials(&mut self, allows: bool) {
        self.allows_explicit_credentials = allows;
    }

    pub fn set_on_init(&mut self, on_init: OnInit) {
        self.on_init = Some(on_init);
    }

    /// The handler's state and last request URL, readable after the handler is handed away.
    pub fn observations(&self) -> Rc<RefCell<MockObservations>> {
        self.observations.clone()
    }

    fn state(&self) -> State {
        self.observations.borrow().state
    }

    fn set_state(&self, state: State) {
        self.observations.borrow_mut().state = state;
    }

    /// The state a finished round leaves: awaiting the next challenge for a connection-based scheme.
    fn finish_round(&self, rv: NetError, auth_token: &mut String) {
        if rv == OK {
            *auth_token = "auth_token".to_owned();
            self.set_state(if self.is_connection_based() {
                State::WaitForChallenge
            } else {
                State::WaitForGenerateAuthToken
            });
        } else {
            self.set_state(State::Done);
        }
    }
}

impl HttpAuthHandler for HttpAuthHandlerMock {
    fn fields(&self) -> &HttpAuthHandlerFields {
        &self.fields
    }

    fn fields_mut(&mut self) -> &mut HttpAuthHandlerFields {
        &mut self.fields
    }

    fn needs_identity(&self) -> bool {
        self.first_round
    }

    fn allows_default_credentials(&self) -> bool {
        self.allows_default_credentials
    }

    fn allows_explicit_credentials(&self) -> bool {
        self.allows_explicit_credentials
    }

    fn init(
        &mut self,
        challenge: &HttpAuthChallengeTokenizer<'_>,
        _ssl_info: &SslInfo,
        _network_anonymization_key: &NetworkAnonymizationKey,
    ) -> bool {
        assert_eq!(self.state(), State::WaitForInit);
        self.set_state(State::WaitForGenerateAuthToken);
        self.fields.auth_scheme = Some(Scheme::Mock);
        self.fields.score = 1;
        self.fields.properties = if self.connection_based {
            IS_CONNECTION_BASED
        } else {
            0
        };
        if let Some(on_init) = self.on_init.take() {
            on_init(self, challenge);
            self.on_init = Some(on_init);
        }
        true
    }

    fn generate_auth_token_impl(
        &mut self,
        _credentials: Option<&AuthCredentials>,
        request: &HttpRequestInfo,
        auth_token: &mut String,
    ) -> NetError {
        assert_eq!(self.state(), State::WaitForGenerateAuthToken);
        self.first_round = false;
        self.observations.borrow_mut().request_url = Some(request.url.clone());
        if self.generate_async {
            self.set_state(State::TokenPending);
            return ERR_IO_PENDING;
        }
        self.finish_round(self.generate_rv, auth_token);
        self.generate_rv
    }

    fn handle_another_challenge_impl(
        &mut self,
        challenge: &HttpAuthChallengeTokenizer<'_>,
    ) -> AuthorizationResult {
        assert!(matches!(
            self.state(),
            State::WaitForChallenge | State::WaitForGenerateAuthToken
        ));
        if !self.is_connection_based() || challenge.base64_param().is_empty() {
            self.set_state(State::Done);
            return AuthorizationResult::Reject;
        }
        if challenge.auth_scheme() != "mock" {
            self.set_state(State::Done);
            return AuthorizationResult::Invalid;
        }
        self.set_state(State::WaitForGenerateAuthToken);
        AuthorizationResult::Accept
    }

    fn has_posted_task(&self) -> bool {
        self.state() == State::TokenPending
    }

    /// OnGenerateAuthToken.
    fn run_posted_task(&mut self, auth_token: &mut String) -> NetError {
        assert!(self.generate_async);
        assert_eq!(self.state(), State::TokenPending);
        self.finish_round(self.generate_rv, auth_token);
        self.generate_rv
    }
}

/// HttpAuthHandlerMock::Factory: hands out the handlers queued for each target, in order.
#[derive(Default)]
pub struct MockFactory {
    handlers: [Vec<Box<dyn HttpAuthHandler>>; AUTH_NUM_TARGETS],
    do_init_from_challenge: bool,
    http_auth_preferences: Option<Rc<HttpAuthPreferences>>,
}

impl MockFactory {
    /// AddMockHandler.
    pub fn add_mock_handler(&mut self, handler: Box<dyn HttpAuthHandler>, target: Target) {
        self.handlers[target as usize].push(handler);
    }

    pub fn set_do_init_from_challenge(&mut self, do_init_from_challenge: bool) {
        self.do_init_from_challenge = do_init_from_challenge;
    }
}

impl HttpAuthHandlerFactory for MockFactory {
    fn create_auth_handler(
        &mut self,
        challenge: &HttpAuthChallengeTokenizer<'_>,
        target: Target,
        ssl_info: &SslInfo,
        network_anonymization_key: &NetworkAnonymizationKey,
        scheme_host_port: &SchemeHostPort,
        _reason: CreateReason,
        _nonce_count: i32,
        handler: &mut Option<Box<dyn HttpAuthHandler>>,
    ) -> NetError {
        let handlers = &mut self.handlers[target as usize];
        if handlers.is_empty() {
            return ERR_UNEXPECTED;
        }
        let mut tmp_handler = handlers.remove(0);
        if self.do_init_from_challenge
            && !tmp_handler.init_from_challenge(
                challenge,
                target,
                ssl_info,
                network_anonymization_key,
                scheme_host_port,
            )
        {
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
