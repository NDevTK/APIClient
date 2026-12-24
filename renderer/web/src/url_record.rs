//! URL §4.1 URL representation in the heap: an address in the texts it is serialized of, each of which may have units from
//! outside, and the parser of `url` over texts that have some.

use renderer_heap::{Mem, Ref, Value, record};
use renderer_js::machine::{A, B, Machine, Next, OWN, Step};
use renderer_js::measure::{self, Negative};
use renderer_js::need;
use renderer_js::object::tag;
use renderer_js::pattern;
use renderer_js::reads;
use renderer_js::store::Store;
use renderer_js::text;
use renderer_js::unknown::{self, Question, as_unknown};
use url::percent::{self, EncodeSet};
use url::{Front, Url};

use crate::member::web;

record! {
    /// An address. Its texts are known ones or unknowns, so that what a path was asked of one it is not asked again.
    pub struct Address = 70 {
        /// Whether its path is opaque.
        opaque: u16,
        /// The places in `front`: see `Front`.
        scheme: u32,
        username: u32,
        host: u32,
        host_end: u32,
        gap: u32,
        /// What stands before the path. It is always known.
        front: Value,
        path: Value,
        /// Null where there is none.
        query: Value,
        fragment: Value,
        /// The whole, or a hole until it is asked for.
        href: Value,
    }
}

pub fn value(r: Ref<Address>) -> Value {
    Value::handle::<{ tag::STATE }, _>(r)
}

pub fn at(v: Value) -> Option<Ref<Address>> {
    v.as_handle::<{ tag::STATE }, _>()
}

/// The text a value is, one of an unknown with what says where its units come from.
pub fn text_of(store: &Store, mem: &mut Mem, v: Value) -> Value {
    if let Some(v) = unknown::known(mem, v) {
        return v;
    }
    let example = unknown::example(mem, v).expect("a text from outside has an example");
    match text::has_parts(store, mem, example) {
        true => example,
        false => {
            let of = as_unknown(v).expect("the path does not know it");
            text::part(store, mem, of, example)
        }
    }
}

pub fn is_known(mem: &Mem, v: Value) -> bool {
    unknown::known(mem, v).is_some()
}

/// The characters of a text, or of an unknown's example.
pub fn string(store: &Store, mem: &Mem, v: Value) -> String {
    let v = unknown::example(mem, v).expect("a text from outside has an example");
    text::whole(store, mem, v).to_string()
}

/// The answer to a question, or the question for the path.
pub fn answer(s: &Step<'_, '_>, question: Question) -> Result<bool, Next> {
    let fixed = unknown::fixed(s.interpreter.store, s.mem, question);
    fixed.ok_or(Next::Ask(question))
}

/// An unknown made of `of`, whose example is `text`.
///
/// Residual: a text that has to be encoded is known by its example alone, and so is what is read of it later. The diff that gives
/// the solver the percent-encoding of a unit says it of every text; until then no attack is found that goes through an address
/// and needs a character that is encoded there.
pub fn remade(mem: &mut Mem, of: Value, text: &str) -> Value {
    let example = text::of_str(mem, text);
    unknown::derived(mem, &[of], example)
}

/// A part of an address or of a form, as the characters that stay as they are in it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Query,
    Fragment,
    Form,
}

const PARTS: [Part; 3] = [Part::Query, Part::Fragment, Part::Form];

/// The ASCII characters that a percent-encode set leaves but these, as in a class of a pattern.
fn kept(set: EncodeSet, except: &[u8]) -> String {
    let stay = (0x21..0x7F).filter(|byte| !set.has(*byte) && !except.contains(byte));
    stay.map(|byte| format!("\\x{byte:02x}")).collect()
}

/// The pattern of the segments of a path none of which is a dot or two or has an escape that spells a dot. With `begins` the first
/// is not empty and is no scheme.
fn segments(begins: bool) -> String {
    let escape = "%(?:[013-9a-fA-F][\\da-fA-F]|2[\\da-dfA-DF])";
    let segment = |except| {
        let kept = kept(percent::PATH, except);
        format!("\\.*(?:[{kept}]|{escape})(?:[{kept}.]|{escape})*")
    };
    let any = segment(b"/\\.%");
    let first = match begins {
        true => segment(b"/\\.%:"),
        false => format!("(?:{any})?"),
    };
    format!("{first}(?:\\/(?:{any})?)*")
}

/// The pattern of the paths that the parser leaves as they are behind a directory.
pub fn path_stays() -> String {
    format!("^{}$", segments(false))
}

impl Part {
    fn set(self) -> EncodeSet {
        match self {
            Part::Query => percent::SPECIAL_QUERY,
            Part::Fragment => percent::FRAGMENT,
            Part::Form => percent::FORM,
        }
    }

    /// The pattern of the texts that are the same behind the parser as before it.
    fn units(self) -> String {
        format!("[{}]*", kept(self.set(), b""))
    }

    fn encoded(self, text: &str) -> String {
        let mut out = String::new();
        match self {
            Part::Form => {
                for (i, word) in text.split(' ').enumerate() {
                    out.push_str(if i > 0 { "+" } else { "" });
                    percent::encode_all(word, self.set(), &mut out);
                }
            }
            _ => {
                let text: String = text.chars().filter(|c| !is_dropped(*c)).collect();
                percent::encode_all(&text, self.set(), &mut out);
            }
        }
        out
    }
}

/// What the parser takes out of an address: an ASCII tab or newline.
fn is_dropped(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r')
}

/// Percent-encodes the text in `A`, or the unknown's, as the part numbered so in `B`.
pub fn encode(s: &mut Step<'_, '_>) -> Next {
    let v = s.at(A);
    let part = PARTS[s.number(B) as usize];
    let encoded = part.encoded(&string(s.interpreter.store, s.mem, v));
    s.work.charge(encoded.len() as u64);
    if is_known(s.mem, v) {
        return Next::Return(text::of_str(s.mem, &encoded));
    }
    let stays = pattern::ready(s.interpreter.store, &format!("^{}$", part.units()), "");
    match need!(answer(s, Question::Match(stays, v, 0))) {
        true => Next::Return(v),
        false => Next::Return(remade(s.mem, v, &encoded)),
    }
}

/// The machine that encodes, and what it is given.
pub fn encodes(store: &Store, v: Value, part: Part) -> (Machine, [Value; 2]) {
    (web(store).encode, [v, Value::int(part as i32)])
}

fn write_front(mem: &mut Mem, r: Ref<Address>, front: Front<'_>) {
    let text = text::of_str(mem, front.text);
    let new = mem.edit(r);
    (new.scheme, new.username) = (front.scheme, front.username);
    (new.host, new.host_end) = (front.host, front.host_end);
    new.front = text;
}

/// A new address of known texts.
pub fn of_url(mem: &mut Mem, url: &Url) -> Ref<Address> {
    let (r, _) = mem.make::<Address>(0);
    for part in [
        Written::Front,
        Written::Path,
        Written::Query,
        Written::Fragment,
    ] {
        write(mem, r, url, part);
    }
    r
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Written {
    Front,
    Path,
    Query,
    Fragment,
}

/// Takes over a part of a known address.
pub fn write(mem: &mut Mem, r: Ref<Address>, url: &Url, part: Written) {
    let mut of = |part: Option<&str>| match part {
        Some(part) => text::of_str(mem, part),
        None => Value::NULL,
    };
    match part {
        Written::Front => write_front(mem, r, url.front()),
        Written::Path => {
            let path = of(Some(url.path()));
            mem.edit(r).opaque = url.has_opaque_path().into();
            mem.edit(r).path = path;
        }
        Written::Query => {
            let query = of(url.query());
            mem.edit(r).query = query;
        }
        Written::Fragment => {
            let fragment = of(url.fragment());
            mem.edit(r).fragment = fragment;
        }
    }
    mem.edit(r).href = Value::HOLE;
}

/// Gives it a query or a fragment that is encoded, or null for none, or a path.
pub fn put(mem: &mut Mem, r: Ref<Address>, part: Written, v: Value) {
    let new = mem.edit(r);
    match part {
        Written::Front => unreachable!("it is always known"),
        Written::Path => new.path = v,
        Written::Query => new.query = v,
        Written::Fragment => new.fragment = v,
    }
    new.href = Value::HOLE;
}

/// Reads something of what stands before the path.
pub fn front<T>(store: &Store, mem: &Mem, r: Ref<Address>, read: impl FnOnce(Front<'_>) -> T) -> T {
    let of = mem.get(r);
    read(Front {
        text: &string(store, mem, of.front),
        scheme: of.scheme,
        username: of.username,
        host: of.host,
        host_end: of.host_end,
    })
}

pub fn path(mem: &Mem, r: Ref<Address>) -> Value {
    mem.get(r).path
}

pub fn has_opaque_path(mem: &Mem, r: Ref<Address>) -> bool {
    mem.get(r).opaque != 0
}

/// The query, or null.
pub fn query(mem: &Mem, r: Ref<Address>) -> Value {
    mem.get(r).query
}

/// The fragment, or null.
pub fn fragment(mem: &Mem, r: Ref<Address>) -> Value {
    mem.get(r).fragment
}

/// The address with the examples of what is from outside.
pub fn url(store: &Store, mem: &Mem, r: Ref<Address>) -> Url {
    let of = mem.get(r);
    let some = |v: Value| (v != Value::NULL).then(|| string(store, mem, v));
    let (query, fragment) = (some(of.query), some(of.fragment));
    let path = string(store, mem, of.path);
    front(store, mem, r, |front| {
        Url::of_parts(
            front,
            &path,
            of.opaque != 0,
            query.as_deref(),
            fragment.as_deref(),
        )
    })
}

/// URL §4.5 URL serializing.
pub fn href(s: &mut Step<'_, '_>, r: Ref<Address>) -> Result<Value, Next> {
    let store = s.interpreter.store;
    let of = s.mem.get(r);
    if of.href != Value::HOLE {
        return Ok(of.href);
    }
    let (front, path, opaque) = (of.front, of.path, of.opaque != 0);
    let is_dotted = !opaque
        && text::len(store, s.mem, front) == of.scheme
        && string(store, s.mem, path).starts_with("//");
    let parts = [("?", of.query), ("#", of.fragment)];
    let mut out = front;
    if is_dotted {
        let dot = Value::name(store.name("/.").0);
        out = s.join(out, dot)?;
    }
    let path = text_of(store, s.mem, path);
    out = s.join(out, path)?;
    for (mark, part) in parts {
        if part != Value::NULL {
            out = s.join(out, Value::name(store.name(mark).0))?;
            let part = text_of(store, s.mem, part);
            out = s.join(out, part)?;
        }
    }
    let href = unknown::whole(store, s.mem, out);
    s.mem.edit(r).href = href;
    Ok(href)
}

/// Where the first unit from outside stands in an address.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Region {
    /// Behind the last known directory of the path.
    Path = 0,
    /// The same, where nothing stands before it.
    Relative = 1,
    Query = 2,
    Fragment = 3,
}

const REGIONS: [Region; 4] = [
    Region::Path,
    Region::Relative,
    Region::Query,
    Region::Fragment,
];

impl Region {
    /// The pattern of the texts there that the parser leaves as they are.
    fn stays(self) -> String {
        let (query, fragment) = (
            Part::Query.units(),
            format!("(?:#{})?", Part::Fragment.units()),
        );
        match self {
            Region::Path => format!("^{}(?:\\?{query})?{fragment}$", segments(false)),
            Region::Relative => format!("^{}(?:\\?{query})?{fragment}$", segments(true)),
            Region::Query => format!("^{query}{fragment}$"),
            Region::Fragment => format!("^{}$", Part::Fragment.units()),
        }
    }
}

/// The address in the text in `A`, seen from the one whose text or `Address` is in `B`, a hole for none: URL §4.4 "URL parser".
/// The result is an `Address`, or undefined where there is none, or null where the base has none.
///
/// What is from outside may lie in the path, the query and the fragment. The path is asked whether the parser leaves all of it as
/// it is, and then where the query and the fragment begin; a text that the parser changes is known by its example alone.
///
/// Residual: a known address is parsed in one step, which is charged for its length. The diff that keeps a `url::parser::Parser`
/// over a rest gives it many; until then a `data:` address of megabytes holds its instance for one long step.
pub fn parse(s: &mut Step<'_, '_>) -> Next {
    const BASE: usize = OWN;
    const PLACE: usize = OWN + 1;
    /// What stands behind the place where the first unit from outside may be, and which region that is.
    const LEFT: usize = OWN + 2;
    const REGION: usize = OWN + 3;
    /// The new address.
    const MADE: usize = OWN + 4;
    let store = s.interpreter.store;
    let mark = |mark: &str| Value::name(store.name(mark).0);
    match s.stage() {
        0 => {
            let base = s.at(B);
            if base == Value::HOLE || at(base).is_some() {
                return s.give(BASE, base, 1);
            }
            s.run(web(store).parse_address, [base, Value::HOLE], BASE, 1)
        }
        1 => {
            if s.at(BASE) == Value::UNDEFINED {
                return Next::Return(Value::NULL);
            }
            let (whole, base) = (s.at(A), at(s.at(BASE)));
            let whole = unknown::whole(store, s.mem, whole);
            s.set(A, whole);
            if is_known(s.mem, whole) {
                let whole = string(store, s.mem, whole);
                s.work.charge(whole.len() as u64);
                let made = need!(of_known(s, &whole, base));
                return Next::Return(made.map_or(Value::UNDEFINED, value));
            }
            let (region, made, left) = match need!(before(s, whole, base)) {
                Some(parts) => parts,
                None => return Next::Return(Value::UNDEFINED),
            };
            s.set(MADE, value(made));
            s.set(LEFT, left);
            s.give(REGION, Value::int(region as i32), 2)
        }
        2 => {
            let left = s.at(LEFT);
            let region = REGIONS[s.number(REGION) as usize];
            let pattern = pattern::ready(store, &region.stays(), "");
            if need!(answer(s, Question::Match(pattern, left, 0))) {
                return s.to(3);
            }
            if region == Region::Relative {
                return Next::Gap(NO_HOST);
            }
            let (whole, base) = (s.at(A), at(s.at(BASE)));
            let example = string(store, s.mem, whole);
            let Some(made) = need!(of_known(s, &example, base)) else {
                return Next::Return(Value::UNDEFINED);
            };
            for (part, v) in from_outside(s, whole, made) {
                let v = string(store, s.mem, v);
                let v = remade(s.mem, whole, &v);
                put(s.mem, made, part, v);
            }
            Next::Return(value(made))
        }
        3 => {
            let (left, made) = (s.at(LEFT), at(s.at(MADE)).expect("made before"));
            let region = REGIONS[s.number(REGION) as usize];
            if region != Region::Fragment
                && let Some([before, fragment]) = need!(reads::parted(s, left, mark("#"), PLACE))
            {
                put(s.mem, made, Written::Fragment, fragment);
                s.set(LEFT, before);
            }
            s.to(4)
        }
        _ => {
            let (mut left, made) = (s.at(LEFT), at(s.at(MADE)).expect("made before"));
            match REGIONS[s.number(REGION) as usize] {
                Region::Fragment => put(s.mem, made, Written::Fragment, left),
                Region::Query => put(s.mem, made, Written::Query, left),
                Region::Path | Region::Relative => {
                    if let Some([before, query]) = need!(reads::parted(s, left, mark("?"), PLACE)) {
                        put(s.mem, made, Written::Query, query);
                        left = before;
                    }
                    let (above, left) = (path(s.mem, made), text_of(store, s.mem, left));
                    let path = need!(s.join(above, left));
                    let path = unknown::whole(store, s.mem, path);
                    put(s.mem, made, Written::Path, path);
                }
            }
            Next::Return(value(made))
        }
    }
}

const NO_HOST: &str = "an address whose scheme or host is an unknown";

/// The address of a known text. What it takes from the base as it is stays an unknown.
fn of_known(
    s: &mut Step<'_, '_>,
    text: &str,
    base: Option<Ref<Address>>,
) -> Result<Option<Ref<Address>>, Next> {
    let store = s.interpreter.store;
    let from = base.map(|base| url(store, s.mem, base));
    let Some(url) = Url::parse(text, from.as_ref()) else {
        return Ok(None);
    };
    let made = of_url(s.mem, &url);
    let (Some(base), Some(from)) = (base, from) else {
        return Ok(Some(made));
    };
    let input = text;
    let text = text.trim_matches(|c| c <= ' ').replace(is_dropped, "");
    let takes = |other: &dyn Fn(&mut Url)| {
        let mut from = from.clone();
        other(&mut from);
        Url::parse(input, Some(&from)).as_ref() != Some(&url)
    };
    let (path, query) = (path(s.mem, base), query(s.mem, base));
    if !is_known(s.mem, path) {
        if text.is_empty() || text.starts_with(['?', '#']) {
            put(s.mem, made, Written::Path, path);
        } else if takes(&|from| from.set_pathname("/a/b/c/d")) {
            return Err(Next::Gap("an address beside one whose path is an unknown"));
        }
    }
    if !is_known(s.mem, query) && (text.is_empty() || text.starts_with('#')) {
        put(s.mem, made, Written::Query, query);
    }
    Ok(Some(made))
}

/// Takes the text from outside apart before the first unit that is from outside: which region that stands in, the address of what
/// is before it, and the rest. None where the parser fails.
#[allow(clippy::type_complexity)]
fn before(
    s: &mut Step<'_, '_>,
    v: Value,
    base: Option<Ref<Address>>,
) -> Result<Option<(Region, Ref<Address>, Value)>, Next> {
    let store = s.interpreter.store;
    let whole = text_of(store, s.mem, v);
    let units = text::units(store, s.mem, whole);
    let runs = text::runs(store, s.mem, whole, 0, units.len() as u32);
    // What was cut off before the first of them is known.
    let first = runs.first().map_or(units.len(), |run| run.at as usize);
    let place = |mark: u8| units[..first].iter().position(|unit| *unit == mark.into());
    let known = |to: usize| String::from_utf16_lossy(&units[..to]);
    let (region, made, from) = match (place(b'#'), place(b'?')) {
        (Some(at), _) => (Region::Fragment, of_known(s, &known(at), base)?, at + 1),
        (None, Some(at)) => (Region::Query, of_known(s, &known(at), base)?, at + 1),
        (None, None) => {
            let slash = units[..first].iter().rposition(|unit| *unit == b'/'.into());
            let from = slash.map_or(0, |at| at + 1);
            let region = match from {
                0 => Region::Relative,
                _ => Region::Path,
            };
            (region, Some(directory(s, &known(from), base)?), from)
        }
    };
    let Some(made) = made else {
        return Ok(None);
    };
    if region == Region::Query {
        put(s.mem, made, Written::Query, Value::NULL);
    }
    let places = [Value::int(from as i32), Value::double(f64::INFINITY)];
    let left = measure::cut(store, s.mem, v, places, Negative::FromEnd);
    Ok(Some((region, made, left)))
}

/// The address of a directory, in which whatever comes behind the text lies, if two names do.
fn directory(
    s: &mut Step<'_, '_>,
    text: &str,
    base: Option<Ref<Address>>,
) -> Result<Ref<Address>, Next> {
    let store = s.interpreter.store;
    if text.is_empty() && base.is_none_or(|base| !is_known(s.mem, path(s.mem, base))) {
        return Err(Next::Gap(NO_HOST));
    }
    let base = base.map(|base| url(store, s.mem, base));
    let with = |last: &str| {
        let mut url = Url::parse(&format!("{text}{last}"), base.as_ref())?;
        let above = url.path().strip_suffix(last)?.to_string();
        if !above.ends_with('/') {
            return None;
        }
        url.set_pathname(&above);
        Some(url)
    };
    let url = with("x").filter(|url| with("yy").as_ref() == Some(url));
    Ok(of_url(s.mem, &url.ok_or(Next::Gap(NO_HOST))?))
}

/// The parts of the address of an unknown's example that have units from outside.
fn from_outside(s: &Step<'_, '_>, v: Value, made: Ref<Address>) -> Vec<(Written, Value)> {
    let store = s.interpreter.store;
    let example = unknown::example(s.mem, v).expect("a text from outside has an example");
    let units = text::units(store, s.mem, example);
    let place = |mark: u8, to: usize| units[..to].iter().position(|unit| *unit == mark.into());
    let hash = place(b'#', units.len()).unwrap_or(units.len());
    let query = place(b'?', hash).unwrap_or(hash);
    // An example that says nothing of its units may have any from outside.
    let is_outside = |from: usize, to: usize| {
        !text::has_parts(store, s.mem, example)
            || !text::runs(store, s.mem, example, from as u32, (to - from) as u32).is_empty()
    };
    let parts = [
        (Written::Path, path(s.mem, made), is_outside(0, query)),
        (
            Written::Query,
            self::query(s.mem, made),
            is_outside(query, hash),
        ),
        (
            Written::Fragment,
            fragment(s.mem, made),
            is_outside(hash, units.len()),
        ),
    ];
    let parts = parts
        .into_iter()
        .filter(|part| part.2 && part.1 != Value::NULL);
    parts.map(|(part, v, _)| (part, v)).collect()
}
