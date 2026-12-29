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
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use apiclient_messages::Bytes;
use apiclient_messages::cookies::{
    Answer, KEYS, OfSite, Partition, Place, Question, Refused, Sent, SiteName, Source,
};
use apiclient_sandbox::os_crypt::{Keeper, NoKey, StoreKey};
use apiclient_sandbox::platform::fill_random;
use apiclient_sandbox::pump::{Next, Peer, PeerEvent, Pump};
use apiclient_sandbox::secret::Secret;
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
/// Who asks where no page does.
const PERSON: &str = "the person";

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
    kept: Kept,
    /// The last write, which waits for the disk beside the zone.
    writes: Option<JoinHandle<std::io::Result<()>>>,
}

impl Disk {
    /// The write that is under way is over, or `Ok` where none is.
    fn is_written(&mut self) -> std::io::Result<()> {
        let of = self.writes.take().map(JoinHandle::join);
        of.map_or(Ok(()), |of| {
            of.expect("a panic of it is fatal before it unwinds")
        })
    }
}

pub struct CookieStore {
    side: Side,
    disk: Option<Disk>,
    /// By which a cookie without an expiry is told from one of an earlier session.
    session: u64,
    /// Whether the person has the last session again.
    restores: bool,
    /// What a new process begins with. Of a site that is open it has the block by its key.
    sealed: Option<Vec<u8>>,
    /// The key of that, which each process is given.
    key: StoreKey,
    /// How many cookies were set.
    set: u64,
    /// When what changed is to be sealed, and when `sealed` is to be written, where it is not in the file.
    seals_at: Option<Instant>,
    writes_at: Option<Instant>,
    /// The questions that set a cookie since `sealed` was made, which a new process is asked again, and how many of them the one that runs
    /// was asked.
    unsealed: Vec<Question>,
    has: usize,
    /// The sites that are behind the person's password and open, by the key of that, which a new process is told first, and whether the one that runs
    /// was.
    open: BTreeMap<String, Secret>,
    has_keys: bool,
    /// How often a process ended by what each site set, and by what the pages of each asked, whosesoever cookies they asked for.
    ends: BTreeMap<String, u32>,
    asked: BTreeMap<String, u32>,
    /// How often one ended over the sealed bytes that it began with.
    begins_ended: u32,
    troubles: Vec<String>,
    /// Those that `news` has not told.
    untold: Vec<String>,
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

fn opens(site: &str, key: &Secret) -> Question {
    let by = std::array::from_fn(|at| u32::from_le_bytes(key.as_chunks().0[at]));
    Question::Opens {
        site: SiteName::new(site).expect("no site is behind a password that has no name"),
        by,
        drawn: drawn(),
        now: now(),
    }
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
        | (Question::Opens { .. }, Answer::Opened { .. })
        | (Question::Removes { .. } | Question::Closes { .. }, Answer::Sealed { bytes: Some(_) }) => {
            true
        }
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
            key: StoreKey::of_session(),
            set: 0,
            seals_at: None,
            writes_at: None,
            unsealed: Vec::new(),
            has: 0,
            open: BTreeMap::new(),
            has_keys: false,
            ends: BTreeMap::new(),
            asked: BTreeMap::new(),
            begins_ended: 0,
            troubles: Vec::new(),
            untold: Vec::new(),
            started: 0,
        }
    }

    /// The cookies of the profile that has them in this file. This program is the cookie process. `key`: theirs, or why there is none.
    pub fn start(file: PathBuf, key: Result<StoreKey, NoKey>, restores: bool) -> CookieStore {
        let me = std::env::current_exe().expect("this binary's path");
        let args = ["apiclient-cookies", SWITCH].map(OsString::from).to_vec();
        CookieStore::of_program((me, args), file, key, restores)
    }

    /// The same with the cookie process `program` started with `args`.
    pub fn of_program(
        (program, args): (PathBuf, Vec<OsString>),
        file: PathBuf,
        key: Result<StoreKey, NoKey>,
        restores: bool,
    ) -> CookieStore {
        let side = Side::Process {
            program,
            args,
            pump: Pump::new(),
            running: None,
        };
        let disk = Disk {
            file: CookieFile::at(file),
            kept: Kept::Not,
            writes: None,
        };
        let mut store = CookieStore::of(side, Some(disk), restores);
        store.reads(key);
        // It is under way as the first page asks. Where it does not start, that question says why.
        let _ = store.runs();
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

    /// Those since this was asked last.
    pub fn news(&mut self) -> Vec<String> {
        std::mem::take(&mut self.untold)
    }

    /// Whether the profile has a file of cookies that could not be opened, of which no list says what it has.
    pub fn has_unopened(&self) -> bool {
        let is_so =
            |disk: &Disk| disk.file.has_asides() || disk.kept == Kept::Not && disk.file.is_there();
        self.disk.as_ref().is_some_and(is_so)
    }

    /// Another number where a cookie was set.
    pub fn set(&self) -> u64 {
        self.set
    }

    fn says(&mut self, why: String) {
        if !self.troubles.contains(&why) {
            eprintln!("[host] @COOKIES {why}");
            self.untold.push(why.clone());
            self.troubles.push(why);
        }
    }

    /// The file as the last session left it. Where the key of that is not to be had, it stays as it is, and nothing of this session is kept.
    fn reads(&mut self, key: Result<StoreKey, NoKey>) {
        let Some(disk) = &mut self.disk else {
            return;
        };
        let read = match disk.file.read() {
            Ok(read) => read,
            Err(why) => return self.says(format!("the saved cookies cannot be read: {why}")),
        };
        let key = match key {
            Ok(key) => key,
            Err(no) => return self.says(not_kept(&no)),
        };
        let has_key = match read {
            Read::Sealed(_, Keeper::System) => key.keeper == Keeper::System,
            Read::Sealed(_, Keeper::File) => key.keeper == Keeper::File || key.before.is_some(),
            Read::Nothing | Read::Other => true,
        };
        if !has_key {
            let why = "the cookies are not kept: the key of the saved ones is not to be had now";
            return self.says(why.to_owned());
        }
        disk.kept = Kept::By(key.keeper);
        self.key = key;
        match read {
            Read::Nothing => {}
            Read::Sealed(bytes, _) => self.sealed = Some(bytes),
            Read::Other => self.puts_aside("they are of another form"),
        }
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

    /// A process runs, one that was started just now with its keys and the sealed bytes before it.
    fn runs(&mut self) -> Result<(), String> {
        if !matches!(&self.side, Side::Process { running: None, .. }) {
            return Ok(());
        }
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
            both[..32].copy_from_slice(&*self.key.key);
            both[32..].copy_from_slice(&**self.key.before.as_ref().unwrap_or(&self.key.key));
            let given = chan.write_all(&both);
            openssl_cleanse(&mut both);
            given.map_err(|why| format!("it did not take its keys: {why}"))?;
            Ok(process)
        });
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
        self.runs()?;
        self.has_keys_told()?;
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
                self.runs()?;
                self.has_keys_told()?;
            }
        }
        Ok(())
    }

    /// The process has the keys of the sites that are open.
    fn has_keys_told(&mut self) -> Result<(), String> {
        if std::mem::replace(&mut self.has_keys, true) {
            return Ok(());
        }
        let all: Vec<Question> = { self.open.iter() }
            .map(|(site, key)| opens(site, key))
            .collect();
        for question in all {
            match self.asks_once(&question) {
                Ok(Some(Answer::Opened { is_open: true })) => {}
                Ok(_) => return Err("it has not the cookies of a site that is open".to_owned()),
                Err(why) => return Err(self.ended(&why).0),
            }
        }
        Ok(())
    }

    /// The site is behind the person's password, and open by this key until `closes`: whether that is the key of what the file has of it.
    pub fn opens(&mut self, site: &str, key: Secret) -> Result<bool, String> {
        let answer = self.asks(&opens(site, &key), None)?;
        let is_open = matches!(answer, Some(Answer::Opened { is_open: true }));
        if is_open {
            self.open.insert(site.to_owned(), key);
            self.set += 1;
            // What the file had of it in the clear until now is behind the key.
            self.seals();
            self.writes();
        }
        Ok(is_open)
    }

    /// It is open no more, or behind no password any more where that is said. The file says so before this is over. Where the process does not answer
    /// the file has it behind the password as before: a site that was to be free is open yet, and none stays so that was to close.
    pub fn closes(&mut self, site: &str, is_free: bool) -> Result<(), String> {
        let Some(name) = SiteName::new(site).filter(|_| self.open.contains_key(site)) else {
            return Ok(());
        };
        let question = Question::Closes {
            site: name,
            is_free,
            drawn: drawn(),
            now: now(),
        };
        let answer = self.asks(&question, None);
        if !is_free || answer.is_ok() {
            self.open.remove(site);
        }
        self.set += 1;
        let answer = answer.inspect_err(|why| self.says(why.clone()))?;
        self.is_sealed(answer);
        self.writes();
        self.is_through();
        Ok(())
    }

    /// `by`: whose cookies the question is about, and whose page asks.
    fn asks(
        &mut self,
        question: &Question,
        by: Option<(&str, &str)>,
    ) -> Result<Option<Answer>, String> {
        if let Some((site, asker)) = by {
            let is_out = |of: &BTreeMap<_, u32>, who| of.get(who).is_some_and(|n| *n >= ENDS);
            if is_out(&self.ends, site) || is_out(&self.asked, asker) {
                return Err("the process that has the cookies ended over it before".to_owned());
            }
        }
        self.stands()?;
        let first = match self.asks_once(question) {
            Ok(answer) => return Ok(answer),
            Err(why) => self.ended(&why).0,
        };
        self.stands()?;
        self.asks_once(question).map_err(|why| {
            let (why, has_begun) = self.ended(&why);
            // It pays for what it asked, and not whose cookies it asked for.
            if let Some((_, asker)) = by.filter(|_| has_begun) {
                let ends = self.asked.entry(asker.to_owned()).or_default();
                *ends += 1;
                if *ends == ENDS {
                    self.says(format!(
                        "no request of {asker} takes cookies along until the browser is started again: {why}, {ENDS} times over what it asked"
                    ));
                }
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
        self.has_keys = false;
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
    /// leave. `asker`: the site of the page that has it leave, or none where the person does.
    pub fn carries(
        &mut self,
        place: Place,
        (by, asker): (Sent, Option<&str>),
        is_sent: bool,
    ) -> Result<Carried, String> {
        let site = site(&place);
        let question = Question::Carries {
            place,
            by,
            is_sent,
            now: now(),
        };
        let answer = self.asks(&question, Some((&site, asker.unwrap_or(PERSON))))?;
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
        match self.asks(&question, Some((&site, &site))) {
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

    /// All that the profile has of cookies goes, with each file that did not open, before this is over. An error says what stays. Behind it `begins` says
    /// how those are kept that are set from now on.
    pub fn removes_all(&mut self) -> Result<(), String> {
        self.set += 1;
        if let Side::Here(_) = self.side {
            let question = Question::Removes {
                site: None,
                within: None,
                drawn: drawn(),
                now: now(),
            };
            self.asks(&question, None).expect("it is this process");
            return Ok(());
        }
        self.stops();
        self.sealed = None;
        self.unsealed.clear();
        self.has = 0;
        (self.seals_at, self.writes_at) = (None, None);
        self.ends.clear();
        self.troubles.clear();
        self.key = StoreKey::of_session();
        let Some(disk) = &mut self.disk else {
            return Ok(());
        };
        disk.kept = Kept::Not;
        // What is written yet goes too.
        let _ = disk.is_written();
        disk.file.goes().map_err(|why| {
            let why = format!("the saved cookies stay there, as they cannot be deleted: {why}");
            self.says(why.clone());
            why
        })
    }

    /// Nothing is in the profile: it begins anew with this key, or without one.
    pub fn begins(&mut self, key: Result<StoreKey, NoKey>) {
        self.reads(key);
        let _ = self.runs();
    }

    /// Those of a site go, from the file too before this is over. Where they do not, `troubles` says it.
    pub fn removes(&mut self, site: SiteName) {
        let question = Question::Removes {
            site: Some(site),
            within: None,
            drawn: drawn(),
            now: now(),
        };
        match self.asks(&question, None) {
            Ok(answer) => {
                self.set += 1;
                self.is_sealed(answer);
                self.writes();
                self.is_through();
            }
            Err(why) => self.says(why),
        }
    }

    /// A server has those of its site go, which are not partitioned or are by the pages that it answers in: `cookie_jar::Jar::clears`.
    pub fn clears(&mut self, site: SiteName, within: Partition) {
        let question = Question::Removes {
            site: Some(site),
            within: Some(within),
            drawn: drawn(),
            now: now(),
        };
        self.set += 1;
        match self.asks(&question, None) {
            Ok(answer) => self.is_sealed(answer),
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
        let of = self.disk.as_ref().and_then(|disk| disk.writes.as_ref());
        if of.is_some_and(JoinHandle::is_finished) {
            self.is_through();
        }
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
        self.is_through();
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
        self.is_through();
        self.writes_at = None;
        let (Some(disk), Some(sealed)) = (&mut self.disk, &self.sealed) else {
            return;
        };
        let Kept::By(keeper) = disk.kept else {
            return;
        };
        let (file, sealed) = (disk.file.clone(), sealed.clone());
        let thread = std::thread::Builder::new().name("cookie file".to_owned());
        let of = thread.spawn(move || file.write(&sealed, keeper));
        disk.writes = Some(of.expect("the OS refused a thread"));
    }

    /// What was written last is on the disk by now, or is to be written again.
    fn is_through(&mut self) {
        let of = self.disk.as_mut().map_or(Ok(()), Disk::is_written);
        if let Err(why) = of {
            let at = Instant::now() + WRITES;
            self.writes_at.get_or_insert(at);
            self.says(format!("the cookies cannot be saved: {why}"));
        }
    }

    /// The process ends with its channel.
    fn stops(&mut self) {
        self.has_keys = false;
        if let Side::Process { running, .. } = &mut self.side
            && let Some(process) = running.take()
        {
            let pids = process.peer.pids();
            let exit = process.peer.end_and_reap(END_GRACE);
            apiclient_check::emit(&ended_record(Role::Cookies, &pids, exit));
        }
    }
}

impl Drop for CookieStore {
    fn drop(&mut self) {
        self.stops();
        // A write that is under way is let go on to its end.
        self.is_through();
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

fn not_kept(no: &NoKey) -> String {
    format!("the cookies are not kept: {}", no.why)
}
