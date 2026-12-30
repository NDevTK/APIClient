//! What a request's body is made of, read from its text: the members of JSON or the entries of a form, where a part of the text that no path had
//! stands for a whole value, a part of one, or a name. So nobody has to read a text with holes. Nothing here recurses, since the page chooses
//! how deep its values nest.

use crate::fact::{Asks, Held};
use crate::protobuf;
use crate::record::{Body, Entry, Kind, Node, Run, Runs, Value};
use crate::way::Way;
use renderer_js::spot::Sort;
use renderer_js::store::{Name, Store};
use std::cmp::Reverse;

/// A unit of the text, or a part without any, and the number of its run.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Bit {
    Is(char, usize),
    Hole(usize),
}

impl Bit {
    pub(crate) fn is(self) -> Option<char> {
        match self {
            Bit::Is(c, _) => Some(c),
            Bit::Hole(_) => None,
        }
    }
}

pub(crate) fn bits(runs: &Runs) -> Vec<Bit> {
    let of = |(i, run): (usize, &Run)| -> Vec<Bit> {
        match &run.text {
            // An empty one says where a source has nothing.
            Some(text) if !text.is_empty() || run.from.is_empty() => {
                text.chars().map(|c| Bit::Is(c, i)).collect()
            }
            _ => vec![Bit::Hole(i)],
        }
    };
    runs.iter().enumerate().flat_map(of).collect()
}

/// Puts the bits together to runs again.
pub(crate) struct Made<'r>(pub(crate) &'r Runs);

impl Made<'_> {
    pub(crate) fn of(&self, bits: &[Bit]) -> Runs {
        let mut all: Runs = Vec::new();
        let mut last = None;
        for bit in bits {
            let (Bit::Is(_, i) | Bit::Hole(i)) = *bit;
            // What the page wrote is one, whichever of its texts it was.
            let from = &self.0[i].from;
            let is_same = last.is_some_and(|last: usize| last == i || self.0[last].from == *from);
            let text = match bit {
                Bit::Hole(i) => self.0[*i].text.clone(),
                Bit::Is(c, _) => {
                    if let Some(text) = all
                        .last_mut()
                        .filter(|_| is_same)
                        .and_then(|of| of.text.as_mut())
                    {
                        text.push(*c);
                        last = Some(i);
                        continue;
                    }
                    Some(c.to_string())
                }
            };
            let from = from.clone();
            all.push(Run { text, from });
            last = Some(i);
        }
        all
    }
}

/// The structure that the text of this type has, or the text itself where none is read. `bytes`: the units are bytes, and of each run this is
/// the text that the path has, which is no value that anybody has where the run has none.
pub(crate) fn read(kind: String, mut runs: Runs, bytes: Option<&[Option<String>]>) -> Body {
    if let Some(texts) = bytes {
        if let Some(body) = protobuf::read(&kind, &runs, texts) {
            return body;
        }
        let units = bits(&runs);
        let Some(text) = protobuf::decoded(&units) else {
            let length = units.iter().filter(|bit| bit.is().is_some()).count() as u64;
            return Body::Bytes { length };
        };
        runs = Made(&runs).of(&text);
    }
    let essence = kind.split(';').next().unwrap_or_default();
    let essence = essence.trim().to_ascii_lowercase();
    let bits = bits(&runs);
    let is_json = essence == "application/json" || essence.ends_with("+json");
    if essence == "multipart/form-data" {
        let mark = kind.split("boundary=").nth(1);
        let entries = mark.and_then(|mark| parts(&bits, mark.trim_matches('"'), &Made(&runs)));
        if let Some(entries) = entries {
            return Body::Form { kind, entries };
        }
    } else if let Some(nodes) = json(&bits, &Made(&runs), is_json) {
        // A script that names no type, or that of a form, may send it all the same.
        let nodes = without_unnamed(nodes);
        return Body::Json { kind, nodes };
    } else if essence == "application/x-www-form-urlencoded" {
        let entries = fields(&bits, &Made(&runs));
        return Body::Form { kind, entries };
    }
    Body::Text { kind, runs }
}

/// A cursor over JSON text (RFC 8259 §2 JSON Grammar).
struct Json<'b> {
    bits: &'b [Bit],
    at: usize,
}

impl Json<'_> {
    fn peek(&mut self) -> Option<Bit> {
        let is_space = |bit: Bit| matches!(bit.is(), Some(' ' | '\t' | '\n' | '\r'));
        while self.bits.get(self.at).copied().is_some_and(is_space) {
            self.at += 1;
        }
        self.bits.get(self.at).copied()
    }

    fn take(&mut self, c: char) -> Option<()> {
        (self.peek()?.is()? == c).then(|| self.at += 1)
    }

    fn next(&mut self) -> Option<Bit> {
        let bit = self.bits.get(self.at).copied()?;
        self.at += 1;
        Some(bit)
    }

    fn hex4(&mut self) -> Option<u32> {
        let digit = |of: &mut Self| of.next()?.is()?.to_digit(16);
        (0..4).try_fold(0, |all, _| Some(all * 16 + digit(self)?))
    }

    /// RFC 8259 §7 Strings, behind the quote.
    fn string(&mut self) -> Option<Vec<Bit>> {
        let mut out = Vec::new();
        loop {
            let bit = self.next()?;
            let Bit::Is(c, i) = bit else {
                out.push(bit);
                continue;
            };
            let c = match c {
                '"' => return Some(out),
                '\\' => match self.next()?.is()? {
                    c @ ('"' | '\\' | '/') => c,
                    'b' => '\u{8}',
                    'f' => '\u{c}',
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    'u' => self.unit()?,
                    _ => return None,
                },
                c => c,
            };
            out.push(Bit::Is(c, i));
        }
    }

    /// A unit that is none by itself is what stands for one.
    fn unit(&mut self) -> Option<char> {
        let first = self.hex4()?;
        let at = self.at;
        if (0xD800..0xDC00).contains(&first)
            && let (Some(Bit::Is('\\', _)), Some(Bit::Is('u', _))) = (self.next(), self.next())
            && let Some(second @ 0xDC00..0xE000) = self.hex4()
        {
            return char::from_u32(0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00));
        }
        if (0xD800..0xDC00).contains(&first) {
            self.at = at;
        }
        Some(char::from_u32(first).unwrap_or(char::REPLACEMENT_CHARACTER))
    }

    /// A name or a value that is no container, and what of it: its kind, or none for one that is not known.
    fn leaf(&mut self) -> Option<(Option<Kind>, Vec<Bit>)> {
        if let Some(Bit::Is('"', _)) = self.peek() {
            self.at += 1;
            return Some((Some(Kind::Text), self.string()?));
        }
        let from = self.at;
        let ends = |bit: Bit| {
            matches!(
                bit.is(),
                Some(',' | '}' | ']' | ':' | ' ' | '\n' | '\r' | '\t')
            )
        };
        while self.bits.get(self.at).is_some_and(|bit| !ends(*bit)) {
            self.at += 1;
        }
        let of = self.bits[from..self.at].to_vec();
        if let [Bit::Hole(_)] = of[..] {
            return Some((None, of));
        }
        let word: Option<String> = of.iter().map(|bit| bit.is()).collect();
        let kind = match &word?[..] {
            "true" | "false" => Kind::Truth,
            "null" => Kind::Null,
            word => {
                let is_plain = word.starts_with(|c: char| c == '-' || c.is_ascii_digit());
                (is_plain && word.parse::<f64>().is_ok()).then_some(Kind::Number)?
            }
        };
        Some((Some(kind), of))
    }
}

/// The nodes of the text, or `None` where it is no JSON. `is_json`: its type says that it is, so one that is no list and no object is a value too.
fn json(bits: &[Bit], made: &Made<'_>, is_json: bool) -> Option<Vec<Node>> {
    let mut j = Json { bits, at: 0 };
    let mut nodes: Vec<Node> = Vec::new();
    // Each container that is open: its node, and whether it is an object.
    let mut open: Vec<(usize, bool)> = Vec::new();
    if !is_json && !matches!(j.peek()?, Bit::Is('{' | '[', _)) {
        return None;
    }
    let count = |nodes: &mut Vec<Node>, open: &[(usize, bool)]| {
        if let Some((k, _)) = open.last() {
            let (Value::Object { count, .. } | Value::List(count)) = &mut nodes[*k].value else {
                unreachable!("only a container is open")
            };
            *count += 1;
        }
    };
    loop {
        let name = match open.last() {
            Some((_, true)) => {
                let (_, name) = j.leaf()?;
                j.take(':')?;
                Some(made.of(&name))
            }
            _ => None,
        };
        let depth = u32::try_from(open.len()).ok()?;
        let begins = j.peek()?.is().filter(|c| matches!(c, '{' | '['));
        if let Some(c) = begins {
            j.at += 1;
            open.push((nodes.len(), c == '{'));
            let value = if c == '{' {
                Value::Object {
                    count: 0,
                    is_open: false,
                }
            } else {
                Value::List(0)
            };
            nodes.push(Node { depth, name, value });
            if !matches!(j.peek()?, Bit::Is('}' | ']', _)) {
                continue;
            }
        } else {
            let (kind, of) = j.leaf()?;
            let mut runs = made.of(&of);
            if kind.is_none() {
                // An empty text spells no value.
                runs[0].text = None;
            }
            let value = Value::Leaf { kind, runs };
            nodes.push(Node { depth, name, value });
            count(&mut nodes, &open);
        }
        // Every container that ends here, then the next member or the end of the text.
        loop {
            let Some(&(_, is_object)) = open.last() else {
                return j.peek().is_none().then_some(nodes);
            };
            match j.peek()?.is()? {
                ',' => {
                    j.at += 1;
                    break;
                }
                '}' if is_object => j.at += 1,
                ']' if !is_object => j.at += 1,
                _ => return None,
            }
            open.pop();
            count(&mut nodes, &open);
        }
    }
}

/// A member whose name no path had says that its object has some, and is none by itself.
fn without_unnamed(nodes: Vec<Node>) -> Vec<Node> {
    let mut all: Vec<Node> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    let mut left_out = None;
    for node in nodes {
        if left_out.is_some_and(|depth| node.depth > depth) {
            continue;
        }
        left_out = None;
        open.truncate(node.depth as usize);
        if let Some([Run { text: None, .. }]) = node.name.as_deref() {
            left_out = Some(node.depth);
            let holder = open.last().expect("a member stands in an object");
            let Value::Object { count, is_open } = &mut all[*holder].value else {
                unreachable!("only the members of an object have names")
            };
            (*count, *is_open) = (*count - 1, true);
            continue;
        }
        open.push(all.len());
        all.push(node);
    }
    all
}

/// The body, of which an object is open where the page went through the members of one that nobody has, which had none on this path but those that
/// it was asked for: an argument, or a part of a reply that was made up. It is the one that has a member of that; or, since what goes through the
/// members of an object copies them to one of its own, the first that is empty. The whole is it where the call that made the request was given the
/// object and no other part of the body is of what that was given: who copies one argument into the headers or the options sends another in the body,
/// and what a page went through as it began is no matter of a request.
///
/// Of the members of such an object those are left out that it has for no more than that something asked for them, as a client that asks any body
/// whether it has a method: a field of a body is one that the page put there, or of which the page knows the name and compares
/// the value with one that it has.
///
/// Residual: which object the copy is, is not known. The next diff that keeps where an object's members were copied from says it of that one.
/// Absence shows as: an empty object that the page's code made is called open beside an argument whose members went elsewhere, and what a page
/// takes out of an argument and puts beside a copy of all others, as in `{id, ...others}`, is missing in the body.
pub(crate) fn with_open(store: &Store, body: Body, names: &[Name], way: &Way) -> Body {
    let Body::Json { kind, mut nodes } = body else {
        return body;
    };
    let gone_through = way.values.iter().filter_map(|wanted| {
        let is_none =
            wanted.held.is_further && wanted.yes && wanted.what == Asks::Is(Sort::Nothing);
        let source = wanted.held.sources().next().filter(|_| is_none)?;
        let is_made = way.source(source)?.is_made;
        let (above, _) = wanted.held.pointer.rsplit_once('/')?;
        Some((above, source, is_made))
    });
    let mut gone_through: Vec<_> = gone_through.collect();
    gone_through
        .sort_unstable_by_key(|(above, source, _)| (Reverse(above.len()), *above, source.0));
    gone_through.dedup();
    // One that the solver sent has a text of its own.
    let is_sent = |source| way.has_acts() && store.text(source).to_string().starts_with("message ");
    // Those that stand in others come first, so that an object is empty by its turn that has no field.
    for (above, source, is_made) in gone_through {
        let of = Caller {
            way,
            names,
            source,
            above,
            is_made,
            is_sent: is_sent(source),
        };
        let mut holders: Vec<usize> = Vec::new();
        let mut found = None;
        for (i, node) in nodes.iter().enumerate() {
            holders.truncate(node.depth as usize);
            if of.has(node) {
                found = holders.last().copied();
                break;
            }
            holders.push(i);
        }
        let is_empty = |node: &Node| matches!(node.value, Value::Object { count: 0, .. });
        let is_own = way.called().is_some_and(|called| called.source == source);
        let whole = || (is_own && !nodes.iter().any(|node| of.is_in(node))).then_some(0);
        let any = || nodes.iter().position(is_empty).or_else(whole);
        // What was given has the members that it has, unless the path took it for one with more.
        let Some(at) = found.or_else(|| any().filter(|_| is_made)) else {
            continue;
        };
        if matches!(nodes[at].value, Value::Object { .. }) {
            let is_less = leave_out(&mut nodes, at, |node| of.is_only_asked(node));
            if let Value::Object { is_open, .. } = &mut nodes[at].value {
                *is_open |= is_made || is_less;
            }
        }
    }
    Body::Json { kind, nodes }
}

/// An object whose members the page went through. `is_made`: nobody has it, as a caller's, or one in a reply that was made up.
struct Caller<'w> {
    way: &'w Way,
    names: &'w [Name],
    source: Name,
    /// Where it stands in the source, as a JSON Pointer.
    above: &'w str,
    is_made: bool,
    is_sent: bool,
}

impl Caller<'_> {
    /// The name of its member that stands at this place.
    fn member(&self, place: &str) -> Option<String> {
        let (above, member) = place.rsplit_once('/')?;
        (above == self.above).then(|| member.replace("~1", "/").replace("~0", "~"))
    }

    /// The places of its members that a value was read from.
    fn places<'n>(&self, runs: &'n Runs) -> impl Iterator<Item = &'n str> {
        let from = runs.iter().flat_map(|run| &run.from);
        let from = from.filter(|place| self.names[place.source as usize] == self.source);
        let places = from.filter_map(|place| place.path.as_deref());
        places.filter(|place| self.member(place).is_some())
    }

    fn is_at(&self, held: &Held, place: &str) -> bool {
        held.pointer == place && held.sources().next() == Some(self.source)
    }

    /// Whether the page asked for a member of this name, which one that was given has whatever was asked: then as a further one.
    fn is_asked(&self, name: Option<&Runs>) -> bool {
        let name = name.into_iter().flatten().map(|run| run.text.as_deref());
        let name: Option<String> = name.collect();
        self.way.values.iter().any(|wanted| {
            let is_its = wanted.held.sources().next() == Some(self.source)
                && (self.is_made || wanted.held.is_further);
            is_its && self.member(&wanted.held.pointer) == name
        })
    }

    /// Whether a part of the node is anything of the source.
    fn is_in(&self, node: &Node) -> bool {
        let runs = match &node.value {
            Value::Leaf { runs, .. } => Some(runs),
            _ => None,
        };
        let mut from = runs.into_iter().flatten().flat_map(|run| &run.from);
        from.any(|place| self.names[place.source as usize] == self.source)
    }

    /// Whether the node is a member of it.
    fn has(&self, node: &Node) -> bool {
        match &node.value {
            Value::Leaf { runs, .. } => self.places(runs).next().is_some(),
            _ => node.name.is_some() && self.is_asked(node.name.as_ref()),
        }
    }

    /// Whether the member says no more than that something asked for it. One that the page asked for by no name, but as a further one, says so
    /// whatever its name was led to, and so does one that the solver's own text has and nothing asked for.
    fn is_only_asked(&self, node: &Node) -> bool {
        let runs = match &node.value {
            Value::Leaf { runs, .. } => runs,
            Value::Object { count, .. } | Value::List(count) => {
                return *count == 0 && self.is_asked(node.name.as_ref());
            }
        };
        let name = node.name.iter().flatten().map(|run| run.text.as_deref());
        let name: Option<String> = name.collect();
        self.places(runs).any(|place| {
            let asked = || {
                let all = self.way.values.iter();
                all.filter(|wanted| self.is_at(&wanted.held, place))
            };
            let texts = || {
                let all = self.way.sources.iter();
                let within = all.filter_map(|of| Some((of, of.within.as_deref()?)));
                within.filter(|(_, held)| self.is_at(held, place))
            };
            let is_further = asked().any(|wanted| wanted.held.is_further)
                || texts().any(|(_, held)| held.is_further);
            let is_compared = asked().any(|wanted| wanted.is_literal())
                || texts().any(|(of, _)| of.facts.iter().any(|fact| fact.is_literal()));
            // Each value that the body has is a source by now, whether it was asked for or not.
            let is_unnamed = asked().next().is_none() && texts().all(|(of, _)| of.facts.len() == 0);
            let of = self.way.source(self.source);
            let is_solvers = self.is_sent || of.is_some_and(|of| of.is_made || of.held != of.visit);
            is_further
                || is_unnamed && is_solvers
                || self.is_made && self.member(place) == name && !is_compared
        })
    }
}

/// Leaves the members of the object at this place out of which that is so, with all that stands in them. Whether there was one.
fn leave_out(nodes: &mut Vec<Node>, at: usize, is_out: impl Fn(&Node) -> bool) -> bool {
    let depth = nodes[at].depth;
    let end = nodes[at + 1..].iter().position(|node| node.depth <= depth);
    let end = end.map_or(nodes.len(), |end| at + 1 + end);
    let mut goes = false;
    let mut left_out = 0;
    let inner: Vec<Node> = nodes.drain(at + 1..end).collect();
    let stays = inner.into_iter().filter(|node| {
        if node.depth == depth + 1 {
            goes = is_out(node);
            left_out += u32::from(goes);
        }
        !goes
    });
    let stays: Vec<Node> = stays.collect();
    nodes.splice(at + 1..at + 1, stays);
    if let Value::Object { count, .. } = &mut nodes[at].value {
        *count -= left_out;
    }
    left_out > 0
}

/// Percent-decodes a text, where a `+` is a space if so. The bytes of what is no UTF-8 are what stands for one that is none.
fn decoded(bits: &[Bit], plus: bool) -> Vec<Bit> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(bit) = bits.get(at) {
        at += 1;
        let Bit::Is(c, i) = *bit else {
            out.push(*bit);
            continue;
        };
        let mut bytes = Vec::new();
        let digit = |at: usize| bits.get(at)?.is()?.to_digit(16);
        let mut next = at - 1;
        while bits.get(next).copied().and_then(Bit::is) == Some('%')
            && let (Some(high), Some(low)) = (digit(next + 1), digit(next + 2))
        {
            bytes.push((high * 16 + low) as u8);
            next += 3;
        }
        if !bytes.is_empty() {
            at = next;
            let text = String::from_utf8_lossy(&bytes);
            out.extend(text.chars().map(|c| Bit::Is(c, i)));
            continue;
        }
        out.push(Bit::Is(if plus && c == '+' { ' ' } else { c }, i));
    }
    out
}

/// URL §5.1 application/x-www-form-urlencoded parsing.
pub(crate) fn fields_of(runs: &Runs) -> Vec<Entry> {
    fields(&bits(runs), &Made(runs))
}

fn fields(bits: &[Bit], made: &Made<'_>) -> Vec<Entry> {
    let entries = bits.split(|bit| bit.is() == Some('&'));
    let entries = entries.filter(|of| !of.is_empty());
    let entry = |of: &[Bit]| {
        let cut = of.iter().position(|bit| bit.is() == Some('='));
        let (name, value) = cut.map_or((of, &[][..]), |cut| (&of[..cut], &of[cut + 1..]));
        let [name, value] = [name, value].map(|of| made.of(&decoded(of, true)));
        Entry {
            name,
            value,
            file: None,
            kind: None,
        }
    };
    entries.map(entry).collect()
}

fn find(bits: &[Bit], from: usize, text: &str) -> Option<usize> {
    let text: Vec<Option<char>> = text.chars().map(Some).collect();
    let mut all = bits.get(from..)?.windows(text.len());
    let is_it = |of: &[Bit]| of.iter().zip(&text).all(|(bit, c)| bit.is() == *c);
    all.position(is_it).map(|at| from + at)
}

/// HTML §4.10.22.7 Multipart form data, as `renderer_web::form_data` writes it.
fn parts(bits: &[Bit], mark: &str, made: &Made<'_>) -> Option<Vec<Entry>> {
    let (begin, next) = (format!("--{mark}\r\n"), format!("\r\n--{mark}"));
    let mut all = Vec::new();
    let mut at = find(bits, 0, &begin)? + begin.chars().count();
    loop {
        let head = find(bits, at, "\r\n\r\n")?;
        let end = find(bits, head + 2, &next)?;
        let quoted = |name: &str| {
            let from = find(&bits[..head], at, name)? + name.chars().count();
            let to = find(&bits[..head], from, "\"")?;
            Some(made.of(&decoded(&bits[from..to], false)))
        };
        let kind = find(&bits[..head], at, "Content-Type: ").map(|from| {
            let line = &bits[from + "Content-Type: ".len()..head];
            line.iter().filter_map(|bit| bit.is()).collect()
        });
        all.push(Entry {
            name: quoted(" name=\"")?,
            value: made.of(&bits[(head + 4).min(end)..end]),
            file: quoted(" filename=\""),
            kind,
        });
        at = end + next.chars().count();
        match bits.get(at)?.is()? {
            '-' => return Some(all),
            _ => at += 2,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{Kept, Place};

    fn runs(all: &[&str]) -> Runs {
        let from = |source| Place {
            source,
            from: 0,
            to: 0,
            kept: Kept::Made,
            path: None,
        };
        let run = |(i, text): (usize, &&str)| match text.strip_prefix('~') {
            None => Run {
                text: Some((*text).to_owned()),
                from: Vec::new(),
            },
            Some(text) => Run {
                text: (!text.is_empty()).then(|| text.to_owned()),
                from: vec![from(i as u32)],
            },
        };
        all.iter().enumerate().map(run).collect()
    }

    fn spelled(runs: &Runs) -> String {
        let of = |run: &Run| match (&run.text, run.from.is_empty()) {
            (Some(text), true) => text.clone(),
            (text, _) => format!("<{}>", text.clone().unwrap_or_default()),
        };
        runs.iter().map(of).collect()
    }

    fn json_of(all: &[&str]) -> Vec<String> {
        let Body::Json { nodes, .. } = read("application/json".to_owned(), runs(all), None) else {
            return Vec::new();
        };
        let node = |of: &Node| {
            let name = of.name.as_ref().map(spelled).unwrap_or_default();
            let value = match &of.value {
                Value::Object { count, is_open } => {
                    let more = if *is_open { " and more" } else { "" };
                    format!("object of {count}{more}")
                }
                Value::List(count) => format!("list of {count}"),
                Value::Leaf { kind, runs } => format!("{kind:?} {}", spelled(runs)),
            };
            format!("{} {name}: {value}", of.depth)
        };
        nodes.iter().map(node).collect()
    }

    #[test]
    fn a_value_that_nobody_has_stands_in_json() {
        let all = [
            r#"{"a":"#,
            "~",
            r#","b":{"c":["#,
            "~",
            r#",1,"x"#,
            "~",
            r#"\n""#,
            r#"],"d":""#,
            "~he\\\"y",
            r#""},"e":true,"#,
            "~",
            r#":{"z":[1]},"f":{}}"#,
        ];
        let nodes = json_of(&all);
        let is = [
            "0 : object of 4 and more",
            "1 a: None <>",
            "1 b: object of 2",
            "2 c: list of 3",
            "3 : None <>",
            "3 : Some(Number) 1",
            "3 : Some(Text) x<>\n",
            "2 d: Some(Text) <he\"y>",
            "1 e: Some(Truth) true",
            "1 f: object of 0",
        ];
        assert_eq!(nodes, is);
        assert_eq!(json_of(&["~"]), ["0 : None <>"]);
        assert_eq!(
            json_of(&["~{\"a\":1}"]),
            ["0 : object of 1", "1 <a>: Some(Number) <1>"]
        );
        for wrong in ["", "{", "[1", "{\"a\"}", "[1 2]", "01x", "{\"a\":1}}"] {
            assert_eq!(json_of(&[wrong]), [""; 0], "{wrong}");
        }
    }

    #[test]
    fn the_entries_of_a_form() {
        let entry = |of: &Entry| {
            let file = of.file.as_ref().map(spelled);
            (spelled(&of.name), spelled(&of.value), file)
        };
        let all = fields_of(&runs(&["a=1+%E2%82%AC&b=", "~", "x&", "~k", "=&c"]));
        let all: Vec<_> = all.iter().map(entry).collect();
        let is = [("a", "1 €"), ("b", "<>x"), ("<k>", ""), ("c", "")];
        let is = is.map(|(name, value)| (name.to_owned(), value.to_owned(), None));
        assert_eq!(all, is);
        let text = "--M\r\nContent-Disposition: form-data; name=\"n%22\"\r\n\r\n";
        let file = "\r\n--M\r\nContent-Disposition: form-data; name=\"f\"; filename=\"a.txt\"\r\nContent-Type: text/plain\r\n\r\n";
        let runs = runs(&[text, "~", file, "~v", "\r\n--M--\r\n"]);
        let Body::Form { entries, .. } =
            read("multipart/form-data; boundary=M".to_owned(), runs, None)
        else {
            panic!("it is a form")
        };
        let all: Vec<_> = entries.iter().map(entry).collect();
        let is = [
            ("n\"".to_owned(), "<>".to_owned(), None),
            ("f".to_owned(), "<v>".to_owned(), Some("a.txt".to_owned())),
        ];
        assert_eq!(all, is);
        assert_eq!(entries[1].kind.as_deref(), Some("text/plain"));
    }
}
