//! The solver panel as the zone keeps it: which tab and which row the person looks at, and what they asked of it. The session gives
//! it what the store and the zone hold, and the window draws the state that it answers (panel_state.rs).

use std::sync::mpsc::Receiver;

use apiclient_net_stack::json_object;
use apiclient_view::surface::Feed;
use apiclient_window::Key;
use apiclient_zone::record_store::RecordStore;

use crate::confirmation::{Answer, Ask, Confirmation};
use crate::egress_list::{EgressList, Group};
use crate::fetch::{
    FetchRequest, Grant, Outcome, Paused, Preview, Response, ZoneFetch, isomorphic,
};
use crate::gap_list::GapList;
use crate::panel_state::{PanelIntent, PanelState, ROW, Room, RowRef, Section, Solver, Tab};
use crate::person_send::Speaker;
use crate::record_list::{self, RecordList};
use crate::send_form::{Reply, Sent};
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
        Outcome::Declined(why) => Sent::Failed(why.clone()),
        Outcome::NetworkError { why, .. } => Sent::Failed(why.clone()),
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

/// The row the arrow keys stand on: one by what it is, or the first or the last in view of the next state shown.
enum RowCursor {
    On(RowRef),
    First,
    Last,
}

pub struct PanelView {
    link: ConfirmLink,
    pub room: Room,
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
    cursor: Option<RowCursor>,
    /// The wheel's turn in lines that has moved nothing yet.
    wheel: f64,
    /// The asks made so far, and the one shown.
    asks: u64,
    asked: Option<GrantAsk>,
    /// The send the person is asked to confirm, by its ask, as it was shown; and the ones they made that the zone has not
    /// begun.
    asked_send: Option<(u64, PendingSend)>,
    sends: Vec<PendingSend>,
    /// How many were made, which numbers them.
    sent: u64,
    /// The redirect the form's send stopped at, which the person can follow.
    stopped: Option<Box<Paused>>,
}

/// The one request a send is.
pub enum Leaving {
    /// The form's, in the partition of a top-level site.
    First(Box<FetchRequest>, String),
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
            room: Room::of(0, 0),
            tab: Tab::Findings,
            findings: RecordList::new(Tab::Findings),
            api: RecordList::new(Tab::Api),
            egress: EgressList::default(),
            gaps: GapList::default(),
            filter: TextFilter::default(),
            solver: Solver::Running,
            shown: None,
            cursor: None,
            wheel: 0.0,
            asks: 0,
            asked: None,
            asked_send: None,
            sends: Vec::new(),
            sent: 0,
            stopped: None,
        }
    }

    /// What follows from the person's acts and answers since the last turn, and what is new in the store and of the solver.
    /// `page`: the address before the person. Whether another state is to be shown.
    pub fn turn(
        &mut self,
        store: &mut RecordStore,
        zone: &mut ZoneFetch,
        speakers: &[Speaker],
        page: Option<&str>,
        solver: Solver,
    ) -> bool {
        let answers: Vec<Answer> = self.link.answers.try_iter().collect();
        let mut turned = std::mem::replace(&mut self.solver, solver) != solver;
        for answer in answers {
            turned |= self.answered_send(zone, answer) || self.answered(zone, answer);
        }
        turned |= self.turn_wheel();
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
        let feed = store.feed();
        turned |= self.findings.copied(feed) | self.api.copied(feed);
        turned |= page.is_some_and(|url| self.api.on_page(url));
        turned |= self.findings.fold(feed) | self.api.fold(feed);
        turned | self.egress.fold(feed) | self.gaps.fold(feed)
    }

    /// The address that the person asked to open, of a finding's proof.
    pub fn take_opened(&mut self, feed: &Feed) -> Option<String> {
        self.findings.take_opened(feed)
    }

    /// The person's sends that are to leave, each with its number.
    pub fn take_sends(&mut self) -> impl Iterator<Item = (u64, Leaving)> + use<> {
        let sends = std::mem::take(&mut self.sends);
        sends.into_iter().map(|send| (send.n, send.request))
    }

    /// The person's send of this number ended.
    pub fn replied(&mut self, n: u64, outcome: Outcome) {
        // A form that the person closed or changed meanwhile asks for no reply.
        if let Some(form) = self.api.form_mut()
            && form.sent == Sent::Out(n)
        {
            form.sent = sent_outcome(&outcome);
            if let Outcome::Redirect(paused) = outcome {
                self.stopped = Some(paused);
            }
        }
    }

    pub fn turned_wheel(&mut self, lines: f64) {
        self.wheel += lines;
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

    /// `request` sent, or shown to the person on the window's own surface first: where it spends their session or may change
    /// something, and where a server chose its target.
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
        if matches!(send.request, Leaving::First(..)) && !send.shown.confirmed_first() {
            form.sent = Sent::Out(n);
            self.sends.push(send);
            return;
        }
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

    /// What the window is to show: the tab's state, with a detail read from `feed` and a refusal group's release from `zone`'s
    /// policy.
    pub fn state(&mut self, feed: &Feed, zone: &ZoneFetch, speakers: &[Speaker]) -> PanelState {
        let room = self.room;
        let mut state = match self.tab {
            Tab::Findings => self.findings.view(room, feed, speakers),
            Tab::Api => self.api.view(room, feed, speakers),
            Tab::NotSent => self.egress.view(room, &|o, s, v| zone.grant(o, s, v)),
            Tab::Gaps => self.gaps.view(room),
        };
        state.counts = [
            self.findings.count(Section::Proven),
            self.api.count(Section::Requests),
            self.egress.count(),
            self.gaps.count(),
        ];
        state.filter = self.filter.text().to_owned();
        let halves = |e: &TextEdit| {
            let (before, after) = e.halves();
            (before.to_owned(), after.to_owned())
        };
        state.typing = self.filter.editing.as_ref().map(halves);
        state.solver = self.solver;
        let edge = match self.cursor {
            Some(RowCursor::First) => state.rows.first(),
            Some(RowCursor::Last) => state.rows.last(),
            Some(RowCursor::On(_)) | None => None,
        };
        if let Some(row) = edge {
            self.cursor = Some(RowCursor::On(row.key.clone()));
        }
        if let Some(at) = self.at_cursor(&state) {
            state.selected = Some(at);
        }
        self.shown = Some(state.clone());
        state
    }

    /// The slot of the row the arrow keys stand on, where `state` shows it.
    fn at_cursor(&self, state: &PanelState) -> Option<usize> {
        let Some(RowCursor::On(key)) = &self.cursor else {
            return None;
        };
        state.rows.iter().position(|r| r.key == *key)
    }

    /// The view moved by `by` rows, or lines of a detail; whether it could.
    fn scroll(&mut self, by: isize) -> bool {
        let to = self
            .shown
            .as_ref()
            .and_then(|seen| record_list::moved(seen, self.room, by));
        let Some(to) = to else { return false };
        match self.tab {
            Tab::Findings => self.findings.show_from(to),
            Tab::Api => self.api.show_from(to),
            Tab::NotSent => self.egress.show_from(to),
            Tab::Gaps => self.gaps.show_from(to),
        }
        true
    }

    /// The wheel's turn since the last taken as whole rows or lines; whether the view moved.
    fn turn_wheel(&mut self) -> bool {
        let detail = self.shown.as_ref().is_some_and(|s| s.detail.is_some());
        let step = if detail { 1.0 } else { ROW as f64 };
        let by = (self.wheel / step).trunc();
        self.wheel -= by * step;
        by != 0.0 && self.scroll(by as isize)
    }

    /// The person's key `k` where no field is edited: the arrows walk the rows, or move a
    /// detail's lines, Enter opens the row they stand on and Escape leaves the detail. Whether it did anything.
    fn navigate(&mut self, k: &Key) -> bool {
        let Some(seen) = self.shown.clone() else {
            return false;
        };
        let at = self.at_cursor(&seen);
        let act = |p: &mut PanelView, intent| p.act(intent, &seen).is_ok();
        match (k.key.as_str(), &seen.detail) {
            ("PageUp", _) => act(self, PanelIntent::PageUp),
            ("PageDown", _) => act(self, PanelIntent::PageDown),
            ("Home", _) => self.scroll(isize::MIN),
            ("End", _) => self.scroll(isize::MAX),
            ("Escape" | "ArrowLeft", Some(_)) => act(self, PanelIntent::List),
            ("ArrowUp", Some(_)) => self.scroll(-1),
            ("ArrowDown", Some(_)) => self.scroll(1),
            ("Enter" | "ArrowRight", None) => {
                at.is_some_and(|slot| act(self, PanelIntent::Row(slot)))
            }
            ("ArrowUp" | "ArrowDown", None) => {
                let down = k.key == "ArrowDown";
                let next = match at {
                    Some(slot) if down => seen.rows.get(slot + 1),
                    Some(slot) => slot.checked_sub(1).map(|s| &seen.rows[s]),
                    // Keys that begin in the list, or whose row was scrolled out of view, begin at the view's edge.
                    None => None,
                };
                if let Some(row) = next {
                    self.cursor = Some(RowCursor::On(row.key.clone()));
                    return true;
                }
                if at.is_some() && !self.scroll(if down { 1 } else { -1 }) {
                    return false;
                }
                self.cursor = Some(if down == at.is_some() {
                    RowCursor::Last
                } else {
                    RowCursor::First
                });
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
    /// than the zone's is refused, and the rest are the shown tab's list's.
    pub fn act(&mut self, intent: PanelIntent, seen: &PanelState) -> Result<(), String> {
        match intent {
            _ if seen.tab != self.tab => Err("the panel showed another tab".to_owned()),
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
            PanelIntent::PageUp | PanelIntent::PageDown => {
                let shown = match &seen.detail {
                    Some(d) => d.lines.len(),
                    None => seen.rows.len(),
                } as isize;
                let up = intent == PanelIntent::PageUp;
                if self.scroll(if up { -shown } else { shown }) {
                    Ok(())
                } else {
                    Err("the view showed its end".to_owned())
                }
            }
            _ => {
                self.filter.leave();
                if let PanelIntent::Row(k) = intent {
                    self.cursor = seen.rows.get(k).map(|r| RowCursor::On(r.key.clone()));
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
