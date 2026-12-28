//! SVG 2 §5 Document Structure and §12.4 The foreignObject element: which elements of a drawing are rendered, and the boxes in it.

use crate::style::{Length, Size, Styles};
use crate::unit::LayoutUnit;
use renderer_css::style::Style;
use renderer_dom::{Kind, Node, QName, Space, Tree as _, attributes, node};
use renderer_heap::{Mem, Ref};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use std::sync::Arc;

/// The languages that the person reads, the first the most: HTML §8.10.1.3 `navigator.languages`.
pub const LANGUAGES: [&str; 2] = ["en-US", "en"];

/// Elements that are painted where something names them and not where they are.
const UNSEEN: [&str; 18] = [
    "clipPath",
    "defs",
    "desc",
    "filter",
    "linearGradient",
    "marker",
    "mask",
    "metadata",
    "pattern",
    "radialGradient",
    "script",
    "stop",
    "style",
    "symbol",
    "title",
    "view",
    "animate",
    "set",
];

/// What an attribute without a namespace says.
pub fn attribute(store: &Store, mem: &Mem, r: Ref<Node>, name: &str) -> Option<String> {
    let name = store.name(name);
    let value = attributes::animated(store, mem, r, name)
        .or_else(|| attributes::get(mem, r, QName::plain(name)))?;
    Some(text::whole(store, mem, value).to_string())
}

/// The local name of an element of SVG, or none of another node.
pub fn tag(store: &Store, mem: &Mem, r: Ref<Node>) -> Option<String> {
    let of = mem.get(r);
    let is_svg = of.is_a(Kind::Element) && of.name().space() == Space::Svg;
    is_svg.then(|| store.text(of.name().local()).to_string())
}

/// §5.7.2 "Conditional processing", as SVGTests::IsValid has it.
fn is_valid(store: &Store, mem: &Mem, r: Ref<Node>) -> bool {
    const KNOWN: [&str; 2] = [
        "http://www.w3.org/1999/xhtml",
        "http://www.w3.org/1998/Math/MathML",
    ];
    let reads = |said: &str| {
        LANGUAGES.iter().any(|language| {
            let start = said.get(..language.len());
            let is_same = start.is_some_and(|start| start.eq_ignore_ascii_case(language));
            is_same && matches!(said.as_bytes().get(language.len()), None | Some(b'-'))
        })
    };
    let languages = attribute(store, mem, r, "systemLanguage");
    let asked = attribute(store, mem, r, "requiredExtensions");
    languages.is_none_or(|all| all.split(',').any(|said| reads(said.trim_ascii())))
        && asked.is_none_or(|all| {
            let mut all = all.split_ascii_whitespace().peekable();
            all.peek().is_some() && all.all(|of| KNOWN.contains(&of))
        })
}

/// Whether a node is an element that is rendered in what has it, unless a style says otherwise.
pub fn may_be_seen(store: &Store, mem: &Mem, r: Ref<Node>) -> bool {
    let tag = tag(store, mem, r);
    tag.is_some_and(|tag| !UNSEEN.contains(&&tag[..])) && is_valid(store, mem, r)
}

/// Whether a node is a text that a drawing shows.
pub fn is_text(store: &Store, mem: &Mem, r: Ref<Node>) -> bool {
    let of = mem.get(r);
    if !matches!(of.kind(), Kind::Text | Kind::CDataSection) {
        return false;
    }
    let name = mem.get(of.parent()).name();
    let tag = store.text(name.local()).to_string();
    name.space() == Space::Svg && matches!(&tag[..], "text" | "tspan" | "a" | "textPath")
}

/// The same where it is. §5.7.3 The switch element: of what is in one that is the first that may be.
pub fn is_seen(store: &Store, mem: &Mem, r: Ref<Node>) -> bool {
    if !may_be_seen(store, mem, r) {
        return false;
    }
    let parent = mem.get(r).parent().some();
    if parent.is_none_or(|parent| mem.get(parent).name() != QName::svg(store.name("switch"))) {
        return true;
    }
    let is_one = |r: &Ref<Node>| self::tag(store, mem, *r).is_some() && is_valid(store, mem, *r);
    let mut all = node::children(mem, parent.expect("it was looked at"));
    all.find(is_one) == Some(r)
}

/// §8.6 The viewBox attribute, a list of four numbers whose size is not negative.
pub fn view_box(store: &Store, mem: &Mem, r: Ref<Node>) -> Option<[f64; 4]> {
    let text = attribute(store, mem, r, "viewBox")?;
    let parts = text.split(|c: char| c == ',' || c.is_ascii_whitespace());
    let parts = parts.filter(|part| !part.is_empty());
    let all: Vec<f64> = parts.map(|part| part.parse().ok()).collect::<Option<_>>()?;
    let of: [f64; 4] = all.try_into().ok()?;
    (of[2] >= 0.0 && of[3] >= 0.0).then_some(of)
}

/// The size of a viewport in a drawing, which is that of the content box of the whole along an axis that has none.
pub type Port = [Option<LayoutUnit>; 2];

/// §8.2: the viewport that an element stands in, by the way down to it from the outermost `svg`, each with its style.
///
/// Residual. Not covered: an `svg` in another that is a share of the content box of the outermost one. The next diff builds: a share of a share
/// as a length. Absence shows as: what is a share of such a one is as large as if it were one of the outermost.
pub fn port(
    store: &Store,
    mem: &Mem,
    styles: &mut Styles,
    way: &[(Ref<Node>, Arc<Style>)],
) -> Port {
    let mut port: Port = [None; 2];
    for (at, (r, style)) in way.iter().enumerate() {
        if mem.get(*r).name() != QName::svg(Name::SVG) {
            continue;
        }
        if at > 0 {
            let size = &styles.of(store, style).own.size;
            port = [0, 1].map(|axis: usize| match (&size[axis], port[axis]) {
                (Size::Of(Length::Of(size)), _) => Some(*size),
                (Size::Of(share), Some(whole)) => Some(share.get(whole)),
                (_, whole) => whole,
            });
        }
        if let Some([_, _, width, height]) = view_box(store, mem, *r) {
            port = [width, height].map(|side| Some(LayoutUnit::of(side as f32)));
        }
    }
    port
}
