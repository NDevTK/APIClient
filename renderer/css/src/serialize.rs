//! cssom-1 §2.1 Common Serializing Idioms and the text of selectors (§5.2 Serializing Selectors).

use crate::pseudo::{Argument, Element};
use crate::selector::{Attribute, Combinator, Complex, ListId, Prefix, Selectors, Simple, Test};
use crate::unit::{is_digit, is_ident};
use renderer_base::Text;
use renderer_content::store::{Name, Store};

fn put(text: &str, to: &mut Vec<u16>) {
    to.extend(text.encode_utf16());
}

fn put_code(unit: u16, to: &mut Vec<u16>) {
    put(&format!("\\{unit:x} "), to);
}

/// §2.1 "serialize an identifier".
pub fn identifier(units: impl Iterator<Item = u16>, to: &mut Vec<u16>) {
    let start = to.len();
    for unit in units {
        // Digits are escaped where they would begin a number.
        let begins = to.len() == start || to[start..] == [0x2D];
        match unit {
            0 => to.push(0xFFFD),
            1..=0x1F | 0x7F => put_code(unit, to),
            unit if is_digit(unit) && begins => put_code(unit, to),
            unit if is_ident(unit) => to.push(unit),
            unit => to.extend([0x5C, unit]),
        }
    }
    if to[start..] == [0x2D] {
        to.insert(start, 0x5C);
    }
}

/// §2.1 "serialize a string".
pub fn string(units: impl Iterator<Item = u16>, to: &mut Vec<u16>) {
    to.push(0x22);
    for unit in units {
        match unit {
            0 => to.push(0xFFFD),
            1..=0x1F | 0x7F => put_code(unit, to),
            0x22 | 0x5C => to.extend([0x5C, unit]),
            unit => to.push(unit),
        }
    }
    to.push(0x22);
}

/// What is still to be written, the next last.
enum Item {
    Text(&'static str),
    List(ListId),
    Complex(Complex),
    Part(Simple),
}

/// The text of a list, as `selectorText` gives it.
pub fn selectors(store: &Store, all: &Selectors, list: ListId) -> Vec<u16> {
    let mut to = Vec::new();
    let mut rest = vec![Item::List(list)];
    while let Some(item) = rest.pop() {
        let from = rest.len();
        match item {
            Item::Text(text) => put(text, &mut to),
            Item::List(list) => {
                for (i, complex) in all.of(list).iter().enumerate() {
                    if i > 0 {
                        rest.push(Item::Text(", "));
                    }
                    rest.push(Item::Complex(*complex));
                }
            }
            Item::Complex(complex) => complex_items(all.parts(complex), &mut rest),
            Item::Part(part) => write_part(store, all, part, &mut to, &mut rest),
        }
        rest[from..].reverse();
    }
    to
}

/// The parts of a selector in the order in which they are written, the compound that stands last being its left end.
fn complex_items(parts: &[Simple], rest: &mut Vec<Item>) {
    let mut end = parts.len();
    // What `:has()` stands on is not written, nor the descendant combinator behind it.
    let anchored = parts.last() == Some(&Simple::Anchor);
    let mut first = anchored;
    if anchored {
        end -= 1;
    }
    loop {
        let combinator = |part: &Simple| matches!(part, Simple::Combinator(_));
        let before = parts[..end].iter().rposition(combinator);
        let compound = &parts[before.map_or(0, |at| at + 1)..end];
        rest.extend(compound.iter().map(|part| Item::Part(*part)));
        let Some(before) = before else {
            return;
        };
        let text = match parts[before] {
            Simple::Combinator(Combinator::Child) => " > ",
            Simple::Combinator(Combinator::NextSibling) => " + ",
            Simple::Combinator(Combinator::SubsequentSibling) => " ~ ",
            Simple::Combinator(Combinator::Descendant) if !first => " ",
            _ => "",
        };
        rest.push(Item::Text(if first { text.trim_start() } else { text }));
        first = false;
        end = before;
    }
}

fn write_part(
    store: &Store,
    all: &Selectors,
    part: Simple,
    to: &mut Vec<u16>,
    rest: &mut Vec<Item>,
) {
    let name = |name: Name, to: &mut Vec<u16>| identifier(store.text(name).units(), to);
    let names = |names: &[Name], between: &str, to: &mut Vec<u16>| {
        for (i, one) in names.iter().enumerate() {
            put(if i > 0 { between } else { "" }, to);
            name(*one, to);
        }
    };
    let mut call = |text: &str, list: ListId, to: &mut Vec<u16>| {
        put(text, to);
        put("(", to);
        rest.extend([Item::List(list), Item::Text(")")]);
    };
    let around = |text: &str, one: Name, to: &mut Vec<u16>| {
        put(text, to);
        name(one, to);
        put(")", to);
    };
    match part {
        Simple::Universal => put("*", to),
        Simple::Tag(tag) => name(tag, to),
        // Chrome 159 writes tag names and attribute names in lower case.
        Simple::CasedTag(tag) => name(all.cased[tag as usize][1], to),
        Simple::Space(space) => prefix(store, &all.spaces[space as usize], to),
        Simple::Id(id) => {
            put("#", to);
            name(id, to);
        }
        Simple::CasedId(id) => {
            put("#", to);
            name(all.cased[id as usize][0], to);
        }
        Simple::CasedClass(class) => {
            put(".", to);
            name(all.cased[class as usize][0], to);
        }
        Simple::Class(class) => {
            put(".", to);
            name(class, to);
        }
        Simple::Attribute(at) => attribute(store, &all.attributes[at as usize], to),
        Simple::State(state) => put(&format!(":{}", state.name()), to),
        Simple::Is(list) => call(":is", list, to),
        Simple::Where(list) => call(":where", list, to),
        Simple::WebkitAny(list) => call(":-webkit-any", list, to),
        Simple::Not(list) => call(":not", list, to),
        Simple::Has(list) => call(":has", list, to),
        Simple::HostIs(list) => call(":host", list, to),
        Simple::HostContext(list) => call(":host-context", list, to),
        Simple::Nth(at) => nth(all, at, to, rest),
        Simple::Lang(lang) => around(":lang(", lang, to),
        Simple::Dir(dir) => around(":dir(", dir, to),
        Simple::Custom(state) => around(":state(", state, to),
        Simple::TransitionType(at) => {
            put(":active-view-transition-type(", to);
            names(&all.names[at as usize], ", ", to);
            put(")", to);
        }
        Simple::Host => put(":host", to),
        Simple::Nesting(_) | Simple::NestingRoot => put("&", to),
        Simple::Anchor => {}
        Simple::Element(Element::Webkit, one) => {
            put("::", to);
            name(Name(one), to);
        }
        Simple::Element(element, argument) => {
            // One by another of its names has that beside it.
            if element.argument() == Argument::None && argument != 0 {
                put("::", to);
                return name(Name(argument), to);
            }
            put(&format!("::{}", element.name()), to);
            match element.argument() {
                Argument::None => {}
                Argument::Compound | Argument::Compounds => call("", ListId(argument), to),
                Argument::Side if *store.text(Name(argument)) == Text::from("*") => put("(*)", to),
                Argument::Name | Argument::Select | Argument::Side => {
                    around("(", Name(argument), to)
                }
                Argument::Names => {
                    put("(", to);
                    names(&all.names[argument as usize], " ", to);
                    put(")", to);
                }
                Argument::Transition => {
                    let all = &all.names[argument as usize];
                    let any = *store.text(all[0]) == Text::from("*");
                    put(if any { "(*." } else { "(" }, to);
                    names(&all[usize::from(any)..], ".", to);
                    if any && all.len() == 1 {
                        to.pop();
                    }
                    put(")", to);
                }
            }
        }
        Simple::Combinator(_) => unreachable!("a combinator is written with its selector"),
        Simple::Unread(at) => to.extend(all.unread[at as usize].units()),
    }
}

fn prefix(store: &Store, prefix: &Prefix, to: &mut Vec<u16>) {
    match prefix {
        Prefix::Implied(_) => {}
        Prefix::None => put("|", to),
        Prefix::Any => put("*|", to),
        Prefix::Named { prefix, .. } => {
            identifier(store.text(*prefix).units(), to);
            put("|", to);
        }
    }
}

fn attribute(store: &Store, attribute: &Attribute, to: &mut Vec<u16>) {
    put("[", to);
    // Chrome 159 leaves the bar out that says no namespace, which an attribute without one is in all the same.
    if attribute.space != Prefix::None {
        prefix(store, &attribute.space, to);
    }
    identifier(store.text(attribute.lower).units(), to);
    let test = match attribute.test {
        Test::Exists => return put("]", to),
        Test::Equals => "=",
        Test::Word => "~=",
        Test::Dash => "|=",
        Test::Prefix => "^=",
        Test::Suffix => "$=",
        Test::Substring => "*=",
    };
    put(test, to);
    string(attribute.value.units(), to);
    put(if attribute.insensitive { " i]" } else { "]" }, to);
}

fn nth(all: &Selectors, at: u32, to: &mut Vec<u16>, rest: &mut Vec<Item>) {
    let nth = all.nths[at as usize];
    let last = if nth.last { "last-" } else { "" };
    let of = if nth.typed { "of-type" } else { "child" };
    put(&format!(":nth-{last}{of}("), to);
    // css-syntax-3 §9.1 Serializing <an+b>.
    let step = match nth.step {
        0 => String::new(),
        1 => "n".into(),
        -1 => "-n".into(),
        step => format!("{step}n"),
    };
    put(&step, to);
    match nth.offset {
        offset if nth.step == 0 => put(&offset.to_string(), to),
        0 => {}
        offset => put(&format!("{offset:+}"), to),
    }
    if let Some(list) = nth.of {
        put(" of ", to);
        rest.push(Item::List(list));
    }
    rest.push(Item::Text(")"));
}
