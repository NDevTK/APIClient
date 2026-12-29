//! HTML §4.8.4.3.7 to §4.8.4.3.12: which image an img element shows, of those that its attributes and the sources of its picture name.

use crate::links;
use crate::media;
use crate::sheets;
use crate::style::tokenized;
use crate::window;
use renderer_css::media::source_size;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, QName, Tree, attributes};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::store::Name;
use renderer_js::text;

/// What was chosen.
#[derive(Clone, Copy, Debug)]
pub struct Selected {
    /// A text, or a hole where there is none to choose from.
    pub address: Value,
    /// The "pixel density", or none where only `src` names an image: Chrome 159 leaves the one before then.
    pub density: Option<f64>,
    /// The "dimension attribute source": the element, or a source of its picture.
    pub sides: Ref<Node>,
}

/// An image source of a list: where its address stands in the text, and its descriptor.
struct Candidate {
    start: usize,
    end: usize,
    is: Descriptor,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Descriptor {
    None,
    Density(f64),
    Width(f64),
}

fn is_space(unit: u16) -> bool {
    matches!(unit, 0x09 | 0x0A | 0x0C | 0x0D | 0x20)
}

/// §4.8.4.3.10 "parse a srcset attribute".
fn parsed(units: &[u16]) -> Vec<Candidate> {
    const COMMA: u16 = 0x2C;
    let mut all = Vec::new();
    let mut at = 0;
    loop {
        let skipped = units[at..].iter();
        at += skipped
            .take_while(|unit| is_space(**unit) || **unit == COMMA)
            .count();
        if at >= units.len() {
            return all;
        }
        let start = at;
        at += units[at..]
            .iter()
            .take_while(|unit| !is_space(**unit))
            .count();
        let commas = units[start..at].iter().rev();
        let commas = commas.take_while(|unit| **unit == COMMA).count();
        let end = at - commas;
        let mut words: Vec<&[u16]> = Vec::new();
        if commas == 0 {
            let (mut from, mut is_within) = (at, false);
            let mut put = |from: usize, to: usize| {
                if from < to {
                    words.push(&units[from..to]);
                }
            };
            loop {
                match units.get(at) {
                    None => {
                        put(from, at);
                        break;
                    }
                    Some(unit) if is_within => is_within = *unit != 0x29,
                    Some(&COMMA) => {
                        put(from, at);
                        at += 1;
                        break;
                    }
                    Some(unit) if is_space(*unit) => {
                        put(from, at);
                        from = at + 1;
                    }
                    Some(unit) => is_within = *unit == 0x28,
                }
                at += 1;
            }
        }
        if let Some(is) = descriptor(&words) {
            all.push(Candidate { start, end, is });
        }
    }
}

/// The "descriptor parser", which has none for an error.
fn descriptor(words: &[&[u16]]) -> Option<Descriptor> {
    let (mut width, mut density, mut height) = (None, None, None);
    for word in words {
        let word = String::from_utf16(word).ok()?;
        let whole = |digits: &str| {
            let is_one = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
            let number = is_one.then(|| digits.parse::<f64>().expect("digits"));
            number.filter(|number| *number > 0.0)
        };
        if let Some(digits) = word.strip_suffix('w') {
            if width.is_some() || density.is_some() {
                return None;
            }
            width = Some(whole(digits)?);
        } else if let Some(digits) = word.strip_suffix('h') {
            if height.is_some() || density.is_some() {
                return None;
            }
            height = Some(whole(digits)?);
        } else {
            let number = word.strip_suffix('x')?;
            if width.is_some() || density.is_some() || height.is_some() {
                return None;
            }
            density = Some(float(number).filter(|number| *number >= 0.0)?);
        }
    }
    match (width, density) {
        (None, _) if height.is_some() => None,
        (Some(width), _) => Some(Descriptor::Width(width)),
        (_, Some(density)) => Some(Descriptor::Density(density)),
        _ => Some(Descriptor::None),
    }
}

/// HTML §2.3.4.3 "valid floating-point number".
fn float(text: &str) -> Option<f64> {
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    let bare = text.strip_prefix('-').unwrap_or(text);
    let (number, power) = match bare.split_once(['e', 'E']) {
        Some((number, power)) => (number, Some(power)),
        None => (bare, None),
    };
    let power = power.map(|power| power.strip_prefix(['+', '-']).unwrap_or(power));
    let is_valid = match number.split_once('.') {
        Some((whole, part)) => (whole.is_empty() || digits(whole)) && digits(part),
        None => digits(number),
    };
    if !is_valid || power.is_some_and(|power| !digits(power)) {
        return None;
    }
    text.parse().ok()
}

/// Whether the browser may use images of this type.
pub fn is_supported(kind: &str) -> bool {
    let kind = kind.trim_ascii().to_ascii_lowercase();
    kind.strip_prefix("image/")
        .is_some_and(|kind| links::IMAGES.split(' ').any(|one| one == kind))
}

/// The attribute `sizes` and what the word `auto` stands for in it.
#[derive(Clone, Copy)]
struct Sizes {
    given: Option<Value>,
    auto: Option<f64>,
}

/// "Normalize the source densities" and "select an image source from a source set": the address, a part of the attribute, and its
/// density.
fn chosen(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    srcset: Value,
    src: Option<Value>,
    sizes: Sizes,
) -> Option<(Value, f64)> {
    let store = interpreter.store;
    let units = text::units(store, mem, srcset);
    let all = parsed(&units);
    let machine = media::machine(window::sizes(interpreter, mem));
    let is_wide = |of: &Candidate| matches!(of.is, Descriptor::Width(_));
    let size = match sizes.given {
        Some(sizes_given) if all.iter().any(is_wide) => {
            let given = text::whole(store, mem, sizes_given);
            tokenized(&given, |text| {
                source_size(store, text, &machine, sizes.auto)
            })
        }
        _ => machine.viewport[0],
    };
    let density = |of: &Candidate| match of.is {
        Descriptor::None => 1.0,
        Descriptor::Density(density) => density,
        Descriptor::Width(width) => width / size,
    };
    let is_plain = |of: &Candidate| matches!(of.is, Descriptor::None | Descriptor::Density(1.0));
    let has_one = all.iter().any(|of| is_plain(of) || is_wide(of));
    let own = src.filter(|_| !has_one).map(|_| (None, 1.0));
    let named = all.iter().map(|of| (Some(of), density(of)));
    let mut dense: Vec<(Option<&Candidate>, f64)> = named.chain(own).collect();
    // Of two that are as dense the first one counts.
    dense.sort_by(|a, b| a.1.total_cmp(&b.1));
    dense.dedup_by(|next, kept| next.1 == kept.1);
    // HTMLSrcsetParser's SelectionLogic: the first that is as dense as the screen, or the one before where the screen is nearer to that.
    let own = machine.scale;
    let next = dense.iter().position(|of| of.1 >= own);
    let is_nearer = |at: &usize| {
        let (before, next) = (dense[at - 1].1, dense[*at].1);
        own > 1.0 && own < (before * next).sqrt()
    };
    let best = match next {
        Some(0) => 0,
        Some(at) if is_nearer(&at) => at - 1,
        Some(at) => at,
        None => dense.len().checked_sub(1)?,
    };
    let (of, density) = dense[best];
    let address = match of {
        None => src.expect("it is its own"),
        Some(of) => {
            let (start, end) = (of.start as u32, of.end as u32);
            text::cut(store, mem, srcset, start, end - start)
        }
    };
    Some((address, density))
}

/// §4.8.4.3.9 "update the source set" of an img element and §4.8.4.3.7 "select an image source" of it. `auto`: see `Sizes`.
pub fn select(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    img: Ref<Node>,
    auto: Option<f64>,
) -> Selected {
    let store = interpreter.store;
    let get = |mem: &Mem, r: Ref<Node>, name: &str| {
        attributes::get(mem, r, QName::plain(store.name(name)))
    };
    let own_sizes = get(mem, img, "sizes");
    let parent = mem.get(img).parent();
    let is_in_picture = parent
        .some()
        .is_some_and(|parent| is(mem, parent, Name::PICTURE));
    let mut at = Ref::NONE;
    if is_in_picture {
        at = mem.get(parent).first();
    }
    while let Some(child) = at.some().filter(|child| *child != img) {
        at = mem.get(child).next();
        if !is(mem, child, Name::SOURCE) {
            continue;
        }
        let Some(srcset) = get(mem, child, "srcset") else {
            continue;
        };
        let kind = get(mem, child, "type").map(|kind| text::whole(store, mem, kind).to_string());
        if kind.is_some_and(|kind| !kind.is_empty() && !is_supported(&kind))
            || !sheets::applies(interpreter, mem, child)
        {
            continue;
        }
        let given = get(mem, child, "sizes").or(own_sizes);
        let sizes = Sizes { given, auto };
        if let Some((address, density)) = chosen(interpreter, mem, srcset, None, sizes) {
            return Selected {
                address,
                density: Some(density),
                sides: child,
            };
        }
    }
    let src = get(mem, img, "src");
    let given = own_sizes;
    let Some(srcset) = get(mem, img, "srcset") else {
        return Selected {
            address: src.unwrap_or(Value::HOLE),
            density: None,
            sides: img,
        };
    };
    let src = src.filter(|src| text::len(store, mem, *src) > 0);
    let found = chosen(interpreter, mem, srcset, src, Sizes { given, auto });
    Selected {
        address: found.map_or(Value::HOLE, |found| found.0),
        density: found.map(|found| found.1),
        sides: img,
    }
}

/// HTML §4.8.4.3.5 "update the image data": whether the element uses a source set of more than its `src`.
pub fn is_used(interpreter: &Interpreter<'_>, mem: &Mem, img: Ref<Node>) -> bool {
    let of = mem.get(img);
    if of.name() != QName::html(Name::IMG) {
        return false;
    }
    let srcset = QName::plain(interpreter.store.name("srcset"));
    let has = |mem: &Mem, r| attributes::get(mem, r, srcset).is_some();
    let is = |mem: &Mem, r: Ref<Node>, name| mem.get(r).name() == QName::html(name);
    let picture = of.parent().some().filter(|r| is(mem, *r, Name::PICTURE));
    let first = picture.and_then(|r| mem.get(r).first().some());
    let mut before = std::iter::successors(first, |r| mem.get(*r).next().some());
    has(mem, img)
        || before
            .by_ref()
            .take_while(|r| *r != img)
            .any(|r| is(mem, r, Name::SOURCE) && has(mem, r))
}

/// The address that a link with `imagesrcset` preloads.
pub fn of_link(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    href: Option<Value>,
) -> Option<Value> {
    let store = interpreter.store;
    let get = |mem: &Mem, name: &str| attributes::get(mem, r, QName::plain(store.name(name)));
    let Some(srcset) = get(mem, "imagesrcset") else {
        return href;
    };
    let given = get(mem, "imagesizes");
    let found = chosen(interpreter, mem, srcset, href, Sizes { given, auto: None });
    found.map(|found| found.0)
}

fn is(mem: &Mem, r: Ref<Node>, name: Name) -> bool {
    mem.get(r).is_a(Kind::Element) && mem.get(r).name() == QName::html(name)
}

/// Whether a change of the child of this parent may have an image choose another source.
pub fn is_choice(mem: &Mem, parent: Ref<Node>, child: Ref<Node>) -> bool {
    let is_picture = parent.some().is_some_and(|r| is(mem, r, Name::PICTURE));
    is_picture && (is(mem, child, Name::SOURCE) || is(mem, child, Name::IMG))
}

/// The images that are children of the picture.
pub fn images(mem: &Mem, picture: Ref<Node>) -> Vec<Ref<Node>> {
    node::children(mem, picture)
        .filter(|child| is(mem, *child, Name::IMG))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Descriptor, parsed};

    #[test]
    fn a_list_is_read_as_the_standard_says() {
        let read = |text: &str| -> Vec<(String, Descriptor)> {
            let units: Vec<u16> = text.encode_utf16().collect();
            let part = |start, end| String::from_utf16_lossy(&units[start..end]);
            let all = parsed(&units).into_iter();
            all.map(|of| (part(of.start, of.end), of.is)).collect()
        };
        let one = |name: &str, is| (name.to_owned(), is);
        use Descriptor::{Density, None, Width};
        assert_eq!(
            read(" ,,a, b 2x ,c"),
            [one("a", None), one("b", Density(2.0)), one("c", None)]
        );
        assert_eq!(
            read("a 100w 50h, b 5h, c 1x 2x, d -1x, e +1x, f 1.e2x"),
            [one("a", Width(100.0))]
        );
        assert_eq!(read("a (b, c) 1x, d 1e1x,"), [one("d", Density(10.0))]);
        assert_eq!(read("data:,a 1x"), [one("data:,a", Density(1.0))]);
    }
}
