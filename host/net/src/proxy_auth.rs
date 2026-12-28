//! The zone's half of a CONNECT tunnel's proxy authentication (docs/net-stack-design.md §3, HTTP authentication):
//! the profile's HttpAuthCache and, for each connect job of a tunnel, the proxy's
//! HttpAuthController, as Chromium 159.0.8154.112's HttpProxyConnectJob holds one per job. The network process
//! holds neither: each CONNECT carries the one field computed here, and a 407 comes back as a challenge.
//!
//! Whether a send may carry the person's proxy credentials is the egress policy's credential-state signal,
//! decided by the caller: a send without it has a controller over a cache of its own that holds nothing, so it
//! sends no field, chooses a handler as Chrome's does, and meets its challenge as a cancelled prompt. The cache is
//! no flow's input: a replay answers each send from its record and never reaches here.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Instant;

use apiclient_net_stack::base::auth::{AuthChallengeInfo, AuthCredentials};
use apiclient_net_stack::base::host_port_pair::HostPortPair;
use apiclient_net_stack::base::net_errors::{
    ERR_PROXY_AUTH_REQUESTED, ERR_TOO_MANY_RETRIES, NetError,
};
use apiclient_net_stack::base::network_anonymization_key::NetworkAnonymizationKey;
use apiclient_net_stack::base::time::{Clock, Time, TimeTicks};
use apiclient_net_stack::http::http_auth::{IdentitySource, Target};
use apiclient_net_stack::http::http_auth_cache::HttpAuthCache;
use apiclient_net_stack::http::http_auth_controller::HttpAuthController;
use apiclient_net_stack::http::http_auth_handler_factory::HttpAuthHandlerRegistryFactory;
use apiclient_net_stack::http::http_response_headers::HttpResponseHeaders;
use apiclient_net_stack::http::http_response_info::HttpResponseInfo;
use apiclient_net_stack::http::proxy_client_socket::{
    handle_proxy_auth_challenge, proxy_authorization_for_round,
};
use url::Url;

use crate::protocol::ConnectCause;

/// The egress policy's credential-state signal for one send (SECURITY.md, egress_policy.rs's `cookies` row):
/// whether the person's credentials may ride on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CredentialState {
    Credentialed,
    Uncredentialed,
}

/// The zone's answer to a tunnel's challenge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// CONNECT again on the kept connection with this field (RestartWithAuth).
    Restart(Option<Vec<u8>>),
    /// The tunnel fails with this error (ProxyAuthFailed).
    Fail(NetError),
    /// No identity answers the challenge (CancelAuth): the 407 is the send's response, its body never read.
    Cancel,
    /// The person is to be asked about this challenge; the send waits, its tunnel kept, until `set_auth` or
    /// `cancel_auth` answers it.
    Prompt(AuthChallengeInfo),
}

/// One CONNECT's field and the identity it came from, which a send's record states in place of the field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub value: Vec<u8>,
    pub identity: &'static str,
}

/// The tick clock the cache orders its entries by.
struct MonotonicClock(Instant);

impl Clock for MonotonicClock {
    fn now(&mut self) -> Time {
        unreachable!("the auth cache reads only ticks")
    }
    fn now_ticks(&mut self) -> TimeTicks {
        TimeTicks::from_microseconds(
            i64::try_from(self.0.elapsed().as_micros()).expect("the zone's uptime fits"),
        )
    }
}

/// HttpNetworkTransaction's kMaxRestarts: a transaction restarted this many times fails ERR_TOO_MANY_RETRIES.
pub(crate) const K_MAX_RESTARTS: usize = 32;

/// The controller of a tunnel's connect job, with what it was made of, the endpoint its CONNECT names, and whether the person's
/// credentials may ride on it.
struct Tunnel {
    auth: HttpAuthController,
    proxy: String,
    partition: String,
    endpoint: HostPortPair,
    credentials: CredentialState,
    /// The send that hears of the job's challenges.
    send: Option<u64>,
}

pub struct ProxyAuth {
    cache: Rc<RefCell<HttpAuthCache>>,
    factory: Rc<RefCell<HttpAuthHandlerRegistryFactory>>,
    /// Each tunnelling connect job's controller, until the job ends.
    tunnels: BTreeMap<u64, Tunnel>,
    /// How often the transaction of each send was restarted, which spans its connect jobs (CheckMaxRestarts).
    restarts: BTreeMap<u64, usize>,
}

/// An empty HttpAuthCache ordered by the zone's tick clock.
pub(crate) fn new_cache() -> Rc<RefCell<HttpAuthCache>> {
    Rc::new(RefCell::new(HttpAuthCache::new(
        false,
        Box::new(MonotonicClock(Instant::now())),
    )))
}

impl Default for ProxyAuth {
    fn default() -> Self {
        Self {
            cache: new_cache(),
            factory: Rc::new(RefCell::new(
                HttpAuthHandlerRegistryFactory::create_default(None),
            )),
            tunnels: BTreeMap::new(),
            restarts: BTreeMap::new(),
        }
    }
}

/// The identity source's word in a send's record.
fn identity_word(source: IdentitySource) -> &'static str {
    match source {
        IdentitySource::PathLookup | IdentitySource::RealmLookup => "cache",
        IdentitySource::External => "person",
        IdentitySource::Url => "url",
        IdentitySource::DefaultCredentials => "platform",
        IdentitySource::None => panic!("a field was computed with no identity chosen"),
    }
}

impl ProxyAuth {
    /// The profile's cache, which the person's answers fill.
    pub fn cache(&self) -> &Rc<RefCell<HttpAuthCache>> {
        &self.cache
    }

    /// A controller of the proxy's challenges. That of an uncredentialed send reads a cache of its own, which holds nothing.
    fn controller(
        &self,
        proxy: &str,
        partition: &str,
        credentials: CredentialState,
    ) -> HttpAuthController {
        let cache = match credentials {
            CredentialState::Credentialed => self.cache.clone(),
            CredentialState::Uncredentialed => new_cache(),
        };
        HttpAuthController::new(
            Target::Proxy,
            &Url::parse(proxy, None).expect("an address"),
            &NetworkAnonymizationKey::create_same_site(partition),
            cache,
            self.factory.clone(),
        )
    }

    /// DoGenerateAuthToken for the first CONNECT of a new connection of the connect job `job`, a tunnel through the HTTP
    /// proxy `proxy` (`http://host:port`) to `endpoint` in the partition `partition`, asked for `cause`: the
    /// field its controller has. A connect job's first connection makes the job's controller, whose field comes
    /// preemptively from the cache; a reconnect within the job keeps it, after OnConnectionClosed where the
    /// connection closed under the credentials.
    pub fn round(
        &mut self,
        job: u64,
        proxy: &str,
        endpoint: HostPortPair,
        partition: &str,
        credentials: CredentialState,
        cause: ConnectCause,
    ) -> Option<Field> {
        let tunnel = match cause {
            ConnectCause::Job => {
                let tunnel = Tunnel {
                    auth: self.controller(proxy, partition, credentials),
                    proxy: proxy.to_owned(),
                    partition: partition.to_owned(),
                    endpoint,
                    credentials,
                    send: None,
                };
                self.tunnels.insert(job, tunnel);
                self.tunnels.get_mut(&job).expect("inserted above")
            }
            ConnectCause::AuthReconnect | ConnectCause::AuthReconnectAfterClose => {
                let tunnel = self
                    .tunnels
                    .get_mut(&job)
                    .filter(|t| t.auth.have_auth_handler())
                    .expect("the client refused a reconnect no answered challenge asked");
                if cause == ConnectCause::AuthReconnectAfterClose {
                    tunnel.auth.on_connection_closed();
                }
                tunnel
            }
        };
        let field = Self::field(tunnel);
        assert!(
            credentials == CredentialState::Credentialed || field.is_none(),
            "an uncredentialed send's empty cache computed a field"
        );
        field
    }

    /// Whether `job` may ask a reconnect within itself: a challenge of its tunnel chose a handler.
    pub fn may_reconnect(&self, job: u64) -> bool {
        self.tunnels
            .get(&job)
            .is_some_and(|t| t.auth.have_auth_handler())
    }

    /// RestartWithAuth's CheckMaxRestarts, then the restart's field.
    fn restart(tunnel: &mut Tunnel, restarts: &mut BTreeMap<u64, usize>) -> Answer {
        let send = tunnel.send.expect("a challenge named its send");
        let restarts = restarts.entry(send).or_default();
        *restarts += 1;
        if *restarts >= K_MAX_RESTARTS {
            return Answer::Fail(ERR_TOO_MANY_RETRIES);
        }
        Answer::Restart(Self::field(tunnel).map(|f| f.value))
    }

    /// The next CONNECT's field from `tunnel`'s controller, with its identity.
    fn field(tunnel: &mut Tunnel) -> Option<Field> {
        let value = proxy_authorization_for_round(&mut tunnel.auth, &tunnel.endpoint)
            .unwrap_or_else(|e| {
                panic!("Basic, the one scheme the factory builds, failed a token: {e}")
            })?;
        Some(Field {
            value,
            identity: identity_word(tunnel.auth.identity_source()),
        })
    }

    /// HandleProxyAuthChallenge for the 407 `headers` of `job`, which `send` hears of, then URLRequestHttpJob's choice: an identity
    /// the controller chose from the cache restarts at once (IsReadyToRestartForAuth); one only the person can
    /// give is a prompt, which an uncredentialed send never shows, cancelling it; a challenge no handler answers
    /// fails the tunnel with the controller's error. A job that a send of the other credential state began has a new controller by
    /// this one's. None where `job` made no tunnel the zone counted.
    pub fn challenge(
        &mut self,
        job: u64,
        (send, credentials): (u64, CredentialState),
        headers: HttpResponseHeaders,
    ) -> Option<Answer> {
        let tunnel = self.tunnels.get(&job)?;
        let other = (tunnel.credentials != credentials)
            .then(|| self.controller(&tunnel.proxy, &tunnel.partition, credentials));
        let tunnel = self.tunnels.get_mut(&job).expect("just seen");
        if let Some(other) = other {
            (tunnel.auth, tunnel.credentials) = (other, credentials);
        }
        tunnel.send = Some(send);
        let mut response = HttpResponseInfo {
            headers: Some(headers),
            ..HttpResponseInfo::default()
        };
        let rv = handle_proxy_auth_challenge(&mut tunnel.auth, &mut response);
        if rv != ERR_PROXY_AUTH_REQUESTED {
            return Some(Answer::Fail(rv));
        }
        if tunnel.auth.have_auth() {
            assert_eq!(
                tunnel.credentials,
                CredentialState::Credentialed,
                "an uncredentialed send's empty cache chose an identity"
            );
            // RestartWithAuth(AuthCredentials()): the chosen identity stays and is stored for the realm.
            tunnel.auth.reset_auth(&AuthCredentials::default());
            return Some(Self::restart(tunnel, &mut self.restarts));
        }
        if tunnel.credentials == CredentialState::Uncredentialed {
            return Some(Answer::Cancel);
        }
        Some(Answer::Prompt(response.auth_challenge.expect(
            "a handler with no identity left populates its prompt",
        )))
    }

    /// SetAuth: the person's `credentials` answer the prompt of `job`; the next CONNECT carries them.
    pub fn set_auth(&mut self, job: u64, credentials: &AuthCredentials) -> Answer {
        let tunnel = self
            .tunnels
            .get_mut(&job)
            .expect("a prompt is answered for a job whose challenge asked it");
        tunnel.auth.reset_auth(credentials);
        Self::restart(tunnel, &mut self.restarts)
    }

    /// CancelAuth: no identity answers the prompt of `job`, so its 407 is the response.
    pub fn cancel_auth(&mut self, job: u64) -> Answer {
        assert!(
            self.tunnels.contains_key(&job),
            "a prompt is cancelled for a job whose challenge asked it"
        );
        Answer::Cancel
    }

    /// Send `send` was answered.
    pub fn end(&mut self, send: u64) {
        self.restarts.remove(&send);
    }

    /// `job` is over: its controller goes.
    pub fn end_job(&mut self, job: u64) {
        self.tunnels.remove(&job);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_net_stack::base::scheme_host_port::SchemeHostPort;
    use apiclient_net_stack::http::http_auth::Scheme;
    use apiclient_net_stack::http::http_util::assemble_raw_headers;

    const PROXY: &str = "http://proxy.test:3128";

    fn endpoint() -> HostPortPair {
        HostPortPair::new("example.test", 443)
    }

    fn challenge_407() -> HttpResponseHeaders {
        HttpResponseHeaders::new(&assemble_raw_headers(
            b"HTTP/1.1 407 Proxy Authentication Required\r\n\
              Proxy-Authenticate: Basic realm=\"MyRealm1\"\r\nContent-Length: 0\r\n\r\n",
        ))
    }

    const FOO_BAR: &[u8] = b"Basic Zm9vOmJhcg==";

    /// NeedAuth's zone half: no field before the challenge, a prompt, the person's foo:bar on the restart, and
    /// the next send's first CONNECT carrying them preemptively from the cache.
    #[test]
    fn the_person_answers_and_the_cache_serves_the_next_send() {
        let mut z = ProxyAuth::default();
        let credentialed = CredentialState::Credentialed;
        assert_eq!(
            z.round(1, PROXY, endpoint(), "p", credentialed, ConnectCause::Job),
            None
        );
        let Answer::Prompt(info) = z
            .challenge(1, (1, credentialed), challenge_407())
            .expect("send 1 tunnels")
        else {
            panic!("an empty cache asks the person")
        };
        assert!(info.is_proxy);
        assert_eq!(info.realm, "MyRealm1");
        assert_eq!(
            z.set_auth(1, &AuthCredentials::new("foo", "bar")),
            Answer::Restart(Some(FOO_BAR.to_vec()))
        );
        z.end(1);
        let field = z.round(2, PROXY, endpoint(), "p", credentialed, ConnectCause::Job);
        assert_eq!(
            field,
            Some(Field {
                value: FOO_BAR.to_vec(),
                identity: "cache",
            })
        );
    }

    /// A cache entry by realm: an entry stored after the send's first CONNECT left (another send's answer)
    /// answers its challenge at once, with no prompt.
    #[test]
    fn a_cached_realm_restarts_without_asking() {
        let mut z = ProxyAuth::default();
        let credentialed = CredentialState::Credentialed;
        assert_eq!(
            z.round(1, PROXY, endpoint(), "p", credentialed, ConnectCause::Job),
            None
        );
        z.cache().borrow_mut().add(
            &SchemeHostPort::from_url(&Url::parse(PROXY, None).expect("an address")),
            Target::Proxy,
            "MyRealm1",
            Scheme::Basic,
            &NetworkAnonymizationKey::default(),
            b"Basic realm=MyRealm1",
            &AuthCredentials::new("foo", "bar"),
            "/",
        );
        assert_eq!(
            z.challenge(1, (1, credentialed), challenge_407())
                .expect("send 1 tunnels"),
            Answer::Restart(Some(FOO_BAR.to_vec()))
        );
    }

    /// An uncredentialed send never reads the cache: no field although the cache holds one, and its challenge is
    /// cancelled, never shown to the person; a credentialed send is the control.
    #[test]
    fn an_uncredentialed_send_carries_nothing() {
        let mut z = ProxyAuth::default();
        z.cache().borrow_mut().add(
            &SchemeHostPort::from_url(&Url::parse(PROXY, None).expect("an address")),
            Target::Proxy,
            "MyRealm1",
            Scheme::Basic,
            &NetworkAnonymizationKey::default(),
            b"Basic realm=MyRealm1",
            &AuthCredentials::new("foo", "bar"),
            "/",
        );
        let uncredentialed = CredentialState::Uncredentialed;
        assert_eq!(
            z.round(1, PROXY, endpoint(), "p", uncredentialed, ConnectCause::Job),
            None
        );
        assert_eq!(
            z.challenge(1, (1, uncredentialed), challenge_407())
                .expect("send 1 tunnels"),
            Answer::Cancel
        );
        let credentialed = CredentialState::Credentialed;
        assert!(
            z.round(2, PROXY, endpoint(), "p", credentialed, ConnectCause::Job)
                .is_some()
        );
        // Its handler is chosen as Chrome's is: a scheme no handler answers fails the tunnel.
        assert_eq!(
            z.round(3, PROXY, endpoint(), "p", uncredentialed, ConnectCause::Job),
            None
        );
        let unsupported = HttpResponseHeaders::new(&assemble_raw_headers(
            b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Mystery x\r\n\r\n",
        ));
        assert_eq!(
            z.challenge(3, (3, uncredentialed), unsupported)
                .expect("send 3 tunnels"),
            Answer::Fail(apiclient_net_stack::base::net_errors::ERR_PROXY_AUTH_UNSUPPORTED)
        );
        // A job that it began, and that a credentialed send hears of then, is answered as that one's.
        z.round(4, PROXY, endpoint(), "p", uncredentialed, ConnectCause::Job);
        assert_eq!(
            z.challenge(4, (5, credentialed), challenge_407()),
            Some(Answer::Restart(Some(FOO_BAR.to_vec())))
        );
    }

    /// A reconnect within the job keeps the controller and its identity; after OnConnectionClosed, where the
    /// connection closed, the identity comes from the cache again; a new job's controller takes the realm's entry from the cache by path, as Chrome's new
    /// HttpProxyConnectJob does. No reconnect is asked before a challenge chose a handler.
    #[test]
    fn a_connect_cause_decides_the_controller() {
        let mut z = ProxyAuth::default();
        let credentialed = CredentialState::Credentialed;
        assert_eq!(
            z.round(1, PROXY, endpoint(), "p", credentialed, ConnectCause::Job),
            None
        );
        assert!(!z.may_reconnect(1));
        assert!(matches!(
            z.challenge(1, (1, credentialed), challenge_407())
                .expect("send 1 tunnels"),
            Answer::Prompt(_)
        ));
        assert!(z.may_reconnect(1));
        z.set_auth(1, &AuthCredentials::new("foo", "bar"));
        let field = |identity| {
            Some(Field {
                value: FOO_BAR.to_vec(),
                identity,
            })
        };
        let reconnect = ConnectCause::AuthReconnect;
        assert_eq!(
            z.round(1, PROXY, endpoint(), "p", credentialed, reconnect),
            field("person")
        );
        // PrepareIdentityForReuse: an identity is not reused on a new connection; the cache serves it again.
        let closed = ConnectCause::AuthReconnectAfterClose;
        assert_eq!(
            z.round(1, PROXY, endpoint(), "p", credentialed, closed),
            field("cache")
        );
        assert_eq!(
            z.round(1, PROXY, endpoint(), "p", credentialed, ConnectCause::Job),
            field("cache")
        );
    }

    /// The person cancels the prompt: the 407 is the response; a send the zone handed no tunnel states none.
    #[test]
    fn a_cancelled_prompt() {
        let mut z = ProxyAuth::default();
        let credentialed = CredentialState::Credentialed;
        z.round(1, PROXY, endpoint(), "p", credentialed, ConnectCause::Job);
        assert!(matches!(
            z.challenge(1, (1, credentialed), challenge_407())
                .expect("send 1 tunnels"),
            Answer::Prompt(_)
        ));
        assert_eq!(z.cancel_auth(1), Answer::Cancel);
        assert_eq!(z.challenge(2, (2, credentialed), challenge_407()), None);
    }

    /// CheckMaxRestarts: a proxy that rejects every answer fails the send's 32nd restart ERR_TOO_MANY_RETRIES.
    #[test]
    fn the_thirty_second_restart_fails() {
        let mut z = ProxyAuth::default();
        let credentialed = CredentialState::Credentialed;
        z.round(1, PROXY, endpoint(), "p", credentialed, ConnectCause::Job);
        for n in 1..K_MAX_RESTARTS {
            assert!(matches!(
                z.challenge(1, (1, credentialed), challenge_407())
                    .expect("send 1 tunnels"),
                Answer::Prompt(_)
            ));
            let answer = z.set_auth(1, &AuthCredentials::new("foo", "bar"));
            assert_eq!(
                answer,
                Answer::Restart(Some(FOO_BAR.to_vec())),
                "restart {n}"
            );
        }
        assert!(matches!(
            z.challenge(1, (1, credentialed), challenge_407())
                .expect("send 1 tunnels"),
            Answer::Prompt(_)
        ));
        assert_eq!(
            z.set_auth(1, &AuthCredentials::new("foo", "bar")),
            Answer::Fail(ERR_TOO_MANY_RETRIES)
        );
    }

    /// Rejected credentials leave the cache, and the person is asked again; a 407 with no challenge this client
    /// answers fails the tunnel with ERR_PROXY_AUTH_UNSUPPORTED.
    #[test]
    fn rejection_and_an_unsupported_scheme() {
        let mut z = ProxyAuth::default();
        let credentialed = CredentialState::Credentialed;
        z.round(1, PROXY, endpoint(), "p", credentialed, ConnectCause::Job);
        assert!(matches!(
            z.challenge(1, (1, credentialed), challenge_407())
                .expect("send 1 tunnels"),
            Answer::Prompt(_)
        ));
        z.set_auth(1, &AuthCredentials::new("foo", "bar"));
        assert!(matches!(
            z.challenge(1, (1, credentialed), challenge_407())
                .expect("send 1 tunnels"),
            Answer::Prompt(_)
        ));
        assert_eq!(
            z.round(2, PROXY, endpoint(), "p", credentialed, ConnectCause::Job),
            None
        );
        let unsupported = HttpResponseHeaders::new(&assemble_raw_headers(
            b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Mystery x\r\n\r\n",
        ));
        assert_eq!(
            z.challenge(2, (2, credentialed), unsupported)
                .expect("send 2 tunnels"),
            Answer::Fail(apiclient_net_stack::base::net_errors::ERR_PROXY_AUTH_UNSUPPORTED)
        );
    }
}
