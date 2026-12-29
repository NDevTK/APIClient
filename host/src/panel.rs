//! The solver panel as the zone keeps it: which tab and which row the person looks at, and what they asked of it. The session gives
//! it what the store and the zone hold, and panel_page.rs shows the state that it answers.

use std::sync::mpsc::Receiver;

use apiclient_net_stack::json_object;
use apiclient_view::endpoint::GroupKey;
use apiclient_window::Key;
use apiclient_zone::record_store::RecordStore;
use url::Url;

use crate::confirmation::{Answer, Ask, Confirmation};
use crate::egress_list::{EgressList, Group};
use crate::fetch::{
    FetchRequest, Grant, Outcome, Paused, Preview, Response, ZoneFetch, isomorphic,
};
use crate::gap_list::GapList;
use crate::panel_state::{Count, PanelIntent, PanelState, RowRef, Section, Solver, Tab};
use crate::person_send::Speaker;
use crate::record_list::{Copied, RecordList};
use crate::send_form::{Asks, Reply, Sent};
use crate::site::{self, Site};
use crate::solving::Composed;
use crate::text_edit::TextEdit;
use crate::text_filter::TextFilter;

/// The window's surface for what the zone asks the person to confirm (confirmation.rs), and the person's answers.
pub struct ConfirmLink {
    pub confirm: Box<dyn Fn(Option<Confirmation>) + Send>,
    pub answers: Receiver<Answer>,
}

/// What a send is asked about with: every byte of its head but the cookies' values.
fn sent_lines(p: &Preview) -> Vec<String> {
    let mut l = vec![format!("{} {}", p.method(), p.url())];
    l.extend(p.headers().iter().map(|(n, v)| format!("{n}: {v}")));
    l.push(if p.cookies.is_empty() {
        "No cookies".to_owned()
    } else {
        let named = |c: &String| match c.as_str() {
            "" => "(one with no name)".to_owned(),
            c => c.to_owned(),
        };
        let names: Vec<String> = p.cookies.iter().map(named).collect();
        format!("Cookies: {}", names.join(", "))
    });
    l
}

/// How a send's fetch ended, as the form shows it.
fn sent_outcome(o: &Outcome) -> Sent {
    let reply = |r: &Response| Reply {
        status: r.status,
        url: r.url_list.last().cloned().unwrap_or_default(),
        headers: r
            .headers
            .iter()
            .map(|h| (isomorphic(&h.name), isomorphic(&h.value)))
            .collect(),
        body: r.body.clone(),
    };
    match o {
        Outcome::Declined(why) | Outcome::NetworkError { why } | Outcome::Lost { why } => {
            Sent::Failed(why.clone())
        }
        Outcome::Forbidden(_) | Outcome::Walled(_) | Outcome::Mixed => {
            unreachable!("nothing guards what the person sends, which is no navigation")
        }
        Outcome::Redirect(p) => Sent::Redirected {
            reply: reply(&p.response),
            target: p.target.clone(),
            followed: p.resumable,
        },
        Outcome::Response(r) => Sent::Replied(reply(r)),
    }
}

/// A grant the zone asked the person to confirm: the ask's number, the origin and the values it permits there,
/// exactly as the surface showed them.
struct GrantAsk {
    ask: u64,
    origin: String,
    permits: Vec<(&'static str, &'static str)>,
}

pub struct PanelView {
    link: ConfirmLink,
    tab: Tab,
    findings: RecordList,
    api: RecordList,
    egress: EgressList,
    gaps: GapList,
    /// What the person types to filter every tab.
    filter: TextFilter,
    /// Where the solving stood as the last turn saw it.
    solver: Solver,
    /// The state the window was last handed; None before the first.
    shown: Option<PanelState>,
    /// The row that the arrow keys stand on.
    cursor: Option<RowRef>,
    /// The asks made so far, and the one shown.
    asks: u64,
    asked: Option<GrantAsk>,
    /// The send the person is asked to confirm, by its ask, as it was shown; and the ones they made that the zone has not
    /// begun.
    asked_send: Option<(u64, PendingSend)>,
    /// The address that the person is asked about, since its page sends something, by its ask; and the one that is to be opened.
    asked_open: Option<(u64, String)>,
    opened: Option<String>,
    sends: Vec<PendingSend>,
    /// How many were made, which numbers them.
    sent: u64,
    /// The redirect the form's send stopped at, which the person can follow.
    stopped: Option<Box<Paused>>,
    /// What of a record the person had put on the clipboard last, for the window's own surface to say.
    noted: Option<Copied>,
}

/// The one request a send is.
pub enum Leaving {
    /// The form's, in the partition of a top-level site.
    First(Box<FetchRequest>, Site),
    /// The target of the redirect the last one stopped at.
    Next(Box<Paused>),
}

impl Leaving {
    fn preview(&self, zone: &mut ZoneFetch) -> Result<Preview, String> {
        match self {
            Leaving::First(r, site) => zone.preview((**r).clone(), site.clone()),
            Leaving::Next(p) => zone.preview_next(p),
        }
    }
}

/// A send from the panel's form as the zone composed it, with what the person was shown of it.
struct PendingSend {
    request: Leaving,
    shown: Preview,
    /// What the form showed when it was asked.
    before: Sent,
    /// Its number, which the reply answers the form by.
    n: u64,
}

impl PanelView {
    pub fn new(link: ConfirmLink) -> PanelView {
        PanelView {
            link,
            tab: Tab::Findings,
            findings: RecordList::new(Tab::Findings),
            api: RecordList::new(Tab::Api),
            egress: EgressList::default(),
            gaps: GapList::default(),
            filter: TextFilter::default(),
            solver: Solver::Running,
            shown: None,
            cursor: None,
            asks: 0,
            asked: None,
            asked_send: None,
            asked_open: None,
            opened: None,
            sends: Vec::new(),
            sent: 0,
            stopped: None,
            noted: None,
        }
    }

    /// Whether the person is asked to confirm something in this window.
    pub fn asks(&self) -> bool {
        self.asked.is_some() || self.asked_send.is_some() || self.asked_open.is_some()
    }

    /// What follows from the person's acts and answers since the last turn, and what is new in the store and of the solver.
    /// `page`: the address before the person. Whether another state is to be shown.
    pub fn turn(
        &mut self,
        store: &mut RecordStore,
        zone: &mut ZoneFetch,
        speakers: &[Speaker],
        page: Option<&str>,
        (solver, done): (Solver, Option<(u64, bool)>),
    ) -> bool {
        let answers: Vec<Answer> = self.link.answers.try_iter().collect();
        let mut turned = std::mem::replace(&mut self.solver, solver) != solver;
        for answer in answers {
            turned |= self.answered_send(zone, answer)
                || self.answered_open(answer)
                || self.answered(zone, answer);
        }
        if let Some((page, is_done)) = done {
            self.api.is_done(page, is_done);
        }
        turned |= self.api.goes();
        self.api.open_form(store);
        if self.api.take_send() {
            self.ask_send(zone, speakers);
            turned = true;
        }
        if self.api.take_follow() {
            self.ask_next(zone);
            turned = true;
        }
        if let Some(group) = self.egress.take_asked() {
            self.ask_grant(zone, group);
        }
        // The person's split of a guess regroups the store's rows, which the fold below brings to the list.
        if let Some((endpoint, part, split)) = self.api.take_split() {
            store.split(&endpoint, part, split);
        }
        let adds = self.api.adds_to_copy(store, zone, speakers);
        let feed = store.feed();
        for copied in [
            self.findings.copied(feed, None),
            self.api.copied(feed, adds),
        ] {
            turned |= copied.is_some();
            self.noted = copied.flatten().or(self.noted.take());
        }
        let mut opened = self.findings.take_opened(feed);
        opened = opened.or_else(|| self.api.take_opened(feed));
        if let Some((address, sends)) = opened {
            self.opens(address, sends);
            turned = true;
        }
        turned |= page.is_some_and(|url| self.api.on_page(url));
        turned |= self.findings.fold(feed) | self.api.fold(feed);
        turned | self.egress.fold(feed) | self.gaps.fold(feed)
    }

    /// What was copied since this was asked last.
    pub fn take_copied(&mut self) -> Option<Copied> {
        self.noted.take()
    }

    /// The address that the person asked to open, of what an attacker does.
    pub fn take_opened(&mut self) -> Option<String> {
        self.opened.take()
    }

    /// A page that has something sent that may change what a server holds is opened by the person's word on the window's own surface.
    fn opens(&mut self, address: String, sends: Option<String>) {
        let Some(sends) = sends else {
            self.opened = Some(address);
            return;
        };
        self.asks += 1;
        let c = Confirmation {
            ask: self.asks,
            kind: Ask::Open {
                address: address.clone(),
                sends: vec![sends],
            },
        };
        self.asked_open = Some((self.asks, address));
        (self.link.confirm)(Some(c));
    }

    fn answered_open(&mut self, a: Answer) -> bool {
        let Some((_, address)) = self.asked_open.take_if(|(ask, _)| *ask == a.ask) else {
            return false;
        };
        self.opened = a.confirmed.then_some(address);
        true
    }

    /// What the Send form asks of the page's solver.
    pub fn take_asks(&mut self) -> Option<Asks> {
        self.api.take_asks()
    }

    /// The solver makes the form's request under this number, or there is none to do it.
    pub fn composes(&mut self, number: Option<u32>) {
        if let Some(form) = self.api.form_mut() {
            form.runs(number);
        }
    }

    /// What came of that. Whether the panel shows something else by it.
    pub fn composed(&mut self, number: u32, came: &Composed) -> bool {
        let form = self.api.form_mut();
        form.is_some_and(|form| form.came(number, came.clone()))
    }

    /// The person's sends that are to leave, each with its number.
    pub fn take_sends(&mut self) -> impl Iterator<Item = (u64, Leaving)> + use<> {
        let sends = std::mem::take(&mut self.sends);
        sends.into_iter().map(|send| (send.n, send.request))
    }

    /// The person's send of this number ended.
    pub fn replied(&mut self, n: u64, outcome: Outcome) {
        // A form that the person closed or changed meanwhile asks for no reply.
        if self.api.sent(n, sent_outcome(&outcome))
            && let Outcome::Redirect(paused) = outcome
        {
            self.stopped = Some(paused);
        }
    }

    /// The Send form's request composed as its document would speak it.
    fn ask_send(&mut self, zone: &mut ZoneFetch, speakers: &[Speaker]) {
        if let Some(form) = self.api.form_mut() {
            let composed = form.request(speakers);
            self.send(zone, composed.map(|(r, s)| Leaving::First(Box::new(r), s)));
        }
    }

    /// The request the redirect the last send stopped at asks for.
    fn ask_next(&mut self, zone: &mut ZoneFetch) {
        let stopped = self.stopped.take();
        self.send(
            zone,
            stopped
                .map(Leaving::Next)
                .ok_or_else(|| "the redirect is no longer held".to_owned()),
        );
    }

    /// Shows `request` to the person on the window's own surface, by whose answer there it leaves: the panel, whose page may be anybody's by the
    /// words in it, has none leave.
    fn send(&mut self, zone: &mut ZoneFetch, request: Result<Leaving, String>) {
        let Some(form) = self.api.form_mut() else {
            return;
        };
        self.sent += 1;
        self.stopped = None;
        let (n, before) = (self.sent, form.sent.clone());
        let composed = request.and_then(|request| {
            let shown = request.preview(zone)?;
            Ok(PendingSend {
                request,
                shown,
                before,
                n,
            })
        });
        let send = match composed {
            Ok(s) => s,
            Err(why) => {
                form.sent = Sent::No(why);
                return;
            }
        };
        form.sent = Sent::Asked;
        self.asks += 1;
        let c = Confirmation {
            ask: self.asks,
            kind: Ask::Send {
                head: sent_lines(&send.shown),
                body: send.shown.body().unwrap_or_default().to_vec(),
            },
        };
        self.asked_send = Some((self.asks, send));
        (self.link.confirm)(Some(c));
    }

    /// The person's answer `a` to a send they were asked about, or false where it answers another ask. What leaves is what
    /// was shown: one the zone would compose otherwise by now is asked about again.
    fn answered_send(&mut self, zone: &mut ZoneFetch, a: Answer) -> bool {
        let Some((_, send)) = self.asked_send.take_if(|(ask, _)| *ask == a.ask) else {
            return false;
        };
        let sent = if !a.confirmed {
            match send.request {
                Leaving::First(..) => Sent::No("you cancelled it".to_owned()),
                // The redirect stands, to be followed after all.
                Leaving::Next(p) => {
                    self.stopped = Some(p);
                    send.before
                }
            }
        } else if send
            .request
            .preview(zone)
            .is_ok_and(|now| now == send.shown)
        {
            let n = send.n;
            self.sends.push(send);
            Sent::Out(n)
        } else {
            if let Some(form) = self.api.form_mut() {
                form.sent = send.before;
            }
            self.send(zone, Ok(send.request));
            return true;
        };
        if let Some(form) = self.api.form_mut() {
            form.sent = sent;
        }
        true
    }

    /// The grant that releases group `g`'s requests, computed now, handed to the window's surface for the person
    /// to confirm; where none does any longer, the ask is refused.
    fn ask_grant(&mut self, zone: &ZoneFetch, g: Group) {
        let (permits, released) = match zone.grant(&g.0, &g.1, &g.2) {
            Grant::Releases { permits, released } => (permits, released),
            Grant::None(why) => {
                eprintln!(
                    "[host] @PANELREFUSED {}",
                    json_object!("intent": "Grant", "why": why)
                );
                return;
            }
        };
        self.asks += 1;
        let c = Confirmation {
            ask: self.asks,
            kind: Ask::Grant {
                origin: g.0.clone(),
                permits: permits.iter().map(|(s, v)| format!("{s}={v}")).collect(),
                released: released
                    .iter()
                    .map(|(seq, _)| {
                        let r = zone.refused(*seq);
                        format!("{} {}", r.method, r.url)
                    })
                    .collect(),
            },
        };
        self.asked = Some(GrantAsk {
            ask: self.asks,
            origin: g.0,
            permits,
        });
        (self.link.confirm)(Some(c));
    }

    /// The person's answer `a` from the window's surface: a confirmation of the ask shown permits its values on
    /// the zone's live policy and in the profile. An answer to an ask a later one replaced changes nothing. Answers whether the
    /// policy changed.
    fn answered(&mut self, zone: &mut ZoneFetch, a: Answer) -> bool {
        let Some(asked) = self.asked.take_if(|k| k.ask == a.ask) else {
            eprintln!(
                "[host] @PANELREFUSED {}",
                json_object!("intent": "Answer", "why": "the surface answered an ask it no longer shows")
            );
            return false;
        };
        if !a.confirmed {
            return false;
        }
        zone.confirmed(&asked.origin, &asked.permits);
        let words: Vec<String> = asked
            .permits
            .iter()
            .map(|(s, v)| format!("{s}={v}"))
            .collect();
        eprintln!(
            "[host] @EGRESSGRANT {}",
            json_object!("origin": asked.origin, "permits": words)
        );
        true
    }

    /// How many rows each tab has, in TABS' order.
    pub fn counts(&self) -> [Count; 4] {
        [
            self.findings.count(Section::Proven),
            self.api.count(Section::Requests),
            self.egress.count(),
            self.gaps.count(),
        ]
    }

    pub fn solver(&self) -> Solver {
        self.solver
    }

    /// What the window is to show: the tab's state, with a detail read from `store` and a refusal group's release from `zone`'s
    /// policy.
    pub fn state(
        &mut self,
        store: &RecordStore,
        zone: &mut ZoneFetch,
        speakers: &[Speaker],
    ) -> PanelState {
        let adds = match self.tab {
            Tab::Api => self.api.adds(store, zone, speakers),
            _ => None,
        };
        let feed = store.feed();
        let list_of = |key: &GroupKey, at| store.list_of(key, at).cloned();
        let mut state = match self.tab {
            Tab::Findings => self.findings.view(feed, (speakers, None), &list_of),
            Tab::Api => self.api.view(feed, (speakers, adds), &list_of),
            Tab::NotSent => self.egress.view(&|o, s, v| zone.grant(o, s, v)),
            Tab::Gaps => self.gaps.view(),
        };
        let opens = match self.tab {
            Tab::Findings => self.findings.opens(feed),
            Tab::Api => self.api.opens(feed),
            Tab::NotSent | Tab::Gaps => None,
        };
        let to = opens.and_then(|to| Url::parse(&to, None));
        let site = to.filter(|to| site::host(to).is_some());
        let site = site.map(|to| Site::of_url(&to));
        if let (Some(detail), Some(site)) = (&mut state.detail, site)
            && detail.open
            && zone.isolation.has(&site)
        {
            detail.warning.get_or_insert(format!(
                "You isolated {site}, so no other site can open this. It opens here all the same, since you ask for it."
            ));
        }
        state.counts = self.counts();
        state.filter = self.filter.text().to_owned();
        let halves = |e: &TextEdit| {
            let (before, after) = e.halves();
            (before.to_owned(), after.to_owned())
        };
        state.typing = self.filter.editing.as_ref().map(halves);
        state.solver = self.solver;
        if let Some(at) = self.at_cursor(&state) {
            state.selected = Some(at);
        }
        self.shown = Some(state.clone());
        state
    }

    /// The place of the row the arrow keys stand on, where `state` shows it.
    fn at_cursor(&self, state: &PanelState) -> Option<usize> {
        let key = self.cursor.as_ref()?;
        state.rows.iter().position(|r| r.key == *key)
    }

    /// The person's key `k` where no field is edited: the arrows walk the rows, Enter opens the one they stand on and Escape leaves the
    /// detail. Whether it did anything, and else it is for the document that shows the panel, which it scrolls.
    fn navigate(&mut self, k: &Key) -> bool {
        let Some(seen) = self.shown.clone() else {
            return false;
        };
        let at = self.at_cursor(&seen);
        let act = |p: &mut PanelView, intent| p.act(intent, &seen, &seen).is_ok();
        match (k.key.as_str(), &seen.detail) {
            ("Escape" | "ArrowLeft", Some(_)) => act(self, PanelIntent::List),
            ("Enter" | "ArrowRight", None) => {
                at.is_some_and(|row| act(self, PanelIntent::Row(row)))
            }
            ("ArrowUp" | "ArrowDown", None) => {
                let next = match (at, k.key.as_str()) {
                    (None, _) => Some(0),
                    (Some(row), "ArrowDown") => Some(row + 1),
                    (Some(row), _) => row.checked_sub(1),
                };
                if let Some(row) = next.and_then(|next| seen.rows.get(next)) {
                    self.cursor = Some(row.key.clone());
                }
                true
            }
            _ => false,
        }
    }

    /// Every tab's list passed through the filter as it stands.
    fn refilter(&mut self) {
        let words = self.filter.words();
        self.findings.filter(&words);
        self.api.filter(&words);
        self.egress.filter(&words);
        self.gaps.filter(&words);
    }

    /// The person went on to something else: what they typed in the filter or a field stands.
    pub fn leave_field(&mut self) {
        self.filter.leave();
        self.api.leave_field();
    }

    /// Whether a field has the keys.
    pub fn is_written(&self) -> bool {
        self.filter.editing.is_some() || self.tab == Tab::Api && self.api.typing()
    }

    /// The person's key: a field's that they edit, or the view's. Whether it did anything.
    pub fn key(&mut self, k: &Key) -> bool {
        if self.filter.editing.is_some() {
            self.filter.key(k);
            self.refilter();
            true
        } else if self.tab == Tab::Api && self.api.typing() {
            self.api.key(k);
            true
        } else {
            self.navigate(k)
        }
    }

    /// The person's `intent` on the panel that showed `seen`, validated against it: one made on another tab
    /// than the zone's is refused, one that the panel does not offer any more, as it is `now`, and the rest are the shown tab's list's.
    pub fn act(
        &mut self,
        intent: PanelIntent,
        seen: &PanelState,
        now: &PanelState,
    ) -> Result<(), String> {
        match intent {
            _ if seen.tab != self.tab => Err("the panel showed another tab".to_owned()),
            _ if !seen.offers(intent, now) => {
                Err("the panel shows something else there now".to_owned())
            }
            PanelIntent::Tab(t) if t == self.tab => Err("the panel showed that tab".to_owned()),
            PanelIntent::Tab(t) => {
                self.leave_field();
                self.tab = t;
                Ok(())
            }
            PanelIntent::Filter | PanelIntent::FilterClear if seen.detail.is_some() => {
                Err("the panel showed a detail, which is not filtered".to_owned())
            }
            PanelIntent::Filter => {
                self.filter.edit();
                Ok(())
            }
            PanelIntent::FilterClear => {
                self.filter.clear();
                self.refilter();
                Ok(())
            }
            _ => {
                self.filter.leave();
                if let PanelIntent::Row(k) = intent {
                    self.cursor = seen.rows.get(k).map(|r| r.key.clone());
                }
                match self.tab {
                    Tab::Findings => self.findings.act(intent, seen),
                    Tab::Api => self.api.act(intent, seen),
                    Tab::NotSent => self.egress.act(intent, seen),
                    Tab::Gaps => self.gaps.act(intent, seen),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fetch::tests::zone_fetch;
    use apiclient_view::unknown::Span;
    use std::sync::mpsc;

    /// The panel's process says which state a press was on, and says what it likes: a line of the form that stood there before is no line of
    /// what stands there now.
    #[test]
    fn a_press_reaches_only_the_record_that_was_seen() {
        let dir = std::env::temp_dir().join(format!("panel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (mut store, mut zone) = (RecordStore::open(&dir), zone_fetch());
        let long = crate::record_detail::tests_row();
        let mut short = long.clone();
        short.identity.digest += 1;
        short.address = vec![Span::own("https://a.test/short")];
        (short.params, short.headers, short.body) = (Vec::new(), Vec::new(), None);
        for row in [long, short] {
            store.solved(row, 0);
        }
        let speakers = [Speaker {
            record: crate::visit::attackers_page(),
            top_level_site: Site::of_url(
                &url::Url::parse("https://attacker.test", None).expect("a URL"),
            ),
            place: String::new(),
        }];
        let mut before: Vec<PanelState> = Vec::new();
        let mut panel = PanelView::new(ConfirmLink {
            confirm: Box::new(|_| {}),
            answers: mpsc::channel().1,
        });
        panel.tab = Tab::Api;
        // What the panel shows after its record of that name was opened, and then its form.
        let mut opens = |name: &str| {
            let mut shows = |panel: &mut PanelView| {
                panel.turn(
                    &mut store,
                    &mut zone,
                    &[],
                    Some("https://a.test/"),
                    (Solver::Done, None),
                );
                panel.state(&store, &mut zone, &speakers)
            };
            let list = shows(&mut panel);
            let at = list.rows.iter().position(|of| of.main.contains(name));
            let row = PanelIntent::Row(at.expect("the record is in the list"));
            panel.act(row, &list, &list).unwrap();
            let request = shows(&mut panel);
            panel.act(PanelIntent::Send, &request, &request).unwrap();
            let form = shows(&mut panel);
            assert!(form.detail.as_ref().is_some_and(|of| of.form));
            // Every press that the panel's process may name, on each state that was there, and none ends the browser.
            for seen in [&list, &request, &form].into_iter().chain(&before) {
                let lines = seen.detail.as_ref().map_or(0, |of| of.lines.len());
                for k in 0..lines {
                    let now = panel.state(&store, &mut zone, &speakers);
                    let is_that = seen.offers(PanelIntent::Line(k), &now);
                    let done = panel.act(PanelIntent::Line(k), seen, &now);
                    assert!(is_that || done.is_err());
                }
            }
            before.extend([request, form]);
            for _ in 0..2 {
                let now = panel.state(&store, &mut zone, &speakers);
                panel.act(PanelIntent::List, &now, &now).unwrap();
            }
        };
        opens("/users");
        opens("/short");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
