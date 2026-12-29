//! Local Network Access §3.2 "Integration with Fetch": a request from a page of the web to a server of this machine or of its network goes there only
//! where the person lets the site. What a connection reaches is the network process's word, at each connection and before a byte of the request; the
//! session has what the person said.
//!
//! Residual. Not covered: an answer that the HTTP cache had from such a server, which goes to a page of the web that has no leave by now. The next
//! diff builds: the space with each entry of the cache. Absence shows as: a page whose leave was taken back, and that has a file of the
//! person's network again without a question.

use apiclient_net::address_space::{Space, Spaces};
use apiclient_net::{NetProcess, SendError};
use apiclient_view::endpoint::Outcome as ObservedOutcome;
use fetch_metadata::{Destination, Origin, potentially_trustworthy};
use url::Url;

use super::{
    Asker, DocumentRecord, Fetch, FetchId, Stop, ZoneFetch, origin_of_url, serialized_origin,
};

/// One that waits for the person's leave: its send, or its WebSocket.
pub struct Reaching {
    pub send: u64,
    /// None of a WebSocket, whose fetch is over.
    pub fetch: Option<FetchId>,
    /// `Local` or `Loopback`.
    pub space: Space,
    pub client: DocumentRecord,
}

impl Fetch {
    /// Where the next request may go without the person's leave.
    ///
    /// Chrome 159 asks for what goes from the web to the person's network or machine, and not for what goes from the network to the machine, where the
    /// standard has it ask for any less public one. What the solver asks has nobody to give leave, so it goes to none that is less public than its page.
    pub(super) fn spaces(&self) -> Spaces {
        let r = &self.r;
        // A tab goes anywhere, and what the person sends was shown to them.
        let is_free = r.destination == Destination::Document || r.asker == Asker::Send;
        let Some(client) = r.client.as_ref().filter(|_| !is_free) else {
            return Spaces::ALL;
        };
        let current = origin_of_url(self.url_list.last().expect("it is never empty"));
        // LocalNetworkAccessChecker::SetRequestUrl.
        if current == self.request_origin && potentially_trustworthy(&current) {
            return Spaces::ALL;
        }
        let least = match (r.asker, client.space) {
            (Asker::Solver, space) => space,
            (_, Space::Public) => Space::Public,
            (_, Space::Local | Space::Loopback) => Space::Loopback,
        };
        match r.target {
            Some(target) => Spaces::from(least).only(target),
            None => Spaces::from(least),
        }
    }
}

/// Why it does not go there, whoever would let it, or none.
fn stops(f: &Fetch, space: Space) -> Option<String> {
    if let Some(target) = f.r.target.filter(|of| *of != space) {
        let (is, said) = (space.word(), target.word());
        return Some(format!(
            "its server is of the {is} address space, and the page said {said}"
        ));
    }
    let whose = match space {
        Space::Loopback => "this machine",
        _ => "the network around this machine",
    };
    if f.r.asker == Asker::Solver {
        return Some(format!("its server is on {whose}, and the page is not"));
    }
    let is_secure = f.r.client.as_ref().is_some_and(|of| of.is_secure);
    (!is_secure).then(|| format!("its server is on {whose}, and the page came without encryption"))
}

impl ZoneFetch {
    /// What the servers of this origin are, as the answers of this session came: the most public of those, so that a name that leads to
    /// another place by now gets nothing by it, and before any what its address says.
    pub fn space_of(&self, origin: &Origin) -> Space {
        let name = serialized_origin(origin);
        self.reached.get(&name).copied().unwrap_or_else(|| {
            let url = Url::parse(&name, None);
            let host = url.as_ref().and_then(Url::host_str).unwrap_or_default();
            let host = host.trim_start_matches('[').trim_end_matches(']');
            match host.parse() {
                Ok(address) => Space::of(address),
                Err(_) if host == "localhost" || host.ends_with(".localhost") => Space::Loopback,
                Err(_) => Space::Public,
            }
        })
    }

    pub(super) fn reaches(&mut self, origin: &Origin, space: Space) {
        let known = self.reached.entry(serialized_origin(origin));
        let known = known.or_insert(space);
        *known = space.max(*known);
    }

    /// Those that wait at a connection where the person has to let them go on, for each of which `NetProcess::goes_on` or `stays` is owed. The
    /// others are over.
    pub fn take_reaching(&mut self, net: &mut NetProcess) -> Vec<Reaching> {
        let mut all = Vec::new();
        for (send, space) in net.take_asked() {
            let fetch = self.sends.get(&send).map(|of| of.fetch);
            let f = match &fetch {
                Some(fetch) => self.fetches.get(fetch),
                None => self.handshakes.get(&send).map(|(f, _)| f),
            };
            // The page gave it up.
            let Some(f) = f else {
                continue;
            };
            let stops = stops(f, space);
            let client = f.r.client.clone().expect("a tab goes anywhere");
            match stops {
                Some(why) => self.stays(net, send, &why),
                None => all.push(Reaching {
                    send,
                    fetch,
                    space,
                    client,
                }),
            }
        }
        all
    }

    /// Whether it waits still.
    pub fn is_reaching(&self, of: &Reaching) -> bool {
        self.sends.contains_key(&of.send) || self.handshakes.contains_key(&of.send)
    }

    /// It does not go there: a network error.
    pub fn stays(&mut self, net: &mut NetProcess, send: u64, why: &str) {
        if self.handshakes.contains_key(&send) {
            return net.fail_socket(send, why);
        }
        let Some(out) = self.sends.remove(&send) else {
            return;
        };
        net.cancel(send);
        if out.x.asker != Asker::Solver {
            let why = SendError::Refused(why.to_owned());
            return self.failed(net, out.fetch, out.leg, out.x, out.cached, why);
        }
        if let Some(c) = out.cached {
            let key = c.tx.writes().cloned();
            self.cache.abandon(c.tx);
            self.release(net, key);
        }
        // The page's code goes on as with every other request that does not leave.
        let kept = ObservedOutcome::Unsent(why.to_owned());
        self.record_passive(out.fetch, out.leg, &out.x, kept);
        self.release_behind(net, &out.x.act);
        let why = Stop::Declined(why.to_owned());
        self.answered(net, out.fetch, out.leg, Err(why));
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{client_at, forced_at, zone_fetch};
    use super::*;

    #[test]
    fn a_page_of_the_web_asks_before_it_reaches_the_machine() {
        let web = Spaces::from(Space::Public);
        let of = |asker, space, to: &str| {
            let mut f = forced_at(to);
            f.r.destination = Destination::None;
            f.r.asker = asker;
            let client = client_at("https://a.test/");
            f.r.client = Some(DocumentRecord { space, ..client });
            f.request_origin = Origin::Opaque(1);
            f
        };
        let to = "http://b.test/";
        let spaces = |asker, space| of(asker, space, to).spaces();
        assert_eq!(spaces(Asker::Person, Space::Public), web);
        assert_eq!(spaces(Asker::Person, Space::Local), Spaces::ALL);
        assert_eq!(spaces(Asker::Person, Space::Loopback), Spaces::ALL);
        assert_eq!(spaces(Asker::Solver, Space::Public), web);
        let local = Spaces::from(Space::Local);
        assert_eq!(spaces(Asker::Solver, Space::Local), local);
        assert_eq!(spaces(Asker::Solver, Space::Loopback), Spaces::ALL);
        assert_eq!(spaces(Asker::Send, Space::Public), Spaces::ALL);
        let mut f = of(Asker::Person, Space::Public, to);
        f.r.target = Some(Space::Local);
        assert!(!Space::ALL.iter().any(|space| f.spaces().has(*space)));
        assert!(stops(&f, Space::Loopback).is_some());
        assert_eq!(stops(&f, Space::Local), None);
        f.r.target = None;
        f.r.destination = Destination::Document;
        assert_eq!(f.spaces(), Spaces::ALL);
        // Its own origin, where that is one to trust.
        for (address, is_free) in [("https://b.test/", true), (to, false)] {
            let mut f = of(Asker::Person, Space::Public, address);
            f.request_origin = origin_of_url(f.url_list.last().expect("it has one"));
            assert_eq!(f.spaces() == Spaces::ALL, is_free, "{address}");
        }
        let mut f = of(Asker::Person, Space::Public, to);
        assert_eq!(stops(&f, Space::Loopback), None);
        f.r.client.as_mut().expect("it has one").is_secure = false;
        assert!(stops(&f, Space::Loopback).is_some());
    }

    #[test]
    fn an_origin_is_as_public_as_it_ever_was() {
        let mut z = zone_fetch();
        let of = |address: &str| origin_of_url(&Url::parse(address, None).expect("an address"));
        let name = of("https://a.test/");
        for (address, space) in [
            ("http://127.0.0.1:81/", Space::Loopback),
            ("http://[::1]/", Space::Loopback),
            ("http://a.localhost/", Space::Loopback),
            ("http://192.168.0.1/", Space::Local),
            ("https://a.test/", Space::Public),
        ] {
            assert_eq!(z.space_of(&of(address)), space, "{address}");
        }
        z.reaches(&name, Space::Loopback);
        assert_eq!(z.space_of(&name), Space::Loopback);
        z.reaches(&name, Space::Public);
        z.reaches(&name, Space::Loopback);
        assert_eq!(z.space_of(&name), Space::Public);
    }
}
