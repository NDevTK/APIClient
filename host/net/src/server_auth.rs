//! What servers ask credentials for: RFC 9110 §11 "HTTP Authentication" and Fetch §4.6 "HTTP-network-or-cache fetch", where the status is
//! 401. The zone has the profile's HttpAuthCache and, for each fetch, the HttpAuthController that Chromium's HttpNetworkTransaction has
//! (159.0.8154.112), so that a request carries at once what the person gave for its place, and is sent again behind a challenge. The network
//! process has neither, and no renderer hears of them.
//!
//! Residual. Not covered: what the person sends from the panel, which has no credentials of these. The next diff builds: `field` for
//! `Answerer::Send`. Absence shows as: a send that a server answers with 401 where the visit had its answer.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use apiclient_net_stack::base::auth::{AuthChallengeInfo, AuthCredentials};
use apiclient_net_stack::base::net_errors::{ERR_IO_PENDING, OK};
use apiclient_net_stack::base::network_anonymization_key::NetworkAnonymizationKey;
use apiclient_net_stack::http::http_auth::Target;
use apiclient_net_stack::http::http_auth_cache::HttpAuthCache;
use apiclient_net_stack::http::http_auth_controller::HttpAuthController;
use apiclient_net_stack::http::http_auth_handler_factory::HttpAuthHandlerRegistryFactory;
use apiclient_net_stack::http::http_request_headers::{HttpRequestHeaders, K_AUTHORIZATION};
use apiclient_net_stack::http::http_request_info::HttpRequestInfo;
use apiclient_net_stack::http::http_response_headers::HttpResponseHeaders;
use apiclient_net_stack::ssl::ssl_info::SslInfo;
use url::Url;

use crate::proxy_auth::{K_MAX_RESTARTS, new_cache};

/// What follows a 401.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Challenged {
    /// The request again, with what `field` has for it now.
    Again,
    /// It is the response: nothing answers it.
    Response,
    /// The person may answer it, by `answer`.
    Asks(AuthChallengeInfo),
}

/// The controller of a fetch for the address that it asks now.
struct Asked {
    url: Url,
    auth: HttpAuthController,
    restarts: usize,
}

pub struct ServerAuth {
    cache: Rc<RefCell<HttpAuthCache>>,
    factory: Rc<RefCell<HttpAuthHandlerRegistryFactory>>,
    asked: BTreeMap<u64, Asked>,
}

impl Default for ServerAuth {
    fn default() -> ServerAuth {
        let factory = HttpAuthHandlerRegistryFactory::create_default(None);
        ServerAuth {
            cache: new_cache(),
            factory: Rc::new(RefCell::new(factory)),
            asked: BTreeMap::new(),
        }
    }
}

impl ServerAuth {
    /// The value of `Authorization` for the request that the fetch `id` sends to `url` in this partition, where there is one: what
    /// answered its last challenge, or what is known for the place of the address.
    pub fn field(&mut self, id: u64, url: &Url, partition: &str) -> Option<Vec<u8>> {
        if self.asked.get(&id).is_none_or(|of| of.url != *url) {
            let auth = HttpAuthController::new(
                Target::Server,
                url,
                &NetworkAnonymizationKey::create_same_site(partition),
                self.cache.clone(),
                self.factory.clone(),
            );
            let asked = Asked {
                url: url.clone(),
                auth,
                restarts: 0,
            };
            self.asked.insert(id, asked);
        }
        let auth = &mut self.asked.get_mut(&id).expect("just made").auth;
        let request = HttpRequestInfo::new(url.clone());
        let mut result = auth.maybe_generate_auth_token(&request, &SslInfo::default());
        if result == ERR_IO_PENDING {
            let done = auth.run_posted_tasks();
            result = done.expect("a token that is pending ends with its posted task");
        }
        assert_eq!(result, OK, "Basic, the one scheme there is, has a token");
        if !auth.have_auth() {
            return None;
        }
        let mut headers = HttpRequestHeaders::new();
        auth.add_authorization_header(&mut headers);
        headers.get_header(K_AUTHORIZATION).map(<[u8]>::to_vec)
    }

    /// HandleAuthChallenge of the head of a 401 that came of such a request, as the status line and the fields, each ended by a zero.
    pub fn challenged(&mut self, id: u64, head: &[u8]) -> Challenged {
        let asked = self.asked.get_mut(&id);
        let Asked { auth, restarts, .. } = asked.expect("its request had its field asked for");
        let headers = HttpResponseHeaders::new(head);
        let result = auth.handle_auth_challenge(&headers, &SslInfo::default(), false, false);
        assert_eq!(result, OK, "only a tunnel's challenge fails");
        if auth.have_auth() {
            *restarts += 1;
            if *restarts >= K_MAX_RESTARTS {
                return Challenged::Response;
            }
            auth.reset_auth(&AuthCredentials::default());
            return Challenged::Again;
        }
        let mut info = None;
        auth.take_auth_info(&mut info);
        info.map_or(Challenged::Response, Challenged::Asks)
    }

    /// The person gave these for the last challenge, which the next request carries.
    pub fn answer(&mut self, id: u64, credentials: &AuthCredentials) {
        let asked = self.asked.get_mut(&id);
        asked
            .expect("a challenge that asks is of a fetch")
            .auth
            .reset_auth(credentials);
    }

    /// What the person gave a server goes where this is true of its address, or of the site that they gave it in.
    pub fn forgets(&mut self, is_its: impl Fn(&str) -> bool) {
        let mut cache = self.cache.borrow_mut();
        cache.removes(|server, site| is_its(&server.serialize()) || site.is_some_and(&is_its));
    }

    /// The fetch is over.
    pub fn ends(&mut self, id: u64) {
        self.asked.remove(&id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_net_stack::http::http_util::assemble_raw_headers;

    fn head(challenge: &str) -> Vec<u8> {
        assemble_raw_headers(format!("HTTP/1.1 401 No\r\n{challenge}\r\n\r\n").as_bytes())
    }

    #[test]
    fn what_the_person_gave_is_sent_to_its_place() {
        let at = |of: &str| Url::parse(&format!("https://a.test{of}"), None).expect("an address");
        let mut auth = ServerAuth::default();
        let ask = head("WWW-Authenticate: Basic realm=\"r\"");
        assert_eq!(auth.field(1, &at("/in/one"), "https://a.test"), None);
        let Challenged::Asks(info) = auth.challenged(1, &ask) else {
            panic!("nobody gave any");
        };
        assert_eq!(
            (&info.realm[..], &info.scheme[..], info.is_proxy),
            ("r", "basic", false)
        );
        auth.answer(1, &AuthCredentials::new("me", "wrong"));
        assert_eq!(
            auth.field(1, &at("/in/one"), "https://a.test"),
            Some(b"Basic bWU6d3Jvbmc=".to_vec())
        );
        // They were refused, so they are asked for again and known no more.
        assert!(matches!(auth.challenged(1, &ask), Challenged::Asks(_)));
        auth.answer(1, &AuthCredentials::new("me", "it"));
        let right = Some(b"Basic bWU6aXQ=".to_vec());
        assert_eq!(auth.field(1, &at("/in/one"), "https://a.test"), right);
        auth.ends(1);
        // Beside it they go at once, above it they do behind a challenge of the same realm.
        assert_eq!(auth.field(2, &at("/in/two"), "https://a.test"), right);
        assert_eq!(auth.field(3, &at("/"), "https://a.test"), None);
        assert_eq!(auth.challenged(3, &ask), Challenged::Again);
        assert_eq!(auth.field(3, &at("/"), "https://a.test"), right);
        let is_own = |of: &str| of == "https://a.test";
        auth.forgets(|of| !is_own(of));
        assert_eq!(auth.field(6, &at("/in/two"), "https://a.test"), right);
        // A scheme that nobody here knows is not asked for.
        assert_eq!(auth.field(4, &at("/x"), "https://a.test"), right);
        assert_eq!(
            auth.field(
                5,
                &Url::parse("https://b.test/", None).expect("one"),
                "https://b.test"
            ),
            None
        );
        assert_eq!(
            auth.challenged(5, &head("WWW-Authenticate: Mystery x")),
            Challenged::Response
        );
        auth.forgets(is_own);
        assert_eq!(auth.field(7, &at("/in/two"), "https://a.test"), None);
    }

    #[test]
    fn those_of_an_address_are_tried_before_the_person_is_asked() {
        let url = Url::parse("https://me:it@a.test/", None).expect("an address");
        let mut auth = ServerAuth::default();
        let ask = head("WWW-Authenticate: Basic realm=\"r\"");
        assert_eq!(auth.field(1, &url, "https://a.test"), None);
        assert_eq!(auth.challenged(1, &ask), Challenged::Again);
        assert_eq!(
            auth.field(1, &url, "https://a.test"),
            Some(b"Basic bWU6aXQ=".to_vec())
        );
        assert!(matches!(auth.challenged(1, &ask), Challenged::Asks(_)));
    }
}
