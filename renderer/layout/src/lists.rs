//! css-lists-3 §3 Markers, and what css-content-3 §2 has in `content` beside strings: numbers and quotation marks. Which counters the lists of
//! HTML have, and where a marker stands beside its item, is as Chrome 159 has it (Blink's ListMarker).
//!
//! Residual. Not covered: `list-style-image` and other images in `content`, for which the marker of `list-style-type` stands, and the
//! quotation marks of other languages than English where `quotes` is `auto`. The next diffs build: a picture as an item of a line, and the
//! delimiters of the CLDR. Absence shows as: a disc where a page has a picture of its own, and “ around what is quoted in German.

use crate::counters::{Counters, Says};
use crate::lines::Metrics;
use crate::style::{BoxStyle, Length, Outer, TextStyle};
use crate::tree::Source;
use crate::unit::LayoutUnit;
use renderer_content::store::Name;
use renderer_css::counter_style::{CounterStyle, CounterStyles, Mark};
use renderer_css::grammar::Grammar;
use renderer_css::style::{Computed, Style};
use renderer_css::value::Item as Value;
use renderer_dom::node::Node;
use renderer_dom::{Kind, QName, Tree, attributes};
use renderer_heap::{Mem, Ref};
use renderer_js::store::Store;
use renderer_js::text;

/// The counter of list items, and what no style can name: the number of a marker, and how deep quotation marks are nested.
const LIST_ITEM: &str = "list-item";
const NUMBERS: &str = "numbers of markers";
const QUOTES: &str = "quotes of a document";

fn attribute(store: &Store, mem: &Mem, r: Ref<Node>, name: &str) -> Option<String> {
    let value = attributes::get(mem, r, QName::plain(store.name(name)))?;
    Some(text::whole(store, mem, value).to_string())
}

/// HTML §2.3.4.1 Signed integers.
fn integer(text: &str) -> Option<i32> {
    let text = text.trim_start_matches(['\t', '\n', '\x0C', '\r', ' ']);
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    let end = digits.find(|c: char| !c.is_ascii_digit());
    let digits = &digits[..end.unwrap_or(digits.len())];
    let value: i32 = digits.parse().ok()?;
    Some(if text.starts_with('-') { -value } else { value })
}

fn tag(store: &Store, mem: &Mem, r: Ref<Node>) -> String {
    let name = mem.get(r).name();
    match name.is_html() {
        true => store.text(name.local()).to_string(),
        false => String::new(),
    }
}

/// HTML §4.4.5 "starting value" of a list that counts down: how many items are its own.
fn count(store: &Store, mem: &Mem, list: Ref<Node>) -> i32 {
    let mut next = mem.get(list).first().some();
    let mut count = 0;
    while let Some(r) = next {
        let node = mem.get(r);
        let tag = match node.kind() {
            Kind::Element => tag(store, mem, r),
            _ => String::new(),
        };
        count += i32::from(tag == "li");
        let is_list = matches!(&tag[..], "ol" | "ul" | "menu" | "dir");
        let down = node.first().some().filter(|_| !is_list);
        next = down.or_else(|| {
            let mut at = r;
            loop {
                if let Some(behind) = mem.get(at).next().some() {
                    return Some(behind);
                }
                at = mem.get(at).parent();
                if at == list {
                    return None;
                }
            }
        });
    }
    count
}

/// What an element does to a counter.
pub struct Does {
    pub name: Name,
    pub says: Says,
    /// What the items of a list go on by that it begins.
    pub step: i32,
    /// The counter is there for what is in the element alone.
    pub is_inside: bool,
}

/// What an element does to the counters: what its style says, and css-lists-3 §4.6 The Implicit list-item Counter.
///
/// The numbers of markers are a counter of their own beside `list-item`. As in Chrome 159 one that a list begins is there for that list alone,
/// what the style of an `ol` resets does not count for it, and the `value` of an item counts for the items behind it.
pub fn does(
    store: &Store,
    mem: &Mem,
    r: Ref<Node>,
    is_item: bool,
    said: &[(Name, Says)],
    counters: &Counters,
) -> Vec<Does> {
    let new = |name: Name, says: Says| Does {
        name,
        says,
        step: 1,
        is_inside: false,
    };
    let mut all: Vec<Does> = said.iter().map(|(name, says)| new(*name, *says)).collect();
    let tag = tag(store, mem, r);
    let is_list = matches!(&tag[..], "ol" | "ul" | "menu" | "dir");
    if !is_item && !is_list {
        return all;
    }
    let item = store.name(LIST_ITEM);
    let own = said.iter().find(|(name, _)| *name == item);
    let own = own.map(|(_, says)| *says);
    let set = match tag == "li" && is_item {
        true => attribute(store, mem, r, "value").and_then(|text| integer(&text)),
        false => None,
    };
    let numbers = store.name(NUMBERS);
    let (mut number, mut plain) = (
        new(numbers, own.unwrap_or_default()),
        new(item, Says::default()),
    );
    if is_list {
        let (mut step, mut from) = (1, 0);
        if tag == "ol" {
            let start = attribute(store, mem, r, "start").and_then(|text| integer(&text));
            let is_reversed = attribute(store, mem, r, "reversed").is_some();
            let start = start.unwrap_or_else(|| if is_reversed { count(store, mem, r) } else { 1 });
            step = if is_reversed { -1 } else { 1 };
            from = start.saturating_sub(step);
        }
        (plain.says.reset, plain.step) = (Some(from), step);
        number.says = Says {
            reset: Some(from),
            ..Says::default()
        };
        (number.step, number.is_inside) = (step, true);
    } else {
        number.says.add = number.says.add.or(Some(counters.step(numbers)));
        number.says.set = number.says.set.or(set);
        // One that says its value begins a counter that later items do not see.
        plain.says = match set {
            Some(_) => Says {
                reset: set,
                ..Says::default()
            },
            None => Says {
                add: Some(counters.step(item)),
                ..Says::default()
            },
        };
    }
    all.push(number);
    all.extend(own.is_none().then_some(plain));
    all
}

/// What a `<counter-style>` or a string is written by.
pub enum Written {
    Nothing,
    Text(String),
    By(Box<CounterStyle>),
}

impl Written {
    /// Of the items of a value.
    fn of(store: &Store, styles: &CounterStyles, value: &Computed, items: &[Value]) -> Written {
        let words = &Grammar::get().keywords;
        let text = |at: u32| value.values().texts[at as usize].to_string();
        let named = |name: &str| Written::By(Box::new(styles.get(name)));
        match items {
            [] => named("decimal"),
            [Value::String(at)] => Written::Text(text(*at)),
            [Value::Ident(name)] => named(&store.text(*name).to_string()),
            [Value::Keyword(word)] if words.name(*word) == "none" => Written::Nothing,
            [Value::Keyword(word)] => named(words.name(*word)),
            // css-counter-styles-3 §4 symbols().
            [Value::Function(..), rest @ ..] => {
                let mut kind = "symbolic";
                let mut symbols = Vec::new();
                for item in rest {
                    match item {
                        Value::Keyword(word) => kind = words.name(*word),
                        Value::String(at) => symbols.push(text(*at)),
                        _ => {}
                    }
                }
                let style = CounterStyle::of_symbols(kind, symbols);
                style.map_or_else(|| named("decimal"), |style| Written::By(Box::new(style)))
            }
            _ => unreachable!("the grammar has no other"),
        }
    }
}

/// What a marker shows.
pub enum Shows {
    Mark(Mark),
    Text(Vec<u16>),
}

/// css-lists-3 §3.2 Generating Marker Contents, of an item whose style is `style`, where `content` of its marker is `normal`.
pub fn marker(source: &dyn Source, style: &Style, counters: &mut Counters) -> Option<Shows> {
    let (store, value) = (source.store(), style.named("list-style-type"));
    let text = match Written::of(store, source.counters(), value, value.items()) {
        Written::Nothing => return None,
        Written::Text(text) => text,
        Written::By(by) => match by.mark() {
            Some(mark) => return Some(Shows::Mark(mark)),
            None => {
                let number = counters.last(store.name(NUMBERS));
                source.counters().marker(&by, number)
            }
        },
    };
    Some(Shows::Text(text.encode_utf16().collect()))
}

/// css-content-3 §2: the text of a value of `content`, and what of it is not built.
pub fn content(
    source: &dyn Source,
    style: &Style,
    counters: &mut Counters,
) -> (Vec<u16>, Option<&'static str>) {
    let (store, value) = (source.store(), style.named("content"));
    let words = &Grammar::get().keywords;
    let (mut units, mut gap): (Vec<u16>, _) = (Vec::new(), None);
    let items = value.items();
    let mut at = 0;
    while let Some(item) = items.get(at) {
        at += 1;
        match *item {
            Value::String(of) => units.extend(value.values().texts[of as usize].units()),
            // Behind it stands what is read aloud.
            Value::Slash => break,
            Value::Function(name, count) if words.name(name).starts_with("counter") => {
                let args = &items[at..at + count as usize];
                at += count as usize;
                let args = args.iter().filter(|item| !matches!(item, Value::Comma));
                let args: Vec<Value> = args.copied().collect();
                let text = counted(
                    source,
                    value,
                    words.name(name) == "counters",
                    &args,
                    counters,
                );
                units.extend(text.encode_utf16());
            }
            Value::Keyword(word) if words.name(word).ends_with("-quote") => {
                units.extend(quoted(store, style, words.name(word), counters).encode_utf16());
            }
            Value::Function(_, count) => {
                at += count as usize;
                gap = Some("an image in `content`");
            }
            _ => gap = Some("an image in `content`"),
        }
    }
    (units, gap)
}

/// css-lists-3 §4.7 Outputting Counters: counter() and counters().
fn counted(
    source: &dyn Source,
    value: &Computed,
    is_of_all: bool,
    args: &[Value],
    counters: &mut Counters,
) -> String {
    let Some((Value::Ident(name), rest)) = args.split_first() else {
        unreachable!("the grammar has a name first");
    };
    let (between, rest) = match rest {
        [Value::String(at), rest @ ..] if is_of_all => {
            (value.values().texts[*at as usize].to_string(), rest)
        }
        _ => (String::new(), rest),
    };
    let numbers = match is_of_all {
        true => counters.all(*name),
        false => vec![counters.last(*name)],
    };
    let styles = source.counters();
    match Written::of(source.store(), styles, value, rest) {
        Written::Nothing => String::new(),
        Written::Text(text) => text,
        Written::By(by) => {
            let all: Vec<String> = numbers
                .iter()
                .map(|value| styles.write(&by, *value))
                .collect();
            all.join(&between)
        }
    }
}

/// css-content-3 §2.4.2: a quotation mark as deep as those before it have it.
fn quoted(store: &Store, style: &Style, word: &str, counters: &mut Counters) -> String {
    let name = store.name(QUOTES);
    let depth = counters.last(name);
    let opens = word.ends_with("open-quote");
    // One that closes nothing is not written.
    if !opens && depth == 0 {
        return String::new();
    }
    let add = |by: i32| Says {
        add: Some(by),
        ..Says::default()
    };
    counters.say(name, add(if opens { 1 } else { -1 }), 0, None);
    if word.starts_with("no-") {
        return String::new();
    }
    let value = style.named("quotes");
    let own = value.items().iter().filter_map(|item| match item {
        Value::String(at) => Some(value.values().texts[*at as usize].to_string()),
        _ => None,
    });
    let mut own: Vec<String> = own.collect();
    if own.is_empty() {
        if crate::style::word(style, "quotes") == "none" {
            return String::new();
        }
        own = ["“", "”", "‘", "’"].map(str::to_owned).to_vec();
    }
    let depth = if opens { depth } else { depth - 1 } as usize;
    let pair = depth.min(own.len() / 2 - 1);
    own[pair * 2 + usize::from(!opens)].clone()
}

/// How wide the box of a mark is, in a text of a size.
pub fn width(mark: Mark, metrics: Metrics, size: f32) -> LayoutUnit {
    match mark {
        _ if size == 0.0 => LayoutUnit::ZERO,
        Mark::Open | Mark::Closed => disclosure(size),
        _ => LayoutUnit::whole((ascent(metrics) * 2 / 3 + 1) / 2 + 2),
    }
}

fn ascent(metrics: Metrics) -> i32 {
    metrics.ascent.pixels() as i32
}

fn disclosure(size: f32) -> LayoutUnit {
    LayoutUnit::of((f64::from(size) * 0.66) as f32)
}

/// How far from the start of an item's border box its marker stands that is beside it: of so wide a text, or of a mark.
pub fn start(mark: Option<Mark>, metrics: Metrics, size: f32, width: LayoutUnit) -> LayoutUnit {
    let offset = match mark {
        None => return -width,
        Some(Mark::Open | Mark::Closed) => disclosure(size),
        Some(_) => LayoutUnit::whole(ascent(metrics) * 2 / 3),
    };
    -offset - LayoutUnit::whole(8)
}

/// Where a mark is drawn, from the corner of its text on: its corner and its size.
pub fn place(mark: Mark, metrics: Metrics, size: f32) -> [[LayoutUnit; 2]; 2] {
    let above = ascent(metrics);
    match mark {
        Mark::Open | Mark::Closed => {
            let size = disclosure(size);
            [[LayoutUnit::ZERO, metrics.ascent - size], [size; 2]]
        }
        _ => {
            let side = LayoutUnit::whole((above * 2 / 3 + 1) / 2);
            let top = LayoutUnit::whole(3 * (above - above * 2 / 3) / 2);
            [[LayoutUnit::whole(1), top], [side; 2]]
        }
    }
}

/// The inline box of a marker in the lines of its item, which has this text.
pub fn inside(mark: Option<Mark>, text: &TextStyle) -> BoxStyle {
    let size = text.font.size.get();
    let mut style = BoxStyle {
        outer: Outer::Inline,
        ..BoxStyle::anonymous()
    };
    let mut margins = match mark {
        None => return style,
        Some(Mark::Open | Mark::Closed) => [0.0, 0.4 * size],
        Some(_) => [-1.0, size],
    };
    if text.is_rtl {
        margins.reverse();
    }
    let of = |length: f32| Some(Length::Of(LayoutUnit::of(length)));
    style.margin[crate::style::LEFT] = of(margins[0]);
    style.margin[crate::style::RIGHT] = of(margins[1]);
    style
}
