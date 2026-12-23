//! The trusted zone's record store: the merged surface of every document and session, the one copy that
//! novelty against the product (an instance is handed what the product holds and pays only for what it lacks)
//! and the browser's solver panel both read. It lives in the profile (the host's `--user-data-dir`) across
//! sessions and builds, and is never reset.
//!
//! Identities are engine/host/solver/novelty.h's, kept per partition and spelling. The partition is the origin
//! this zone stamped on the emitting instance, never the engine's word: a set an engine could write into another
//! origin's partition would let one page zero the reward of another's discoveries. Spellings' sets are disjoint
//! and none is dropped. An identity is held once and a counted one holds one total, so a set grows with novel
//! identities, never with repeats; each change takes a sequence number, so a handover costs what changed.
//!
//! Each partition is one append-only file of change lines, compacted to one line per identity once it holds
//! more than twice that plus a constant, so a partition's disk is under about 160 bytes per novel identity it
//! ever met, and only the partitions of this session's instances are read into memory. The profile's index
//! file holds each partition's count of value identities, so the whole profile's size is known unread.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use apiclient_view::assumptions::AssumptionLog;
use apiclient_view::endpoint::GroupKey;
use apiclient_view::identity::{Identity, Line};
use apiclient_view::surface::{
    ApiRow, Construct, Feed, GapRow, ParkedRow, ParkedSearch, RefusedRow, Row, RowKey, Search,
    SentHere, Witness,
};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::api_row::Stated;
use crate::document_name::name_parent;
use crate::groups::{self, Groups, Moved};
use crate::observed::{self, Endpoint, Exchange, Kept};
use crate::splits::{self, Splits};
use crate::state_chain::{STATE_SPELLING, StateChains};
use crate::{api_row, entry_row, finding_row, parked_row};

/// A reporter of this store, numbered from 1; 0 files what an earlier session restored.
type ReporterId = u32;
const RESTORED: ReporterId = 0;

/// A partition file's first line, before its partition: the format's name and version.
const MAGIC: &str = "apiclient-record-store/1";
/// A take page's first line: solver/endpoint.h's ENDPOINT_TAKE_SPELLING for endpoint rows, solver/solve.h's
/// SOLVE_TAKE_SPELLING for findings.
const RECORD_SPELLING: &str = "endpoint-rows/6";
const FINDING_SPELLING: &str = "finding-rows/1";
const ENTRY_SPELLING: &str = "entry-rows/4";
/// The change lines a partition file may hold beyond twice its identities before it is compacted.
const SLACK_LINES: u64 = 64;
/// The index file's name in the store's directory, and its first line.
const INDEX_FILE: &str = "profile.index";
/// The reader's splits, in the same directory (splits.rs).
const SPLITS_FILE: &str = "profile.splits";
const INDEX_MAGIC: &str = "apiclient-record-index/1";

/// One identity's place in its set.
#[derive(Clone, Copy, Debug)]
struct Entry {
    /// The sequence number of its last change.
    seq: u64,
    /// The product's total, for a counted kind: the sum of every reporter's latest count.
    total: Option<u64>,
    /// The reporter that first filed it, which is never handed its own plain identity back.
    by: ReporterId,
}

/// One spelling's identities within a partition.
#[derive(Default, Debug)]
struct Set {
    /// Each identity by the sequence number of its last change: the order a handover walks.
    order: BTreeMap<u64, Identity>,
    at: HashMap<Identity, Entry>,
    /// How many of `at` are plain (not counted): the value identities.
    plain: usize,
}

impl Set {
    /// `id` filed at `seq` with `total` (None for a plain identity), first by `by`.
    fn put(&mut self, id: Identity, total: Option<u64>, by: ReporterId, seq: u64) {
        match self.at.get(&id) {
            Some(p) => {
                let moved = self.order.remove(&p.seq);
                debug_assert_eq!(
                    moved,
                    Some(id),
                    "an entry's sequence number indexes its identity"
                );
            }
            None if total.is_none() => self.plain += 1,
            None => {}
        }
        let by = self.at.get(&id).map_or(by, |p| p.by);
        self.at.insert(id, Entry { seq, total, by });
        self.order.insert(seq, id);
    }
}

/// One partition's sets and its file.
#[derive(Debug)]
struct Partition {
    sets: BTreeMap<String, Set>,
    /// The file's name before its extension, a digest of the partition, which keys it in the index.
    stem: String,
    path: PathBuf,
    /// The file, open for appending; None once the store was released (RecordStore::release).
    file: Option<File>,
    /// The change lines the file holds after its first.
    lines: u64,
}

impl Partition {
    /// One first asked for after the store was released: what this session files, and nothing of the profile's.
    fn released(path: &Path, stem: &str) -> Partition {
        Partition {
            sets: BTreeMap::new(),
            stem: stem.to_owned(),
            path: path.to_owned(),
            file: None,
            lines: 0,
        }
    }

    fn entries(&self) -> u64 {
        self.sets.values().map(|s| s.at.len() as u64).sum()
    }

    /// How many value identities it holds across its spellings.
    fn plain(&self) -> u64 {
        self.sets.values().map(|s| s.plain as u64).sum()
    }

    /// `text`, `n` change lines, appended to the file.
    fn append(&mut self, text: &str, n: u64) {
        let Some(file) = &mut self.file else { return };
        file.write_all(text.as_bytes())
            .unwrap_or_else(|e| panic!("{} cannot be written: {e}", self.path.display()));
        self.lines += n;
    }

    /// The file rewritten as one line per identity under `partition`, in the order of their last change, so a
    /// read restores the handover order; it replaces the old by rename.
    fn compact(&mut self, partition: &str) {
        debug_assert!(self.file.is_some(), "a released partition grew its file");
        let mut text = format!("{MAGIC}\t{partition}\n");
        for (spelling, set) in &self.sets {
            for id in set.order.values() {
                text.push_str(&change_line(spelling, *id, set.at[id].total));
            }
        }
        let tmp = self
            .path
            .with_extension(format!("tmp-{}", std::process::id()));
        std::fs::write(&tmp, &text)
            .unwrap_or_else(|e| panic!("{} cannot be written: {e}", tmp.display()));
        std::fs::rename(&tmp, &self.path).unwrap_or_else(|e| {
            panic!(
                "{} cannot replace {}: {e}",
                tmp.display(),
                self.path.display()
            )
        });
        self.file = Some(append_to(&self.path));
        self.lines = self.entries();
    }
}

/// A change line: the spelling, a tab, and the identity's set line at the product's total.
fn change_line(spelling: &str, id: Identity, total: Option<u64>) -> String {
    match total {
        None => format!("{spelling}\t{}\n", Line::Plain(id)),
        Some(n) => format!("{spelling}\t{}\n", Line::Counted(id, n)),
    }
}

/// The profile's index: each partition file's count of value identities by its stem, and their sum. Its file is
/// `stem<TAB>count` lines after INDEX_MAGIC, the last line of a stem standing, compacted as a partition file is.
/// It is derived from the partition files, which are written first: a partition read whose count differs from
/// its line (a write cut between the two) states its count again.
#[derive(Debug)]
struct Index {
    counts: HashMap<String, u64>,
    total: u64,
    path: PathBuf,
    /// Open for appending; None once the store was released.
    file: Option<File>,
    lines: u64,
}

impl Index {
    fn load(dir: &Path) -> Index {
        let path = dir.join(INDEX_FILE);
        let header = format!("{INDEX_MAGIC}\n");
        let text = match std::fs::read(&path) {
            Ok(b) => String::from_utf8(b).unwrap_or_else(|_| {
                panic!("{} is not UTF-8, and this zone writes it", path.display())
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => panic!("{} cannot be read: {e}", path.display()),
        };
        let complete = text.rfind('\n').map_or("", |at| &text[..=at]);
        if complete.len() < header.len() {
            std::fs::write(&path, &header)
                .unwrap_or_else(|e| panic!("{} cannot be written: {e}", path.display()));
        } else if complete.len() < text.len() {
            cut_to(&path, complete.len());
        }
        let mut counts = HashMap::new();
        let mut lines = 0;
        if complete.len() >= header.len() {
            let body = complete
                .strip_prefix(header.as_str())
                .unwrap_or_else(|| panic!("{} does not begin with {header:?}", path.display()));
            for l in body.lines() {
                let Some((stem, n)) = l
                    .split_once('\t')
                    .and_then(|(stem, n)| n.parse::<u64>().ok().map(|n| (stem, n)))
                else {
                    panic!(
                        "{} holds a line that is not an index line: {l:?}",
                        path.display()
                    )
                };
                counts.insert(stem.to_owned(), n);
                lines += 1;
            }
        }
        Index {
            total: counts.values().sum(),
            counts,
            file: Some(append_to(&path)),
            path,
            lines,
        }
    }

    /// Partition file `stem` holds `n` value identities.
    fn state(&mut self, stem: &str, n: u64) {
        // A stem with no line holds no identity.
        let was = self.counts.get(stem).copied().unwrap_or(0);
        if was == n {
            return;
        }
        self.total = self.total - was + n;
        self.counts.insert(stem.to_owned(), n);
        let Some(file) = &mut self.file else { return };
        file.write_all(format!("{stem}\t{n}\n").as_bytes())
            .unwrap_or_else(|e| panic!("{} cannot be written: {e}", self.path.display()));
        self.lines += 1;
        if self.lines > 2 * self.counts.len() as u64 + SLACK_LINES {
            let mut text = format!("{INDEX_MAGIC}\n");
            for (stem, n) in &self.counts {
                text.push_str(&format!("{stem}\t{n}\n"));
            }
            let tmp = self
                .path
                .with_extension(format!("tmp-{}", std::process::id()));
            std::fs::write(&tmp, &text)
                .unwrap_or_else(|e| panic!("{} cannot be written: {e}", tmp.display()));
            std::fs::rename(&tmp, &self.path).unwrap_or_else(|e| {
                panic!(
                    "{} cannot replace {}: {e}",
                    tmp.display(),
                    self.path.display()
                )
            });
            self.file = Some(append_to(&self.path));
            self.lines = self.counts.len() as u64;
        }
    }
}

/// `path` cut to its first `len` bytes, a torn last line's removal. The handle asks for write access: an
/// append-only one cannot change a file's end on Windows (SetEndOfFile needs FILE_WRITE_DATA).
fn cut_to(path: &Path, len: usize) {
    OpenOptions::new()
        .write(true)
        .open(path)
        .and_then(|f| f.set_len(len as u64))
        .unwrap_or_else(|e| panic!("{}'s torn last line cannot be cut: {e}", path.display()));
}

fn append_to(path: &Path) -> File {
    OpenOptions::new()
        .append(true)
        .open(path)
        .unwrap_or_else(|e| panic!("{} cannot be opened: {e}", path.display()))
}

/// One engine instance's account with the store: the partition the zone stamped on it, the sequence number its
/// last handover reached, and its own latest count of each counted identity, since the engine re-states its
/// counts whole in every result and adds its own drives to what it is handed.
#[derive(Debug)]
pub struct Reporter {
    id: ReporterId,
    partition: String,
    handed: u64,
    counted: HashMap<(String, Identity), u64>,
    /// Its instance's latest crossing count of each gap construct, with the site line it stated.
    gaps: HashMap<Construct, (u32, u64)>,
    /// Its instance's parked searches as it last stated them.
    parked: HashMap<Search, ParkedSearch>,
    /// The address of its instance's page without its fragment, as the zone loaded it (`page_is`).
    page: String,
    /// The documents its instance holds, by the session's numbers for the zone's records of them.
    speakers: Vec<(String, usize)>,
    /// What its instance's paths assumed, by the instance's own numbers, which no other instance's mix with. A record
    /// holds the log while it names a set of it, so the memory goes with the instance and its records.
    log: AssumptionLog,
    /// The API records its instance stated, each with the witnesses it stated of it.
    rows: HashMap<Identity, ApiRow>,
}

impl Reporter {
    /// The documents the zone seated in the instance by now, by name, the first one first.
    pub fn speak(&mut self, speakers: Vec<(String, usize)>) {
        self.speakers = speakers;
    }

    /// The zone's document of the name an engine states: one of the instance's, or the nearest one it was minted from.
    fn seated(&self, mut name: &str) -> Option<usize> {
        loop {
            if let Some((_, s)) = self.speakers.iter().find(|(n, _)| n == name) {
                return Some(*s);
            }
            name = name_parent(name)?;
        }
    }

    pub fn partition(&self) -> &str {
        &self.partition
    }

    /// Its instance solves the page the zone loaded at `url`.
    pub fn page_is(&mut self, url: &str) {
        url.split('#')
            .next()
            .unwrap_or_default()
            .clone_into(&mut self.page);
    }
}

/// A line of an engine's statement the store refused, with why. The statement is input, so a refusal changes
/// nothing and is reported, never asserted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub line: String,
    pub reason: String,
}

/// What one absorb did: how many lines changed the product, and each refused line.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Absorbed {
    pub added: usize,
    pub refused: Vec<Refusal>,
}

#[derive(Debug)]
pub struct RecordStore {
    dir: PathBuf,
    /// The partitions read this session, by origin.
    parts: BTreeMap<String, Partition>,
    index: Index,
    /// The next change's sequence number.
    seq: u64,
    /// The changes filed after the store was released, which no file holds.
    unwritten: u64,
    reporters: ReporterId,
    /// The solver panel's rows.
    feed: Feed,
    /// Each gap row's crossings summed over the reporters, by partition and construct.
    gap_totals: HashMap<(String, Construct), u64>,
    /// Each parked search every reporter states, by partition and search, and the searches a finding of the
    /// partition solved.
    parked: HashMap<(String, Search), BTreeMap<ReporterId, ParkedSearch>>,
    found: BTreeSet<(String, Search)>,
    /// Each stated finding's kept sighting: its recipe's digest and how many things its PoC relies on
    /// (finding_row::relies_on).
    finding_kept: BTreeMap<(String, Identity), (String, usize)>,
    /// The searches with a finding that states no claim about the server, and the finding of one that has only such
    /// a claim, under the partition.
    proven: BTreeSet<(String, Search)>,
    claimed: BTreeMap<(String, Search), Identity>,
    /// The guesses of an endpoint's unknowns the reader split.
    splits: Splits,
    /// The API records by endpoint.
    groups: Groups,
    /// The endpoints the person's page sent requests to.
    observed: HashMap<GroupKey, Endpoint>,
    /// The documents each API record was seen in, by the numbers its reporters' accounts held (`Reporter::speak`).
    seen_in: HashMap<RowKey, Vec<usize>>,
    /// Which instance's statement each API row is.
    api_stated_by: HashMap<RowKey, ReporterId>,
    /// Which of the pages solved write and lack which pieces of their origins' state.
    pub chains: StateChains,
}

/// A spelling as a set text's first line carries it: non-empty, with no whitespace or control character.
fn spelling_ok(s: &str) -> bool {
    !s.is_empty() && !s.chars().any(|c| c.is_whitespace() || c.is_control())
}

impl RecordStore {
    /// The store in directory `dir` of the profile, made if it does not exist. Its files are read when an
    /// instance of their partition is seated.
    pub fn open(dir: &Path) -> RecordStore {
        std::fs::create_dir_all(dir)
            .unwrap_or_else(|e| panic!("the record store {} cannot be made: {e}", dir.display()));
        RecordStore {
            dir: dir.to_owned(),
            parts: BTreeMap::new(),
            index: Index::load(dir),
            seq: 1,
            unwritten: 0,
            reporters: RESTORED,
            feed: Feed::default(),
            gap_totals: HashMap::new(),
            parked: HashMap::new(),
            found: BTreeSet::new(),
            finding_kept: BTreeMap::new(),
            proven: BTreeSet::new(),
            claimed: BTreeMap::new(),
            splits: Splits::load(&dir.join(SPLITS_FILE)),
            groups: Groups::default(),
            observed: HashMap::new(),
            seen_in: HashMap::new(),
            api_stated_by: HashMap::new(),
            chains: StateChains::default(),
        }
    }

    /// The profile's files closed and touched no more, so another host may open the store: what is filed after stays
    /// in this session's memory, which its last results still read, and is counted (`unwritten`).
    pub fn release(&mut self) {
        self.index.file = None;
        for p in self.parts.values_mut() {
            p.file = None;
        }
    }

    /// How many changes were filed after the store was released: known to this session, and to no later one unless a
    /// park's member replays to them.
    pub fn unwritten(&self) -> u64 {
        self.unwritten
    }

    /// `partition`'s sets, read from its file at the first ask. The file's name is a digest of the partition,
    /// and its first line names the partition, which is asserted: the file is this zone's own write.
    fn part(&mut self, partition: &str) -> &mut Partition {
        if !self.parts.contains_key(partition) {
            let digest = Sha256::digest(partition.as_bytes());
            let name: String = digest[..16].iter().map(|b| format!("{b:02x}")).collect();
            let path = self.dir.join(format!("{name}.set"));
            let p = if self.index.file.is_some() {
                load(&path, &name, partition, &mut self.seq)
            } else {
                Partition::released(&path, &name)
            };
            self.index.state(&name, p.plain());
            self.parts.insert(partition.to_owned(), p);
        }
        self.parts
            .get_mut(partition)
            .expect("the partition was just read")
    }

    /// A new instance's account, in the partition `partition` the zone stamped on its cluster (HTML §7.1.1's
    /// serialization of its origin). Its first handover is every set of the partition,
    /// which is read from the profile if this session has not read it.
    pub fn reporter(&mut self, partition: &str) -> Reporter {
        self.reporters = self
            .reporters
            .checked_add(1)
            .expect("fewer than 2^32 instances report to one store");
        self.part(partition);
        Reporter {
            id: self.reporters,
            partition: partition.to_owned(),
            handed: 0,
            counted: HashMap::new(),
            gaps: HashMap::new(),
            parked: HashMap::new(),
            page: String::new(),
            speakers: Vec::new(),
            log: AssumptionLog::default(),
            rows: HashMap::new(),
        }
    }

    /// How many value identities the whole profile holds, every partition's whether read or not, by the index.
    pub fn profile_size(&self) -> u64 {
        self.index.total
    }

    /// How many value identities `partition` holds across its spellings. A counted identity is optimism about
    /// uncalled code, not value, and is not counted.
    pub fn partition_size(&self, partition: &str) -> usize {
        self.parts
            .get(partition)
            .map_or(0, |p| p.sets.values().map(|s| s.plain).sum())
    }

    /// Folds one set text an instance stated (novelty.h's novelty_take: its spelling line, then one
    /// newline-terminated line per identity it filed) into `r`'s partition and its file. A text with no spelling
    /// line or an unterminated last line is refused whole; a line outside the set grammar, or a count below the
    /// one `r` reported before, is refused alone. A counted line adds what `r`'s count rose by since its last
    /// report, so one drive is counted once however many takes repeat it.
    pub fn absorb(&mut self, r: &mut Reporter, text: &str) -> Absorbed {
        let whole = text
            .strip_suffix('\n')
            .and_then(|t| t.split_once('\n').or(Some((t, ""))))
            .filter(|(spelling, _)| spelling_ok(spelling));
        let Some((spelling, body)) = whole else {
            let shown: String = text.chars().take(200).collect();
            return Absorbed {
                added: 0,
                refused: vec![Refusal {
                    line: shown,
                    reason:
                        "not a set text: a one-word spelling line, then newline-terminated lines"
                            .to_owned(),
                }],
            };
        };
        let mut seq = self.seq;
        let part = self.part(&r.partition.clone());
        let set = part.sets.entry(spelling.to_owned()).or_default();
        let (mut out, mut log) = (Absorbed::default(), String::new());
        for text in body.split('\n').filter(|_| !body.is_empty()) {
            let line = match Line::parse(text) {
                Ok(l) => l,
                Err(why) => {
                    out.refused.push(Refusal {
                        line: text.to_owned(),
                        reason: why.to_owned(),
                    });
                    continue;
                }
            };
            let (id, total) = match line {
                Line::Plain(id) => {
                    if set.at.contains_key(&id) {
                        continue;
                    }
                    (id, None)
                }
                Line::Counted(id, n) => {
                    let key = (spelling.to_owned(), id);
                    let last = r.counted.get(&key).copied().unwrap_or(0);
                    if n < last {
                        out.refused.push(Refusal {
                            line: text.to_owned(),
                            reason: format!(
                                "a count below the {last} this instance reported before"
                            ),
                        });
                        continue;
                    }
                    if n == last {
                        continue;
                    }
                    r.counted.insert(key, n);
                    let before = set.at.get(&id).and_then(|e| e.total).unwrap_or(0);
                    let total = before
                        .checked_add(n - last)
                        .expect("a drive count below 2^64");
                    (id, Some(total))
                }
            };
            set.put(id, total, r.id, seq);
            seq += 1;
            log.push_str(&change_line(spelling, id, total));
            out.added += 1;
        }
        if out.added > 0 {
            part.append(&log, out.added as u64);
            if part.lines > 2 * part.entries() + SLACK_LINES {
                part.compact(&r.partition);
            }
        }
        let (stem, plain, released) = (part.stem.clone(), part.plain(), part.file.is_none());
        if released {
            self.unwritten += out.added as u64;
        }
        self.index.state(&stem, plain);
        self.seq = seq;
        out
    }

    /// One page of the surface rows `r`'s instance states changed (qjs_record_take: the line RECORD_SPELLING,
    /// FINDING_SPELLING or ENTRY_SPELLING, then one JSON row per line) folded into the API, Findings or Entry
    /// points rows of its partition, each upserted by its identity. A page with another first line is refused
    /// whole and a row of another shape alone. The rows describe this session's builds, so they are not kept in
    /// the profile.
    pub fn records(&mut self, r: &mut Reporter, page: &str) -> Vec<Refusal> {
        let refuse = |line: &str, reason: String| Refusal {
            line: line.chars().take(200).collect(),
            reason,
        };
        let page_of = |spelling: &str| {
            page.strip_prefix(spelling)
                .and_then(|b| b.strip_prefix('\n'))
                .filter(|b| b.is_empty() || b.ends_with('\n'))
        };
        let fold: fn(&mut Self, &mut Reporter, &str) -> Result<(), String>;
        let body = if let Some(body) = page_of(RECORD_SPELLING) {
            fold = Self::record;
            body
        } else if let Some(body) = page_of(FINDING_SPELLING) {
            fold = Self::finding;
            body
        } else if let Some(body) = page_of(ENTRY_SPELLING) {
            fold = Self::entry;
            body
        } else if let Some(body) = page_of(STATE_SPELLING) {
            fold = Self::state_write;
            body
        } else {
            return vec![refuse(
                page,
                format!(
                    "not a take page: the line {RECORD_SPELLING}, {FINDING_SPELLING}, {ENTRY_SPELLING} or \
                     {STATE_SPELLING}, then newline-terminated rows"
                ),
            )];
        };
        let mut refused = Vec::new();
        for line in body.lines() {
            let done = fold(self, r, line);
            match done {
                Ok(()) => {}
                Err(why) => refused.push(refuse(line, why)),
            }
        }
        refused
    }

    /// One line of an `endpoint-rows` page (solver/endpoint.h's ENDPOINT_TAKE_SPELLING): a fact or a set of what the
    /// instance's paths assumed, a record's row, or one of its witnesses. Each line names only what the same instance
    /// stated earlier, and one that does not is refused.
    fn record(&mut self, r: &mut Reporter, line: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(line).map_err(|e| format!("not JSON: {e}"))?;
        let o = v.as_object().ok_or("a row that is not an object")?;
        if o.contains_key("set") && o.contains_key("from") {
            return api_row::set_line(o, &r.log);
        }
        if o.contains_key("fact") {
            return api_row::fact_line(o, &r.log);
        }
        if o.contains_key("witness") {
            return self.witness(r, o);
        }
        let identity = o
            .get("identity")
            .and_then(Value::as_str)
            .and_then(Identity::parse)
            .ok_or("no `identity` novelty.h spells")?;
        let key = RowKey::Record(r.partition.clone(), identity);
        let mut row = api_row::read(&r.partition, identity, o, &r.log)?;
        let documents = api_row::documents(o)?;
        if let Some(was) = r.rows.get_mut(&identity) {
            row.witnesses = std::mem::take(&mut was.witnesses);
        }
        r.rows.insert(identity, row.clone());
        for s in documents.iter().filter_map(|name| r.seated(name)) {
            let seen = self.seen_in.entry(key.clone()).or_default();
            if !seen.contains(&s) {
                seen.push(s);
            }
        }
        self.api_stated_by.insert(key, r.id);
        self.api_row(row);
        Ok(())
    }

    /// A witness line: a further witness of a record `r` stated, one it holds, whose verification rose, or that another
    /// took the place of one it holds.
    /// The record's row in the feed is the instance's that stated it last, so another instance's witness brings
    /// that instance's row back.
    fn witness(
        &mut self,
        r: &mut Reporter,
        o: &serde_json::Map<String, Value>,
    ) -> Result<(), String> {
        let (of, at, w) = api_row::witness_line(o, &r.log)?;
        let row = r
            .rows
            .get_mut(&of)
            .ok_or_else(|| format!("a witness of {of}, which no earlier line states"))?;
        let held = row.witnesses.contains_key(&at);
        let last = row.witnesses.keys().next_back();
        if matches!(w, Stated::Superseded) && !held {
            return Err(format!(
                "witness {at} of {of} was superseded, which it does not hold"
            ));
        }
        if !held && last.is_some_and(|n| at < *n) {
            return Err(format!("witness {at} of {of} was stated after a later one"));
        }
        let put = |v: &mut BTreeMap<u64, Option<Arc<Witness>>>, w| {
            match w {
                Stated::Is(w) => v.insert(at, w),
                Stated::Superseded => v.remove(&at),
            };
        };
        put(&mut row.witnesses, w.clone());
        let key = RowKey::Record(r.partition.clone(), of);
        if self.api_stated_by.insert(key.clone(), r.id) == Some(r.id) {
            self.feed.edit(&key, |row| {
                if let Row::Api(a) = row {
                    put(&mut a.witnesses, w);
                }
            });
        } else {
            let row = row.clone();
            self.api_row(row);
        }
        Ok(())
    }

    /// A finding row folded into the Findings rows of `r`'s partition, upserted by its identity.
    fn finding(&mut self, r: &mut Reporter, line: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(line).map_err(|e| format!("not JSON: {e}"))?;
        let o = v.as_object().ok_or("a row that is not an object")?;
        let identity = o
            .get("identity")
            .and_then(Value::as_str)
            .and_then(Identity::parse)
            .ok_or("no `identity` novelty.h spells")?;
        let row = finding_row::read(&r.partition, identity, o)?;
        let search = Search {
            sink: row.sink.clone(),
            source: row.source.clone(),
        };
        // The finding whose page a run fetched stands for the one whose page no run asked for (solver/solve.c's
        // finding_identity), whichever is told first.
        let key = (r.partition.clone(), search.clone());
        if !row.not_asked.is_empty() {
            if self.proven.contains(&key) {
                return Ok(());
            }
            self.claimed.insert(key, identity);
        } else {
            if let Some(claimed) = self.claimed.remove(&key) {
                self.feed
                    .remove(&RowKey::Record(r.partition.clone(), claimed));
            }
            self.proven.insert(key);
        }
        // One finding sighted by several instances keeps the PoC that relies on the fewest things, the first told
        // among equals; a sighting of the recipe kept is that finding restated.
        let relies = finding_row::relies_on(o);
        let kept = (r.partition.clone(), identity);
        let states = self
            .finding_kept
            .get(&kept)
            .is_none_or(|(digest, least)| *digest == row.recipe_digest || relies < *least);
        if states {
            self.finding_kept
                .insert(kept, (row.recipe_digest.clone(), relies));
            self.feed.upsert(Row::Finding(Box::new(row)));
        }
        // One proven over two pages is the proof of the second page's search too, which lacked what the first stores.
        for page in finding_row::opens(o) {
            let proven: Vec<Search> = self
                .parked
                .iter()
                .filter(|((p, s), by)| {
                    *p == r.partition
                        && s.sink == search.sink
                        && by
                            .keys()
                            .any(|&i| self.chains.lacks_at(&r.partition, page, i))
                })
                .map(|((_, s), _)| s.clone())
                .collect();
            for s in proven {
                self.found.insert((r.partition.clone(), s.clone()));
                self.restate_parked(&r.partition, &s);
            }
        }
        // The search it fired out of is solved in the partition, so no instance's parked statement stands for it.
        self.found.insert((r.partition.clone(), search.clone()));
        self.restate_parked(&r.partition, &search);
        Ok(())
    }

    /// An entry point row folded into the Entry points rows of `r`'s partition, upserted by its identity.
    fn entry(&mut self, r: &mut Reporter, line: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(line).map_err(|e| format!("not JSON: {e}"))?;
        let o = v.as_object().ok_or("a row that is not an object")?;
        let identity = o
            .get("identity")
            .and_then(Value::as_str)
            .and_then(Identity::parse)
            .ok_or("no `identity` novelty.h spells")?;
        let row = entry_row::read(&r.partition, identity, o)?;
        self.feed.upsert(Row::Entry(Box::new(row)));
        Ok(())
    }

    /// A piece of its origin's state that the page of `r`'s instance stores an attacker's input in. The page and the origin are
    /// the zone's record of the instance; the row names the piece alone.
    fn state_write(&mut self, r: &mut Reporter, line: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(line).map_err(|e| format!("not JSON: {e}"))?;
        let name = v
            .get("name")
            .and_then(Value::as_str)
            .filter(|n| !n.is_empty())
            .ok_or("a write that names no piece of state")?;
        if r.page.is_empty() {
            return Err("a write of an instance that solves no page the zone loaded".to_owned());
        }
        if self.chains.writes(&r.partition, name, &r.page) {
            let lacking: Vec<Search> = self
                .parked
                .iter()
                .filter(|((p, _), by)| {
                    *p == r.partition
                        && by
                            .values()
                            .flat_map(|s| &s.missing)
                            .any(|m| m.of.kind == "state" && m.of.name == name)
                })
                .map(|((_, search), _)| search.clone())
                .collect();
            for search in lacking {
                self.restate_parked(&r.partition, &search);
            }
        }
        Ok(())
    }

    /// An exchange of the person's world, which the zone recorded, added to the row of each endpoint it was sent to, with
    /// the session's number for the zone's record of the document that sent it; the endpoints where it is the first of its
    /// shape.
    pub fn observed(&mut self, x: Exchange, document: Option<usize>) -> Vec<GroupKey> {
        let sent = Kept {
            exchange: x,
            documents: document.into_iter().collect(),
            times: 1,
        };
        self.sent(&sent, |_| true)
    }

    /// `sent` added to each endpoint it was sent to that `to` takes; those where it is the first of its shape.
    fn sent(&mut self, sent: &Kept, to: impl Fn(&GroupKey) -> bool) -> Vec<GroupKey> {
        let parts = observed::read(&sent.exchange, &self.splits);
        let mut new = Vec::new();
        for part in parts.into_iter().filter(|p| to(&p.key)) {
            let key = part.key;
            let split = self.splits.of(&key);
            let e = self
                .observed
                .entry(key.clone())
                .or_insert_with(|| Endpoint::new(key.clone(), split));
            if e.add(sent, part.body, part.beside) {
                new.push(key.clone());
            }
            self.feed.upsert(Row::Observed(Box::new(e.row.clone())));
            let moved = self.groups.observe(&key, &self.splits);
            self.regroup(moved);
            self.tell_records(&key);
        }
        new
    }

    /// What the page itself sent to the addresses of `key`'s template, by whatever method and for whatever operation: each
    /// header by the value it was last sent with there.
    fn sent_here(&self, key: &GroupKey) -> SentHere {
        let mut here = SentHere::default();
        let mut methods = BTreeSet::new();
        let mut alike: Vec<&Endpoint> = self
            .observed
            .values()
            .filter(|e| e.row.key.origin == key.origin && splits::alike(&e.row.key, key))
            .collect();
        alike.sort_by(|a, b| a.row.key.cmp(&b.row.key));
        for e in alike {
            methods.insert(&e.row.key.method);
            for (name, value) in e.row.requests.iter().flat_map(|r| &r.headers) {
                let same = |(n, _): &&mut (String, String)| n.eq_ignore_ascii_case(name);
                match here.headers.iter_mut().find(same) {
                    Some((_, v)) => v.clone_from(value),
                    None => here.headers.push((name.clone(), value.clone())),
                }
            }
        }
        let mut methods = methods.into_iter();
        here.method = methods.next().filter(|_| methods.next().is_none()).cloned();
        here
    }

    /// The records of `key`'s template told what the page sent there.
    fn tell_records(&mut self, key: &GroupKey) {
        let here = self.sent_here(key);
        for (partition, identity) in self.groups.alike(key) {
            let at = RowKey::Record(partition, identity);
            let Some(Row::Api(a)) = self.feed.get(&at) else {
                panic!("a group holds a record the feed does not")
            };
            if a.sent_here != here {
                self.feed.edit(&at, |row| {
                    if let Row::Api(a) = row {
                        a.sent_here = here.clone();
                    }
                });
            }
        }
    }

    /// API record `a` as it stands now, in its endpoint's group and in the feed.
    fn api_row(&mut self, mut a: ApiRow) {
        a.sent_here = self.sent_here(&groups::key_of(&a, &self.splits).0);
        let moved = self.groups.put(&a, &self.splits);
        self.regroup(moved);
        self.feed.upsert(Row::Api(Box::new(a)));
    }

    /// Segment `segment` of endpoint `key`, which a guess groups, split into its values for this and every later session,
    /// or its split undone; whether that changed anything. The records and what the page sent stand under their new
    /// endpoints at once, and the ones they left are gone from the feed.
    pub fn split(&mut self, key: &GroupKey, segment: usize, split: bool) -> bool {
        if !self.splits.set(key, segment, split) {
            return false;
        }
        for (partition, identity) in self.groups.alike(key) {
            let Some(Row::Api(a)) = self.feed.get(&RowKey::Record(partition, identity)) else {
                panic!("a group holds a record the feed does not")
            };
            let moved = self.groups.put(a, &self.splits);
            self.regroup(moved);
        }
        let sent = self.observed.keys().filter(|k| splits::alike(k, key));
        let sent: Vec<GroupKey> = sent.cloned().collect();
        let gone: Vec<Endpoint> = sent
            .iter()
            .filter_map(|k| self.observed.remove(k))
            .collect();
        for k in &sent {
            let moved = self.groups.forget(k, &self.splits);
            self.regroup(moved);
            self.feed.remove(&RowKey::Observed(k.clone()));
        }
        for (k, e) in sent.iter().zip(gone) {
            for kept in e.into_kept() {
                self.sent(&kept, |to| {
                    (&to.method, &to.operation) == (&k.method, &k.operation)
                });
            }
        }
        true
    }

    /// The rows `moved` names stated again.
    fn regroup(&mut self, moved: Moved) {
        for (key, group) in moved.observed {
            let e = self.observed.get_mut(&key);
            let e = e.expect("an address the page sent a request to");
            e.row.group = group;
            self.feed.upsert(Row::Observed(Box::new(e.row.clone())));
        }
        for (key, group) in moved.groups {
            match group {
                Some(g) => self.feed.upsert(Row::Group(Box::new(g))),
                None => self.feed.remove(&RowKey::Group(key)),
            }
        }
    }

    /// A request the zone's egress decision refused (fetch.rs's RefusedRequest), recorded beside the solver's
    /// rows, or restated with its sightings and witnesses since; its identity and its first refusal's order never
    /// change.
    pub fn refused(&mut self, row: RefusedRow) {
        if let Some(Row::Refused(was)) = self.feed.get(&RowKey::Refused(row.seq)) {
            assert!(
                (&was.method, &was.url, &was.signal, &was.value)
                    == (&row.method, &row.url, &row.signal, &row.value)
                    && was.sightings < row.sightings
                    && row.witnesses.starts_with(&was.witnesses),
                "refused row {} was restated as another request, or with fewer sightings or witnesses; the zone \
                 keeps each refused request under its first refusal's order and only adds to it",
                row.seq
            );
        }
        self.feed.upsert(Row::Refused(Box::new(row)));
    }

    /// The documents the API record `key` was seen in, oldest first: the zone's own records of them. A row says only which
    /// of its instance's documents, all of one origin, asked for it.
    pub fn seen_in(&self, key: &RowKey) -> &[usize] {
        self.seen_in.get(key).map_or(&[], Vec::as_slice)
    }

    /// The documents that sent request `k` of what the person's page sent to endpoint `key`, oldest first.
    pub fn sent_by(&self, key: &GroupKey, k: usize) -> &[usize] {
        let e = self.observed.get(key);
        e.expect("an endpoint the page sent a request to")
            .documents(k)
    }

    /// The solver panel's rows and their changes.
    pub fn feed(&self) -> &Feed {
        &self.feed
    }

    /// The DFAIL constructs `r`'s instance states it crossed (a result document's `_instanceGaps`,
    /// solver/gap_report.h: `[{siteFile, siteLine, message, composed, reached}]`, lifetime counts of the
    /// instance) folded into the Gaps rows of its partition, each row's count the sum of its reporters' latest.
    /// The list is the engine's statement: one of another shape is refused whole, and a row alone where its
    /// count falls below what `r` stated before. The rows describe this session's builds, so they are not kept
    /// in the profile.
    pub fn gaps(&mut self, r: &mut Reporter, list: &Value) -> Vec<Refusal> {
        let refuse = |v: &Value, reason: &str| Refusal {
            line: v.to_string().chars().take(200).collect(),
            reason: reason.to_owned(),
        };
        let Some(rows) = list.as_array() else {
            return vec![refuse(list, "`_instanceGaps` is not an array")];
        };
        let mut refused = Vec::new();
        for v in rows {
            let fields = (
                v.get("siteFile").and_then(Value::as_str),
                v.get("message").and_then(Value::as_str),
                v.get("siteLine")
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok()),
                v.get("reached").and_then(Value::as_u64).filter(|&n| n > 0),
            );
            let (Some(site_file), Some(message), Some(site_line), Some(reached)) = fields else {
                refused.push(refuse(
                    v,
                    "not {siteFile, siteLine, message, reached} with a crossing",
                ));
                continue;
            };
            let construct = Construct {
                site_file: site_file.to_owned(),
                message: message.to_owned(),
            };
            let last = r.gaps.get(&construct).map_or(0, |g| g.1);
            if reached < last {
                refused.push(refuse(
                    v,
                    "a crossing count below the one this instance stated",
                ));
                continue;
            }
            r.gaps.insert(construct.clone(), (site_line, reached));
            let total = self
                .gap_totals
                .entry((r.partition.clone(), construct.clone()))
                .or_insert(0);
            *total += reached - last;
            self.feed.upsert(Row::Gap(GapRow {
                partition: r.partition.clone(),
                construct,
                site_line,
                reached: *total,
            }));
        }
        refused
    }

    /// The sink searches `r`'s instance states parked (a result or surface document's `securitySinks`,
    /// solve.h's two entry shapes; a fire-verified entry reaches the store by the take, with its identity),
    /// folded into the parked rows of its partition. A statement replaces `r`'s last: a search it no longer
    /// states left it, as solve_json_array omits a solved one. An entry of another shape is refused and leaves
    /// `r`'s last statement of its search standing; a list that is not one, or an entry naming no search, is
    /// refused and leaves every search standing. The rows describe this session's runs, so they are not kept in
    /// the profile.
    pub fn parked(&mut self, r: &mut Reporter, list: &Value) -> Vec<Refusal> {
        let refuse = |v: &Value, reason: &str| Refusal {
            line: v.to_string().chars().take(200).collect(),
            reason: reason.to_owned(),
        };
        let Some(entries) = list.as_array() else {
            return vec![refuse(list, "`securitySinks` is not an array")];
        };
        let mut refused = Vec::new();
        let mut stated: HashMap<Search, Option<ParkedSearch>> = HashMap::new();
        let mut unnamed = false;
        for v in entries {
            let Some(o) = v.as_object() else {
                refused.push(refuse(v, "an entry that is not an object"));
                unnamed = true;
                continue;
            };
            if !o.contains_key("search") {
                continue;
            }
            let search = match parked_row::search(o) {
                Ok(s) => s,
                Err(why) => {
                    refused.push(refuse(v, &why));
                    unnamed = true;
                    continue;
                }
            };
            let read = parked_row::read(o).and_then(|p| match r.parked.get(&search) {
                Some(was) if p.tried < was.tried || p.reached < was.reached => {
                    Err("a count below the one this instance stated".to_owned())
                }
                _ => Ok(p),
            });
            if stated.contains_key(&search) {
                refused.push(refuse(v, "a search the list states twice"));
                continue;
            }
            match read {
                Ok(p) => {
                    stated.insert(search, Some(p));
                }
                Err(why) => {
                    refused.push(refuse(v, &why));
                    stated.insert(search, None);
                }
            }
        }
        let left: Vec<Search> = if unnamed {
            Vec::new()
        } else {
            r.parked
                .keys()
                .filter(|s| !stated.contains_key(*s))
                .cloned()
                .collect()
        };
        for search in left {
            r.parked.remove(&search);
            let key = (r.partition.clone(), search.clone());
            if let Some(by) = self.parked.get_mut(&key) {
                by.remove(&r.id);
                if by.is_empty() {
                    self.parked.remove(&key);
                }
            }
            self.restate_parked(&r.partition, &search);
        }
        // A search that only state of the page's origin keeps from proof asks for a page that writes it.
        let lacks: BTreeSet<&str> = stated
            .values()
            .flatten()
            .filter(|p| p.missing.iter().all(|m| m.of.kind == "state"))
            .flat_map(|p| p.missing.iter().map(|m| m.of.name.as_str()))
            .collect();
        self.chains.lacks(&r.partition, &r.page, &lacks, r.id);
        for (search, p) in stated {
            let Some(p) = p else { continue };
            r.parked.insert(search.clone(), p.clone());
            self.parked
                .entry((r.partition.clone(), search.clone()))
                .or_default()
                .insert(r.id, p);
            self.restate_parked(&r.partition, &search);
        }
        refused
    }

    /// The parked row of `search` in `partition` as its reporters state it now: gone where none does or a
    /// finding solved it.
    fn restate_parked(&mut self, partition: &str, search: &Search) {
        let key = (partition.to_owned(), search.clone());
        match self.parked.get(&key) {
            Some(by) if !self.found.contains(&key) => {
                let mut searches: Vec<ParkedSearch> = by.values().cloned().collect();
                // Who else could set a piece of state: the pages of the origin seen to store an attacker's input there.
                for m in searches.iter_mut().flat_map(|s| &mut s.missing) {
                    if m.of.kind == "state" {
                        let writers = self.chains.writers(partition, &m.of.name);
                        m.by.extend(writers.map(|w| format!("page:{w}")));
                    }
                }
                self.feed.upsert(Row::Parked(Box::new(ParkedRow {
                    partition: partition.to_owned(),
                    search: search.clone(),
                    class: finding_row::class_of(&search.sink),
                    searches,
                })));
            }
            _ => self
                .feed
                .remove(&RowKey::Parked(partition.to_owned(), search.clone())),
        }
    }

    /// What `r` has not yet been handed of its partition, as novelty.h's set texts (the spelling line, then one
    /// line per identity, each newline-terminated), one per spelling with a line owed; empty when nothing is
    /// owed. `r` is advanced here, so the caller hands every text in the same turn. A plain identity `r` filed
    /// first is not handed back to it; a counted one is handed at the product's total less `r`'s own count,
    /// since the engine adds its own drives to what it is handed, and not at all where that is zero; it is handed
    /// again whenever any reporter's count of it rose, at the same value where only `r`'s own did.
    pub fn owed(&self, r: &mut Reporter) -> Vec<String> {
        let mut texts = Vec::new();
        if let Some(p) = self.parts.get(&r.partition) {
            for (spelling, set) in &p.sets {
                let mut text = String::new();
                for (_, id) in set.order.range(r.handed..) {
                    let e = set.at[id];
                    match e.total {
                        None if e.by == r.id => {}
                        None => text.push_str(&format!("{}\n", Line::Plain(*id))),
                        Some(total) => {
                            let own = r
                                .counted
                                .get(&(spelling.clone(), *id))
                                .copied()
                                .unwrap_or(0);
                            debug_assert!(
                                own <= total,
                                "{id}'s own count {own} exceeds the product's total {total}, which sums every \
                                 reporter's latest count including this one's"
                            );
                            if total > own {
                                text.push_str(&format!("{}\n", Line::Counted(*id, total - own)));
                            }
                        }
                    }
                }
                if !text.is_empty() {
                    texts.push(format!("{spelling}\n{text}"));
                }
            }
        }
        r.handed = self.seq;
        texts
    }
}

/// The partition at `path` read into memory, its changes numbered from `*seq`, or a new file for it. A last line
/// with no newline is a write the host did not finish, and is cut off; any other line outside the grammar is
/// this zone's own write gone wrong, which is fatal.
fn load(path: &Path, stem: &str, partition: &str, seq: &mut u64) -> Partition {
    let header = format!("{MAGIC}\t{partition}\n");
    let text = match std::fs::read(path) {
        Ok(b) => String::from_utf8(b)
            .unwrap_or_else(|_| panic!("{} is not UTF-8, and this zone writes it", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => panic!("{} cannot be read: {e}", path.display()),
    };
    let complete = text.rfind('\n').map_or("", |at| &text[..=at]);
    if complete.len() < header.len() {
        std::fs::write(path, &header)
            .unwrap_or_else(|e| panic!("{} cannot be written: {e}", path.display()));
    } else if complete.len() < text.len() {
        cut_to(path, complete.len());
    }
    let mut p = Partition {
        sets: BTreeMap::new(),
        stem: stem.to_owned(),
        path: path.to_owned(),
        file: Some(append_to(path)),
        lines: 0,
    };
    let Some(body) = complete.strip_prefix(header.as_str()) else {
        assert!(
            complete.len() < header.len(),
            "{} does not begin with {header:?}: it is not this partition's file",
            path.display()
        );
        return p;
    };
    for l in body.lines() {
        let parsed = l
            .split_once('\t')
            .filter(|(spelling, _)| spelling_ok(spelling))
            .and_then(|(spelling, line)| Line::parse(line).ok().map(|line| (spelling, line)));
        let Some((spelling, line)) = parsed else {
            panic!(
                "{} holds a line that is not a change line: {l:?}",
                path.display()
            )
        };
        let set = p.sets.entry(spelling.to_owned()).or_default();
        let total = match line {
            Line::Plain(id) if set.at.contains_key(&id) => None,
            Line::Plain(_) => Some(None),
            Line::Counted(id, n) => {
                (set.at.get(&id).and_then(|e| e.total) < Some(n)).then_some(Some(n))
            }
        };
        if let Some(total) = total {
            set.put(line.identity(), total, RESTORED, *seq);
            *seq += 1;
        }
        p.lines += 1;
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_view::endpoint::{RequestKind, template_text};
    use apiclient_view::surface::{
        Assumed, Bound, Change, EntryRow, EntryValue, InputClass, Over, Performer, Proof,
        Provenance, RecordClass, Root, SourceInput, UrlAuthority,
    };

    const A: &str = "endpoint 3f3cd10f7581604d87d28e192080bc3b";
    const B: &str = "endpoint 5a83af37d66c115d2c920bbefe05a03f";
    const H: &str = "header 35d83127707995eb9af9484e840c6cd3";
    const D: &str = "drive 8f1c30432055408df67b4da407278909";

    /// A store in a directory of its own, removed when the test ends.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let d = std::env::temp_dir().join(format!(
                "apiclient-record-store-{}-{name}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&d);
            Scratch(d)
        }
        fn open(&self) -> RecordStore {
            RecordStore::open(&self.0)
        }
        /// The one partition file's path and its lines.
        fn file(&self) -> (PathBuf, Vec<String>) {
            let files: Vec<PathBuf> = std::fs::read_dir(&self.0)
                .expect("the store's directory")
                .map(|e| e.expect("an entry").path())
                .filter(|p| p.extension().is_some_and(|x| x == "set"))
                .collect();
            assert_eq!(files.len(), 1, "{files:?}");
            let text = std::fs::read_to_string(&files[0]).expect("the file");
            (files[0].clone(), text.lines().map(str::to_owned).collect())
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn nov(lines: &[&str]) -> String {
        lines
            .iter()
            .fold("novelty/2\n".to_owned(), |t, l| t + l + "\n")
    }

    /// One instance's identities reach a second instance of its partition, and no other partition's; the
    /// first is not handed its own identities back; a repeat changes nothing.
    #[test]
    fn identities_reach_the_partition_only() {
        let dir = Scratch::new("identities_reach_the_partition_only");
        let mut s = dir.open();
        let mut one = s.reporter("https://a.test");
        let got = s.absorb(&mut one, &nov(&[A, H]));
        assert_eq!(
            got,
            Absorbed {
                added: 2,
                refused: vec![]
            }
        );
        assert_eq!(
            s.absorb(&mut one, &nov(&[A, H])).added,
            0,
            "a repeat is no growth"
        );
        assert_eq!(s.partition_size("https://a.test"), 2);
        assert_eq!(s.partition_size("https://b.test"), 0);
        let mut two = s.reporter("https://a.test");
        assert_eq!(s.owed(&mut two), vec![format!("novelty/2\n{A}\n{H}\n")]);
        assert!(s.owed(&mut two).is_empty(), "a handover is not repeated");
        assert!(
            s.owed(&mut one).is_empty(),
            "an instance is not handed its own identities"
        );
        let mut other = s.reporter("https://b.test");
        assert!(
            s.owed(&mut other).is_empty(),
            "another origin's partition holds nothing"
        );
        // Growth after a handover is handed incrementally.
        assert_eq!(s.absorb(&mut two, &nov(&[A, B])).added, 1);
        assert_eq!(s.owed(&mut one), vec![format!("novelty/2\n{B}\n")]);
    }

    /// A counted identity's total sums each reporter's latest count, a re-stated count adds nothing, and each
    /// reporter is handed the total less its own.
    #[test]
    fn counts_add_once_per_rise() {
        let dir = Scratch::new("counts_add_once_per_rise");
        let mut s = dir.open();
        let (mut one, mut two) = (s.reporter("o"), s.reporter("o"));
        s.absorb(&mut one, &nov(&[&format!("{D} 2")]));
        s.absorb(&mut one, &nov(&[&format!("{D} 2")]));
        s.absorb(&mut two, &nov(&[&format!("{D} 3")]));
        assert_eq!(s.owed(&mut one), vec![format!("novelty/2\n{D} 3\n")]);
        assert_eq!(s.owed(&mut two), vec![format!("novelty/2\n{D} 2\n")]);
        s.absorb(&mut one, &nov(&[&format!("{D} 5")]));
        assert_eq!(s.owed(&mut two), vec![format!("novelty/2\n{D} 5\n")]);
        // Its own rise moved the identity, so it is handed again, at the others' unchanged count: the engine
        // raises a known count to the line's and never lowers it, so the repeat changes nothing there.
        assert_eq!(s.owed(&mut one), vec![format!("novelty/2\n{D} 3\n")]);
        let r = s.absorb(&mut one, &nov(&[&format!("{D} 4")]));
        assert_eq!(
            (r.added, r.refused.len()),
            (0, 1),
            "a count below its last is refused"
        );
        assert_eq!(s.partition_size("o"), 0, "a drive is not a value identity");
    }

    /// The engine's statement is input: a malformed member is refused whole and a malformed line alone, and
    /// neither changes the product.
    #[test]
    fn statements_outside_the_grammar_are_refused() {
        let dir = Scratch::new("statements_outside_the_grammar_are_refused");
        let mut s = dir.open();
        let mut r = s.reporter("o");
        for bad in [
            String::new(),
            format!("{A}\n"),
            format!("novelty 2\n{A}\n"),
            format!("novelty/2\n{A}"),
            "novelty/2".to_owned(),
        ] {
            let got = s.absorb(&mut r, &bad);
            assert_eq!(
                (got.added, got.refused.len()),
                (0, 1),
                "{bad:?} is refused whole"
            );
        }
        assert_eq!(
            s.absorb(&mut r, "novelty/2\n"),
            Absorbed::default(),
            "an empty set text"
        );
        let got = s.absorb(&mut r, &nov(&[A, "", "endpoint 3F", &format!("{A} 2"), D]));
        assert_eq!(got.added, 1);
        assert_eq!(got.refused.len(), 4, "{:?}", got.refused);
        assert_eq!(s.partition_size("o"), 1);
    }

    /// Two spellings' sets are kept apart and both are handed.
    #[test]
    fn spellings_are_disjoint() {
        let dir = Scratch::new("spellings_are_disjoint");
        let mut s = dir.open();
        let mut one = s.reporter("o");
        s.absorb(&mut one, &nov(&[A]));
        s.absorb(&mut one, &format!("novelty/3\n{A}\n"));
        assert_eq!(s.partition_size("o"), 2);
        let mut two = s.reporter("o");
        assert_eq!(
            s.owed(&mut two),
            vec![format!("novelty/2\n{A}\n"), format!("novelty/3\n{A}\n")]
        );
    }

    /// A second session's instance is handed what the first filed, under the same partition only, and a
    /// reporter of an origin nothing was filed under is handed nothing.
    #[test]
    fn the_product_outlives_the_session() {
        let dir = Scratch::new("outlives");
        {
            let mut s = dir.open();
            let mut one = s.reporter("https://a.test");
            s.absorb(&mut one, &nov(&[A, &format!("{D} 2")]));
            let mut two = s.reporter("https://a.test");
            s.absorb(&mut two, &nov(&[&format!("{D} 3")]));
        }
        let mut s = dir.open();
        let mut later = s.reporter("https://a.test");
        assert_eq!(s.owed(&mut later), vec![format!("novelty/2\n{A}\n{D} 5\n")]);
        assert_eq!(s.partition_size("https://a.test"), 1);
        let mut other = s.reporter("https://b.test");
        assert!(s.owed(&mut other).is_empty());
        // A restored identity is no growth.
        assert_eq!(s.absorb(&mut later, &nov(&[A])).added, 0);
    }

    /// What is filed after the store is let go of is this session's alone, a partition first read then among it.
    #[test]
    fn a_released_store_writes_no_file() {
        let d = Scratch::new("released");
        let mut s = d.open();
        let mut r = s.reporter("https://a.test");
        let first = nov(&[A]);
        s.absorb(&mut r, &first);
        let before = d.file();
        s.release();
        s.absorb(&mut r, &nov(&[B]));
        let mut other = s.reporter("https://b.test");
        s.absorb(&mut other, &first);
        assert_eq!(d.file(), before, "a released store has the one file it had");
        assert_eq!(s.partition_size("https://a.test"), 2);
        assert_eq!(s.partition_size("https://b.test"), 1);
        assert_eq!(s.profile_size(), 3);
        assert_eq!(s.unwritten(), 2, "what no file holds is counted");
        assert_eq!(d.open().profile_size(), 1, "the next host reads what stood");
    }

    /// A last line the host did not finish is cut off at the next read, and what was whole survives.
    #[test]
    fn a_torn_last_line_is_cut_off() {
        let dir = Scratch::new("torn");
        {
            let mut s = dir.open();
            let mut one = s.reporter("o");
            s.absorb(&mut one, &nov(&[A]));
        }
        let (path, _) = dir.file();
        let mut f = append_to(&path);
        f.write_all(b"novelty/2\tendpoint 5a83")
            .expect("the torn write");
        drop(f);
        let mut s = dir.open();
        let mut r = s.reporter("o");
        assert_eq!(s.owed(&mut r), vec![format!("novelty/2\n{A}\n")]);
        let (_, lines) = dir.file();
        assert_eq!(
            lines,
            vec![format!("{MAGIC}\to"), format!("novelty/2\t{A}")]
        );
    }

    /// Repeated rises of one counted identity are compacted, so the file stays within twice its identities
    /// plus the slack; without compaction it would hold one line per rise.
    #[test]
    fn a_file_is_bounded_by_its_identities() {
        let dir = Scratch::new("bounded");
        let mut s = dir.open();
        let mut r = s.reporter("o");
        s.absorb(&mut r, &nov(&[A, B]));
        for n in 1..=1000 {
            s.absorb(&mut r, &nov(&[&format!("{D} {n}")]));
        }
        let (_, lines) = dir.file();
        assert!(
            lines.len() as u64 <= 1 + 2 * 3 + SLACK_LINES + 1,
            "{} lines for 3 identities",
            lines.len()
        );
        drop(s);
        let mut s = dir.open();
        let mut r = s.reporter("o");
        assert_eq!(
            s.owed(&mut r),
            vec![format!("novelty/2\n{A}\n{B}\n{D} 1000\n")]
        );
    }

    /// A file whose first line names another partition is not this partition's, and reading it is fatal.
    #[test]
    #[should_panic(expected = "it is not this partition's file")]
    fn another_partitions_file_is_refused() {
        let dir = Scratch::new("foreign");
        {
            let mut s = dir.open();
            s.reporter("o");
        }
        let (path, _) = dir.file();
        std::fs::write(&path, format!("{MAGIC}\tp\n")).expect("the forged file");
        dir.open().reporter("o");
    }

    /// The take's first line is endpoint.h's ENDPOINT_TAKE_SPELLING.
    #[test]
    fn take_spelling_is_the_header() {
        let h = include_str!("../../../engine/host/solver/endpoint.h");
        let line = format!("#define ENDPOINT_TAKE_SPELLING \"{RECORD_SPELLING}\"");
        assert!(h.lines().any(|l| l == line), "{line} is not in endpoint.h");
    }

    /// The findings take's first line is solve.h's SOLVE_TAKE_SPELLING.
    #[test]
    fn finding_spelling_is_the_header() {
        let h = include_str!("../../../engine/host/solver/solve.h");
        let line = format!("#define SOLVE_TAKE_SPELLING \"{FINDING_SPELLING}\"");
        assert!(h.lines().any(|l| l == line), "{line} is not in solve.h");
    }

    /// The whole profile's size counts a partition this session never read, from the index alone, and a
    /// partition read whose index line is stale states its count again.
    #[test]
    fn the_profile_size_spans_unread_partitions() {
        let dir = Scratch::new("index");
        {
            let mut s = dir.open();
            let mut a = s.reporter("https://a.test");
            let mut b = s.reporter("https://b.test");
            s.absorb(&mut a, &format!("novelty/2\n{A}\n{B}\n"));
            s.absorb(&mut b, &format!("novelty/2\n{A}\n{D} 3\n"));
            assert_eq!(
                s.profile_size(),
                3,
                "value identities only, a counted one aside"
            );
        }
        let mut s = dir.open();
        assert_eq!(s.profile_size(), 3);
        let mut a = s.reporter("https://a.test");
        assert_eq!(
            s.partition_size("https://b.test"),
            0,
            "b's partition is not read"
        );
        s.absorb(&mut a, &format!("novelty/2\n{H}\n"));
        assert_eq!(s.profile_size(), 4);
        let index = dir.0.join(INDEX_FILE);
        let text = std::fs::read_to_string(&index).expect("the index");
        std::fs::write(&index, format!("{INDEX_MAGIC}\n")).expect("an emptied index");
        drop(s);
        let mut s = dir.open();
        assert_eq!(s.profile_size(), 0, "{text}");
        s.reporter("https://a.test");
        assert_eq!(s.profile_size(), 3, "a's read restates its count");
    }

    /// The state writes take's first line is state_chain.h's STATE_TAKE_SPELLING, and its row names a page of nobody's.
    #[test]
    fn a_state_write_is_of_the_page_the_zone_loaded() {
        let header = include_str!("../../../engine/host/solver/state_chain.h");
        assert!(header.contains(&format!("#define STATE_TAKE_SPELLING \"{STATE_SPELLING}\"")));
        let dir = Scratch::new("state-writes");
        let mut s = dir.open();
        let mut w = s.reporter("https://o");
        let row = |page: &str| {
            format!(
                "{STATE_SPELLING}\n{{\"name\":\"localStorage[\\\"k\\\"]\",\"page\":\"{page}\"}}\n"
            )
        };
        assert_eq!(s.records(&mut w, &row("https://o/forged")).len(), 1);
        w.page_is("https://o/w?a#b");
        assert!(s.records(&mut w, &row("https://o/forged")).is_empty());
        let mut r = s.reporter("https://o");
        r.page_is("https://o/r");
        let mut o = serde_json::json!({"sink": "innerHTML", "source": "localStorage[\"k\"]", "search": "over",
            "tried": 1, "reached": 1, "why": "forced", "attackerRoute": "none",
            "missing": [{"kind": "state", "name": "localStorage[\"k\"]"}]});
        assert_eq!(s.parked(&mut r, &serde_json::json!([o])), []);
        let by = |s: &RecordStore| {
            s.feed()
                .rows()
                .filter_map(|row| match row {
                    Row::Parked(p) => Some(p.searches[0].missing[0].by.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(by(&s), [["page:https://o/w?a"]]);
        let runs = s.chains.proposals(|_| true);
        assert_eq!(runs.len(), 1);
        assert_eq!(
            (runs[0].writer.as_str(), runs[0].reads[0].1.as_str()),
            ("https://o/w?a", "https://o/r")
        );
        o["missing"] = serde_json::json!([{"kind": "caller", "name": "f"}]);
        s.chains.ended(&runs[0]);
        assert_eq!(s.parked(&mut r, &serde_json::json!([o])), []);
        assert_eq!(s.chains.proposals(|_| true), []);
    }

    /// The entry points take's first line is entry_point.h's ENTRY_TAKE_SPELLING.
    #[test]
    fn entry_spelling_is_the_header() {
        let h = include_str!("../../../engine/host/solver/entry_point.h");
        let line = format!("#define ENTRY_TAKE_SPELLING \"{ENTRY_SPELLING}\"");
        assert!(
            h.lines().any(|l| l == line),
            "{line} is not in entry_point.h"
        );
    }

    /// An entry point row is a SecurityApi row where its act hands the listener a source and a PlainApi row
    /// where it hands none, each path with the acts that reached it; a performer, route or source the act does
    /// not admit, or a path that is not an object, refuses the row.
    #[test]
    fn entries_fill_the_entry_rows() {
        let dir = Scratch::new("entries");
        let mut s = dir.open();
        let mut r = s.reporter("https://a.test");
        let (m, c) = (
            "entry 0123456789abcdef0123456789abcdef",
            "entry 00000000000000000000000000000001",
        );
        let message = serde_json::json!({"identity": m, "act": {"kind": "message", "target": "window",
            "type": "message", "route": "opener", "handler": "onMsg"}, "listener": "00112233445566ff",
            "origin": "https://a.test", "by": "attacker", "reached": true, "sources": [
                {"name": "message.data:0011223344556677", "value": "js", "types": ["string", "object"]},
                {"name": "message.origin:8899aabbccddeeff", "value": "js", "types": ["string"]}],
            "paths": [{"classes": ["domain", "exact"], "acts": [{"kind": "message", "target": "window",
                "type": "message", "route": "opener", "origin": "https://attacker.test",
                "originOwned": "attacker-site", "data": "{\"kind\":\"x\"}"}]},
                {"classes": ["any", "any"], "acts": null, "composeRefused": "no value"}]});
        let click = serde_json::json!({"identity": c, "act": {"kind": "click", "target": "#go", "type": "click"},
            "listener": "00112233445566ff", "origin": "https://a.test", "by": "victim", "reached": true, "sources": [],
            "paths": [{"classes": [], "acts": [{"kind": "click", "target": "#go", "type": "click"}]}]});
        let mut wrong = click.clone();
        wrong["by"] = "attacker".into();
        let mut bytes = click.clone();
        bytes["sources"] =
            serde_json::json!([{"name": "file:drop-x.bin", "value": "bytes", "types": []}]);
        let mut short = message.clone();
        short["paths"] = serde_json::json!([{"classes": ["exact"], "acts": null}]);
        let mut forced = message.clone();
        forced["reached"] = false.into();
        let mut bare = message.clone();
        bare["paths"] = serde_json::json!([["domain", "exact"]]);
        let page = format!(
            "{ENTRY_SPELLING}\n{message}\n{click}\n{wrong}\n{bytes}\n{short}\n{bare}\n{forced}\n{}\n",
            serde_json::json!({"identity": A})
        );
        let got = s.records(&mut r, &page);
        assert_eq!(got.len(), 6, "{got:?}");
        let rows: Vec<EntryRow> = s
            .feed()
            .rows()
            .map(|x| match x {
                Row::Entry(e) => (**e).clone(),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(rows.len(), 2);
        let msg = rows
            .iter()
            .find(|e| e.act == "message")
            .expect("the message row");
        assert_eq!(msg.class, RecordClass::SecurityApi);
        assert_eq!(msg.by, Performer::Attacker);
        assert_eq!(msg.route.as_deref(), Some("opener"));
        assert_eq!(msg.handler.as_deref(), Some("onMsg"));
        assert_eq!(
            msg.paths
                .iter()
                .map(|p| p.classes.clone())
                .collect::<Vec<_>>(),
            vec![
                vec![InputClass::Domain, InputClass::Exact],
                vec![InputClass::Any, InputClass::Any]
            ]
        );
        assert!(
            msg.paths[0]
                .acts
                .as_deref()
                .is_some_and(|a| a.contains("\"originOwned\":\"attacker-site\""))
        );
        assert_eq!(
            (
                msg.paths[1].acts.as_deref(),
                msg.paths[1].compose_refused.as_deref()
            ),
            (None, Some("no value"))
        );
        assert_eq!(
            msg.sources[1].value,
            EntryValue::Js(vec!["string".to_owned()])
        );
        let go = rows
            .iter()
            .find(|e| e.act == "click")
            .expect("the click row");
        assert_eq!(
            (go.class, go.by, go.route.clone()),
            (RecordClass::PlainApi, Performer::Victim, None)
        );
    }

    /// A finding whose attack opens a page no run asked for gives way to the one proved in the page fetched there, whichever
    /// arrives first, and another search's stays.
    #[test]
    fn a_proven_finding_replaces_the_claimed_one() {
        let row = |id: u8, sink: &str, claims: bool| {
            let mut open = serde_json::json!({"step": "open", "address": "https://a.test/x"});
            if claims {
                open["notAsked"] = serde_json::json!([{"what": "path"}]);
            }
            serde_json::json!({"identity": format!("finding {id:032x}"), "sink": sink, "source": "location.pathname",
                               "poc": "/<img src=x>", "firesOn": "script-run", "searched": 3,
                               "delivery": "url-path", "deliveryPrefix": "/", "attack": [open],
                               "recipeDigest": "ab", "recipe": "00", "inputClass": []})
            .to_string()
        };
        for order in [[1u8, 2], [2, 1]] {
            let dir = Scratch::new(&format!("claimed-{}", order[0]));
            let mut s = dir.open();
            let mut r = s.reporter("https://a.test");
            for id in order {
                s.finding(&mut r, &row(id, "innerHTML", id == 1)).unwrap();
            }
            s.finding(&mut r, &row(3, "eval", true)).unwrap();
            let mut kept: Vec<(String, bool)> = s
                .feed()
                .rows()
                .filter_map(|row| match row {
                    Row::Finding(f) => Some((f.sink.clone(), !f.not_asked.is_empty())),
                    _ => None,
                })
                .collect();
            kept.sort();
            assert_eq!(
                kept,
                [("eval".to_owned(), true), ("innerHTML".to_owned(), false)]
            );
        }
    }

    /// One finding told by several instances keeps the PoC that relies on the fewest things, whichever arrives first,
    /// and the first told among equals; the kept recipe told again restates its row.
    #[test]
    fn a_finding_keeps_the_poc_that_relies_on_least() {
        let row = |digest: &str, pins: usize, acts: usize, searched: u32| {
            let pinned: Vec<Value> = (0..pins)
                .map(|i| serde_json::json!({"source": format!("window.name{i}"), "equals": "x"}))
                .collect();
            let mut v = serde_json::json!({"identity": "finding 0123456789abcdef0123456789abcdef", "sink": "eval",
                                           "source": "location.hash", "poc": "x", "firesOn": "script-run",
                                           "searched": searched, "pinnedSources": pinned, "attack": [],
                                           "recipeDigest": digest, "recipe": "00", "inputClass": []});
            if acts > 0 {
                v["acts"] = vec![serde_json::json!({"kind": "click"}); acts].into();
            }
            v.to_string()
        };
        let told = [
            (row("aa", 1, 1, 3), "aa", 3),
            (row("bb", 1, 0, 4), "bb", 4),
            (row("cc", 0, 1, 5), "bb", 4),
            (row("aa", 1, 1, 6), "bb", 4),
            (row("bb", 1, 0, 7), "bb", 7),
            (row("dd", 0, 0, 8), "dd", 8),
        ];
        let dir = Scratch::new("least");
        let mut s = dir.open();
        for (i, (line, digest, searched)) in told.iter().enumerate() {
            let mut r = s.reporter("https://a.test");
            s.finding(&mut r, line).unwrap();
            let rows: Vec<_> = s.feed().rows().collect();
            let [Row::Finding(f)] = rows[..] else {
                panic!("{rows:?}");
            };
            assert_eq!(
                (f.recipe_digest.as_str(), f.searched),
                (*digest, *searched),
                "after sighting {i}"
            );
        }
    }

    /// Two documents of one page, one loaded from the attack's own long address, tell one finding with both
    /// pages fetched: they tie, so the first told stands whichever address it states. Between two that open pages no
    /// run asked for, the one with fewer stands.
    #[test]
    fn a_tie_between_two_addresses_keeps_the_first_told() {
        let row = |digest: &str, address: &str, claims: usize| {
            let mut steps =
                vec![serde_json::json!({"step": "open", "address": address}); claims.max(1)];
            for s in steps.iter_mut().take(claims) {
                s["notAsked"] = serde_json::json!([{"what": "path"}]);
            }
            serde_json::json!({"identity": "finding 0123456789abcdef0123456789abcdef", "sink": "innerHTML",
                               "source": "location.pathname", "poc": "/<img src=x>", "firesOn": "script-run",
                               "searched": 3, "delivery": "url-path", "deliveryPrefix": "/",
                               "attack": steps, "recipeDigest": digest, "recipe": "00", "inputClass": []})
            .to_string()
        };
        let (short, long) = (
            "https://a.test/<img src=x>",
            "https://a.test/a/b/<img src=x>",
        );
        let kept = |name: &str, told: [String; 2]| {
            let dir = Scratch::new(name);
            let mut s = dir.open();
            for line in &told {
                let mut r = s.reporter("https://a.test");
                s.finding(&mut r, line).unwrap();
            }
            let rows: Vec<_> = s.feed().rows().collect();
            let [Row::Finding(f)] = rows[..] else {
                panic!("{rows:?}");
            };
            f.recipe_digest.clone()
        };
        assert_eq!(
            kept("tie-a", [row("aa", short, 0), row("bb", long, 0)]),
            "aa"
        );
        assert_eq!(
            kept("tie-b", [row("bb", long, 0), row("aa", short, 0)]),
            "bb"
        );
        assert_eq!(
            kept("claims", [row("cc", short, 2), row("dd", long, 1)]),
            "dd"
        );
    }

    /// A finding row is a SinkFinding, or a RequestFinding for the request class, keyed by its identity; a row
    /// whose identity is not a finding's is refused.
    #[test]
    fn findings_fill_the_findings_rows() {
        let dir = Scratch::new("findings");
        let mut s = dir.open();
        let mut r = s.reporter("https://a.test");
        let f = "finding 0123456789abcdef0123456789abcdef";
        let row = |id: &str, sink: &str| {
            let mut v = serde_json::json!({"identity": id, "sink": sink, "source": "location.hash",
                               "poc": "<img src=x>", "firesOn": "script-run", "searched": 3,
                               "delivery": "url-fragment", "deliveryPrefix": "#",
                               "attack": [{"step": "open", "address": "https://a.test/#x"}], "recipeDigest": "ab",
                               "recipe": "00", "inputClass": []});
            if sink == "request" {
                v["requestLeft"] = serde_json::json!({"method": "GET", "url": "https://attacker.test/x",
                                                      "addressClass": "concrete", "destination": "",
                                                      "credentials": "include"});
            }
            v.to_string()
        };
        let page = format!(
            "{FINDING_SPELLING}\n{}\n{}\n",
            row(f, "html"),
            row(A, "html")
        );
        let got = s.records(&mut r, &page);
        assert_eq!(got.len(), 1, "{got:?}");
        let found = match s.feed().rows().next() {
            Some(Row::Finding(x)) => x.clone(),
            other => panic!("{other:?}"),
        };
        assert_eq!(found.class, RecordClass::SinkFinding);
        assert_eq!(found.delivery.prefix.as_deref(), Some("#"));
        assert_eq!(found.acts, None);
        assert!(
            s.records(
                &mut r,
                &format!("{FINDING_SPELLING}\n{}\n", row(f, "request"))
            )
            .is_empty()
        );
        assert!(
            matches!(s.feed().rows().next(), Some(Row::Finding(x)) if x.class == RecordClass::RequestFinding)
        );
        assert_eq!(s.feed().rows().count(), 1);
    }

    /// A row as endpoint.c's endpoint_row_json writes one, attacker-rooted when `marked`.
    /// What the paths of the test's instance assumed: set 2 is both facts.
    fn assumption_lines() -> Vec<String> {
        [
            serde_json::json!({"fact": 1, "source": "location.hash", "value": "x", "kind": "string"}),
            serde_json::json!({"fact": 2, "decision": "{orphan1.arg0}.on", "taken": true,
                               "over": ["driven"]}),
            serde_json::json!({"set": 1, "from": null, "fact": 1}),
            serde_json::json!({"set": 2, "from": 1, "fact": 2}),
        ]
        .iter()
        .map(Value::to_string)
        .collect()
    }

    /// Record `id`'s two witnesses: a sighting no flow stood at, and one of set 2 at `world`.
    fn witness_lines(id: &str, verification: &str, world: &str) -> Vec<String> {
        let mut w = serde_json::json!({"witness": 1, "of": id, "verification": verification, "world": world,
                                       "work": 812, "acts": [], "set": 2});
        if verification == "verified" {
            w["proofRefused"] =
                serde_json::json!("the run that verified it called a member no person's act calls");
        }
        vec![
            serde_json::json!({"witness": 0, "of": id, "asked": false}).to_string(),
            w.to_string(),
        ]
    }

    fn record_page(lines: &[String]) -> String {
        lines
            .iter()
            .fold(format!("{RECORD_SPELLING}\n"), |t, l| t + l + "\n")
    }

    fn api_line(id: &str, marked: bool) -> String {
        let attacker = if marked {
            serde_json::json!({"address": "location.hash", "victimAct": false})
        } else {
            serde_json::json!(false)
        };
        serde_json::json!({
            "identity": id, "kind": "call", "method": "GET", "url": "https://a.test/u/{location.hash}",
            "resolved": "https://a.test/u/", "operations": [], "documents": ["1"], "addressSpans": [{"text": "https://a.test/u/"},
                             {"text": "{location.hash}", "root": "location.hash", "attackerSource": true}],
            "provenance": "derived", "driven": false, "sightings": 2, "door": "fetch", "mintedAt": "post-program",
            "addressClass": "unknown", "witnessClass": "may-rest-on",
            "addressRoot": "location.hash", "attackerPart": {"part": if marked { "shaped" } else { "opened" }, "victimAct": false, "triggers": []},
            "attackerRooted": attacker, "credentials": ["include", null],
            "destinations": ["same-origin"], "attackerNeeds": false, "assumes": [null],
            "inputClass": [{"source": "location.hash", "class": "exact"}],
            "params": [{"name": "q", "location": "query", "valueClass": "unknown", "validValues": ["abc"],
                        "bounds": {"exclusiveMinimum": 5}}],
            "headers": {"Authorization": "{state}.token"}
        })
        .to_string()
    }

    /// A take page upserts each row by its identity, re-classed when a later take marks it and re-kinded
    /// when its reply shows it is a file; a row of another shape is refused alone and a page of another first line whole.
    #[test]
    fn records_fill_the_api_rows() {
        let dir = Scratch::new("records");
        let mut s = dir.open();
        let mut r = s.reporter("https://a.test");
        let page = record_page;
        let mut first = assumption_lines();
        first.push(api_line(A, false));
        first.extend(witness_lines(A, "candidate", "1:0:3"));
        assert_eq!(s.records(&mut r, &page(&first)), []);
        let row = match s.feed().rows().find(|x| matches!(x, Row::Api(_))) {
            Some(Row::Api(a)) => a.clone(),
            other => panic!("{other:?}"),
        };
        assert_eq!(row.class, RecordClass::PlainApi);
        assert_eq!(row.identity, Identity::parse(A).expect("an identity"));
        assert_eq!(row.url_authority, UrlAuthority::Unknown);
        assert_eq!(row.credentials, vec![Some("include".to_owned()), None]);
        assert_eq!(row.params[0].examples[0].provenance, Provenance::Derived);
        assert_eq!(
            row.params[0].domain.minimum,
            Some(Bound {
                value: "5".to_owned(),
                inclusive: false
            })
        );
        assert_eq!(
            row.address_spans
                .iter()
                .map(|x| x.root.clone())
                .collect::<Vec<_>>(),
            vec![Root::Literal, Root::Attacker("location.hash".to_owned())]
        );
        let mut torn: Value = serde_json::from_str(&api_line(B, false)).expect("a row");
        torn["addressSpans"][0]["text"] = Value::from("https://b.test/u/");
        assert_eq!(
            s.records(&mut r, &page(&[torn.to_string()])).len(),
            1,
            "spans that do not spell the url"
        );
        let mut unsorted: Value = serde_json::from_str(&api_line(B, false)).expect("a row");
        unsorted["inputClass"] = serde_json::json!([{"source": "window.name", "class": "any"},
                                                    {"source": "location.hash", "class": "type"}]);
        assert_eq!(
            s.records(&mut r, &page(&[unsorted.to_string()])).len(),
            1,
            "input classes out of source order"
        );
        assert_eq!(
            row.input_class,
            Some(vec![SourceInput {
                source: "location.hash".to_owned(),
                class: InputClass::Exact
            }])
        );
        assert_eq!((row.witnesses[&0].clone(), row.sightings), (None, 2));
        let w = row.witnesses[&1].as_ref().expect("an asked witness");
        assert_eq!((w.world.as_str(), w.work), ("1:0:3", 812));
        assert_eq!(
            w.assumed.assumed(),
            [
                Assumed::Pin {
                    source: "location.hash".to_owned(),
                    value: "x".to_owned(),
                    kind: "string".to_owned()
                },
                Assumed::Branch {
                    decision: "{orphan1.arg0}.on".to_owned(),
                    taken: true,
                    over: vec![Over::Driven]
                }
            ]
        );
        for over in [
            serde_json::json!([]),
            serde_json::json!(["driven", "state"]),
        ] {
            let v = serde_json::json!({"fact": 3, "decision": "d", "taken": true, "over": over});
            assert_eq!(
                s.records(&mut r, &page(&[v.to_string()])).len(),
                1,
                "a decision over no population, or over two out of order"
            );
        }
        let rev = s.feed().revision();
        assert_eq!(s.records(&mut r, &page(&[api_line(A, false)])), []);
        assert_eq!(s.feed().revision(), rev, "an equal row is no change");
        let mut again = vec![api_line(A, true)];
        again.extend(witness_lines(A, "verified", "1:0:3"));
        assert_eq!(s.records(&mut r, &page(&again)), []);
        let changes = s.feed().changes_since(rev);
        assert!(
            matches!(&changes[..], [Change::Upsert(Row::Group(g)), Change::Upsert(Row::Api(a))] if g.security == 1 && a.class == RecordClass::SecurityApi
                && matches!(a.witnesses[&1].as_ref().and_then(|w| w.proof.as_ref()), Some(Proof::Refused(_)))),
            "{changes:?}"
        );
        let mut asset: Value = serde_json::from_str(&api_line(A, true)).expect("a row");
        asset["kind"] = Value::from("asset");
        assert_eq!(s.records(&mut r, &page(&[asset.to_string()])), []);
        let kinds: Vec<RequestKind> = s
            .feed()
            .rows()
            .map(|x| match x {
                Row::Api(a) => a.kind,
                Row::Group(g) => g.kind,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(
            kinds,
            [RequestKind::Asset, RequestKind::Asset],
            "the record and its endpoint are the asset its reply showed it to be"
        );
        assert_eq!(s.records(&mut r, "novelty/2\n").len(), 1);
        assert_eq!(
            s.records(&mut r, &format!("{RECORD_SPELLING}\n{{}}")).len(),
            1
        );
    }

    /// A concrete row at `url`.
    fn concrete_line(id: &str, url: &str) -> String {
        let mut v: Value = serde_json::from_str(&api_line(id, false)).expect("a row");
        v["url"] = Value::from(url);
        v["resolved"] = Value::from(url);
        v["addressSpans"] = serde_json::json!([{ "text": url }]);
        v["addressClass"] = Value::from("concrete");
        v["addressRoot"] = Value::Null;
        v.to_string()
    }

    /// A line that names a fact, a set, a record or a witness its instance has not stated is refused and changes
    /// nothing, and another instance's numbers are not this one's.
    #[test]
    fn a_line_names_only_what_its_instance_stated() {
        let dir = Scratch::new("assumption-lines");
        let mut s = dir.open();
        let (mut one, mut two) = (s.reporter("https://a.test"), s.reporter("https://a.test"));
        assert_eq!(s.records(&mut one, &record_page(&assumption_lines())), []);
        assert_eq!(s.records(&mut one, &record_page(&[api_line(A, false)])), []);
        let revision = s.feed().revision();
        let mut unstated: Value = serde_json::from_str(&api_line(A, true)).expect("a row");
        unstated["assumes"] = serde_json::json!([3]);
        let mut other_list = unstated.clone();
        other_list["assumes"] = serde_json::json!([2]);
        for (line, why) in [
            (unstated, "set 3"),
            (other_list, "not a set of the list"),
            (
                serde_json::json!({"set": 3, "from": 3, "fact": 1}),
                "extends set 3",
            ),
            (
                serde_json::json!({"set": 3, "from": 2, "fact": 9}),
                "adds fact 9",
            ),
            (
                serde_json::json!({"set": 2, "from": 1, "fact": 1}),
                "where set 3 is due",
            ),
            (
                serde_json::json!({"set": 3, "from": 0, "fact": 1}),
                "number from 1",
            ),
            (
                serde_json::json!({"fact": 9, "kind": "environment-arm", "name": "k"}),
                "where fact 3 is due",
            ),
            (
                serde_json::json!({"witness": 0, "of": B, "asked": false}),
                "no earlier line states",
            ),
            (
                serde_json::json!({"witness": 1, "of": A, "superseded": true}),
                "does not hold",
            ),
            (
                serde_json::json!({"witness": 0, "of": A, "asked": true}),
                "`asked`",
            ),
            (
                serde_json::from_str(&witness_lines(A, "nearly", "1:0:3")[1]).expect("a witness"),
                "verification",
            ),
        ] {
            let got = s.records(&mut one, &record_page(&[line.to_string()]));
            assert!(
                matches!(&got[..], [r] if r.reason.contains(why)),
                "{line}: {got:?}"
            );
        }
        assert_eq!(s.feed().revision(), revision);
        let mut theirs = vec![api_line(B, false)];
        theirs.extend(witness_lines(B, "candidate", "2:0:1"));
        let got = s.records(&mut two, &record_page(&theirs));
        assert!(
            matches!(&got[..], [r] if r.reason.contains("set 2")),
            "{got:?}"
        );
    }

    /// One record two instances state: the feed holds the row of the instance that stated it last, with that
    /// instance's witnesses, and a witness that joins changes the row it stands on alone.
    #[test]
    fn a_record_of_two_instances_is_the_last_ones() {
        let dir = Scratch::new("two-instances");
        let mut s = dir.open();
        let (mut one, mut two) = (s.reporter("https://a.test"), s.reporter("https://a.test"));
        let record = RowKey::Record(
            "https://a.test".to_owned(),
            Identity::parse(A).expect("one"),
        );
        let worlds = |s: &RecordStore| match s.feed().get(&record) {
            Some(Row::Api(a)) => a
                .witnesses
                .values()
                .map(|w| {
                    w.as_ref()
                        .map(|w| (w.world.clone(), w.assumed.assumed().len()))
                })
                .collect::<Vec<_>>(),
            other => panic!("{other:?}"),
        };
        let state = |s: &mut RecordStore, r: &mut Reporter, world| {
            let mut lines = assumption_lines();
            lines.push(api_line(A, false));
            lines.extend(witness_lines(A, "candidate", world));
            assert_eq!(s.records(r, &record_page(&lines)), []);
        };
        state(&mut s, &mut one, "1:0:3");
        state(&mut s, &mut two, "2:0:5");
        assert_eq!(worlds(&s), [None, Some(("2:0:5".to_owned(), 2))]);
        let third = serde_json::json!({"witness": 2, "of": A, "verification": "candidate", "world": "1:0:4",
                                       "work": 900, "acts": null, "set": 1});
        assert_eq!(s.records(&mut one, &record_page(&[third.to_string()])), []);
        assert_eq!(
            worlds(&s),
            [
                None,
                Some(("1:0:3".to_owned(), 2)),
                Some(("1:0:4".to_owned(), 1))
            ]
        );
        let gone = serde_json::json!({"witness": 1, "of": A, "superseded": true});
        assert_eq!(s.records(&mut one, &record_page(&[gone.to_string()])), []);
        assert_eq!(worlds(&s), [None, Some(("1:0:4".to_owned(), 1))]);
        let late = serde_json::json!({"witness": 1, "of": A, "asked": false});
        let got = s.records(&mut one, &record_page(&[late.to_string()]));
        assert!(
            matches!(&got[..], [r] if r.reason.contains("after a later one")),
            "{got:?}"
        );
        drop((one, two));
        assert_eq!(worlds(&s).len(), 2, "the row outlives its instance");
    }

    /// The page's requests stand beside the solver's records: neither row changes the other, and a poll adds none.
    #[test]
    fn an_exchange_is_beside_the_records() {
        let dir = Scratch::new("observed");
        let mut s = dir.open();
        let mut r = s.reporter("https://a.test");
        let u = "https://a.test/api/me";
        let line = concrete_line(A, u);
        assert!(
            s.records(&mut r, &format!("{RECORD_SPELLING}\n{line}\n"))
                .is_empty()
        );
        let x = || observed::tests::exchange("GET", u, "", "application/json");
        assert!(s.observed(x(), Some(4)).len() == 1);
        assert!(s.observed(x(), Some(2)).is_empty());
        let of = |f: fn(&Row) -> bool| s.feed().rows().filter(|r| f(r)).count();
        assert_eq!(of(|r| matches!(r, Row::Api(_))), 1);
        assert_eq!(of(|r| matches!(r, Row::Observed(_))), 1);
        let key = RowKey::Observed(observed::tests::key_of(&x()));
        let Some(Row::Observed(o)) = s.feed().get(&key) else {
            panic!("an endpoint the page sent a request to has a row")
        };
        assert_eq!((o.exchanges, o.requests.len()), (2, 1));
        assert_eq!(s.sent_by(&o.key, 0), [4, 2]);
    }

    /// A record of `https://a.test` whose address is `parts`, each the page's bytes or an unknown spelled `{…}`.
    fn shaped_line(id: &str, parts: &[&str]) -> String {
        let mut v: Value = serde_json::from_str(&api_line(id, false)).expect("a row");
        let spans = parts.iter().map(|p| {
            if p.starts_with('{') {
                serde_json::json!({"text": p, "root": "state", "attackerSource": false})
            } else {
                serde_json::json!({ "text": p })
            }
        });
        v["url"] = Value::from(parts.concat());
        v["addressSpans"] = spans.collect();
        v["resolved"] = Value::from(format!("https://a.test{}", parts[0]));
        v.to_string()
    }

    /// The endpoint of the records that takes what the page sent to `url`, with every observed address its row names.
    fn taken(s: &RecordStore, url: &str) -> Option<(String, Vec<String>)> {
        let own = observed::tests::key_of(&observed::tests::exchange("GET", url, "", ""));
        let Some(Row::Observed(o)) = s.feed().get(&RowKey::Observed(own)) else {
            panic!("the page sent a request to {url}")
        };
        let key = o.group.clone()?;
        let Some(Row::Group(g)) = s.feed().get(&RowKey::Group(key)) else {
            panic!("a group that takes an address has a row")
        };
        let of = |k: &GroupKey| template_text(&k.template);
        Some((of(&g.key), g.observed.iter().map(of).collect()))
    }

    /// What the page sent and the endpoint the solver learned meet by the template that takes the address, whichever came
    /// first; of two that take it, the one with more of the page's bytes; and each keeps its own row.
    #[test]
    fn a_page_s_address_belongs_to_the_closest_template() {
        let dir = Scratch::new("join");
        let mut s = dir.open();
        let mut r = s.reporter("https://a.test");
        let sent = |s: &mut RecordStore, u: &str| {
            s.observed(observed::tests::exchange("GET", u, "", ""), None);
        };
        let page = |l: String| format!("{RECORD_SPELLING}\n{l}\n");
        let (order, shoe, fresh) = (
            "https://a.test/orders/42",
            "https://a.test/products/blue-shoe",
            "https://a.test/products/new",
        );
        sent(&mut s, order);
        sent(&mut s, shoe);
        assert_eq!((taken(&s, order), taken(&s, shoe)), (None, None));

        let orders = shaped_line(A, &["/orders/", "{user.id}"]);
        assert!(s.records(&mut r, &page(orders)).is_empty());
        let label = "/orders/{id}".to_owned();
        assert_eq!(
            taken(&s, order),
            Some((label, vec!["/orders/{orders id}".to_owned()])),
            "a decimal segment is the unknown the page's code computes, under its name"
        );
        let slugs = shaped_line(B, &["/products/", "{p.slug}"]);
        assert!(s.records(&mut r, &page(slugs)).is_empty());
        sent(&mut s, fresh);
        let own = |t: &[&str]| t.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
        let both = Some((
            "/products/{slug}".to_owned(),
            own(&["/products/blue-shoe", "/products/new"]),
        ));
        assert_eq!((taken(&s, shoe), taken(&s, fresh)), (both.clone(), both));

        // A closer template takes the address the page's code also writes out, and gives it back as it goes.
        let literal = concrete_line(A, fresh);
        assert!(s.records(&mut r, &page(literal)).is_empty());
        assert_eq!(
            taken(&s, fresh),
            Some(("/products/new".to_owned(), own(&["/products/new"])))
        );
        assert_eq!(
            taken(&s, shoe),
            Some(("/products/{slug}".to_owned(), own(&["/products/blue-shoe"])))
        );
        assert_eq!(
            taken(&s, order),
            None,
            "the orders record is another address now"
        );
        assert!(
            s.records(&mut r, &page(concrete_line(A, "https://a.test/other")))
                .is_empty()
        );
        assert_eq!(
            taken(&s, fresh).map(|t| t.0),
            Some("/products/{slug}".to_owned())
        );
    }

    /// Two addresses no run determined are one endpoint where they come from one place, and two where they do not.
    #[test]
    fn an_unknown_address_is_its_source_s() {
        let dir = Scratch::new("unknown-address");
        let mut s = dir.open();
        let mut r = s.reporter("https://a.test");
        for (id, from) in [(A, "{f.arg0}"), (B, "{g.arg0}")] {
            let mut v: Value =
                serde_json::from_str(&shaped_line(id, &[from, "/token"])).expect("a row");
            v["resolved"] = Value::Null;
            assert!(s.records(&mut r, &record_page(&[v.to_string()])).is_empty());
        }
        let groups = |s: &RecordStore| -> Vec<(String, usize)> {
            let rows = s.feed().rows().filter_map(|r| match r {
                Row::Group(g) => Some((g.key.origin.clone(), g.records.len())),
                _ => None,
            });
            let mut v: Vec<_> = rows.collect();
            v.sort();
            v
        };
        let two = [("{f.arg0}".to_owned(), 1), ("{g.arg0}".to_owned(), 1)];
        assert_eq!(groups(&s), two);
        let mut v: Value =
            serde_json::from_str(&shaped_line(B, &["{f.arg0}", "/token"])).expect("a row");
        v["resolved"] = Value::Null;
        assert!(s.records(&mut r, &record_page(&[v.to_string()])).is_empty());
        assert_eq!(groups(&s), [("{f.arg0}".to_owned(), 2)]);
    }

    /// A record is told what the page sent to its address, whichever came first and by whatever method, and an operation
    /// that only its body's example states is marked as one.
    #[test]
    fn a_record_knows_what_the_page_sent_there() {
        let dir = Scratch::new("sent-here");
        let mut s = dir.open();
        let mut r = s.reporter("https://a.test");
        let u = "https://a.test/gql";
        let mut v: Value = serde_json::from_str(&concrete_line(A, u)).expect("a row");
        v["method"] = Value::from("{o(ob@1#1).method}.normalize a method()");
        v["headers"] = serde_json::json!({"Client-ID": "{o(ob@1#1).id}", "Accept": "*/*"});
        let text = r#"{"operationName":"Play","variables":{}}"#;
        let span = serde_json::json!({"text": text, "root": "{b}", "attackerSource": false, "shape": "{b}"});
        v["body"] = serde_json::json!({"encoding": "text", "mime": "text/plain",
                                       "nodes": [{"type": "string", "spans": [span]}]});
        let got = s.records(&mut r, &record_page(&[v.to_string()]));
        assert!(got.is_empty(), "{got:?}");
        let row = |s: &RecordStore| {
            let at = RowKey::Record(
                "https://a.test".to_owned(),
                Identity::parse(A).expect("one"),
            );
            match s.feed().get(&at) {
                Some(Row::Api(a)) => a.clone(),
                other => panic!("{other:?}"),
            }
        };
        let a = row(&s);
        assert_eq!(a.operations[0].value, "Play");
        assert!(a.operations_by_example && !a.method_known());
        assert_eq!(a.sent_here, SentHere::default());
        let mut x = observed::tests::exchange("POST", u, "", "application/json");
        x.headers = vec![("Client-Id".to_owned(), "k1".to_owned())];
        s.observed(x.clone(), None);
        let here = SentHere {
            method: Some("POST".to_owned()),
            headers: x.headers.clone(),
        };
        assert_eq!(row(&s).sent_here, here);
        x.method = "PUT".to_owned();
        s.observed(x, None);
        assert_eq!(row(&s).sent_here.method, None, "two methods are none alone");
    }

    /// A batch is of each operation it states, on both sides, and an operation the solver has no name for takes any.
    #[test]
    fn an_operation_is_an_endpoint() {
        let dir = Scratch::new("operation");
        let mut s = dir.open();
        let mut r = s.reporter("https://a.test");
        let gql = |body: &str| Exchange {
            body: Some(body.as_bytes().to_vec()),
            ..observed::tests::exchange("POST", "https://a.test/gql", "", "application/json")
        };
        let new = s.observed(
            gql(r#"[{"operationName":"A"},{"operationName":"B"}]"#),
            None,
        );
        assert_eq!(new.len(), 2);
        assert_eq!(s.observed(gql(r#"[{"operationName":"B"}]"#), None).len(), 0);
        let line = |id: &str, operations: &[&str]| {
            let mut v: Value =
                serde_json::from_str(&concrete_line(id, "https://a.test/gql")).expect("a row");
            v["method"] = Value::from("POST");
            let of = |o: &&str| serde_json::json!({"member": "operationName", "value": o});
            v["operations"] = operations.iter().map(of).collect();
            format!("{RECORD_SPELLING}\n{v}\n")
        };
        let taken = |s: &RecordStore, k: &GroupKey| {
            let Some(Row::Observed(o)) = s.feed().get(&RowKey::Observed(k.clone())) else {
                panic!("an endpoint the page sent a request to has a row")
            };
            let of = |g: GroupKey| g.operation.map_or("any".to_owned(), |o| o.value);
            o.group.clone().map(of)
        };
        assert!(s.records(&mut r, &line(A, &[])).is_empty());
        assert_eq!(
            new.iter().map(|k| taken(&s, k)).collect::<Vec<_>>(),
            [Some("any".to_owned()), Some("any".to_owned())]
        );
        assert!(s.records(&mut r, &line(B, &["B", "C"])).is_empty());
        assert_eq!(
            new.iter().map(|k| taken(&s, k)).collect::<Vec<_>>(),
            [Some("any".to_owned()), Some("B".to_owned())]
        );
        let groups = s.feed().rows().filter(|r| matches!(r, Row::Group(_)));
        assert_eq!(groups.count(), 3);
        assert!(s.records(&mut r, &line(B, &["C"])).is_empty());
        assert_eq!(taken(&s, &new[1]), Some("any".to_owned()));
    }

    /// A file's identifier before its extension: its param holds the identifier alone, and a split of it states the file's
    /// own address.
    #[test]
    fn a_split_keeps_what_stands_around_the_identifier() {
        let dir = Scratch::new("split-file");
        let mut s = dir.open();
        let file = "149e9513-01fa-4fb0-aad4-566afd725d1b.jpg.webp";
        let url = format!("https://a.test/1024/live/{file}");
        let x = observed::tests::exchange("GET", &url, "image", "image/webp");
        s.observed(x.clone(), None);
        let key = observed::tests::key_of(&x);
        assert_eq!(
            template_text(&key.template),
            "/1024/live/{live id}.jpg.webp"
        );
        let Some(Row::Observed(o)) = s.feed().get(&RowKey::Observed(key.clone())) else {
            panic!("the exchange has a row")
        };
        let value = &o.requests[0].params[0].examples[0].text;
        assert_eq!(value, "149e9513-01fa-4fb0-aad4-566afd725d1b");
        assert!(s.split(&key, 2, true));
        let rows = s.feed().rows().filter_map(|r| match r {
            Row::Observed(o) => Some(template_text(&o.key.template)),
            _ => None,
        });
        assert_eq!(rows.collect::<Vec<_>>(), [format!("/1024/live/{file}")]);
    }

    /// A split divides an endpoint's records and what the page sent there, with every count and document, for a later
    /// session too, and its undoing puts them together again.
    #[test]
    fn a_split_divides_a_guess_and_is_undone() {
        let dir = Scratch::new("split");
        let mut s = dir.open();
        let mut r = s.reporter("https://a.test");
        let page = |l: String| format!("{RECORD_SPELLING}\n{l}\n");
        let url = |id: u32| format!("https://a.test/y/{id}/wins");
        assert!(
            s.records(&mut r, &page(concrete_line(A, &url(2024))))
                .is_empty()
        );
        assert!(
            s.records(&mut r, &page(concrete_line(B, &url(2025))))
                .is_empty()
        );
        let x = |id: u32| observed::tests::exchange("GET", &url(id), "", "application/json");
        for (id, document) in [(2024, 1), (2025, 2), (2024, 3)] {
            s.observed(x(id), Some(document));
        }
        let stands = |s: &RecordStore| {
            let mut v: Vec<(String, usize, u64, Vec<usize>)> = Vec::new();
            for row in s.feed().rows() {
                if let Row::Group(g) = row {
                    let [own] = g.observed.as_slice() else {
                        panic!("{g:?}")
                    };
                    let Some(Row::Observed(o)) = s.feed().get(&RowKey::Observed(own.clone()))
                    else {
                        panic!("an endpoint's row names a row")
                    };
                    assert_eq!(g.split, o.split);
                    let text = format!("{}{:?}", template_text(&g.key.template), g.split);
                    v.push((
                        text,
                        g.records.len(),
                        o.exchanges,
                        s.sent_by(own, 0).to_vec(),
                    ));
                }
            }
            v.sort();
            v
        };
        let whole = stands(&s);
        assert_eq!(
            whole,
            [("/y/{y id}/wins[]".to_owned(), 2, 3, vec![1, 2, 3])]
        );
        let key = observed::tests::key_of(&x(2024));
        assert!(!s.split(&key, 0, true), "a segment no guess groups");
        assert!(s.split(&key, 1, true));
        let divided = [
            ("/y/2024/wins[1]".to_owned(), 1, 2, vec![1, 3]),
            ("/y/2025/wins[1]".to_owned(), 1, 1, vec![2]),
        ];
        assert_eq!(stands(&s), divided);
        let mut later = dir.open();
        assert_eq!(later.observed(x(2024), None).len(), 1);
        assert_eq!(later.observed(x(2025), None).len(), 1, "the split is kept");
        drop(later);
        assert!(s.split(&key, 1, false));
        let mut again = stands(&s);
        again[0].3.sort_unstable();
        assert_eq!(again, whole);
        assert!(!s.split(&key, 1, false));
        let mut last = dir.open();
        last.observed(x(2024), None);
        assert_eq!(
            last.observed(x(2025), None).len(),
            0,
            "and so is its undoing"
        );
    }

    /// The documents a record was seen in are the zone's, of its reporter's instance: a row that names another origin,
    /// partition, cookie or instance's document changes none of them, and another partition's reporter of the same
    /// identity adds none. Of its own instance's, a record is seen in those that asked for it and no other.
    #[test]
    fn a_record_was_seen_where_the_zone_says() {
        let dir = Scratch::new("seen-in");
        let mut s = dir.open();
        let mut mine = s.reporter("https://a.test");
        let mut other = s.reporter("https://evil.test");
        let frame = "1.4-0123456789abcdef";
        mine.speak(vec![("1".to_owned(), 3), (frame.to_owned(), 4)]);
        other.speak(vec![("2".to_owned(), 7)]);
        let mut lying: Value =
            serde_json::from_str(&concrete_line(A, "https://a.test/api/me")).expect("a row");
        for (member, claim) in [
            ("document", "d1"),
            ("origin", "https://a.test"),
            ("partition", "https://a.test"),
            ("topLevelSite", "https://a.test"),
            ("cookie", "session=1"),
        ] {
            lying[member] = serde_json::json!(claim);
        }
        let page = |row: &str, documents: &[&str]| {
            let mut v: Value = serde_json::from_str(row).expect("a row");
            v["documents"] = serde_json::json!(documents);
            record_page(&[v.to_string()])
        };
        let at = |p: &str| RowKey::Record(p.to_owned(), Identity::parse(A).expect("an identity"));
        s.records(&mut other, &page(&lying.to_string(), &["1", "2"]));
        assert_eq!(s.seen_in(&at("https://a.test")), [0usize; 0]);
        assert_eq!(
            s.seen_in(&at("https://evil.test")),
            [7],
            "its own document, and not the one of another instance it names"
        );
        let honest = concrete_line(A, "https://a.test/api/me");
        assert!(s.records(&mut mine, &page(&honest, &["1"])).is_empty());
        assert_eq!(s.seen_in(&at("https://a.test")), [3]);
        let below = format!("{frame}.2-0123456789abcdef");
        assert!(
            s.records(&mut mine, &page(&honest, &["1", &below]))
                .is_empty()
        );
        assert_eq!(s.seen_in(&at("https://a.test")), [3, 4]);
        assert_eq!(s.seen_in(&at("https://evil.test")), [7]);
    }

    /// A gap row sums its reporters' latest counts; a re-stated count changes nothing; a falling count and a
    /// malformed row are refused.
    #[test]
    fn gaps_sum_their_reporters() {
        let dir = Scratch::new("gaps");
        let mut s = dir.open();
        let (mut one, mut two) = (s.reporter("o"), s.reporter("o"));
        let g = |n: u64| serde_json::json!([{"siteFile": "a.c", "siteLine": 3, "message": "m", "composed": false, "reached": n}]);
        assert!(s.gaps(&mut one, &g(2)).is_empty());
        assert!(s.gaps(&mut two, &g(1)).is_empty());
        let rev = s.feed().revision();
        assert!(s.gaps(&mut one, &g(2)).is_empty());
        assert_eq!(s.feed().revision(), rev, "a re-stated count is no change");
        let rows: Vec<_> = s.feed().rows().cloned().collect();
        assert_eq!(
            rows,
            vec![Row::Gap(GapRow {
                partition: "o".to_owned(),
                construct: Construct {
                    site_file: "a.c".to_owned(),
                    message: "m".to_owned()
                },
                site_line: 3,
                reached: 3,
            })]
        );
        assert_eq!(s.gaps(&mut one, &g(1)).len(), 1);
        assert_eq!(
            s.gaps(&mut one, &serde_json::json!([{"siteFile": "a.c"}]))
                .len(),
            1
        );
        assert_eq!(s.gaps(&mut one, &serde_json::json!({})).len(), 1);
    }

    /// Two instances' statements of one parked search stand in one row; a search an instance stops stating
    /// leaves the row with it, a refused entry leaves its last statement standing, and a finding of the same
    /// sink and source in the partition retires the row while instances still state it parked.
    #[test]
    fn parked_searches_stand_until_solved() {
        let dir = Scratch::new("parked");
        let mut s = dir.open();
        let (mut one, mut two) = (s.reporter("https://a.test"), s.reporter("https://a.test"));
        let parked = |sink: &str, tried: u64, reached: u64| {
            serde_json::json!({"sink": sink, "source": "location.hash", "search": "parked", "attackerRoute": "tried", "tried": tried,
                               "resumed": 0, "reached": reached, "turns": 4, "payloads": ["<x>"],
                               "sourceEncodes": "C0 control", "delivery": "url-fragment", "deliveryPrefix": "#"})
        };
        let fired =
            serde_json::json!({"sink": "innerHTML", "source": "location.search", "poc": "<img>"});
        let searches = |s: &RecordStore| -> Vec<(String, Vec<(u64, u64)>)> {
            let mut rows: Vec<_> = s
                .feed()
                .rows()
                .map(|r| match r {
                    Row::Parked(p) => (
                        p.search.sink.clone(),
                        p.searches.iter().map(|x| (x.tried, x.reached)).collect(),
                    ),
                    other => panic!("{other:?}"),
                })
                .collect();
            rows.sort();
            rows
        };
        let list = serde_json::json!([parked("innerHTML", 3, 0), fired, parked("eval", 1, 0)]);
        assert!(s.parked(&mut one, &list).is_empty());
        assert!(
            s.parked(&mut two, &serde_json::json!([parked("innerHTML", 2, 1)]))
                .is_empty()
        );
        assert_eq!(
            searches(&s),
            [
                ("eval".to_owned(), vec![(1, 0)]),
                ("innerHTML".to_owned(), vec![(3, 0), (2, 1)]),
            ]
        );
        let Some(Row::Parked(p)) = s.feed().rows().find(|r| matches!(r, Row::Parked(_))) else {
            panic!("a parked row stands");
        };
        assert_eq!(p.class, RecordClass::SinkFinding);
        assert_eq!(p.searches[0].delivery.prefix.as_deref(), Some("#"));
        let rev = s.feed().revision();
        assert!(s.parked(&mut one, &list).is_empty());
        assert_eq!(s.feed().revision(), rev, "a re-stated search is no change");
        // A count below the last and a search stated twice are refused; the eval search left `one`.
        let again = serde_json::json!([parked("innerHTML", 2, 0), parked("innerHTML", 4, 0)]);
        assert_eq!(s.parked(&mut one, &again).len(), 2);
        assert_eq!(
            searches(&s),
            [("innerHTML".to_owned(), vec![(3, 0), (2, 1)])]
        );
        // An entry naming no search leaves every search standing.
        assert_eq!(
            s.parked(&mut two, &serde_json::json!([{"search": "parked"}]))
                .len(),
            1
        );
        assert_eq!(s.parked(&mut two, &serde_json::json!({})).len(), 1);
        assert_eq!(searches(&s).len(), 1);
        let finding = serde_json::json!({"identity": "finding 0123456789abcdef0123456789abcdef",
                                         "sink": "innerHTML", "source": "location.hash",
                                         "poc": "<img src=x>", "firesOn": "script-run", "searched": 3,
                                         "attack": [], "recipeDigest": "ab", "recipe": "00",
                                         "inputClass": []});
        assert!(
            s.records(&mut one, &format!("{FINDING_SPELLING}\n{finding}\n"))
                .is_empty()
        );
        assert!(
            s.parked(&mut two, &serde_json::json!([parked("innerHTML", 5, 1)]))
                .is_empty()
        );
        assert!(
            !s.feed().rows().any(|r| matches!(r, Row::Parked(_))),
            "a solved search stands in no parked row"
        );
    }
}
