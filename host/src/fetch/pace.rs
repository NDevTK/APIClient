//! When a request of the solver goes to its server: behind those of the visit, a few at a time to each origin, not while that asks for rest, and
//! only while the budget of its page lasts; and where pages want the same origin, that of the one that the person sees goes first. A site that
//! blocks this browser teaches nothing, to the solver or to the person.
//!
//! What pages need was counted, of ten without a network: four that real sites had given and six published apps, each at 100M units of work. Beside
//! what the visit asks for, their paths ask for 5 to 662 things of which the page knows every part, half of the pages for fewer than 100. What a site
//! puts up with was not measured: `AT_ONCE`, `APART`, `SLOWLY`, `BEHIND`, `REST` and `BYTES` are placeholders.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use apiclient_net::{Header, NetProcess};

use super::{Asker, Exchange, Parked, ZoneFetch, now_micros};

/// How many are out to an origin at a time. Chromium has six connections to an HTTP/1.1 server
/// (net/socket/client_socket_pool_manager.cc, `g_max_sockets_per_group`), so the visit finds most of them free.
const AT_ONCE: usize = 2;
/// How many event streams are open to an origin at a time, since none of them ends.
///
/// Residual. Not covered: what a stream says is heard by the one path that opened it, and another that asks the same waits. The next diff builds:
/// the messages as they came for each of them, as `solving::replay` has them of the visit's. Absence shows as: a path whose EventSource is
/// never open.
const LISTENS: usize = 1;
/// What lies between two to an origin: ten a second is less than a browser asks of a server while it loads a page.
const APART: Duration = Duration::from_millis(100);
/// An origin has so many at that pace from all pages together, which is what seven of the ten asked of any, and then one each `SLOWLY`, by which the
/// others come back.
const AT_FIRST: u32 = 110;
const SLOWLY: Duration = Duration::from_millis(500);
/// How long one waits at most for the visit, which may ask the same once it has its answers and did its work: what it asks for goes whatever the solver
/// has, so the server would hear it twice.
const BEHIND: Duration = Duration::from_secs(2);
/// How long an origin rests behind a 429 that says no time.
const REST: Duration = Duration::from_secs(60);
/// The longest rest that is kept to by the clock. No session is longer.
const LONGEST: Duration = Duration::from_secs(365 * 24 * 60 * 60);
/// What the solver has for one page: a little more than the largest of the ten asked for.
const REQUESTS: u32 = 700;
const BYTES: u64 = 128 << 20;

/// What was fetched for the paths of one page, of what may be. A page can name addresses without end.
#[derive(Default, Debug)]
pub struct Budget {
    requests: AtomicU32,
    bytes: AtomicU64,
    is_spent: AtomicBool,
    /// Whether the person has the page before them, as the turns of work have it, and whether its visit works.
    is_shown: AtomicBool,
    is_visit_busy: AtomicBool,
}

/// How far a budget went, for the person.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Fetched {
    pub requests: u32,
    pub bytes: u64,
    /// Whether something was not fetched for it.
    pub is_spent: bool,
}

impl Budget {
    pub fn stands(&self, is_shown: bool, is_visit_busy: bool) {
        self.is_shown.store(is_shown, Relaxed);
        self.is_visit_busy.store(is_visit_busy, Relaxed);
    }

    /// Whether one more request may go out.
    pub(super) fn has_room(&self) -> bool {
        let has_room = self.requests.load(Relaxed) < REQUESTS && self.has_bytes();
        self.is_spent.fetch_or(!has_room, Relaxed);
        has_room
    }

    pub(super) fn goes(&self) {
        self.requests.fetch_add(1, Relaxed);
    }

    /// Whether more may come of what is under way.
    pub fn has_bytes(&self) -> bool {
        self.bytes.load(Relaxed) < BYTES
    }

    pub(super) fn comes(&self, bytes: usize) {
        self.bytes.fetch_add(bytes as u64, Relaxed);
    }

    pub fn fetched(&self) -> Fetched {
        Fetched {
            requests: self.requests.load(Relaxed),
            bytes: self.bytes.load(Relaxed),
            is_spent: self.is_spent.load(Relaxed) || !self.has_bytes(),
        }
    }
}

/// The origin that a request goes to, and whether it opens an event stream there.
pub(super) type To = (String, bool);

/// Those that wait for their turn.
#[derive(Default)]
struct Line {
    /// Each with since when, in the order they came.
    waits: VecDeque<(Instant, Parked)>,
    /// When the next may go.
    next: Option<Instant>,
}

impl Line {
    /// The place of the next: the first of the page that is shown, or else the first.
    fn next(&self) -> Option<usize> {
        let is_shown = |(_, p): &(Instant, Parked)| {
            let budget = p.x.budget.as_ref();
            budget.is_some_and(|of| of.is_shown.load(Relaxed))
        };
        let shown = self.waits.iter().position(is_shown);
        shown.or((!self.waits.is_empty()).then_some(0))
    }
}

#[derive(Default)]
pub(super) struct Pace {
    lines: BTreeMap<To, Line>,
    /// The origins that asked for rest, and until when.
    rests: BTreeMap<String, Instant>,
    /// When each has all of `AT_FIRST` again: `SLOWLY` for each that went.
    full: BTreeMap<String, Instant>,
    /// The bodies that come in pieces, by their sends, with the budget that they are of.
    comes: BTreeMap<u64, (To, Option<Arc<Budget>>)>,
}

/// When one may go.
#[derive(PartialEq, Eq, Debug)]
pub(super) enum Turn {
    Now,
    At(Instant),
    /// Once another is over.
    Later,
}

impl Pace {
    /// These bytes of a body came, or its end.
    pub(super) fn hears(&mut self, send: u64, bytes: Option<usize>) {
        match (bytes, self.comes.get(&send)) {
            (Some(count), Some((_, Some(budget)))) => budget.comes(count),
            (Some(_), _) => {}
            (None, _) => _ = self.comes.remove(&send),
        }
    }

    pub(super) fn begins(&mut self, send: u64, x: &Exchange) {
        self.comes.insert(send, (x.to.clone(), x.budget.clone()));
    }

    /// RFC 6585 §4 "429 Too Many Requests" and RFC 9110 §10.2.3 "Retry-After": whether this answer of an origin has the solver leave it alone, and
    /// that it does.
    pub(super) fn rests(
        &mut self,
        origin: &str,
        (status, headers): (u16, &[Header]),
        now: Instant,
    ) -> bool {
        let mut own = headers.iter();
        let own = own.find(|of| of.name.eq_ignore_ascii_case(b"retry-after"));
        let said = own.and_then(|of| delay(&of.value, now_micros()));
        let Some(rest) = said.or((status == 429).then_some(REST)) else {
            return false;
        };
        let until = now + rest.min(LONGEST);
        let at = self.rests.entry(origin.to_owned()).or_insert(until);
        *at = until.max(*at);
        true
    }

    pub(super) fn parks(&mut self, since: Instant, p: Parked) {
        let line = self.lines.entry(p.x.to.clone()).or_default();
        line.waits.push_back((since, p));
    }

    /// One goes to this origin.
    pub(super) fn goes(&mut self, to: &To, now: Instant) {
        self.lines.entry(to.clone()).or_default().next = Some(now + APART);
        let full = self.full.entry(to.0.clone()).or_insert(now);
        *full = now.max(*full) + SLOWLY;
    }

    pub(super) fn drops(&mut self, stays: impl Fn(&Parked) -> bool) {
        for line in self.lines.values_mut() {
            line.waits.retain(|(_, p)| stays(p));
        }
    }
}

/// The value of `Retry-After`: a count of seconds, or the date that it names from `now`, in microseconds.
fn delay(value: &[u8], now: i64) -> Option<Duration> {
    let value = value.trim_ascii();
    if !value.is_empty() && value.iter().all(u8::is_ascii_digit) {
        let seconds = std::str::from_utf8(value).expect("digits").parse();
        return Some(Duration::from_secs(seconds.unwrap_or(u64::MAX)));
    }
    let until = http_cache::http_date(value, now)?;
    Some(Duration::from_micros(
        u64::try_from(until - now).unwrap_or(0),
    ))
}

impl ZoneFetch {
    /// When `x`, one of the solver's that waits since then, may go.
    pub(super) fn turn(&self, x: &Exchange, since: Instant, now: Instant) -> Turn {
        let next = self.pace.lines.get(&x.to).and_then(|line| line.next);
        let next = next.max(self.pace.rests.get(&x.to.0).copied());
        let full = self.pace.full.get(&x.to.0);
        let next = next.max(full.map(|full| *full - SLOWLY * (AT_FIRST - 1)));
        if let Some(next) = next.filter(|next| *next > now) {
            return Turn::At(next);
        }
        let sent = self.sends.values().map(|of| &of.x);
        let sent = sent.filter(|of| of.asker == Asker::Solver && of.to == x.to);
        let comes = self.pace.comes.values().filter(|(to, _)| *to == x.to);
        let most = if x.to.1 { LISTENS } else { AT_ONCE };
        if sent.count() + comes.count() >= most {
            return Turn::Later;
        }
        let mut sent = self.sends.values().map(|of| &of.x);
        let is_visits = |of: &Exchange| of.asker == Asker::Person && of.partition == x.partition;
        let is_busy = |of: &Arc<Budget>| of.is_visit_busy.load(Relaxed);
        let is_busy = x.budget.as_ref().is_some_and(is_busy);
        if now < since + BEHIND && (is_busy || sent.any(is_visits)) {
            return Turn::At(since + BEHIND);
        }
        Turn::Now
    }

    /// Has those go whose turn it is.
    pub(super) fn lines_go_on(&mut self, net: &mut NetProcess, now: Instant) {
        let all: Vec<To> = self.pace.lines.keys().cloned().collect();
        for to in all {
            loop {
                let line = self.pace.lines.get_mut(&to).expect("none is taken away");
                let place = line.next();
                let Some((since, p)) = place.and_then(|at| line.waits.remove(at)) else {
                    break;
                };
                if self.turn(&p.x, since, now) != Turn::Now {
                    let line = self.pace.lines.get_mut(&to).expect("just seen");
                    line.waits.insert(place.expect("just seen"), (since, p));
                    break;
                }
                self.starts(net, p, since);
            }
        }
        let is_past = |at: Option<Instant>| at.is_none_or(|at| at <= now);
        (self.pace.lines).retain(|_, line| !line.waits.is_empty() || !is_past(line.next));
        self.pace.rests.retain(|_, until| *until > now);
        self.pace.full.retain(|_, full| *full > now);
    }

    /// When the next one's turn is, where nothing has to be over first.
    pub(super) fn next_turn(&self, now: Instant) -> Option<Instant> {
        let first = self.pace.lines.values();
        let first = first.filter_map(|of| Some(&of.waits[of.next()?]));
        let turns = first.filter_map(|(since, p)| match self.turn(&p.x, *since, now) {
            Turn::Now => Some(now),
            Turn::At(at) => Some(at),
            Turn::Later => None,
        });
        turns.min()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{exchange, zone_fetch};
    use super::super::{FetchId, Leg, Out};
    use super::*;

    fn out(asker: Asker) -> Out {
        Out {
            fetch: FetchId::for_test(1),
            leg: Leg::Actual,
            x: exchange(asker),
            cached: None,
        }
    }

    /// The visit's answers first, though not for ever; then few at a time, each some time behind the other.
    #[test]
    fn the_solver_waits_for_its_turn() {
        let (mut z, x, now) = (zone_fetch(), exchange(Asker::Solver), Instant::now());
        z.sends.insert(1, out(Asker::Person));
        assert_eq!(z.turn(&x, now, now), Turn::At(now + BEHIND));
        assert_eq!(z.turn(&x, now, now + BEHIND), Turn::Now);
        z.sends.clear();
        assert_eq!(z.turn(&x, now, now), Turn::Now);
        z.pace.goes(&x.to, now);
        assert_eq!(z.turn(&x, now, now), Turn::At(now + APART));
        let now = now + APART;
        for send in 0..AT_ONCE as u64 {
            assert_eq!(z.turn(&x, now, now), Turn::Now);
            z.sends.insert(send, out(Asker::Solver));
        }
        assert_eq!(z.turn(&x, now, now), Turn::Later);
        // A body that comes counts until its end.
        z.sends.remove(&0);
        z.pace.begins(0, &x);
        assert_eq!(z.turn(&x, now, now), Turn::Later);
        z.pace.hears(0, None);
        assert_eq!(z.turn(&x, now, now), Turn::Now);
    }

    #[test]
    fn an_origin_has_some_at_first_and_then_few() {
        let (mut z, x, now) = (zone_fetch(), exchange(Asker::Solver), Instant::now());
        let mut at = now;
        for _ in 0..AT_FIRST {
            assert_eq!(z.turn(&x, at, at), Turn::Now);
            z.pace.goes(&x.to, at);
            at += APART;
        }
        // Some came back meanwhile.
        for _ in 0..at.duration_since(now).as_millis() / SLOWLY.as_millis() {
            assert_eq!(z.turn(&x, at, at), Turn::Now);
            z.pace.goes(&x.to, at);
            at += APART;
        }
        let mut behind = 0;
        for _ in 0..1000 {
            match z.turn(&x, at, at) {
                Turn::Now => {
                    z.pace.goes(&x.to, at);
                    behind += 1;
                }
                Turn::At(next) => at = next,
                Turn::Later => panic!("none is out"),
            }
        }
        let took = at.duration_since(now);
        let most = AT_FIRST + (took.as_millis() / SLOWLY.as_millis()) as u32 + 1;
        assert!(
            behind > 100 && behind + AT_FIRST <= most,
            "{behind} in {took:?}"
        );
    }

    #[test]
    fn the_page_that_is_shown_goes_first() {
        let (now, budget) = (Instant::now(), Arc::new(Budget::default()));
        let of = |id, budget| {
            let mut x = exchange(Asker::Solver);
            x.budget = budget;
            let (fetch, leg) = (FetchId::for_test(id), Leg::Actual);
            (now, Parked { fetch, leg, x })
        };
        let mut line = Line::default();
        assert_eq!(line.next(), None);
        line.waits
            .extend([of(1, None), of(2, Some(budget.clone()))]);
        assert_eq!(line.next(), Some(0));
        budget.stands(true, false);
        assert_eq!(line.next(), Some(1));
        let (z, x) = (zone_fetch(), &line.waits[1].1.x);
        assert_eq!(z.turn(x, now, now), Turn::Now);
        budget.stands(true, true);
        assert_eq!(z.turn(x, now, now), Turn::At(now + BEHIND));
    }

    #[test]
    fn an_origin_that_asks_for_rest_has_it() {
        let (mut z, x, now) = (zone_fetch(), exchange(Asker::Solver), Instant::now());
        let after = |value: &[u8]| {
            let (name, value) = (b"Retry-After".to_vec(), value.to_vec());
            [Header { name, value }]
        };
        assert!(!z.pace.rests(&x.to.0, (200, &[]), now));
        assert!(!z.pace.rests(&x.to.0, (503, &after(b"soon")), now));
        assert_eq!(z.turn(&x, now, now), Turn::Now);
        assert!(z.pace.rests(&x.to.0, (503, &after(b"7")), now));
        let seven = Turn::At(now + Duration::from_secs(7));
        assert_eq!(z.turn(&x, now, now), seven);
        assert!(z.pace.rests(&x.to.0, (429, &after(b"2")), now));
        assert_eq!(z.turn(&x, now, now), seven);
        assert!(z.pace.rests(&x.to.0, (429, &[]), now));
        assert_eq!(z.turn(&x, now, now), Turn::At(now + REST));
        assert!(z.pace.rests(&x.to.0, (429, &after(&[b'9'; 40])), now));
        assert_eq!(z.turn(&x, now, now), Turn::At(now + LONGEST));
        let date = 784_111_777_000_000;
        let of = delay(b"Sun, 06 Nov 1994 08:49:37 GMT", date - 3_000_000);
        assert_eq!(of, Some(Duration::from_secs(3)));
        assert_eq!(
            delay(b"Sun, 06 Nov 1994 08:49:37 GMT", date + 1),
            Some(Duration::ZERO)
        );
    }

    #[test]
    fn a_budget_says_that_it_is_spent_once_something_was_kept_back() {
        let of = Budget::default();
        for _ in 0..REQUESTS {
            assert!(of.has_room());
            of.goes();
        }
        assert!(!of.fetched().is_spent);
        assert!(!of.has_room() && of.fetched().is_spent);
        assert_eq!(of.fetched().requests, REQUESTS);
        let of = Budget::default();
        of.comes(BYTES as usize);
        assert!(!of.has_bytes() && !of.has_room() && of.fetched().is_spent);
    }
}
