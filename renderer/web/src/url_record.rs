//! URL §4.1 URL representation in the heap: an address in the texts it is serialized of, each of which may have units from
//! outside, and the parser of `url` over texts that have some.

use encoding::Encoding;
use renderer_content::code::Compare;
use renderer_heap::{Mem, Ref, Value, record};
use renderer_js::machine::{A, B, C, Machine, Next, OWN, Step};
use renderer_js::measure::{self, Negative};
use renderer_js::need;
use renderer_js::object::tag;
use renderer_js::origin::{ALL, Cutting, Split};
use renderer_js::pattern;
use renderer_js::reads;
use renderer_js::spot::Sort;
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_js::unknown::{self, Question, as_unknown};
use url::percent::{self, EncodeSet};
use url::{Front, Url};

use crate::member::web;
use crate::window;

record! {
    /// An address. Its texts are known ones or unknowns, so that what a path was asked of one it is not asked again.
    pub struct Address = 70 {
        /// Whether its path is opaque.
        opaque: u16,
        /// The places in the text of `front`, or in the example of one from outside: see `Front`.
        scheme: u32,
        username: u32,
        host: u32,
        host_end: u32,
        gap: u32,
        /// What stands before the path.
        front: Value,
        /// Of one from outside, its scheme and its host where the parser leaves both as they are, else a hole each.
        its_scheme: Value,
        its_host: Value,
        path: Value,
        /// With its `?`, or an empty text where there is none.
        query: Value,
        /// With its `#`, or an empty text.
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

/// An unknown made of these, whose example is `text`.
///
/// Residual: a text that has to be encoded is known by its example alone, and so is what is read of it later. The diff that gives
/// the solver the percent-encoding of a unit says it of every text; until then no attack is found that goes through an address
/// and needs a character that is encoded there.
pub fn remade(mem: &mut Mem, of: &[Value], text: &str) -> Value {
    let example = text::of_str(mem, text);
    let v = unknown::derived(mem, of, example);
    unknown::always(mem, v, Sort::Text);
    v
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
        format!("(?:\\.{{3,}}|\\.*(?:[{kept}]|{escape})(?:[{kept}.]|{escape})*)")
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
        false => Next::Return(remade(s.mem, &[v], &encoded)),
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
    (new.front, new.its_scheme, new.its_host) = (text, Value::HOLE, Value::HOLE);
}

/// Another address with the same texts.
fn copy(mem: &mut Mem, r: Ref<Address>) -> Ref<Address> {
    let of = mem.get(r);
    let (opaque, scheme, username) = (of.opaque, of.scheme, of.username);
    let (host, host_end) = (of.host, of.host_end);
    let texts = [of.front, of.path, of.query, of.fragment, of.href];
    let parts = [of.its_scheme, of.its_host];
    let (new, to) = mem.make::<Address>(0);
    (to.opaque, to.scheme, to.username) = (opaque, scheme, username);
    (to.host, to.host_end) = (host, host_end);
    [to.front, to.path, to.query, to.fragment, to.href] = texts;
    [to.its_scheme, to.its_host] = parts;
    new
}

/// Whether the text is this address, written whole.
pub fn is(mem: &Mem, r: Ref<Address>, whole: Value) -> bool {
    mem.get(r).href == whole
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
    let mut marked = |mark: char, part: Option<&str>| {
        let part = part.map_or(String::new(), |part| format!("{mark}{part}"));
        text::of_str(mem, &part)
    };
    match part {
        Written::Front => write_front(mem, r, url.front()),
        Written::Path => {
            let path = text::of_str(mem, url.path());
            mem.edit(r).opaque = url.has_opaque_path().into();
            mem.edit(r).path = path;
        }
        Written::Query => {
            let query = marked('?', url.query());
            mem.edit(r).query = query;
        }
        Written::Fragment => {
            let fragment = marked('#', url.fragment());
            mem.edit(r).fragment = fragment;
        }
    }
    mem.edit(r).href = Value::HOLE;
}

/// Gives it what stands before the path, a path, or a query or a fragment with its mark, each encoded.
pub fn put(mem: &mut Mem, r: Ref<Address>, part: Written, v: Value) {
    let new = mem.edit(r);
    match part {
        // The places in it are those that it had: they are written with the text that is its example.
        Written::Front => new.front = v,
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

/// A part of what stands before the path.
///
/// Residual: the parts of one from outside that has a user or a port, or that the parser changes, are known by its example alone. The diff
/// that parts it at their marks asks the path for them; until then no text is found for a comparison of its `port`.
pub fn part_of_front(
    store: &Store,
    mem: &mut Mem,
    r: Ref<Address>,
    read: for<'a> fn(Front<'a>) -> &'a str,
) -> Value {
    let [from, len] = front(store, mem, r, |front| {
        let part = read(front);
        [
            part.as_ptr() as usize - front.text.as_ptr() as usize,
            part.len(),
        ]
        .map(|at| at as u32)
    });
    let of = mem.get(r);
    let (whole, scheme, host) = (of.front, of.its_scheme, of.its_host);
    if scheme != Value::HOLE && len > 0 {
        // It has no user and no port.
        return if from == 0 { scheme } else { host };
    }
    let whole = text_of(store, mem, whole);
    let part = text::cut(store, mem, whole, from, len);
    unknown::whole(store, mem, part)
}

/// URL §4.7 "origin", serialized.
pub fn origin(store: &Store, mem: &mut Mem, r: Ref<Address>) -> Value {
    let of = mem.get(r).front;
    let origin = url(store, mem, r).origin().to_string();
    match is_known(mem, of) {
        true => text::of_str(mem, &origin),
        false if string(store, mem, of) == origin => of,
        false => remade(mem, &[of], &origin),
    }
}

pub fn path(mem: &Mem, r: Ref<Address>) -> Value {
    mem.get(r).path
}

pub fn has_opaque_path(mem: &Mem, r: Ref<Address>) -> bool {
    mem.get(r).opaque != 0
}

/// The query with its mark, or an empty text.
pub fn query(mem: &Mem, r: Ref<Address>) -> Value {
    mem.get(r).query
}

/// The fragment with its mark, or an empty text.
pub fn fragment(mem: &Mem, r: Ref<Address>) -> Value {
    mem.get(r).fragment
}

/// The address with the examples of what is from outside.
pub fn url(store: &Store, mem: &Mem, r: Ref<Address>) -> Url {
    let of = mem.get(r);
    let [query, fragment] = [of.query, of.fragment].map(|v| string(store, mem, v));
    let part = |text: &'_ str| text.get(1..).map(str::to_owned);
    let (query, fragment) = (part(&query), part(&fragment));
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
    let (front, opaque) = (of.front, of.opaque != 0);
    let is_dotted = !opaque
        && string(store, s.mem, front).len() == of.scheme as usize
        && string(store, s.mem, of.path).starts_with("//");
    let parts = [of.path, of.query, of.fragment];
    let mut out = text_of(store, s.mem, front);
    if is_dotted {
        let dot = Value::name(store.name("/.").0);
        out = s.join(out, dot)?;
    }
    for part in parts {
        let part = text_of(store, s.mem, part);
        out = s.join(out, part)?;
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
    /// Behind the host or the port, which end there if this begins so.
    Host = 4,
}

const REGIONS: [Region; 5] = [
    Region::Path,
    Region::Relative,
    Region::Query,
    Region::Fragment,
    Region::Host,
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
            Region::Query => format!("^\\?{query}{fragment}$"),
            Region::Fragment => format!("^#{}$", Part::Fragment.units()),
            Region::Host => unreachable!("it is a path once the host has ended"),
        }
    }
}

/// The address in the text in `A`, seen from the one whose text or `Address` is in `B`, a hole for none: URL §4.4 "URL parser".
/// The result is an `Address`, or undefined where there is none, or null where the base has none. A query is written in the encoding of
/// the number in `C`, or in UTF-8.
///
/// What is from outside may lie anywhere in it. What follows a host is asked whether it ends it, the path whether the parser leaves all
/// of it as it is, and then where the query and the fragment begin; a text that may say its scheme or its host is asked whether it does,
/// and then whether the parser leaves those as they are. What the parser changes is known by its example alone.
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
            if let Some(known) = window::address_with(s, whole) {
                return Next::Return(value(copy(s.mem, known)));
            }
            if is_known(s.mem, whole) {
                let whole = string(store, s.mem, whole);
                s.work.charge(whole.len() as u64);
                let made = need!(of_known(s, &whole, base));
                return Next::Return(made.map_or(Value::UNDEFINED, value));
            }
            let (region, made, left) = match need!(before(s, whole, base)) {
                Before::Known(region, made, left) => (region, made, left),
                Before::Fails => return Next::Return(Value::UNDEFINED),
                Before::HasNoHost => return s.to(5),
            };
            s.set(MADE, value(made));
            s.set(LEFT, left);
            s.give(REGION, Value::int(region as i32), 2)
        }
        2 => {
            let left = s.at(LEFT);
            let mut region = REGIONS[s.number(REGION) as usize];
            if region == Region::Host {
                let begins = |s: &Step<'_, '_>, v: Value, with: &str| {
                    let pattern = pattern::ready(store, with, "");
                    answer(s, Question::Match(pattern, v, 0))
                };
                let first = first_of(store, s.mem, left);
                let has_path = match need!(begins(s, first, "^[\\/\\\\]")) {
                    false if first != left => need!(begins(s, left, "^[\\/\\\\]")),
                    has_path => has_path,
                };
                if !has_path {
                    if !need!(begins(s, left, "^(?:[?#]|$)")) {
                        return s.to(6);
                    }
                    let made = at(s.at(MADE)).expect("made before");
                    put(s.mem, made, Written::Path, mark("/"));
                }
                region = Region::Path;
                s.set(REGION, Value::int(region as i32));
            }
            let pattern = pattern::ready(store, &region.stays(), "");
            if need!(answer(s, Question::Match(pattern, left, 0))) {
                let of_path = matches!(region, Region::Path | Region::Relative);
                let made = at(s.at(MADE)).expect("made before");
                // Its directory may be one of an unknown path: then only the example says what is made of the two.
                return match of_path && !is_known(s.mem, path(s.mem, made)) {
                    true => by_example(s, BASE),
                    false => s.to(3),
                };
            }
            match region {
                Region::Relative => s.to(5),
                _ => by_example(s, BASE),
            }
        }
        3 => {
            let (left, made) = (s.at(LEFT), at(s.at(MADE)).expect("made before"));
            let region = REGIONS[s.number(REGION) as usize];
            if region != Region::Fragment
                && let Some([before, fragment]) =
                    need!(reads::parted_before(s, left, mark("#"), PLACE))
            {
                put(s.mem, made, Written::Fragment, fragment);
                s.set(LEFT, before);
            }
            s.to(4)
        }
        // Whether the text says its own scheme or host, or has them of the base.
        5 => {
            let (whole, base) = (s.at(A), at(s.at(BASE)));
            let begins = if base.is_none() { HAS_SCHEME } else { HAS_HOST };
            let begins = pattern::ready(store, begins, "");
            if need!(answer(s, Question::Match(begins, whole, 0))) {
                return s.to(6);
            }
            match base {
                None => Next::Return(Value::UNDEFINED),
                Some(base) if has_opaque_path(s.mem, base) => s.to(6),
                Some(_) => by_example(s, BASE),
            }
        }
        6 => {
            let stays = pattern::ready(store, FRONT_STAYS, "");
            if !need!(answer(s, Question::Match(stays, s.at(A), 0))) {
                return by_example(s, BASE);
            }
            s.to(7)
        }
        7 => {
            let whole = s.at(A);
            let example = string(store, s.mem, whole);
            let Some(url) = Url::parse(&example, None) else {
                return by_example(s, BASE);
            };
            let whole = text_of(store, s.mem, whole);
            // The places that the first three slashes make: before and behind each.
            let mut between = |from, to| {
                let split = Split {
                    unit: b'/'.into(),
                    from,
                    to,
                };
                let piece = text::cut_as(store, s.mem, whole, Cutting::Split(split));
                unknown::whole(store, s.mem, piece)
            };
            let [front, scheme, host] = [between(0, 5), between(0, 1), between(4, 5)];
            let rest = between(5, ALL);
            // A path that was told what its text is not goes on with that text: then only the example says what is made of it.
            if string(store, s.mem, front) != url.front().text {
                return by_example(s, BASE);
            }
            let made = of_url(s.mem, &url);
            put(s.mem, made, Written::Front, front);
            let new = s.mem.edit(made);
            (new.its_scheme, new.its_host) = (scheme, host);
            let empty = Value::name(Name::EMPTY.0);
            for part in [Written::Path, Written::Query, Written::Fragment] {
                put(s.mem, made, part, empty);
            }
            s.set(MADE, value(made));
            s.set(LEFT, rest);
            s.set(REGION, Value::int(Region::Path as i32));
            s.to(8)
        }
        // What the pattern leaves behind the host: a path, or nothing.
        8 => {
            let empty = Value::name(Name::EMPTY.0);
            let is_none = Question::Compare(Compare::StrictEqual, s.at(LEFT), empty);
            if !need!(answer(s, is_none)) {
                return s.to(2);
            }
            let made = at(s.at(MADE)).expect("made before");
            put(s.mem, made, Written::Path, mark("/"));
            Next::Return(value(made))
        }
        _ => {
            let (mut left, made) = (s.at(LEFT), at(s.at(MADE)).expect("made before"));
            match REGIONS[s.number(REGION) as usize] {
                Region::Fragment => put(s.mem, made, Written::Fragment, left),
                Region::Query => put(s.mem, made, Written::Query, left),
                Region::Path | Region::Relative | Region::Host => {
                    if let Some([before, query]) =
                        need!(reads::parted_before(s, left, mark("?"), PLACE))
                    {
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

/// The address of an unknown's example. The parts that have units from outside are known by it alone.
fn by_example(s: &mut Step<'_, '_>, base: usize) -> Next {
    let (whole, base) = (s.at(A), at(s.at(base)));
    let example = string(s.interpreter.store, s.mem, whole);
    let Some(made) = need!(of_known(s, &example, base)) else {
        return Next::Return(Value::UNDEFINED);
    };
    for (part, v) in from_outside(s, whole, made) {
        let text = string(s.interpreter.store, s.mem, v);
        let v = match is_known(s.mem, v) {
            true => remade(s.mem, &[whole], &text),
            false => remade(s.mem, &[whole, v], &text),
        };
        put(s.mem, made, part, v);
    }
    Next::Return(value(made))
}

/// The texts that begin with a scheme.
const HAS_SCHEME: &str = "^[\\x00- ]*[a-zA-Z][a-zA-Z\\d+\\-.\\t\\n\\r]*:";

/// The same, and those that begin as what an authority follows, which has the scheme of the base.
const HAS_HOST: &str =
    "^[\\x00- ]*(?:[a-zA-Z][a-zA-Z\\d+\\-.\\t\\n\\r]*:|[\\/\\\\][\\t\\n\\r]*[\\/\\\\])";

/// The texts whose scheme and host the parser leaves as they are, with no user and no port, which end at a slash or with the text.
const FRONT_STAYS: &str = "^(?:http|ws)s?:\\/\\/(?:[a-z0-9_\\-]+\\.)*[a-z][a-z0-9_\\-]*(?:\\/|$)";

/// What stands before the first unit from outside.
enum Before {
    /// Which region that unit stands in, the address of what is before it, and the rest of the text.
    Known(Region, Ref<Address>, Value),
    /// The parser fails there.
    Fails,
    /// It does not say what the host is.
    HasNoHost,
}

/// The address of a known text. What it takes from the base as it is stays an unknown.
fn of_known(
    s: &mut Step<'_, '_>,
    text: &str,
    base: Option<Ref<Address>>,
) -> Result<Option<Ref<Address>>, Next> {
    let store = s.interpreter.store;
    let encoding = Encoding::of_number(s.at(C).as_int().unwrap_or(0) as u8);
    let from = base.map(|base| url(store, s.mem, base));
    let Some(url) = Url::parse_in(text, from.as_ref(), encoding) else {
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
        Url::parse_in(input, Some(&from), encoding).as_ref() != Some(&url)
    };
    take_front(store, s.mem, made, base, &text);
    let (path, query) = (path(s.mem, base), query(s.mem, base));
    if !is_known(s.mem, path) {
        if text.is_empty() || text.starts_with(['?', '#']) {
            put(s.mem, made, Written::Path, path);
        } else if takes(&|from| from.set_pathname("/a/b/c/d")) {
            let path = remade(s.mem, &[path], url.path());
            put(s.mem, made, Written::Path, path);
        }
    }
    if !is_known(s.mem, query) && (text.is_empty() || text.starts_with('#')) {
        put(s.mem, made, Written::Query, query);
    }
    Ok(Some(made))
}

/// Gives the address of this text what stands before the path of the base, where that is from outside and the text says none of its own.
fn take_front(store: &Store, mem: &mut Mem, made: Ref<Address>, base: Ref<Address>, text: &str) {
    let of = mem.get(base).front;
    let has_host = text.starts_with("//") || Url::parse(text, None).is_some();
    let is_same = |mem: &Mem| string(store, mem, mem.get(made).front) == string(store, mem, of);
    if !is_known(mem, of) && !has_host && is_same(mem) {
        put(mem, made, Written::Front, of);
        let from = mem.get(base);
        let (scheme, host) = (from.its_scheme, from.its_host);
        let new = mem.edit(made);
        (new.its_scheme, new.its_host) = (scheme, host);
    }
}

/// Takes the text from outside apart before the first unit that is from outside.
fn before(s: &mut Step<'_, '_>, v: Value, base: Option<Ref<Address>>) -> Result<Before, Next> {
    let store = s.interpreter.store;
    let whole = text_of(store, s.mem, v);
    let units = text::units(store, s.mem, whole);
    let runs = text::runs(store, s.mem, whole, 0, units.len() as u32);
    // What was cut off before the first of them is known.
    let first = runs.first().map_or(units.len(), |run| run.at as usize);
    let place = |mark: u8| units[..first].iter().position(|unit| *unit == mark.into());
    let known = |to: usize| String::from_utf16_lossy(&units[..to]);
    let (region, made, from) = match (place(b'#'), place(b'?')) {
        (Some(at), _) => (Region::Fragment, of_known(s, &known(at), base)?, at),
        (None, Some(at)) => (Region::Query, of_known(s, &known(at), base)?, at),
        (None, None) => {
            let slash = units[..first].iter().rposition(|unit| *unit == b'/'.into());
            let from = slash.map_or(0, |at| at + 1);
            if let Some(host) = host(s, &known(first), base) {
                (Region::Host, Some(host), first)
            } else {
                let region = match from {
                    0 => Region::Relative,
                    _ => Region::Path,
                };
                let Some(made) = directory(s, &known(from), base) else {
                    return Ok(Before::HasNoHost);
                };
                (region, Some(made), from)
            }
        }
    };
    let Some(made) = made else {
        return Ok(Before::Fails);
    };
    let places = [Value::int(from as i32), Value::double(f64::INFINITY)];
    let left = measure::cut(store, s.mem, v, places, Negative::FromEnd);
    Ok(Before::Known(region, made, left))
}

/// The address without a path that this is, if it ends in a host or a port.
fn host(s: &mut Step<'_, '_>, text: &str, base: Option<Ref<Address>>) -> Option<Ref<Address>> {
    let behind = text.rfind("//")? + 2;
    if text.len() == behind || text[behind..].contains(['/', '\\']) {
        return None;
    }
    let of_base = base.map(|base| url(s.interpreter.store, s.mem, base));
    let url = Url::parse(&format!("{text}/"), of_base.as_ref()).filter(|url| url.path() == "/")?;
    let made = of_url(s.mem, &url);
    put(s.mem, made, Written::Path, Value::name(Name::EMPTY.0));
    Some(made)
}

/// The unknown whose units this begins with, if it has all of them from its first on: what it is asked is asked once on a path,
/// however many addresses are made of it.
fn first_of(store: &Store, mem: &Mem, v: Value) -> Value {
    let example = unknown::example(mem, v).expect("a text from outside has an example");
    let runs = text::runs(store, mem, example, 0, text::len(store, mem, example));
    match runs.first() {
        Some(run) if run.at == 0 && run.from == 0 && !run.made && run.len > 0 => {
            Value::handle::<{ tag::UNKNOWN }, _>(run.of)
        }
        _ => v,
    }
}

/// The address of a directory, in which whatever comes behind the text lies, if two names do.
fn directory(s: &mut Step<'_, '_>, text: &str, base: Option<Ref<Address>>) -> Option<Ref<Address>> {
    let store = s.interpreter.store;
    if text.is_empty() && base.is_none() {
        return None;
    }
    let of_base = base.map(|base| url(store, s.mem, base));
    let in_base = |last: &str, base: Option<&Url>| {
        let mut url = Url::parse(&format!("{text}{last}"), base)?;
        let above = url.path().strip_suffix(last)?.to_string();
        if !above.ends_with('/') {
            return None;
        }
        url.set_pathname(&above);
        Some(url)
    };
    let with = |last: &str| in_base(last, of_base.as_ref());
    let url = with("x").filter(|url| with("yy").as_ref() == Some(url))?;
    let made = of_url(s.mem, &url);
    if let (Some(base), Some(mut other)) = (base, of_base) {
        take_front(store, s.mem, made, base, text);
        let above = path(s.mem, base);
        other.set_pathname("/a/b/c/d");
        if !is_known(s.mem, above) && in_base("x", Some(&other)).as_ref() != Some(&url) {
            let path = remade(s.mem, &[above], url.path());
            put(s.mem, made, Written::Path, path);
        }
    }
    Some(made)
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
    // Up to what ends the host behind the slashes, or behind the scheme of one that has none.
    let is_any = |unit: &u16, of: &str| of.encode_utf16().any(|other| other == *unit);
    let slashes = units[..query]
        .windows(2)
        .position(|two| two == [b'/'.into(); 2]);
    let colon =
        place(b':', query).filter(|at| !units[..*at].iter().any(|unit| is_any(unit, "/\\")));
    let front = slashes.map_or(colon.unwrap_or(0), |at| {
        let host = units[at + 2..].iter();
        at + 2 + host.take_while(|unit| !is_any(unit, "/?#\\")).count()
    });
    let parts = [
        (Written::Front, s.mem.get(made).front, is_outside(0, front)),
        (Written::Path, path(s.mem, made), is_outside(front, query)),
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
    let parts = parts.into_iter().filter(|part| part.2);
    parts.map(|(part, v, _)| (part, v)).collect()
}
