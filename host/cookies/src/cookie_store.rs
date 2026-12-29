//! The zone's side of the cookie process. It asks and waits: the answer is there in some 70 microseconds, and for 99 of 100 questions in less than 200, on
//! a machine with three times as much to do as it has cores. What comes back is checked as a renderer's word is, since servers wrote what it is made of.
//!
//! A process that ends, says what is no answer or leaves the zone waiting is started again with the file as it was sealed last, told what was set since,
//! and asked once more. A question that has no answer then is an error, and what it was for does not leave: never a request without its cookies, as if
//! there were none.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use apiclient_messages::Bytes;
use apiclient_messages::cookies::{
    Answer, KEYS, OfSite, Place, Question, Refused, Sent, SiteName, Source,
};
use apiclient_sandbox::os_crypt::{self, Keeper, Keys};
use apiclient_sandbox::platform::fill_random;
use apiclient_sandbox::pump::{Next, Peer, PeerEvent, Pump};
use apiclient_sandbox::{
    END_GRACE, Priority, Role, Sandboxed, Spec, channel, ended_record, process_record,
};
use crypto::mem::openssl_cleanse;

use crate::cookie_file::{CookieFile, Read};
use crate::cookie_process::SWITCH;
use crate::parts::{Values, frames};
use crate::server::Server;

/// How long an answer may take. The machine may be at its limit, and the window waits.
const WITHIN: Duration = Duration::from_secs(2);
/// How long a process that broke its conversation has to have ended by itself, which its record then says.
const BROKEN_GRACE: Duration = Duration::from_millis(100);
/// How often the process may end by what a site did, before that site's cookies are not taken any more.
const ENDS: u32 = 3;
/// How long behind a change the bytes are sealed with it, which are what a new process begins with, and how often they are written: the
/// `kCommitInterval` of Chromium's sqlite_persistent_cookie_store.cc.
const SEALS: Duration = Duration::from_secs(1);
const WRITES: Duration = Duration::from_secs(30);
/// How many are set before they are sealed at once.
const UNSEALED: usize = 1024;

/// What a request carries.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Carried {
    /// The value of `Cookie`, none where there is no cookie for it.
    pub header: Option<Vec<u8>>,
    pub names: Vec<Vec<u8>>,
    /// The same request of another site's page would carry fewer.
    pub has_strict: bool,
}

/// How the cookies are kept from session to session, as the person reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    /// Sealed by a key that this one has.
    By(Keeper),
    /// Not: `CookieStore::troubles` says why.
    Not,
}

/// Who answers.
enum Side {
    /// The cookie process, started with the first question and again behind its end.
    Process {
        program: PathBuf,
        args: Vec<OsString>,
        pump: Pump,
        running: Option<Process>,
    },
    /// This one, for the tests of what asks.
    Here(Box<Server>),
}

struct Process {
    peer: Peer,
    values: Values,
    /// Whether its @PROCESS record was written.
    is_stated: bool,
    /// Whether it has answered `Question::Begins`.
    has_begun: bool,
}

/// Where the cookies stand when the session is over, in a profile.
struct Disk {
    file: CookieFile,
    key_file: PathBuf,
    /// Whether the system may ask the person for the key.
    asks: bool,
    kept: Kept,
}

pub struct CookieStore {
    side: Side,
    disk: Option<Disk>,
    /// By which a cookie without an expiry is told from one of an earlier session.
    session: u64,
    /// Whether the person has the last session again.
    restores: bool,
    /// What a new process begins with.
    sealed: Option<Vec<u8>>,
    /// The key of that where nothing is kept, which no process that comes later has from the system.
    own_key: Option<os_crypt::Key>,
    /// How many cookies were set.
    set: u64,
    /// When what changed is to be sealed, and when `sealed` is to be written, where it is not in the file.
    seals_at: Option<Instant>,
    writes_at: Option<Instant>,
    /// The questions that set a cookie since `sealed` was made, which a new process is asked again, and how many of them the one that runs
    /// was asked.
    unsealed: Vec<Question>,
    has: usize,
    /// How often a process ended by what each site set or asked.
    ends: BTreeMap<String, u32>,
    /// How often one ended over the sealed bytes that it began with.
    begins_ended: u32,
    troubles: Vec<String>,
    /// How many processes it has started.
    pub started: u32,
}

fn now() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |now| now.as_secs())
}

/// As many words of the system's own randomness.
fn drawn<const N: usize>() -> [u32; N] {
    std::array::from_fn(|_| {
        let mut four = [0; 4];
        fill_random(&mut four);
        u32::from_le_bytes(four)
    })
}

/// Whether these bytes, which are to stand in a header or in a page, have none that RFC 6265bis-22 §5.6 step 1 refuses in a cookie.
fn is_clean(bytes: &[u8]) -> bool {
    !bytes.iter().any(|of| of.is_ascii_control() && *of != b'\t')
}

/// The site that a process is not asked for again where it ends of its cookies.
fn site(place: &Place) -> String {
    let own = public_suffix::registrable_domain(&place.host).filter(|_| !place.is_address);
    own.unwrap_or(&place.host).to_owned()
}

/// Where a question of `CookieStore::unsealed` sets its cookie.
fn set_at(question: &Question) -> &Place {
    match question {
        Question::Sets { place, .. } => place,
        _ => unreachable!("{question:?} sets none"),
    }
}

/// Whether that can be the answer to that question.
fn is_answer(question: &Question, answer: &Answer) -> bool {
    match (question, answer) {
        (Question::Carries { is_sent, .. }, Answer::Carried { header, names, .. }) => {
            let in_header = match header.is_empty() {
                true => 0,
                false => header.split(|of| *of == b';').count(),
            };
            is_clean(header)
                && names.iter().all(|of| is_clean(of))
                && in_header == if *is_sent { names.len() } else { 0 }
        }
        (Question::Views { .. }, Answer::Viewed { all }) => all.iter().all(|of| is_clean(of)),
        (Question::Lists { .. }, Answer::Listed { .. })
        | (Question::Seals { .. }, Answer::Sealed { .. })
        | (Question::Removes { .. }, Answer::Sealed { bytes: Some(_) }) => true,
        _ => false,
    }
}

impl CookieStore {
    fn of(side: Side, disk: Option<Disk>, restores: bool) -> CookieStore {
        let [low, high] = drawn();
        CookieStore {
            side,
            disk,
            session: u64::from(high) << 32 | u64::from(low),
            restores,
            sealed: None,
            own_key: None,
            set: 0,
            seals_at: None,
            writes_at: None,
            unsealed: Vec::new(),
            has: 0,
            ends: BTreeMap::new(),
            begins_ended: 0,
            troubles: Vec::new(),
            started: 0,
        }
    }

    /// The cookies of the profile that has its file and its key file at these places. This program is the cookie process. `asks`: there is a person,
    /// whom the system may ask for the key.
    pub fn start(files: (PathBuf, PathBuf), restores: bool, asks: bool) -> CookieStore {
        let me = std::env::current_exe().expect("this binary's path");
        let args = ["apiclient-cookies", SWITCH].map(OsString::from).to_vec();
        CookieStore::of_program(me, args, files, restores, asks)
    }

    /// The same with the cookie process `program` started with `args`.
    pub fn of_program(
        program: PathBuf,
        args: Vec<OsString>,
        (file, key_file): (PathBuf, PathBuf),
        restores: bool,
        asks: bool,
    ) -> CookieStore {
        let side = Side::Process {
            program,
            args,
            pump: Pump::new(),
            running: None,
        };
        let disk = Disk {
            file: CookieFile::at(file),
            key_file,
            asks,
            kept: Kept::Not,
        };
        let mut store = CookieStore::of(side, Some(disk), restores);
        let keys = store.reads();
        // It is under way as the first page asks. Where it does not start, that question says why.
        let _ = store.runs(keys);
        store
    }

    /// A store that is gone with the session and answers in this process, for a test of what asks one.
    pub fn in_memory() -> CookieStore {
        let mut store = CookieStore::of(Side::Here(Box::default()), None, false);
        let Side::Here(server) = &mut store.side else {
            unreachable!("just made");
        };
        let session = store.session;
        server.answer(Question::Begins {
            sealed: None,
            session,
            restores: false,
            now: now(),
        });
        store
    }

    /// How the cookies are kept, and what is wrong with it, in the words of this program.
    pub fn kept(&self) -> Kept {
        self.disk.as_ref().map_or(Kept::Not, |of| of.kept)
    }

    pub fn troubles(&self) -> &[String] {
        &self.troubles
    }

    /// Another number where a cookie was set.
    pub fn set(&self) -> u64 {
        self.set
    }

    fn says(&mut self, why: String) {
        if !self.troubles.contains(&why) {
            eprintln!("[host] @COOKIES {why}");
            self.troubles.push(why);
        }
    }

    /// The file as the last session left it, and the keys where there are some. Where the key of that file is not to be had now, it stays as it is, and
    /// nothing of this session is kept.
    fn reads(&mut self) -> Option<Keys> {
        let disk = self.disk.as_mut()?;
        let read = match disk.file.read() {
            Ok(read) => read,
            Err(why) => {
                self.says(format!("the saved cookies cannot be read: {why}"));
                return None;
            }
        };
        let mut keys = match os_crypt::keys(&disk.key_file, disk.asks) {
            Ok(keys) => keys,
            Err(why) => {
                self.says(format!("the cookies are not kept: {why}"));
                return None;
            }
        };
        let has_key = match read {
            Read::Sealed(_, Keeper::System) => keys.keeper == Keeper::System,
            Read::Sealed(_, Keeper::File) => keys.keeper == Keeper::File || keys.before.is_some(),
            Read::Nothing | Read::Other => true,
        };
        if !has_key {
            cleanse(&mut keys);
            let why = "the cookies are not kept: the key of the saved ones is not to be had now";
            self.says(why.to_owned());
            return None;
        }
        disk.kept = Kept::By(keys.keeper);
        match read {
            Read::Nothing => {}
            Read::Sealed(bytes, _) => self.sealed = Some(bytes),
            Read::Other => self.puts_aside("they are of another form"),
        }
        Some(keys)
    }

    fn puts_aside(&mut self, why: &str) {
        self.sealed = None;
        let Some(disk) = &mut self.disk else {
            return;
        };
        let said = match disk.file.puts_aside() {
            Ok(to) => format!(
                "the saved cookies were not read, as {why}: {}",
                to.display()
            ),
            Err(wrong) => {
                disk.kept = Kept::Not;
                format!("the saved cookies were not read, as {why}, and stay there: {wrong}")
            }
        };
        self.says(said);
    }

    /// The keys that a process is given: those of the system, asked for each time, or that of a session of which nothing is kept.
    fn keys(&mut self) -> Result<Keys, String> {
        match &self.disk {
            Some(disk) if disk.kept != Kept::Not => os_crypt::keys(&disk.key_file, disk.asks),
            _ => Ok(Keys {
                key: *self.own_key.get_or_insert_with(|| {
                    let mut key = os_crypt::Key::default();
                    fill_random(&mut key);
                    key
                }),
                keeper: Keeper::File,
                before: None,
            }),
        }
    }

    /// A process runs, one that was started just now with its keys and the sealed bytes before it.
    fn runs(&mut self, keys: Option<Keys>) -> Result<(), String> {
        if !matches!(&self.side, Side::Process { running: None, .. }) {
            return Ok(());
        }
        let mut keys = match keys {
            Some(keys) => keys,
            None => self.keys()?,
        };
        let begins = Question::Begins {
            sealed: self.sealed.clone().and_then(Bytes::new),
            session: self.session,
            restores: self.restores,
            now: now(),
        };
        let Side::Process {
            program,
            args,
            pump,
            running,
        } = &mut self.side
        else {
            unreachable!("just seen");
        };
        let args: Vec<&OsStr> = args.iter().map(OsString::as_os_str).collect();
        let (mut chan, child) = channel();
        let process = Sandboxed::spawn(Spec {
            role: Role::Cookies,
            program,
            args: &args,
            env: &[],
            read: &[],
            channel: child,
            region: None,
            priority: Priority::UserBlocking,
        })
        .map_err(|refused| refused.0);
        // The keys go by themselves and before all that is queued, so that this process has no copy which it does not overwrite.
        let given = process.and_then(|process| {
            let mut both = [0; KEYS];
            both[..32].copy_from_slice(&keys.key);
            both[32..].copy_from_slice(keys.before.as_ref().unwrap_or(&keys.key));
            let given = chan.write_all(&both);
            openssl_cleanse(&mut both);
            given.map_err(|why| format!("it did not take its keys: {why}"))?;
            Ok(process)
        });
        cleanse(&mut keys);
        let peer = pump.add(given?, chan);
        self.started += 1;
        peer.send(frames(&begins));
        *running = Some(Process {
            peer,
            values: Values::default(),
            is_stated: false,
            has_begun: false,
        });
        Ok(())
    }

    /// What the process, or the server that stands for it, has for the question. None where it has no answer.
    fn asks_once(&mut self, question: &Question) -> Result<Option<Answer>, String> {
        let is_answered = !matches!(question, Question::Sets { .. });
        let (pump, running) = match &mut self.side {
            Side::Here(server) => return Ok(server.answer(question.clone())),
            Side::Process { pump, running, .. } => (pump, running),
        };
        let process = running.as_mut().expect("it runs");
        process.peer.send(frames(question));
        if !is_answered {
            return Ok(None);
        }
        let until = Instant::now() + WITHIN;
        let mut refused = None;
        if !process.has_begun {
            match process.hears(pump, until)? {
                Answer::Began { refused: why, .. } => refused = why,
                _ => return Err("began with another word".to_owned()),
            }
            process.has_begun = true;
        }
        let answer = process.hears(pump, until)?;
        if !is_answer(question, &answer) {
            return Err("gave an answer of another form".to_owned());
        }
        self.begins_ended = 0;
        if let Some(why) = refused {
            self.puts_aside(match why {
                Refused::Form => "they are of another form",
                Refused::Seal => "they are not sealed with the key that is there",
            });
        }
        Ok(Some(answer))
    }

    /// A process runs and was told all that was set. What it breaks over is left out, and the site counted that set it.
    fn stands(&mut self) -> Result<(), String> {
        self.runs(None)?;
        while let Some(set) = self.unsealed.get(self.has) {
            let (set, place) = (set.clone(), set_at(set).clone());
            self.has += 1;
            let site = site(&place);
            let sees = Question::Views {
                place,
                is_same_site: true,
                now: now(),
            };
            let stands = self.asks_once(&set).and_then(|_| self.asks_once(&sees));
            if let Err(why) = stands {
                let at = self.has - 1;
                let (why, has_begun) = self.ended(&why);
                if has_begun {
                    self.unsealed.remove(at);
                    self.counts(&site, &why);
                }
                self.runs(None)?;
            }
        }
        Ok(())
    }

    /// `site`: whose cookies the question is about.
    fn asks(&mut self, question: &Question, site: Option<&str>) -> Result<Option<Answer>, String> {
        if site.is_some_and(|site| self.has_none(site)) {
            return Err(
                "this site has no cookies, as the process that has them ended over them".into(),
            );
        }
        self.stands()?;
        let first = match self.asks_once(question) {
            Ok(answer) => return Ok(answer),
            Err(why) => self.ended(&why).0,
        };
        self.stands()?;
        self.asks_once(question).map_err(|why| {
            let (why, has_begun) = self.ended(&why);
            if let Some(site) = site.filter(|_| has_begun) {
                self.counts(site, &why);
            }
            format!("the browser's cookies were not to be had: {first}, and then {why}")
        })
    }

    fn has_none(&self, site: &str) -> bool {
        self.ends.get(site).is_some_and(|ends| *ends >= ENDS)
    }

    /// The process ended by this site's doing.
    fn counts(&mut self, of: &str, why: &str) {
        let ends = self.ends.entry(of.to_owned()).or_default();
        *ends += 1;
        if *ends == ENDS {
            self.unsealed.retain(|set| site(set_at(set)) != of);
            self.says(format!(
                "{of} has no cookies until the browser is started again: {why}, {ENDS} times over what it set"
            ));
        }
    }

    /// The process broke the conversation: how that was, and whether it had begun. Where it ended over the sealed bytes again and again, they are put
    /// aside.
    fn ended(&mut self, why: &str) -> (String, bool) {
        let Side::Process { running, .. } = &mut self.side else {
            unreachable!("the server here ends with this process");
        };
        let process = running.take().expect("it was asked");
        let pids = process.peer.pids();
        let has_begun = process.has_begun;
        let exit = process.peer.end_and_reap(BROKEN_GRACE);
        apiclient_check::emit(&ended_record(Role::Cookies, &pids, exit));
        self.has = 0;
        let why = format!("the cookie process {why} ({exit:?})");
        if !has_begun {
            self.begins_ended += 1;
            if self.begins_ended >= ENDS && self.sealed.is_some() {
                self.begins_ended = 0;
                self.puts_aside(&why);
            }
        }
        (why, has_begun)
    }

    /// RFC 6265bis-22 §5.8.1 The Cookie Header Field: what a request for `place` carries. `is_sent`: it leaves with it. An error says why it is not to
    /// leave.
    pub fn carries(&mut self, place: Place, by: Sent, is_sent: bool) -> Result<Carried, String> {
        let site = site(&place);
        let question = Question::Carries {
            place,
            by,
            is_sent,
            now: now(),
        };
        let answer = self.asks(&question, Some(&site))?;
        let Some(Answer::Carried {
            header,
            names,
            has_strict,
        }) = answer
        else {
            unreachable!("`is_answer` was asked");
        };
        if is_sent && !names.is_empty() {
            self.seals_soon(WRITES);
        }
        Ok(Carried {
            header: Some(header.to_vec()).filter(|of| !of.is_empty()),
            names: names.iter().map(|of| of.to_vec()).collect(),
            has_strict,
        })
    }

    /// §5.8.2 Non-HTTP APIs: a set-cookie-string for each cookie that a document at `place` sees. None where they are not to be had.
    pub fn views(&mut self, place: Place, is_same_site: bool) -> Vec<Vec<u8>> {
        let site = site(&place);
        let question = Question::Views {
            place,
            is_same_site,
            now: now(),
        };
        match self.asks(&question, Some(&site)) {
            Ok(Some(Answer::Viewed { all })) => all.iter().map(|of| of.to_vec()).collect(),
            Ok(_) => unreachable!("`is_answer` was asked"),
            Err(why) => {
                self.says(why);
                Vec::new()
            }
        }
    }

    /// §5.7 Storage Model: a set-cookie-string of a reply or of a document. What is asked behind this knows of it.
    pub fn sets(&mut self, place: Place, source: Source, cookie: &[u8]) {
        // One that is longer than any that is kept is ignored: §5.6 step 5.
        let Some(cookie) = Bytes::new(cookie).filter(|_| !self.has_none(&site(&place))) else {
            return;
        };
        let question = Question::Sets {
            place,
            source,
            cookie,
            now: now(),
        };
        self.set += 1;
        self.seals_soon(SEALS);
        let is_running = !matches!(&self.side, Side::Process { running: None, .. });
        // A process that has not all of them is told this one in its turn.
        if is_running && self.has == self.unsealed.len() {
            self.has += 1;
            let sent = self.asks_once(&question);
            debug_assert_eq!(sent, Ok(None), "a cookie that is set has no answer");
        }
        self.unsealed.push(question);
        // A page that sets one after the other waits for the process here, and not this one's memory.
        if self.unsealed.len() >= UNSEALED {
            self.seals();
        }
    }

    /// Those of a site go, or all, from the file too before this is over. Where they do not, `troubles` says it.
    pub fn removes(&mut self, site: Option<SiteName>) {
        let question = Question::Removes {
            site,
            drawn: drawn(),
            now: now(),
        };
        match self.asks(&question, None) {
            Ok(answer) => {
                self.set += 1;
                self.is_sealed(answer);
                self.writes();
            }
            Err(why) => self.says(why),
        }
    }

    /// Which sites have cookies.
    pub fn lists(&mut self) -> Result<Vec<OfSite>, String> {
        match self.asks(&Question::Lists { now: now() }, None)? {
            Some(Answer::Listed { sites }) => Ok(sites.to_vec()),
            _ => unreachable!("`is_answer` was asked"),
        }
    }

    fn seals_soon(&mut self, within: Duration) {
        let at = Instant::now() + within;
        self.seals_at = Some(self.seals_at.map_or(at, |of| of.min(at)));
    }

    /// Seals and writes what is due, and says when the next is.
    pub fn settles(&mut self) -> Option<Instant> {
        let is_due = |at: Option<Instant>| at.is_some_and(|at| at <= Instant::now());
        if is_due(self.seals_at) {
            self.seals();
        }
        if is_due(self.writes_at) {
            self.writes();
        }
        [self.seals_at, self.writes_at].into_iter().flatten().min()
    }

    /// The session is over: what is not in the file yet is written.
    pub fn ends(&mut self) {
        if self.seals_at.is_some() {
            self.seals();
        }
        if self.writes_at.is_some() {
            self.writes();
        }
    }

    fn seals(&mut self) {
        let question = Question::Seals {
            drawn: drawn(),
            now: now(),
        };
        match self.asks(&question, None) {
            Ok(answer) => self.is_sealed(answer),
            Err(why) => {
                self.says(why);
                self.seals_at = Some(Instant::now() + WRITES);
            }
        }
    }

    /// All that was set is in these bytes, or in those before where there are none.
    fn is_sealed(&mut self, answer: Option<Answer>) {
        let Some(Answer::Sealed { bytes }) = answer else {
            unreachable!("`is_answer` was asked");
        };
        self.seals_at = None;
        self.unsealed.clear();
        self.has = 0;
        // The person's last session is in what is sealed from now on, as this one's.
        self.restores = false;
        if let Some(bytes) = bytes {
            self.sealed = Some(bytes.to_vec());
            let at = Instant::now() + WRITES;
            self.writes_at.get_or_insert(at);
        }
    }

    fn writes(&mut self) {
        self.writes_at = None;
        let (Some(disk), Some(sealed)) = (&self.disk, &self.sealed) else {
            return;
        };
        let Kept::By(keeper) = disk.kept else {
            return;
        };
        if let Err(why) = disk.file.write(sealed, keeper) {
            self.writes_at = Some(Instant::now() + WRITES);
            self.says(format!("the cookies cannot be saved: {why}"));
        }
    }
}

impl Drop for CookieStore {
    fn drop(&mut self) {
        if let Side::Process { running, .. } = &mut self.side
            && let Some(process) = running.take()
        {
            // The end of the channel is the process's end.
            let pids = process.peer.pids();
            let exit = process.peer.end_and_reap(END_GRACE);
            apiclient_check::emit(&ended_record(Role::Cookies, &pids, exit));
        }
    }
}

impl Process {
    /// Its next answer, no later than `until`.
    fn hears(&mut self, pump: &Pump, until: Instant) -> Result<Answer, String> {
        loop {
            match self.values.take() {
                Ok(Some(answer)) => return Ok(answer),
                Ok(None) => {}
                Err(wrong) => return Err(format!("said what is no message: {wrong:?}")),
            }
            match pump.next_any(Some(until)) {
                Some(Next::Peer(_, PeerEvent::Bytes(bytes))) => self.values.push(&bytes),
                Some(Next::Peer(..)) | None => return Err("ended".to_owned()),
                Some(Next::Due) => return Err("left the browser waiting".to_owned()),
                // The person's stop is the session's to act on.
                Some(Next::Stop | Next::Woken) => {}
            }
            if !self.is_stated {
                // The program has run by now, so its pid is in its sandbox's list.
                self.is_stated = true;
                apiclient_check::emit(&process_record(Role::Cookies, &self.peer.pids()));
            }
        }
    }
}

fn cleanse(keys: &mut Keys) {
    openssl_cleanse(&mut keys.key);
    if let Some(before) = &mut keys.before {
        openssl_cleanse(before);
    }
}
