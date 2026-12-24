//! The host's one session: the person's visits, each a page in a renderer of its own (solving/), the requests of those pages and of
//! the person, and the records of both. Everything of it happens on one thread, in the order that the pump reports it, and
//! nothing of it waits in place: a page, a server and the person are each taken when they have something.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use apiclient_net::NetProcess;
use apiclient_sandbox::platform;
use apiclient_sandbox::pump::{Next, PeerEvent, Pump};
use apiclient_view::endpoint::{Outcome as ObservedOutcome, Part};
use apiclient_view::surface::{RefusedRow, RefusedWitness, Row, RowKey};
use apiclient_window::Key;
use apiclient_zone::chrome_request::CacheMode;
use apiclient_zone::egress_url::origin_serialization;
use apiclient_zone::omnibox::{self, Typed};
use apiclient_zone::record_store::RecordStore;
use url::Url;

use crate::fetch::{
    DocumentRecord, FetchId, Outcome, SentBy, ZoneFetch, serialized_origin, site_of_origin,
};
use crate::navigation_controller::{NavigationController, NavigationId};
use crate::panel::{ConfirmLink, Leaving, PanelView};
use crate::panel_state::Solver;
use crate::person_send::Speaker;
use crate::process_singleton::ProcessSingleton;
use crate::screen::{Act, Shown};
use crate::solving::{self, Solving};
use crate::text_edit::TextEdit;
use crate::ui::{Link, PersonAct};
use crate::visit;

/// The memory that the machine is left: a page's work is ended before the pages together take the last of it.
///
/// A placeholder: how much a page takes in the work of one slice was measured on no real site.
const RESERVE: u64 = 256 << 20;

/// What a fetch that the session began is for.
enum Then {
    /// The document of the person's navigation to this address.
    Seed {
        address: String,
        navigation: NavigationId,
    },
    /// The answer to a request of a page.
    Solving(solving::Owed),
    /// The reply to the person's send of this number.
    PersonSend(u64),
}

/// What the window shows, and what the person does in it.
struct View {
    link: Link,
    panel: PanelView,
    /// The address as the person edits it.
    editing: Option<TextEdit>,
    /// Why the address that was asked for last shows no page.
    failed: Option<String>,
    /// The address that loads.
    loads: String,
    /// Whether another state than the one shown last is to be shown.
    changed: bool,
}

pub struct Session {
    pump: Pump,
    net: NetProcess,
    zone: ZoneFetch,
    store: RecordStore,
    solving: Solving,
    /// The page that the person has before them.
    solved: Option<solving::PageId>,
    history: NavigationController,
    waiting: BTreeMap<FetchId, Then>,
    /// The documents that a record was seen in, which the person's send may speak as.
    speakers: Vec<Speaker>,
    /// The zone's revision of the refused requests that the store has.
    refused_seen: u64,
    view: Option<View>,
    /// The hold on the profile, let go of as the session ends.
    singleton: Option<ProcessSingleton>,
}

impl Session {
    pub fn new(pump: Pump, net: NetProcess, zone: ZoneFetch, store: RecordStore) -> Session {
        Session {
            pump,
            net,
            zone,
            store,
            solving: Solving::default(),
            solved: None,
            history: NavigationController::default(),
            waiting: BTreeMap::new(),
            speakers: Vec::new(),
            refused_seen: 0,
            view: None,
            singleton: None,
        }
    }

    /// Takes other processes' starts on the profile `singleton` holds, and lets go of it at the session's end.
    pub fn stand_on(&mut self, singleton: ProcessSingleton) {
        singleton.wakes(self.pump.waker());
        self.singleton = Some(singleton);
    }

    /// Shows the session in a window.
    pub fn show(&mut self, link: Link, confirm: ConfirmLink) {
        // A window that has closed takes no waker.
        let _ = link.waker.send(self.pump.waker());
        self.view = Some(View {
            link,
            panel: PanelView::new(confirm),
            editing: None,
            failed: None,
            loads: String::new(),
            changed: true,
        });
    }

    /// Each start another process handed this host on its profile: the window comes to the front and opens the start's address as
    /// one the person entered. A host with no window takes none.
    fn take_second_starts(&mut self) {
        while let Some(start) = self.singleton.as_ref().and_then(ProcessSingleton::next) {
            let Some(view) = self.view.as_ref().filter(|_| start.start.window) else {
                start.refused("another host is running on this user data directory");
                continue;
            };
            (view.link.raise)();
            match start.start.seed.as_deref().map(omnibox::classify) {
                Some(Typed::Refused(why)) => {
                    start.refused(&why);
                    continue;
                }
                Some(Typed::Navigate(url)) => self.navigate(url.as_str()),
                None => {}
            }
            start.opened();
        }
    }

    /// The person's navigation to an address that they named, as a browser loads a typed address.
    pub fn navigate(&mut self, address: &str) {
        let navigation = self.history.navigate(address);
        self.load(address, CacheMode::Default, navigation);
    }

    /// Asks for the document of a navigation that began.
    fn load(&mut self, address: &str, cache_mode: CacheMode, navigation: NavigationId) {
        if let Some(view) = &mut self.view {
            view.loads = address.to_owned();
            view.editing = None;
            view.failed = None;
            view.changed = true;
        }
        let request = visit::request(address, cache_mode);
        let fetch = self.zone.begin(&mut self.net, request, None);
        let address = address.to_owned();
        self.waiting.insert(
            fetch,
            Then::Seed {
                address,
                navigation,
            },
        );
    }

    /// The document of a navigation came, or why there is none. One that another navigation replaced is no page any more (HTML
    /// §7.4.2.5 Aborting navigation).
    fn loaded(&mut self, address: &str, navigation: NavigationId, outcome: Outcome) {
        if !self.history.is_ongoing(navigation) {
            return;
        }
        let document = visit::document(address, outcome);
        if let Some(view) = &mut self.view {
            view.changed = true;
        }
        match document {
            Ok(document) => {
                self.history.finalize(&document.record.url);
                self.solve(document);
            }
            Err(why) => {
                self.history.finalize(address);
                self.solved = None;
                eprintln!(
                    "[host] @ERRORDOCUMENT {}",
                    serde_json::json!({"url": address, "why": why})
                );
                if let Some(view) = &mut self.view {
                    view.failed = Some(why);
                }
            }
        }
    }

    /// Gives the page that the person has before them from now on to a renderer, where it is one that runs code.
    fn solve(&mut self, document: visit::Document) {
        self.solved = None;
        // MIME Sniffing §4 its essence, before its parameters.
        if document.computed_type.split(';').next() != Some("text/html") {
            return;
        }
        let url = document.record.url.clone();
        let page = solving::Page {
            top_level_site: site_of_origin(&document.record.origin),
            document: document.record,
            body: document.body,
        };
        self.solved = match self.solving.open(&self.pump, page) {
            Ok(page) => page,
            Err(why) => crate::refused(&why),
        };
        eprintln!(
            "[host] @SOLVING {}",
            serde_json::json!({"url": url, "solved": self.solved.is_some()})
        );
    }

    /// What a page that is solved said.
    fn hear_solver(&mut self, page: solving::PageId, event: PeerEvent) {
        let mut zone = solving::Zone {
            net: &mut self.net,
            fetch: &mut self.zone,
        };
        let document = self.solving.document(page).clone();
        let heard = self.solving.hear(page, event, &mut zone);
        for (fetch, owed) in heard.owed {
            self.waiting.insert(fetch, Then::Solving(owed));
        }
        if let Some(why) = heard.gone {
            eprintln!(
                "[host] @SOLVERGONE {}",
                serde_json::json!({"url": document.url, "why": why})
            );
        }
        for said in heard.said {
            self.keep(document.clone(), said);
        }
        if let Some(slices) = heard.done {
            eprintln!(
                "[host] @SOLVED {}",
                serde_json::json!({"url": document.url, "slices": slices})
            );
        }
    }

    fn keep(&mut self, document: DocumentRecord, said: solving::Said) {
        match said {
            solving::Said::Found(row) => {
                eprintln!(
                    "[host] @FOUND {}",
                    serde_json::json!({"url": document.url, "identity": row.identity.to_string(), "sink": row.sink, "source": row.source,
                                       "poc": row.poc, "attack": row.attack, "notAsked": !row.not_asked.is_empty()})
                );
                self.store.proven(*row);
            }
            solving::Said::Record(row) => {
                eprintln!(
                    "[host] @RECORD {}",
                    serde_json::json!({"url": document.url, "identity": row.identity.to_string(), "kind": format!("{:?}", row.kind),
                                       "method": row.method, "address": row.address, "resolved": row.resolved,
                                       "provenance": format!("{:?}", row.provenance)})
                );
                let speaker = Speaker {
                    top_level_site: site_of_origin(&document.origin),
                    record: document,
                    place: "the page".to_owned(),
                };
                let speaker = numbered(&mut self.speakers, speaker);
                self.store.solved(*row, speaker);
            }
            solving::Said::Gap(construct) => {
                let partition = serialized_origin(&document.origin);
                let what = construct.message.clone();
                if self.store.lacks(&partition, construct) == 1 {
                    eprintln!(
                        "[host] @GAP {}",
                        serde_json::json!({"url": document.url, "what": what})
                    );
                }
            }
            solving::Said::Threw(what) => eprintln!(
                "[host] @THREW {}",
                serde_json::json!({"url": document.url, "what": what})
            ),
        }
    }

    /// Gives the pages that are solved their next work, as many at once as there are processors beside the one that the person's
    /// page has: the page that they have before them first, and then the one that had least.
    fn give_work(&mut self) {
        self.solving.end_done(self.solved);
        if platform::commit_room() < RESERVE && self.solving.end_one(self.solved) {
            // The room comes back as the process ends.
            return;
        }
        let most = std::thread::available_parallelism().map_or(1, |n| n.get().max(2) - 1);
        while self.solving.running() < most {
            let shown = self.solved;
            let next = self.solving.ready();
            let Some((page, _)) = next.min_by_key(|(page, had)| (Some(*page) != shown, *had))
            else {
                return;
            };
            self.solving.solve(page);
        }
    }

    /// Hands each fetch that ended to who began it.
    fn settle(&mut self) {
        loop {
            let finished = self.zone.take_finished();
            if finished.is_empty() {
                return;
            }
            for (fetch, outcome) in finished {
                let then = self.waiting.remove(&fetch);
                match then.expect("every fetch the session began waits in its table") {
                    Then::Solving(owed) => self.solving.answered(owed, outcome),
                    Then::Seed {
                        address,
                        navigation,
                    } => self.loaded(&address, navigation, outcome),
                    Then::PersonSend(n) => {
                        let view = self.view.as_mut();
                        let view = view.expect("the person sends from a window");
                        view.panel.replied(n, outcome);
                        view.changed = true;
                    }
                }
            }
        }
    }

    /// Goes on until the person closes the browser, or with no window until no page has anything left to do.
    pub fn run(&mut self) {
        while !platform::stop_requested() {
            self.take_second_starts();
            let due = self.zone.start_due(&mut self.net, Instant::now());
            self.settle();
            self.fold();
            self.take_person();
            self.give_work();
            if self.view.is_none() && self.waiting.is_empty() && !self.solving.is_busy() {
                break;
            }
            // With no process left a window still takes the person's acts.
            let next = match self.pump.next_any(due) {
                Some(next) => next,
                None => self.pump.next_wake(),
            };
            match next {
                Next::Stop | Next::Due => {}
                // The person did something, or the zone made a connection that the network process waits on.
                Next::Woken => self.net.connected(),
                Next::Peer(peer, event) => self.hear(peer, event),
            }
        }
        self.end();
    }

    fn hear(&mut self, peer: u64, event: PeerEvent) {
        if Some(peer) == self.net.peer_id() {
            for (send, answer) in self.net.take(event) {
                self.zone.on_answer(&mut self.net, send, answer);
            }
        } else {
            let page = self.solving.page(peer);
            let page = page.expect("a peer is the network process or a page's renderer");
            self.hear_solver(page, event);
        }
    }

    /// The session's end: the window closes, no request leaves any more, and another host may stand on the profile.
    ///
    /// Residual. Not covered: HTML §7.4.2.4 Preventing navigation, by which a page may keep itself open, and §7.5.9 Unloading
    /// documents, with the events and `keepalive` requests of its end: the renderer has no message for them. The next diff has it
    /// unload the page of the visit. Absence shows as a page's `pagehide` beacon that Chrome sends and this does not.
    fn end(&mut self) {
        if let Some(view) = &self.view {
            (view.link.close)();
        }
        if let Some(singleton) = &mut self.singleton {
            singleton.finishing();
        }
        self.zone.end_fetches(&mut self.net, false);
        self.fold();
        self.waiting.clear();
        self.solving.end_all();
        self.release_profile();
    }

    /// The profile let go of once nothing of this session changes it any more: the person's pages unloaded.
    fn release_profile(&mut self) {
        self.singleton = None;
        eprintln!("[host] @PROFILERELEASED {{}}");
    }

    /// Brings what the zone recorded since the last fold to the store.
    fn fold(&mut self) {
        fold_passive(&mut self.store, &mut self.zone, &mut self.speakers);
        fold_refused(&mut self.store, &self.zone, &mut self.refused_seen);
    }

    /// Where the work on the page before the person stands.
    fn solver(&self) -> Solver {
        match self.solved.map(|page| self.solving.standing(page)) {
            None if self.history.is_loading() => Solver::Running,
            None | Some(solving::Standing::Done) => Solver::Done,
            Some(solving::Standing::Works) => Solver::Running,
            Some(solving::Standing::Gone) => Solver::Stopped,
            Some(solving::Standing::Paused) => Solver::Paused,
        }
    }

    /// Takes what the person did since the last turn, one act after what follows from the one before it.
    fn take_person(&mut self) {
        while let Some(act) = self.view.as_ref().and_then(|v| v.link.acts.try_recv().ok()) {
            self.act(act);
            self.follow();
        }
        self.follow();
    }

    /// Does what follows from the last act of the person, and from what is new of the solver and in the store, and shows it.
    fn follow(&mut self) {
        let solver = self.solver();
        let Some(view) = &mut self.view else {
            return;
        };
        let page = self.history.current_url();
        view.changed |= view.panel.turn(
            &mut self.store,
            &mut self.zone,
            &self.speakers,
            page,
            solver,
        );
        for (n, leaving) in view.panel.take_sends() {
            let fetch = match leaving {
                Leaving::First(mut request, site) => {
                    request.not_before = Instant::now();
                    self.zone.begin(&mut self.net, *request, Some(site))
                }
                Leaving::Next(paused) => self.zone.resume(&mut self.net, *paused),
            };
            self.waiting.insert(fetch, Then::PersonSend(n));
        }
        // An opened proof is a load, since its payload runs as its page's own code does.
        if let Some(address) = view.panel.take_opened(self.store.feed()) {
            self.navigate(&address);
        }
        self.settle();
        self.show_state();
    }

    fn act(&mut self, act: PersonAct) {
        let view = self.view.as_mut().expect("the person acts in a window");
        view.changed = true;
        match act {
            PersonAct::Room(room) => view.panel.room = room,
            PersonAct::Wheel(lines) => view.panel.turned_wheel(lines),
            PersonAct::Key(key) => match view.editing.is_some() {
                true => self.edit(&key),
                false => {
                    view.panel.key(&key);
                }
            },
            PersonAct::On(Act::Panel(intent), seen) => {
                view.editing = None;
                if let Err(why) = view.panel.act(intent, &seen.panel) {
                    eprintln!(
                        "[host] @PANELREFUSED {}",
                        serde_json::json!({"intent": format!("{intent:?}"), "why": why})
                    );
                }
            }
            PersonAct::On(act, _) => {
                view.panel.leave_field();
                self.toolbar(act);
            }
        }
    }

    fn toolbar(&mut self, act: Act) {
        let view = self.view.as_mut().expect("the person acts in a window");
        let traverse = |session: &mut Session, by| {
            if let Some((navigation, address)) = session.history.traverse_by_delta(by) {
                session.load(&address, CacheMode::Default, navigation);
            }
        };
        match act {
            Act::Back => traverse(self, -1),
            Act::Forward => traverse(self, 1),
            Act::Reload => {
                if let Some(navigation) = self.history.reload() {
                    let address = self.history.current_url();
                    let address = address.expect("a document is reloaded").to_owned();
                    self.load(&address, CacheMode::NoCache, navigation);
                }
            }
            Act::Stop => self.history.stop(),
            Act::Address if view.editing.is_none() => {
                let address = self.history.current_url().unwrap_or_default();
                view.editing = Some(TextEdit::of_all(address));
            }
            Act::Address => {}
            Act::Panel(_) => unreachable!("the panel takes its own acts"),
        }
    }

    /// A key of the person's while they edit the address.
    fn edit(&mut self, key: &Key) {
        let view = self.view.as_mut().expect("the person acts in a window");
        let Some(edit) = &mut view.editing else {
            unreachable!("asked while the address is edited");
        };
        match key.key.as_str() {
            "Escape" => view.editing = None,
            "Enter" => match omnibox::classify(&edit.text) {
                Typed::Navigate(url) => self.navigate(url.as_str()),
                Typed::Refused(why) => {
                    view.failed = Some(why);
                    view.editing = None;
                }
            },
            _ => {
                edit.key(key);
            }
        }
    }

    /// Hands the window what it is to show, where that is not what it shows.
    fn show_state(&mut self) {
        let Some(view) = self.view.as_mut().filter(|view| view.changed) else {
            return;
        };
        view.changed = false;
        let loading = self.history.is_loading();
        let address = match loading {
            true => &view.loads,
            false => self.history.current_url().unwrap_or_default(),
        };
        let panel = view
            .panel
            .state(self.store.feed(), &self.zone, &self.speakers);
        (view.link.show)(Arc::new(Shown {
            address: address.to_owned(),
            editing: view.editing.clone(),
            loading,
            can_back: self.history.can_go_back(),
            can_forward: self.history.can_go_forward(),
            failed: view.failed.clone(),
            panel,
        }));
    }
}

/// The requests the zone's egress decision refused that changed after revision `*seen`, recorded or restated in
/// `store` as refused rows, each keyed by the zone's order of its first refusal.
fn fold_refused(store: &mut RecordStore, zone: &ZoneFetch, seen: &mut u64) {
    for (seq, s) in zone.refused_since(*seen) {
        let url =
            Url::parse(&s.url, None).expect("the zone's egress decision parsed the URL it refused");
        store.refused(RefusedRow {
            seq,
            method: s.method.clone(),
            url: s.url.clone(),
            origin: origin_serialization(&url),
            signal: s.signal.to_owned(),
            value: s.value.to_owned(),
            sightings: s.sightings,
            witnesses: s
                .witnesses
                .iter()
                .map(|w| RefusedWitness {
                    fetch: w.fetch.number(),
                    leg: w.leg.to_owned(),
                    redirect: w.redirect,
                    destination: w.destination.clone(),
                    requester: w
                        .requester
                        .as_ref()
                        .map(|d| (d.url.clone(), serialized_origin(&d.origin))),
                    signals: w.signals(),
                })
                .collect(),
        });
    }
    *seen = zone.refused_revision();
}

/// The person's world's exchanges the zone recorded since the last fold, added to `store`'s observed rows beside the
/// solver's rows, each request of a shape its endpoint had not seen as one `[host] @OBSERVED <json>` line.
fn fold_passive(store: &mut RecordStore, zone: &mut ZoneFetch, speakers: &mut Vec<Speaker>) {
    for s in zone.take_passive() {
        let speaker = s.sender.as_ref().and_then(sender);
        let document = speaker.map(|d| numbered(speakers, d));
        for key in store.observed(s.exchange, document) {
            let Some(Row::Observed(row)) = store.feed().get(&RowKey::Observed(key)) else {
                unreachable!("an endpoint the page just sent a request to has a row")
            };
            let r = row
                .requests
                .last()
                .expect("a new shape is the last request");
            let status = match &r.outcome {
                ObservedOutcome::Answered { status, .. } => Some(status),
                ObservedOutcome::NetworkError(_) | ObservedOutcome::Declined(_) => None,
            };
            eprintln!(
                "[host] @OBSERVED {}",
                serde_json::json!({
                    "kind": r.kind.token(),
                    "method": row.key.method, "origin": row.key.origin,
                    "template": row.key.template.iter().map(Part::to_string).collect::<Vec<_>>(),
                    "request": row.requests.len(), "status": status, "redirected": r.redirected,
                    "params": r.params.iter().map(|p| &p.name).collect::<Vec<_>>(),
                    "body": r.body.is_some(),
                    "operation": row.key.operation.as_ref().map(|o| &o.value),
                })
            );
        }
    }
}

/// The number of `s` among `speakers`, added where none of them reads and speaks the same.
fn numbered(speakers: &mut Vec<Speaker>, s: Speaker) -> usize {
    let at = speakers.iter().position(|k| k.same(&s));
    at.unwrap_or_else(|| {
        speakers.push(s);
        speakers.len() - 1
    })
}

/// The document `sender` that made an exchange, as one a send can speak as: the zone's record of it when it asked. None where the
/// request loads a top-level document.
fn sender(sender: &SentBy) -> Option<Speaker> {
    Some(Speaker {
        record: sender.record.clone(),
        top_level_site: sender.top_level_site.clone()?,
        place: "the page".to_owned(),
    })
}
