//! Chromium net/http/http_auth_handler.cc at 159.0.8154.112: one authentication scheme's state for one challenger
//! (RFC 9110 §11): it is made from a challenge, judges the challenges that answer its attempts, and computes
//! the credentials field each attempt sends.

use super::http_auth::{AuthorizationResult, Scheme, Target};
use super::http_auth_challenge_tokenizer::HttpAuthChallengeTokenizer;
use super::http_request_info::HttpRequestInfo;
use crate::base::auth::AuthCredentials;
use crate::base::net_errors::{ERR_IO_PENDING, NetError};
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::base::scheme_host_port::SchemeHostPort;
use crate::ssl::ssl_info::SslInfo;

/// Property::ENCRYPTS_IDENTITY: the scheme does not send the identity in the clear.
pub const ENCRYPTS_IDENTITY: i32 = 1 << 0;
/// Property::IS_CONNECTION_BASED: the scheme's rounds must stay on one connection.
pub const IS_CONNECTION_BASED: i32 = 1 << 1;

/// The members every handler has, which InitFromChallenge sets and a scheme's Init fills in.
#[derive(Clone, Debug, Default)]
pub struct HttpAuthHandlerFields {
    /// None until Init names the scheme (AUTH_SCHEME_MAX).
    pub auth_scheme: Option<Scheme>,
    pub realm: String,
    /// The challenge the handler was made from, as the header held it.
    pub auth_challenge: Vec<u8>,
    pub scheme_host_port: SchemeHostPort,
    /// How strongly the scheme is preferred; -1 until Init sets it.
    pub score: i32,
    /// None until InitFromChallenge (AUTH_NONE).
    pub target: Option<Target>,
    /// The Property bits; -1 until Init sets them.
    pub properties: i32,
}

/// HttpAuthHandler. A scheme implements Init, GenerateAuthTokenImpl and HandleAnotherChallengeImpl over the
/// fields; the rest is shared.
///
/// A token computed asynchronously (GenerateAuthTokenImpl answering ERR_IO_PENDING) is finished by the task the
/// handler posts: the owner sees `has_posted_task` and runs `run_posted_task`, which writes the token and returns
/// the result Chrome's callback would carry.
pub trait HttpAuthHandler {
    fn fields(&self) -> &HttpAuthHandlerFields;
    fn fields_mut(&mut self) -> &mut HttpAuthHandlerFields;

    /// Init: parses the challenge, setting the scheme, score, properties and realm; false when it is not a
    /// valid challenge of this scheme.
    fn init(
        &mut self,
        challenge: &HttpAuthChallengeTokenizer<'_>,
        ssl_info: &SslInfo,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> bool;

    /// GenerateAuthTokenImpl: the credentials field's value for `request` into `auth_token`; OK, an error, or
    /// ERR_IO_PENDING when a posted task finishes it.
    fn generate_auth_token_impl(
        &mut self,
        credentials: Option<&AuthCredentials>,
        request: &HttpRequestInfo,
        auth_token: &mut String,
    ) -> NetError;

    /// HandleAnotherChallengeImpl: what a challenge of this scheme says about the attempt in progress.
    fn handle_another_challenge_impl(
        &mut self,
        challenge: &HttpAuthChallengeTokenizer<'_>,
    ) -> AuthorizationResult;

    /// NeedsIdentity: whether the next round needs an identity; false for a connection-based scheme's later
    /// rounds.
    fn needs_identity(&self) -> bool {
        true
    }

    /// AllowsDefaultCredentials: whether the scheme may answer with the platform's credentials.
    fn allows_default_credentials(&self) -> bool {
        false
    }

    /// AllowsExplicitCredentials: whether the person may be asked for an identity.
    fn allows_explicit_credentials(&self) -> bool {
        true
    }

    /// Whether GenerateAuthTokenImpl answered ERR_IO_PENDING and its task waits to run.
    fn has_posted_task(&self) -> bool {
        false
    }

    /// The posted task that finishes a pending token: the token into `auth_token`, and its result.
    fn run_posted_task(&mut self, _auth_token: &mut String) -> NetError {
        unreachable!("a handler whose token never pends posts no task")
    }

    /// InitFromChallenge: Init over `challenge` for `target` at `scheme_host_port`.
    fn init_from_challenge(
        &mut self,
        challenge: &HttpAuthChallengeTokenizer<'_>,
        target: Target,
        ssl_info: &SslInfo,
        network_anonymization_key: &NetworkAnonymizationKey,
        scheme_host_port: &SchemeHostPort,
    ) -> bool {
        let fields = self.fields_mut();
        fields.scheme_host_port = scheme_host_port.clone();
        fields.target = Some(target);
        fields.score = -1;
        fields.properties = -1;
        fields.auth_challenge = challenge.challenge_text().to_vec();
        let ok = self.init(challenge, ssl_info, network_anonymization_key);
        let fields = self.fields();
        debug_assert!(!ok || fields.score != -1, "Init set the score");
        debug_assert!(!ok || fields.properties != -1, "Init set the properties");
        debug_assert!(!ok || fields.auth_scheme.is_some(), "Init named the scheme");
        ok
    }

    /// GenerateAuthToken: the token for `request` with `credentials`, which only a scheme allowing default
    /// credentials may omit.
    fn generate_auth_token(
        &mut self,
        credentials: Option<&AuthCredentials>,
        request: &HttpRequestInfo,
        auth_token: &mut String,
    ) -> NetError {
        debug_assert!(
            credentials.is_some() || self.allows_default_credentials(),
            "only a scheme allowing default credentials generates without credentials"
        );
        debug_assert!(!self.has_posted_task(), "one token is generated at a time");
        let rv = self.generate_auth_token_impl(credentials, request, auth_token);
        debug_assert_eq!(rv == ERR_IO_PENDING, self.has_posted_task());
        rv
    }

    /// HandleAnotherChallenge.
    fn handle_another_challenge(
        &mut self,
        challenge: &HttpAuthChallengeTokenizer<'_>,
    ) -> AuthorizationResult {
        self.handle_another_challenge_impl(challenge)
    }

    fn auth_scheme(&self) -> Scheme {
        self.fields()
            .auth_scheme
            .expect("an initialized handler named its scheme")
    }

    fn realm(&self) -> &str {
        &self.fields().realm
    }

    /// The challenge the handler was made from.
    fn challenge(&self) -> &[u8] {
        &self.fields().auth_challenge
    }

    fn score(&self) -> i32 {
        self.fields().score
    }

    fn target(&self) -> Target {
        self.fields()
            .target
            .expect("an initialized handler has its target")
    }

    fn scheme_host_port(&self) -> &SchemeHostPort {
        &self.fields().scheme_host_port
    }

    fn encrypts_identity(&self) -> bool {
        self.fields().properties & ENCRYPTS_IDENTITY != 0
    }

    fn is_connection_based(&self) -> bool {
        self.fields().properties & IS_CONNECTION_BASED != 0
    }
}
