//! The icon of the page that the person has before them: when Chrome 159 asks for it (FaviconDriver, FaviconHandler). It is asked for behind
//! the page's `load` event, again for each other address that the page names, and never where its server said 404 before.
//!
//! Residual. Not covered: its picture. The next diff builds: a sandbox that decodes it, its place on the tab, the next of the icons where
//! one is too small or does not come, and what the profile keeps of those before. Absence shows as: a tab with a title alone, and a request
//! for an icon that Chrome has from another visit.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

use apiclient_messages::Credentials;
use apiclient_messages::visit::NavigationType;
use apiclient_zone::chrome_request::CacheMode;
use apiclient_zone::egress_policy::{Actor, Body, Bytes, Driven, Pinned, Reach, Role};
use fetch_metadata::{Destination, Mode};
use url::Url;

use crate::fetch::{DocumentRecord, FetchRequest, Outcome};
use crate::site;

#[derive(Default)]
pub struct TabIcon {
    /// The one that the page names, until it is asked for.
    named: Option<String>,
    is_loaded: bool,
    /// Those that are not there.
    gone: BTreeSet<String>,
}

impl TabIcon {
    /// Another page stands in the tab.
    pub fn leaves(&mut self) {
        (self.named, self.is_loaded) = (None, false);
    }

    /// The page names this one: what is to be asked for now.
    pub fn is(&mut self, address: String) -> Option<String> {
        self.named = Some(address);
        self.due()
    }

    /// The page's `load` event is over: what is to be asked for now.
    pub fn loaded(&mut self) -> Option<String> {
        self.is_loaded = true;
        self.due()
    }

    /// The site of this host locks.
    pub fn forgets(&mut self, host: &str) {
        self.gone.retain(|address| !site::is_at(address, host));
    }

    fn due(&mut self) -> Option<String> {
        let is_there = |address: &String| {
            let url = Url::parse(address, None);
            let is_servers = url.is_some_and(|url| matches!(url.scheme(), "http" | "https"));
            is_servers && !self.gone.contains(address)
        };
        self.named.take_if(|_| self.is_loaded).filter(is_there)
    }

    pub fn came(&mut self, address: String, outcome: &Outcome) {
        if matches!(outcome, Outcome::Response(response) if response.status == 404) {
            self.gone.insert(address);
        }
    }
}

/// HTML §4.6.8.9 Link type "icon": the request for the icon that `document` names, which is the page's own act.
pub fn request(address: &str, document: &DocumentRecord) -> FetchRequest {
    FetchRequest {
        is_upgradeable: false,
        asks_for_form: false,
        method: "GET".to_owned(),
        url: address.to_owned(),
        destination: Destination::Image,
        mode: Mode::NoCors,
        credentials: Credentials::Include,
        referrer: Some(document.url().to_owned()),
        referrer_policy: document.referrer_policy,
        page_headers: Vec::new(),
        body: None,
        body_class: Body::None,
        provenance: Reach::Derived,
        pinned: Pinned::Unpinned,
        driven: Driven::Undriven,
        address: Bytes::Concrete,
        actor: Actor::Page,
        use_cors_preflight: false,
        integrity: String::new(),
        cache_mode: CacheMode::Default,
        streams: false,
        last_event_id: None,
        not_before: Instant::now(),
        is_behind: false,
        client: Some(document.clone()),
        user_activation: false,
        asker: Role::Person.into(),
        asks_redirects: false,
        is_prefetch: false,
        guards: Arc::new([]),
        way: Default::default(),
        travels: None,
        around: Arc::new([]),
        is_attack: false,
        keepalive: false,
        by_worker: None,
        how: NavigationType::Navigates,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_icon_is_asked_for_once_behind_the_load_event() {
        let (one, other) = ("https://a.test/i.png", "https://a.test/other.png");
        let mut icon = TabIcon::default();
        assert_eq!(icon.is(one.into()), None);
        assert_eq!(icon.loaded().as_deref(), Some(one));
        assert_eq!(icon.is(other.into()).as_deref(), Some(other));
        assert_eq!(icon.is("data:,x".into()), None);
        icon.gone.insert(one.into());
        assert_eq!(icon.is(one.into()), None);
        icon.leaves();
        assert_eq!(icon.is(other.into()), None);
    }
}
