//! Chromium net/http/http_auth.cc at 159.0.8154.112: HTTP authentication's shared vocabulary (who is challenged,
//! the schemes, how a challenge answers an attempt, where an identity came from) and the two choices made over a
//! response's challenges (RFC 9110 §11 HTTP Authentication): which challenge to answer first, and what a new
//! round of challenges says about the attempt in progress.

use std::collections::BTreeSet;

use super::http_auth_challenge_tokenizer::HttpAuthChallengeTokenizer;
use super::http_auth_handler::HttpAuthHandler;
use super::http_auth_handler_factory::HttpAuthHandlerFactory;
use super::http_request_headers::{K_AUTHORIZATION, K_PROXY_AUTHORIZATION};
use super::http_response_headers::HttpResponseHeaders;
use crate::base::auth::AuthCredentials;
use crate::base::net_errors::OK;
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::base::scheme_host_port::SchemeHostPort;
use crate::ssl::ssl_info::SslInfo;

/// HttpAuth::Target: a proxy (407, `Proxy-Authenticate`) or the origin server (401, `WWW-Authenticate`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Target {
    Proxy = 0,
    Server = 1,
}

/// AUTH_NUM_TARGETS.
pub const AUTH_NUM_TARGETS: usize = 2;

/// HttpAuth::AuthorizationResult: what a response's challenges say about the attempt that was sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthorizationResult {
    /// The attempt continues: a connection-based scheme's next round.
    Accept,
    /// The attempt was rejected.
    Reject,
    /// The attempt was rejected for a stale nonce, and may be retried with the same identity.
    Stale,
    /// The challenge does not parse.
    Invalid,
    /// The challenge names another realm, so the identity is for a different protection space.
    DifferentRealm,
}

/// HttpAuth::IdentitySource: where the identity being tried came from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IdentitySource {
    /// No identity has been chosen.
    #[default]
    None,
    /// The cache, by the request's path, used preemptively.
    PathLookup,
    /// The URL's username and password.
    Url,
    /// The cache, by the challenge's realm.
    RealmLookup,
    /// The person, answering a prompt.
    External,
    /// The platform's default credentials, which a scheme like Negotiate answers with.
    DefaultCredentials,
}

/// HttpAuth::Scheme, valued as the C++ enum (and the order kSchemeNames lists the names in).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Scheme {
    Basic = 0,
    Digest,
    Ntlm,
    Negotiate,
    /// No longer used; its name is kept so the names stay indexed by the enum.
    SpdyProxy,
    Mock,
}

/// kSchemeNames: each scheme's lower-case name (http_auth_scheme.h), indexed by Scheme.
const SCHEME_NAMES: [&str; 6] = ["basic", "digest", "ntlm", "negotiate", "spdyproxy", "mock"];

/// HttpAuth::Identity: the identity being tried, with where it came from. `invalid` until one is chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub source: IdentitySource,
    pub invalid: bool,
    pub credentials: AuthCredentials,
}

impl Default for Identity {
    fn default() -> Self {
        Self {
            source: IdentitySource::None,
            invalid: true,
            credentials: AuthCredentials::default(),
        }
    }
}

/// GetChallengeHeaderName.
pub fn get_challenge_header_name(target: Target) -> &'static [u8] {
    match target {
        Target::Proxy => b"Proxy-Authenticate",
        Target::Server => b"WWW-Authenticate",
    }
}

/// GetAuthorizationHeaderName.
pub fn get_authorization_header_name(target: Target) -> &'static [u8] {
    match target {
        Target::Proxy => K_PROXY_AUTHORIZATION,
        Target::Server => K_AUTHORIZATION,
    }
}

/// GetAuthTargetString.
pub fn get_auth_target_string(target: Target) -> &'static str {
    match target {
        Target::Proxy => "proxy",
        Target::Server => "server",
    }
}

/// SchemeToString.
pub fn scheme_to_string(scheme: Scheme) -> &'static str {
    SCHEME_NAMES[scheme as usize]
}

/// StringToScheme: the scheme a name from SchemeToString names. Every caller passes such a name.
pub fn string_to_scheme(name: &str) -> Scheme {
    match SCHEME_NAMES.iter().position(|&n| n == name) {
        Some(0) => Scheme::Basic,
        Some(1) => Scheme::Digest,
        Some(2) => Scheme::Ntlm,
        Some(3) => Scheme::Negotiate,
        Some(4) => Scheme::SpdyProxy,
        Some(5) => Scheme::Mock,
        _ => panic!("{name:?} is a name SchemeToString returned"),
    }
}

/// ChooseBestChallenge: of the target's challenges in `response_headers`, the handler of the one whose scheme
/// scores highest and is not disabled; the first of equal scores wins. A challenge no factory can make a handler
/// for is skipped. None when no challenge qualifies.
#[allow(clippy::too_many_arguments)]
pub fn choose_best_challenge(
    http_auth_handler_factory: &mut dyn HttpAuthHandlerFactory,
    response_headers: &HttpResponseHeaders,
    ssl_info: &SslInfo,
    network_anonymization_key: &NetworkAnonymizationKey,
    target: Target,
    scheme_host_port: &SchemeHostPort,
    disabled_schemes: &BTreeSet<Scheme>,
) -> Option<Box<dyn HttpAuthHandler>> {
    let header_name = get_challenge_header_name(target);
    let mut best: Option<Box<dyn HttpAuthHandler>> = None;
    let mut iter = 0;
    while let Some(cur_challenge) = response_headers.enumerate_header(&mut iter, header_name) {
        let mut cur = None;
        let rv = http_auth_handler_factory.create_auth_handler_from_string(
            cur_challenge,
            target,
            ssl_info,
            network_anonymization_key,
            scheme_host_port,
            &mut cur,
        );
        if rv != OK {
            continue;
        }
        let cur = cur.expect("a factory that answered OK made a handler");
        if best.as_ref().is_none_or(|b| b.score() < cur.score())
            && !disabled_schemes.contains(&cur.auth_scheme())
        {
            best = Some(cur);
        }
    }
    best
}

/// HandleChallengeResponse: what the target's challenges in `response_headers` say about `handler`'s attempt.
/// The first challenge of the handler's own scheme that parses decides, and is written to `challenge_used`;
/// with none, or with the scheme disabled, the attempt was rejected.
pub fn handle_challenge_response(
    handler: &mut dyn HttpAuthHandler,
    response_headers: &HttpResponseHeaders,
    target: Target,
    disabled_schemes: &BTreeSet<Scheme>,
    challenge_used: &mut Vec<u8>,
) -> AuthorizationResult {
    challenge_used.clear();
    let current_scheme = handler.auth_scheme();
    if disabled_schemes.contains(&current_scheme) {
        return AuthorizationResult::Reject;
    }
    let current_scheme_name = scheme_to_string(current_scheme);
    let header_name = get_challenge_header_name(target);
    let mut iter = 0;
    while let Some(challenge) = response_headers.enumerate_header(&mut iter, header_name) {
        let challenge_tokens = HttpAuthChallengeTokenizer::new(challenge);
        if challenge_tokens.auth_scheme() != current_scheme_name {
            continue;
        }
        let authorization_result = handler.handle_another_challenge(&challenge_tokens);
        if authorization_result != AuthorizationResult::Invalid {
            *challenge_used = challenge.to_vec();
            return authorization_result;
        }
    }
    AuthorizationResult::Reject
}
