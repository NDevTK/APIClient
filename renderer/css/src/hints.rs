//! HTML §15.2 The CSS user agent style sheet and presentational hints, and SVG 2 §6.6 Presentation attributes: what an element's
//! attributes say of its looks, as declarations in a text.
//!
//! Residual. Not covered: `link`, `vlink` and `alink` of a body, which are about other elements, and the margins that a frame gives its
//! document. The next diff that has frames builds them. Absence shows as: a page of the nineties whose links are blue.

use crate::svg_path;
use renderer_base::Text;
use renderer_content::store::Name;
use renderer_dom::{Attributes, Node, Space, Tree, attributes, node};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::object::ObjectValue;
use renderer_js::property;
use renderer_js::store::Store;
use renderer_js::text;
use std::fmt::Write;

/// SVG 2 §6.6: the attributes that are properties on every SVG element, which are not all of its table in Chrome 159.
const SVG: [&str; 59] = [
    "alignment-baseline",
    "baseline-shift",
    "buffered-rendering",
    "clip",
    "clip-path",
    "clip-rule",
    "color",
    "color-interpolation",
    "color-interpolation-filters",
    "color-rendering",
    "cursor",
    "direction",
    "display",
    "dominant-baseline",
    "fill",
    "fill-opacity",
    "fill-rule",
    "filter",
    "flood-color",
    "flood-opacity",
    "font-family",
    "font-size",
    "font-stretch",
    "font-style",
    "font-variant",
    "font-weight",
    "image-rendering",
    "letter-spacing",
    "lighting-color",
    "marker-end",
    "marker-mid",
    "marker-start",
    "mask",
    "mask-type",
    "opacity",
    "overflow",
    "paint-order",
    "pointer-events",
    "shape-rendering",
    "stop-color",
    "stop-opacity",
    "stroke",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-opacity",
    "stroke-width",
    "text-anchor",
    "text-decoration",
    "text-overflow",
    "text-rendering",
    "transform-origin",
    "unicode-bidi",
    "vector-effect",
    "visibility",
    "word-spacing",
    "writing-mode",
];
/// Those that a number is a length for.
const LENGTHS: [&str; 11] = [
    "font-size",
    "letter-spacing",
    "word-spacing",
    "width",
    "height",
    "x",
    "y",
    "cx",
    "cy",
    "r",
    "rx",
];

/// The elements that §2.2 of SVG 2 names for each geometry property.
fn geometry(tag: &str) -> &'static [&'static str] {
    match tag {
        "svg" | "image" | "foreignObject" | "use" | "mask" => &["x", "y", "width", "height"],
        "rect" => &["x", "y", "width", "height", "rx", "ry"],
        "circle" => &["cx", "cy", "r"],
        "ellipse" => &["cx", "cy", "rx", "ry"],
        _ => &[],
    }
}

struct Element<'a> {
    store: &'a Store,
    mem: &'a Mem,
    r: Ref<Node>,
    /// Its attributes without a namespace.
    all: Vec<(&'a Text, Value)>,
    /// Whether an animation has some of them be others.
    is_animated: bool,
}

/// The key under which an img element keeps the source of its picture that was chosen.
pub fn sides_key(store: &Store) -> Name {
    property::own_key(store, "sides")
}

impl<'a> Element<'a> {
    fn new(store: &'a Store, mem: &'a Mem, r: Ref<Node>) -> Element<'a> {
        let attributes = node::attributes(mem, r);
        let all = (0..).map_while(|at| Attributes::get(mem, attributes, at));
        let all = all.filter(|(name, _)| name.space() == Space::None);
        let is_animated = mem.get(r).name().space() == Space::Svg
            && property::kept(store, mem, r, attributes::animated_key(store)).is_some();
        Element {
            is_animated,
            store,
            mem,
            r,
            all: all
                .map(|(name, value)| (store.text(name.local()), value))
                .collect(),
        }
    }

    fn attribute(&self, name: &str) -> Option<String> {
        let is =
            |own: &Text| own.len() == name.len() && own.units().eq(name.bytes().map(u16::from));
        let value = self.all.iter().find(|(own, _)| is(own))?.1;
        let units = text::units(self.store, self.mem, value);
        Some(String::from_utf16_lossy(&units))
    }

    /// The attribute of an element of a drawing, where an animation may have it be another.
    fn animated(&self, name: &str) -> Option<String> {
        let (store, mem) = (self.store, self.mem);
        let made = self.is_animated.then(|| store.name(name));
        match made.and_then(|name| attributes::animated(store, mem, self.r, name)) {
            Some(value) => Some(text::whole(store, mem, value).to_string()),
            None => self.attribute(name),
        }
    }

    /// HTML §4.8.4.1 "dimension attribute source" of an img element: a source of its picture that has the width or the height, or itself.
    fn side(&self, name: &str) -> Option<String> {
        let kept = property::kept(self.store, self.mem, self.r, sides_key(self.store));
        let from = kept.and_then(ObjectValue::as_object);
        let Some(from) = from.filter(|from| *from != self.r) else {
            return self.attribute(name);
        };
        let from = Element::new(self.store, self.mem, from);
        match from.attribute("width").or(from.attribute("height")) {
            Some(_) => from.attribute(name),
            None => self.attribute(name),
        }
    }

    fn word(&self, name: &str) -> Option<String> {
        self.attribute(name)
            .map(|value| value.trim().to_ascii_lowercase())
    }

    fn tag(&self) -> String {
        self.store
            .text(self.mem.get(self.r).name().local())
            .to_string()
    }

    /// The nearest element around that has the tag, looked for through the parts of a table.
    fn table(&self) -> Option<Element<'a>> {
        let mut at = self.mem.get(self.r).parent().some()?;
        loop {
            let element = Element::new(self.store, self.mem, at);
            if !self.mem.get(at).is_a(renderer_dom::Kind::Element) {
                return None;
            }
            match element.tag().as_str() {
                "table" => return Some(element),
                "tr" | "tbody" | "thead" | "tfoot" => {}
                _ => return None,
            }
            at = self.mem.get(at).parent().some()?;
        }
    }
}

/// The declarations of the element's hints, empty where it has none.
pub fn hints(store: &Store, mem: &Mem, r: Ref<Node>) -> String {
    let mut to = String::new();
    let node = mem.get(r);
    let name = node.name();
    if name.space() == Space::Svg {
        svg(&Element::new(store, mem, r), &mut to);
        return to;
    }
    if node::attributes(mem, r) == Default::default()
        && !matches!(store.text(name.local()).to_string().as_str(), "td" | "th")
    {
        return to;
    }
    let element = Element::new(store, mem, r);
    if let Some(lang) = element.attribute("lang") {
        locale(&lang, &mut to);
    }
    if name.is_html() {
        html(&element, &mut to);
    }
    to
}

fn locale(lang: &str, to: &mut String) {
    if lang.is_empty() {
        put(to, "-webkit-locale", "auto");
    } else {
        let quoted = lang
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\a ");
        put(to, "-webkit-locale", &format!("\"{quoted}\""));
    }
}

fn put(to: &mut String, name: &str, value: &str) {
    write!(to, "{name}:{value};").expect("a String takes all");
}

/// Whether the value stands in a declaration as it is: what the author wrote ends none and opens nothing.
fn is_plain(value: &str) -> bool {
    !value.contains([';', '{', '}', '!', '\\'])
        && value.matches('(').count() == value.matches(')').count()
        && value.matches(['"', '\'']).count().is_multiple_of(2)
        && !value.contains("/*")
}

fn svg(element: &Element<'_>, to: &mut String) {
    if element.all.is_empty() && !element.is_animated {
        return;
    }
    if let Some(lang) = element.attribute("lang") {
        locale(&lang, to);
    }
    let tag = element.tag();
    let mut all: Vec<&str> = SVG.to_vec();
    all.extend(geometry(&tag));
    for name in all {
        let Some(value) = element.animated(name).filter(|value| is_plain(value)) else {
            continue;
        };
        let value = value.trim();
        let number = value.parse::<f64>().is_ok() && !value.contains(['n', 'i']);
        if number && (LENGTHS.contains(&name) || name == "ry") {
            put(to, name, &format!("{value}px"));
        } else {
            put(to, name, value);
        }
    }
    if tag == "path"
        && let Some(path) = element.animated("d")
    {
        let units: Vec<u16> = path.encode_utf16().collect();
        let (segments, _) = svg_path::begun(&units);
        if !segments.is_empty() {
            put(
                to,
                "d",
                &format!("path(\"{}\")", svg_path::write(&segments)),
            );
        }
    }
    let attribute = match tag.as_str() {
        "linearGradient" | "radialGradient" => "gradientTransform",
        "pattern" => "patternTransform",
        _ => "transform",
    };
    if let Some(transform) = element
        .animated(attribute)
        .and_then(|text| transform(&text))
    {
        put(to, "transform", &transform);
    }
}

/// css-transforms-1 §6 The SVG transform Attribute: the list as the property writes it.
fn transform(text: &str) -> Option<String> {
    let mut to = String::new();
    let mut rest = text.trim();
    while !rest.is_empty() {
        let (name, behind) = rest.split_once('(')?;
        let (arguments, behind) = behind.split_once(')')?;
        let numbers: Option<Vec<f64>> = numbers(arguments);
        let numbers = numbers?;
        match (name.trim(), &numbers[..]) {
            ("translate", [x]) => write!(to, "translate({x}px)"),
            ("translate", [x, y]) => write!(to, "translate({x}px,{y}px)"),
            ("scale", [x]) => write!(to, "scale({x})"),
            ("scale", [x, y]) => write!(to, "scale({x},{y})"),
            ("rotate", [a]) => write!(to, "rotate({a}deg)"),
            ("rotate", [a, x, y]) => {
                write!(
                    to,
                    "translate({x}px,{y}px) rotate({a}deg) translate({}px,{}px)",
                    -x, -y
                )
            }
            ("skewX", [a]) => write!(to, "skewX({a}deg)"),
            ("skewY", [a]) => write!(to, "skewY({a}deg)"),
            ("matrix", [a, b, c, d, e, f]) => write!(to, "matrix({a},{b},{c},{d},{e},{f})"),
            _ => return None,
        }
        .expect("a String takes all");
        to.push(' ');
        rest = behind.trim_start_matches([' ', ',', '\t', '\n', '\r']);
    }
    Some(to).filter(|to| !to.is_empty())
}

/// Numbers with spaces or a comma between, or with nothing where a sign or a point tells them apart.
fn numbers(text: &str) -> Option<Vec<f64>> {
    let mut all = Vec::new();
    let mut one = String::new();
    let mut end = |one: &mut String| {
        let number = if one.is_empty() {
            None
        } else {
            Some(one.parse::<f64>())
        };
        one.clear();
        number.transpose().ok().map(|number| all.extend(number))
    };
    for c in text.chars() {
        let begins = match c {
            '+' | '-' => !one.is_empty() && !one.ends_with(['e', 'E']),
            '.' => one.contains('.') && !one.contains(['e', 'E']),
            _ => false,
        };
        if begins || c == ',' || c.is_whitespace() {
            end(&mut one)?;
        }
        if c != ',' && !c.is_whitespace() {
            one.push(c);
        }
    }
    end(&mut one)?;
    Some(all)
}

/// HTML §2.3.4.4 Percentages and lengths: the rules for parsing dimension values.
fn dimension(text: &str) -> Option<String> {
    let text = text.trim_start_matches([' ', '\t', '\n', '\x0C', '\r']);
    let digits = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    if digits == 0 {
        return None;
    }
    let mut end = digits;
    if let Some(behind) = text[end..].strip_prefix('.') {
        let more = behind
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(behind.len());
        end += if more > 0 { more + 1 } else { 0 };
    }
    let unit = if text[end..].starts_with('%') || text[end..].starts_with(".%") {
        "%"
    } else {
        "px"
    };
    Some(format!("{}{unit}", &text[..end]))
}

/// A dimension that is not zero.
fn nonzero(text: &str) -> Option<String> {
    let value = dimension(text)?;
    let number = value.trim_end_matches(['%', 'p', 'x']);
    (number.parse::<f64>() != Ok(0.0)).then_some(value)
}

/// HTML §2.3.4.2: the rules for parsing non-negative integers.
pub fn integer(text: &str) -> Option<u32> {
    let text = text.trim_start();
    let text = text.strip_prefix('+').unwrap_or(text);
    let digits = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    text[..digits].parse().ok()
}

/// HTML §2.3.6 Colors: the rules for parsing a legacy color value.
fn color(text: &str) -> Option<String> {
    let text = text.trim_matches([' ', '\t', '\n', '\x0C', '\r']);
    if text.is_empty() || text.eq_ignore_ascii_case("transparent") {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    if crate::color::NAMED.iter().any(|(name, _)| *name == lower) {
        return Some(lower);
    }
    let hex = |c: char| c.is_ascii_hexdigit();
    if text.len() == 4 && text.starts_with('#') && text[1..].chars().all(hex) {
        return Some(text.into());
    }
    let mut units: Vec<char> = Vec::new();
    for c in text.chars() {
        units.push(c);
        if c as u32 > 0xFFFF {
            units.push('0');
        }
    }
    units.truncate(128);
    if units.first() == Some(&'#') {
        units.remove(0);
    }
    let mut units: Vec<char> = units
        .iter()
        .map(|c| if hex(*c) { *c } else { '0' })
        .collect();
    while units.is_empty() || !units.len().is_multiple_of(3) {
        units.push('0');
    }
    let mut length = units.len() / 3;
    let mut parts: Vec<Vec<char>> = units.chunks(length).map(<[char]>::to_vec).collect();
    if length > 8 {
        parts
            .iter_mut()
            .for_each(|part| *part = part[length - 8..].to_vec());
        length = 8;
    }
    while length > 2 && parts.iter().all(|part| part[0] == '0') {
        parts.iter_mut().for_each(|part| *part = part[1..].to_vec());
        length -= 1;
    }
    let mut to = String::from("#");
    for part in parts {
        let part: String = part.into_iter().take(2).collect();
        write!(to, "{part:0>2}").expect("a String takes all");
    }
    Some(to)
}

fn html(element: &Element<'_>, to: &mut String) {
    let tag = element.tag();
    let tag = tag.as_str();
    let given = |name: &str| element.attribute(name);
    let is_image = tag == "input" && element.word("type").as_deref() == Some("image");
    // §15.4.3 and §15.3.8: the sizes.
    let sized = is_image
        || matches!(
            tag,
            "img"
                | "iframe"
                | "embed"
                | "object"
                | "video"
                | "table"
                | "td"
                | "th"
                | "marquee"
                | "col"
                | "colgroup"
                | "tr"
                | "thead"
                | "tbody"
                | "tfoot"
        );
    if sized {
        let read = |name: &str| match tag {
            "td" | "th" | "col" => given(name).and_then(|value| nonzero(&value)),
            "img" => element.side(name).and_then(|value| dimension(&value)),
            _ => given(name).and_then(|value| dimension(&value)),
        };
        if !matches!(tag, "tr" | "thead" | "tbody" | "tfoot")
            && let Some(width) = read("width")
        {
            put(to, "width", &width);
        }
        if !matches!(tag, "col" | "colgroup")
            && let Some(height) = read("height")
        {
            put(to, "height", &height);
        }
    }
    if is_image || matches!(tag, "img" | "video" | "canvas") {
        let side = |name: &str| {
            let given = if tag == "img" {
                element.side(name)
            } else {
                given(name)
            };
            given
                .and_then(|value| dimension(&value))
                .filter(|v| !v.ends_with('%'))
        };
        if let (Some(width), Some(height)) = (side("width"), side("height")) {
            let plain = |side: &str| side.trim_end_matches("px").to_owned();
            put(
                to,
                "aspect-ratio",
                &format!("auto {} / {}", plain(&width), plain(&height)),
            );
        }
    }
    let embedded = is_image
        || matches!(
            tag,
            "img" | "iframe" | "embed" | "object" | "applet" | "marquee"
        );
    if embedded {
        for (name, sides) in [
            ("hspace", ["margin-left", "margin-right"]),
            ("vspace", ["margin-top", "margin-bottom"]),
        ] {
            if let Some(space) = given(name).and_then(|value| dimension(&value)) {
                sides.iter().for_each(|side| put(to, side, &space));
            }
        }
        if let Some(border) = given("border").and_then(|value| integer(&value))
            && tag != "iframe"
        {
            put(to, "border", &format!("{border}px solid"));
        }
        if tag == "iframe"
            && given("frameborder").is_some_and(|value| integer(&value).unwrap_or(0) == 0)
        {
            put(to, "border-width", "0");
        }
        match element.word("align").as_deref() {
            Some("left") => put(to, "float", "left"),
            Some("right") => put(to, "float", "right"),
            Some("top") => put(to, "vertical-align", "top"),
            Some("absmiddle" | "abscenter") => put(to, "vertical-align", "middle"),
            Some("middle" | "center") => put(to, "vertical-align", "-webkit-baseline-middle"),
            Some("absbottom") => put(to, "vertical-align", "bottom"),
            Some("texttop") => put(to, "vertical-align", "text-top"),
            Some("bottom" | "baseline") => put(to, "vertical-align", "baseline"),
            _ => {}
        }
    }
    let table_part = matches!(
        tag,
        "table" | "thead" | "tbody" | "tfoot" | "tr" | "td" | "th"
    );
    if (table_part || matches!(tag, "body" | "marquee"))
        && let Some(color) = given("bgcolor").and_then(|value| color(&value))
    {
        put(to, "background-color", &color);
    }
    if (table_part || tag == "body")
        && let Some(url) = given("background").filter(|url| !url.trim().is_empty())
    {
        let url = url
            .trim()
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "");
        put(to, "background-image", &format!("url(\"{url}\")"));
    }
    match tag {
        "body" => {
            if let Some(color) = given("text").and_then(|value| color(&value)) {
                put(to, "color", &color);
            }
            for (names, sides) in [
                (
                    ["marginheight", "topmargin"],
                    ["margin-top", "margin-bottom"],
                ),
                (
                    ["marginwidth", "leftmargin"],
                    ["margin-left", "margin-right"],
                ),
            ] {
                let margin = names.iter().find_map(|name| integer(&given(name)?));
                if let Some(margin) = margin {
                    sides
                        .iter()
                        .for_each(|side| put(to, side, &format!("{margin}px")));
                }
            }
        }
        "font" => {
            if let Some(color) = given("color").and_then(|value| color(&value)) {
                put(to, "color", &color);
            }
            if let Some(face) = given("face").filter(|face| is_plain(face)) {
                put(to, "font-family", &face);
            }
            if let Some(size) = given("size").and_then(|value| font_size(&value)) {
                put(to, "font-size", size);
            }
        }
        "br" => match element.word("clear").as_deref() {
            Some(side @ ("left" | "right")) => put(to, "clear", side),
            Some("all" | "both") => put(to, "clear", "both"),
            _ => {}
        },
        "hr" => {
            let (color, size) = (
                given("color"),
                given("size").and_then(|value| integer(&value)),
            );
            if color.is_some() || given("noshade").is_some() {
                put(to, "border-style", "solid");
                put(to, "background-color", "gray");
            }
            if let Some(color) = color.and_then(|value| self::color(&value)) {
                put(to, "border-color", &color);
                put(to, "background-color", &color);
            }
            match size {
                Some(0 | 1) => put(to, "border-bottom-width", "0"),
                Some(size) => put(to, "height", &format!("{}px", size - 2)),
                None => {}
            }
            if let Some(width) = given("width").and_then(|value| dimension(&value)) {
                put(to, "width", &width);
            }
            match element.word("align").as_deref() {
                Some("left") => to.push_str("margin-left:0;margin-right:auto;"),
                Some("right") => to.push_str("margin-left:auto;margin-right:0;"),
                Some(_) => to.push_str("margin-left:auto;margin-right:auto;"),
                None => {}
            }
        }
        "pre" if given("wrap").is_some() => put(to, "white-space", "pre-wrap"),
        "textarea" => match element.word("wrap").as_deref() {
            Some("off") => put(to, "white-space", "pre"),
            Some(_) => put(to, "white-space", "pre-wrap"),
            None => {}
        },
        "ol" | "ul" | "li" => {
            let kind = given("type").and_then(|kind| {
                Some(match kind.trim() {
                    "1" => "decimal",
                    "a" => "lower-alpha",
                    "A" => "upper-alpha",
                    "i" => "lower-roman",
                    "I" => "upper-roman",
                    kind => match kind.to_ascii_lowercase().as_str() {
                        "disc" => "disc",
                        "circle" => "circle",
                        "square" => "square",
                        "none" => "none",
                        _ => return None,
                    },
                })
            });
            if let Some(kind) = kind {
                put(to, "list-style-type", kind);
            }
        }
        "caption" if element.word("align").as_deref() == Some("bottom") => {
            put(to, "caption-side", "bottom")
        }
        "legend" => {
            // By selectors in Chrome 159, which take no spaces.
            let align = given("align").map(|align| align.to_ascii_lowercase());
            if let Some(side @ ("left" | "right" | "center")) = align.as_deref() {
                put(to, "justify-self", side);
            }
        }
        "table" => table(element, to),
        _ => {}
    }
    text_align(tag, element, to);
    if matches!(
        tag,
        "td" | "th" | "tr" | "thead" | "tbody" | "tfoot" | "col" | "colgroup"
    ) && let Some(side @ ("top" | "middle" | "bottom" | "baseline")) =
        element.word("valign").as_deref()
    {
        put(to, "vertical-align", side);
    }
    if matches!(tag, "td" | "th") {
        if given("nowrap").is_some() {
            put(to, "white-space", "nowrap");
        }
        if let Some(table) = element.table() {
            cell(&table, to);
        }
    }
    if let Some(editable) = element.word("contenteditable") {
        match editable.as_str() {
            "" | "true" => {
                to.push_str("-webkit-user-modify:read-write;overflow-wrap:break-word;-webkit-line-break:after-white-space;");
            }
            "plaintext-only" => {
                to.push_str("-webkit-user-modify:read-write-plaintext-only;overflow-wrap:break-word;-webkit-line-break:after-white-space;");
            }
            "false" => put(to, "-webkit-user-modify", "read-only"),
            _ => {}
        }
    }
    match element.word("draggable").as_deref() {
        Some("true") => to.push_str("-webkit-user-drag:element;user-select:none;"),
        Some("false") => put(to, "-webkit-user-drag", "none"),
        _ => {}
    }
}

/// §15.3.4: the rules for parsing a legacy font size.
fn font_size(text: &str) -> Option<&'static str> {
    let text = text.trim_start();
    let (from, digits) = match text.as_bytes().first()? {
        b'+' => (1, &text[1..]),
        b'-' => (-1, &text[1..]),
        _ => (0, text),
    };
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    let value: i64 = digits[..end].parse().ok()?;
    let value = if from == 0 { value } else { 3 + from * value };
    let sizes = [
        "x-small",
        "small",
        "medium",
        "large",
        "x-large",
        "xx-large",
        "xxx-large",
    ];
    Some(sizes[value.clamp(1, 7) as usize - 1])
}

/// HTML §15.3.3 Flow content has `align` for some elements. As in Chrome 159 it is one of all but these, with any alignment of a text.
fn text_align(tag: &str, element: &Element<'_>, to: &mut String) {
    const OTHERS: [&str; 12] = [
        "button", "caption", "embed", "hr", "iframe", "img", "input", "marquee", "object",
        "select", "table", "textarea",
    ];
    if OTHERS.contains(&tag) {
        return;
    }
    let is_part = matches!(
        tag,
        "col" | "colgroup" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr"
    );
    // These have the blocks in them go there as well.
    let is_divided = is_part || matches!(tag, "div" | "p");
    match element.word("align").as_deref() {
        Some("middle" | "center") if is_divided => put(to, "text-align", "-webkit-center"),
        Some(side @ ("left" | "right")) if is_divided => {
            put(to, "text-align", &format!("-webkit-{side}"))
        }
        Some("middle") => put(to, "text-align", "center"),
        Some("absmiddle") if is_part => put(to, "text-align", "center"),
        Some(
            side @ ("left" | "right" | "center" | "justify" | "start" | "end" | "match-parent"
            | "-webkit-left" | "-webkit-right" | "-webkit-center"),
        ) => put(to, "text-align", side),
        _ => {}
    }
}

fn table(element: &Element<'_>, to: &mut String) {
    let given = |name: &str| element.attribute(name);
    match element.word("align").as_deref() {
        Some(side @ ("left" | "right")) => put(to, "float", side),
        Some("center" | "middle") => put(to, "margin-inline", "auto"),
        _ => {}
    }
    if let Some(space) = given("cellspacing").and_then(|value| dimension(&value)) {
        put(to, "border-spacing", &space);
    }
    if let Some(color) = given("bordercolor").and_then(|value| color(&value)) {
        put(to, "border-color", &color);
    }
    let width = border(element);
    if let Some(width) = width {
        put(to, "border-width", &format!("{width}px"));
        if width > 0 {
            put(to, "border-style", "outset");
        }
    }
    let rules = element.word("rules");
    if matches!(
        rules.as_deref(),
        Some("none" | "groups" | "rows" | "cols" | "all")
    ) {
        put(to, "border-style", "hidden");
        put(to, "border-collapse", "collapse");
    }
    let frame = match element.word("frame").as_deref() {
        Some("void") => "hidden",
        Some("above") => "outset hidden hidden hidden",
        Some("below") => "hidden hidden outset hidden",
        Some("hsides") => "outset hidden",
        Some("lhs") => "hidden hidden hidden outset",
        Some("rhs") => "hidden outset hidden hidden",
        Some("vsides") => "hidden outset",
        Some("box" | "border") => "outset",
        _ => return,
    };
    put(to, "border-width", "1px");
    put(to, "border-style", frame);
}

/// The width that a table's `border` says: a pixel where it says nothing that is a number.
fn border(table: &Element<'_>) -> Option<u32> {
    let border = table.attribute("border")?;
    Some(integer(&border).unwrap_or(1))
}

/// What a table says of its cells.
fn cell(table: &Element<'_>, to: &mut String) {
    if let Some(space) = table
        .attribute("cellpadding")
        .and_then(|value| dimension(&value))
    {
        put(to, "padding", &space);
    }
    let lines = match table.word("rules").as_deref() {
        Some("rows") => "border-width:1px;border-style:solid none;",
        Some("cols") => "border-width:1px;border-style:none solid;",
        Some("all") => "border-width:1px;border-style:solid;",
        Some("none" | "groups") => return,
        _ if border(table).is_some_and(|width| width > 0) => "border-width:1px;border-style:inset;",
        _ => return,
    };
    to.push_str(lines);
    to.push_str("border-color:inherit;");
}
