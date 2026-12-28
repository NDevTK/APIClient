//! What is left of markup that another program copied before it goes into a page: Blink's CreateStrictlyProcessedMarkupWithContext. The markup is
//! read into a document that no window shows, in which nothing runs and nothing is asked for, what could change the page around it goes, and what
//! its own sheets say becomes the `style` of each element. That is written and read again until it is the same, so what is a text in one reading
//! and an element in the next is met here; markup that does not come to rest is none.
//!
//! Residual. Not covered: a rule of its own sheets by a unit of a font. The next diff builds: `sheets::measures` for that document. Absence shows
//! as: a pasted text that is a little larger or smaller than where it was copied, where a sheet gives its size in `ch`.

use crate::editing::styled_markup::{row, rows};
use crate::member::web;
use crate::sheets;
use crate::tree;
use renderer_dom::attributes;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, QName, Tree};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::machine::{A, B, C, Next, OWN, Step};
use renderer_js::object::ObjectValue;
use renderer_js::store::{Name, Store};
use renderer_js::text;

const DOCUMENT: usize = OWN;
/// The markup of the round, how many rounds there were, and what it made.
const LAST: usize = OWN + 1;
const ROUND: usize = OWN + 2;
const FRAGMENT: usize = OWN + 3;
const GOT: usize = OWN + 4;
/// Where the walk through it is, and the other fragments that are to be walked through.
const AT: usize = OWN + 5;
const OPEN: usize = OWN + 6;
/// The comments around what is meant.
const FROM: usize = OWN + 7;
const TO: usize = OWN + 8;
/// Whether it has a sheet, or lost a `use`.
const HAS_STYLE: usize = OWN + 9;
pub const CELLS: u8 = 10;

const READS: i32 = 1;
const FINDS: i32 = 2;
const STRIPS: i32 = 3;
const WRITTEN: i32 = 4;

/// `kMaxSanitizationIterations`.
const ROUNDS: i32 = 16;

/// Nodes that a step goes past.
const PIECE: usize = 1 << 10;

const MARK: &str = "webkit-fragment-marker";

/// The body of the document.
fn body(mem: &Mem, document: Ref<Node>) -> Ref<Node> {
    crate::document::body(mem, document)
}

/// The next node behind one in the tree below `root`. `goes_in`: into it first.
fn after(mem: &Mem, root: Ref<Node>, r: Ref<Node>, goes_in: bool) -> Option<Ref<Node>> {
    if goes_in {
        return node::after(mem, root, r).map(|next| next.0);
    }
    let mut path = std::iter::successors(Some(r), |r| mem.get(*r).parent().some());
    let mut path = path.by_ref().take_while(|r| *r != root);
    path.find_map(|r| mem.get(r).next().some())
}

fn is(store: &Store, mem: &Mem, r: Ref<Node>, names: &[&str]) -> bool {
    let of = mem.get(r);
    of.is_a(Kind::Element)
        && of.name().is_html()
        && names.contains(&&store.text(of.name().local()).to_string()[..])
}

/// AncestorToRetainStructureAndAppearanceWithNoLayoutObject.
fn holder(store: &Store, mem: &Mem, r: Ref<Node>) -> Option<Ref<Node>> {
    const BLOCKS: [&str; 11] = [
        "listing", "ol", "pre", "table", "ul", "xmp", "h1", "h2", "h3", "h4", "h5",
    ];
    let mut above = std::iter::successors(Some(r), |r| mem.get(*r).parent().some());
    let is_cell = |r| is(store, mem, r, &["td", "th"]);
    let block = above.find(|r| is_cell(*r) || is(store, mem, *r, &BLOCKS))?;
    (!is_cell(block)).then_some(block)
}

/// Has the fragment hold what lies between the two marks, with what is around it where that gives it its form: TrimFragment.
fn trims(store: &Store, mem: &mut Mem, root: Ref<Node>, [from, to]: [Ref<Node>; 2]) {
    let above = |mem: &Mem, r: Ref<Node>| {
        let all = std::iter::successors(Some(r), |r| mem.get(*r).parent().some());
        all.collect::<Vec<_>>()
    };
    // The range is from behind one to before the other.
    let [one, other] = [from, to].map(|r| above(mem, mem.get(r).parent()));
    let common = other.into_iter().find(|r| one.contains(r));
    let common = common.expect("both are in the fragment");
    if common != root {
        let kept = match holder(store, mem, common) {
            Some(holder) => vec![holder],
            None => node::children(mem, common).collect(),
        };
        for r in &kept {
            tree::remove(store, mem, *r);
        }
        for r in node::children(mem, root).collect::<Vec<_>>() {
            tree::remove(store, mem, r);
        }
        for r in kept {
            node::append(mem, root, r);
        }
    }
    let around = above(mem, from);
    let mut at = mem.get(root).first().some();
    while let Some(r) = at {
        let is_around = r != from && around.contains(&r);
        at = after(mem, root, r, is_around);
        if !is_around {
            tree::remove(store, mem, r);
        }
        if r == from {
            break;
        }
    }
    let mut at = Some(to);
    while let Some(r) = at {
        at = after(mem, root, r, false);
        tree::remove(store, mem, r);
    }
}

/// StripBaseLinkAndMetaElements and StripSvgUseNonLocalHrefs of one node. Whether the node went, and whether it asks for the styles.
fn strips(store: &Store, mem: &mut Mem, r: Ref<Node>) -> [bool; 2] {
    if is(store, mem, r, &["base", "link", "meta"]) {
        tree::remove(store, mem, r);
        return [true, false];
    }
    if mem.get(r).name() == QName::svg(store.name("use")) {
        let own = attributes::get(mem, r, QName::plain(store.name("href")));
        let to = own.or_else(|| Some(attributes::linked(store, mem, r)?.1));
        let to = to.map(|to| text::whole(store, mem, to).to_string());
        // The document has no address that another could be a part of.
        if to.is_some_and(|to| !to.is_empty() && !to.starts_with('#')) {
            tree::remove(store, mem, r);
            return [true, true];
        }
    }
    [false, sheets::is_style(mem, r)]
}

/// What the markup in `A` leaves, or null for none. What is meant of it is from the unit in `B` to that in `C`, and all of it where these are holes.
pub fn sanitizes(s: &mut Step<'_, '_>) -> Next {
    let store: &Store = s.interpreter.store;
    match s.stage() {
        0 => {
            if text::len(store, s.mem, s.at(A)) == 0 {
                return Next::Return(Value::NULL);
            }
            s.set(LAST, s.at(A));
            s.set(ROUND, Value::int(0));
            let blank = Value::name(store.name("about:blank").0);
            let given = [Value::name(Name::EMPTY.0), blank, Value::FALSE];
            s.run(web(store).parse_document, given, DOCUMENT, READS)
        }
        READS => {
            let units = text::units(store, s.mem, s.at(LAST));
            let is_first = s.at(ROUND) == Value::int(0);
            let place = |s: &Step<'_, '_>, cell, otherwise: usize| match s.at(cell) {
                at if is_first && at != Value::HOLE => (s.number(cell) as usize).min(units.len()),
                _ => otherwise,
            };
            let to = place(s, C, units.len());
            let from = place(s, B, 0).min(to);
            let mark: Vec<u16> = format!("<!--{MARK}-->").encode_utf16().collect();
            let whole = [&units[..from], &mark, &units[from..to], &mark, &units[to..]].concat();
            s.work.charge((whole.len() / 16) as u64);
            let markup = text::of_units(s.mem, &whole);
            let document = s.object(DOCUMENT);
            let context = Value::object(body(s.mem, document));
            for cell in [AT, FROM, TO, OPEN] {
                s.set(cell, Value::HOLE);
            }
            s.set(HAS_STYLE, Value::FALSE);
            let given = [
                context,
                Value::object(document),
                markup,
                Value::NULL,
                Value::FALSE,
            ];
            s.run(web(store).parse, given, FRAGMENT, FINDS)
        }
        FINDS => {
            let root = s.object(FRAGMENT);
            let mut at = match s.at(AT) {
                Value::HOLE => s.mem.get(root).first().some(),
                at => Some(node::of_value(at)),
            };
            for _ in 0..PIECE {
                let Some(r) = at else {
                    // The marks went into something that is not of the tree.
                    return Next::Return(Value::NULL);
                };
                let of = s.mem.get(r);
                if of.is_a(Kind::Comment)
                    && text::whole(store, s.mem, of.data()).to_string() == MARK
                {
                    if s.at(FROM) == Value::HOLE {
                        s.set(FROM, Value::object(r));
                    } else {
                        s.set(TO, Value::object(r));
                        let marks = [s.object(FROM), r];
                        trims(store, s.mem, root, marks);
                        s.set(AT, Value::HOLE);
                        return s.to(STRIPS);
                    }
                }
                at = after(s.mem, root, r, true);
            }
            s.work.charge(PIECE as u64);
            s.set(AT, at.map_or(Value::NULL, Value::object));
            match at {
                Some(_) => Next::More,
                None => Next::Return(Value::NULL),
            }
        }
        STRIPS => {
            let fragment = s.object(FRAGMENT);
            let root = match s.at(OPEN) {
                Value::HOLE => fragment,
                open => node::of_value(rows(s.mem, open)[0]),
            };
            let mut at = match s.at(AT) {
                Value::HOLE => s.mem.get(root).first().some(),
                Value::NULL => None,
                at => Some(node::of_value(at)),
            };
            let mut found = Vec::new();
            for _ in 0..PIECE {
                let Some(r) = at else { break };
                let past = after(s.mem, root, r, false);
                let contents = node::contents(s.mem, r).some();
                found.extend(contents.filter(|_| s.mem.get(r).is_a(Kind::Element)));
                let inside = after(s.mem, root, r, true);
                let [went, asks] = strips(store, s.mem, r);
                if asks && root == fragment {
                    s.set(HAS_STYLE, Value::TRUE);
                }
                at = if went { past } else { inside };
            }
            s.work.charge(PIECE as u64);
            let open = match s.at(OPEN) {
                Value::HOLE => vec![Value::object(fragment)],
                open => rows(s.mem, open),
            };
            let found = found.into_iter().map(Value::object);
            let mut open: Vec<Value> = open.into_iter().chain(found).collect();
            if at.is_none() {
                open.remove(0);
            }
            if open.is_empty() {
                return writes(s);
            }
            let open = row(s.mem, open);
            s.set(OPEN, open);
            s.set(AT, at.map_or(Value::HOLE, Value::object));
            Next::More
        }
        _ => {
            let document = s.object(DOCUMENT);
            let body = body(s.mem, document);
            for r in node::children(s.mem, body).collect::<Vec<_>>() {
                tree::remove(store, s.mem, r);
            }
            let [last, new] = [LAST, GOT].map(|cell| text::units(store, s.mem, s.at(cell)));
            s.work.charge((new.len() / 16) as u64);
            let round = s.at(ROUND).as_int().expect("a number") + 1;
            match (last == new, round < ROUNDS) {
                (true, _) => Next::Return(s.at(LAST)),
                (_, true) => {
                    s.set(ROUND, Value::int(round));
                    s.set(LAST, s.at(GOT));
                    s.to(READS)
                }
                _ => Next::Return(Value::NULL),
            }
        }
    }
}

/// Writes what the round made.
fn writes(s: &mut Step<'_, '_>) -> Next {
    let store: &Store = s.interpreter.store;
    let fragment = s.object(FRAGMENT);
    if s.at(HAS_STYLE) != Value::TRUE {
        let given = [Value::UNDEFINED, Value::object(fragment)];
        return s.run(web(store).serialize, given, GOT, WRITTEN);
    }
    let body = body(s.mem, s.object(DOCUMENT));
    let mut count = 0;
    while let Some(r) = s.mem.get(fragment).first().some() {
        tree::remove(store, s.mem, r);
        node::append(s.mem, body, r);
        count += 1;
    }
    let body = Value::object(body);
    let given = [body, Value::int(0), body, Value::int(count)];
    s.run(web(store).styled_markup, given, GOT, WRITTEN)
}
