//! What a copy has as `text/html`: Blink's StyledMarkupSerializer over the flat tree, with ShouldAnnotateForInterchange, as
//! FrameSelection::SelectedHtmlForClipboard asks for it. The markup looks elsewhere as it does here, so what is outermost in it says the look
//! that it has from what is around it, and each element of HTML what the page's sheets say of it.
//!
//! Residual. Not covered: a page with forced colours, and a span that an editor of Blink's made for a tab. The next diffs build: each at the
//! place where Blink asks for it. Absence shows as: a copy that keeps the colours of a system's contrast theme.

use crate::boxes;
use crate::editing::draft::{Draft, Id, Meet, Spot, is_space};
use crate::markup::{self, DONE, Escapes, FLAT, FROM};
use crate::state::States;
use crate::view::asked;
use crate::{address, sheets, window};
use renderer_css::block::{Block, Declaration, Of};
use renderer_css::numeric::Unit;
use renderer_css::resolver::Said;
use renderer_css::style::Style;
use renderer_css::value::Item;
use renderer_dom::attributes::Attributes;
use renderer_dom::node::{self, Node};
use renderer_dom::ranges::Point;
use renderer_dom::shadow::{self, Fold};
use renderer_dom::{Kind, QName, Space, Tree};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::machine::{A, C, Early, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::store::{Name, Store};
use renderer_js::text::{self, Flat};
use renderer_layout::style::word;
use std::sync::Arc;
use url::Url;

/// Blink's inherited editing properties, in the order in which it writes them.
const LOOK: [&str; 20] = [
    "color",
    "font-family",
    "font-size",
    "font-style",
    "font-variant-ligatures",
    "font-variant-caps",
    "font-weight",
    "letter-spacing",
    "orphans",
    "text-align",
    "text-indent",
    "text-transform",
    "widows",
    "word-spacing",
    "-webkit-text-fill-color",
    "-webkit-text-stroke-color",
    "-webkit-text-stroke-width",
    "caret-color",
    "text-wrap-mode",
    "white-space-collapse",
];
const GROUND: &str = "background-color";
const LINE: &str = "text-decoration-line";
const LINES: &str = "-webkit-text-decorations-in-effect";

/// What stands for a paragraph's end that is copied without what is behind it: AppleInterchangeNewline.
const NEW_LINE: &str = "<br class=\"Apple-interchange-newline\">";

/// Units and nodes that a step writes, about.
const PIECE: usize = 1 << 10;

/// The node that is next, the one that ends the walk, and the one that ended last.
const NEXT: usize = OWN;
const PAST: usize = OWN + 1;
/// The look of what stands beside `ANCHOR`, as declarations, or a hole. (The cells from here to `FLAT` are those of `markup::settle`.)
const LOOKS: usize = OWN + 2;
const LAST: usize = OWN + 6;
/// The elements that are open, the innermost last; and the start tags that go before all that is written, the outermost last.
const OPEN: usize = OWN + 7;
const BEFORE: usize = OWN + 8;
/// The node whose siblings say the look: Blink's `last_closed_`.
const ANCHOR: usize = OWN + 9;
/// The outermost element that is written though what is copied does not begin before it, or null.
const TOP: usize = OWN + 10;
/// Whether a line's end is written behind all, and whether `ANCHOR` is written around it.
const ENDS_LINE: usize = OWN + 11;
const WRAPS: usize = OWN + 12;
/// The two ends: a text and an offset in it, or null.
const ENDS: usize = OWN + 13;
const FIRST: usize = OWN + 14;
/// What addresses are resolved against.
const BASE: usize = OWN + 15;
pub const CELLS: u8 = 16;

const DRY: i32 = 1;
const LOOKED: i32 = 2;
const WRITES: i32 = 3;
const AROUND: i32 = 4;

type End = Option<(Ref<Node>, u32)>;

/// What `find` finds before the walk.
struct Found {
    begins_line: bool,
    ends_line: bool,
    /// The first node and the one behind the last, or none where the line's end is all.
    nodes: Option<[Option<Ref<Node>>; 2]>,
    ends: [End; 2],
    top: Option<Ref<Node>>,
}

/// What the styles say of the elements of the document: that of the page, or one that `sanitized` reads.
pub struct Looks<'a> {
    pub style: &'a dyn Fn(Ref<Node>) -> Arc<Style>,
    pub said: &'a dyn Fn(Ref<Node>) -> Said,
    /// What getComputedStyle() says.
    pub text: &'a dyn Fn(Ref<Node>, &str) -> String,
    pub height: &'a dyn Fn(Ref<Node>) -> f64,
    pub is_quirky: bool,
}

struct Writer<'a> {
    view: &'a Looks<'a>,
    /// It is written for `sanitized`: SetIsForMarkupSanitization.
    is_staged: bool,
    states: States<'a>,
    draft: Draft<'a>,
    base: Option<&'a Url>,
    past: Option<Ref<Node>>,
    ends: [End; 2],
    anchor: Option<Ref<Node>>,
    look: Option<Block>,
    /// Nothing is written: Blink's traverser without an accumulator.
    is_dry: bool,
    next: Option<Ref<Node>>,
    /// The unit that a text goes on from.
    from: u32,
    last: Option<Ref<Node>>,
    open: Vec<Ref<Node>>,
    out: Vec<u16>,
    before: Vec<Vec<u16>>,
}

/// The flat tree.
#[derive(Clone, Copy)]
pub struct Flats<'a>(pub States<'a>);

impl Flats<'_> {
    fn first(self, r: Ref<Node>) -> Option<Ref<Node>> {
        let States { store, mem } = self.0;
        match node::has_shadows(mem, mem.get(r).owner()) {
            true => shadow::flat_children(store, mem, r).next(),
            false => mem.get(r).first().some(),
        }
    }

    fn parent(self, r: Ref<Node>) -> Option<Ref<Node>> {
        let States { store, mem } = self.0;
        shadow::flat_parent(store, mem, r)
    }

    fn sibling(self, r: Ref<Node>) -> Option<Ref<Node>> {
        let States { store, mem } = self.0;
        let parent = self.parent(r);
        let is_plain = parent == mem.get(r).parent().some();
        match parent {
            Some(parent) if !is_plain => {
                let mut all = shadow::flat_children(store, mem, parent);
                all.find(|of| *of == r)?;
                all.next()
            }
            _ => mem.get(r).next().some(),
        }
    }

    /// The next one behind a node and all in it.
    pub fn behind(self, r: Ref<Node>) -> Option<Ref<Node>> {
        let mut path = std::iter::successors(Some(r), |r| self.parent(*r));
        path.find_map(|r| self.sibling(r))
    }

    pub fn after(self, r: Ref<Node>) -> Option<Ref<Node>> {
        self.first(r).or_else(|| self.behind(r))
    }

    fn above(self, r: Ref<Node>) -> impl Iterator<Item = Ref<Node>> {
        std::iter::successors(self.parent(r), move |r| self.parent(*r))
    }

    fn is_in(self, r: Ref<Node>, around: Ref<Node>) -> bool {
        self.above(r).any(|of| of == around)
    }

    fn element(self, r: Ref<Node>) -> bool {
        self.0.mem.get(r).is_a(Kind::Element)
    }

    /// The nearest around a node, or itself, that is so, in the host of edits that it is in if it is in one: EnclosingNodeOfType.
    fn nearest(self, r: Ref<Node>, is_it: impl Fn(Ref<Node>) -> bool) -> Option<Ref<Node>> {
        for r in std::iter::once(r).chain(self.above(r)) {
            if self.element(r) && is_it(r) {
                return Some(r);
            }
            if self.element(r) && self.0.is_host_of_edits(r) {
                return None;
            }
        }
        None
    }
}

impl<'a> Writer<'a> {
    /// Whether the walk is at its end.
    fn is_over(&self) -> bool {
        self.open.is_empty() && self.next.is_none_or(|r| Some(r) == self.past)
    }

    fn flats(&self) -> Flats<'a> {
        Flats(self.states)
    }

    fn is(&self, r: Ref<Node>, names: &[&str]) -> bool {
        self.states.mem.get(r).is_a(Kind::Element) && self.states.is_one(r, names)
    }

    fn is_text(&self, r: Ref<Node>) -> bool {
        self.states.mem.get(r).is_a(Kind::Text)
    }

    /// Whether Blink has a layout object for a node.
    fn has_box(&self, r: Ref<Node>) -> bool {
        let mem = self.states.mem;
        if self.flats().element(r) {
            return self.has_element_box(r);
        }
        if self.is_misplaced(r) {
            return false;
        }
        self.is_text(r)
            && !self.is_in_control(r)
            && self.has_text_box(r)
            && !mem.get(r).data().eq(&Value::HOLE)
    }

    fn has_element_box(&self, r: Ref<Node>) -> bool {
        !self.is_misplaced(r) && (self.view.style)(r).makes_box() && !self.is_in_control(r)
    }

    /// Whether it is one that SVG and MathML draw nothing of: what is no graphic, and a text or an element of HTML outside of what holds those.
    fn is_misplaced(&self, r: Ref<Node>) -> bool {
        const NO_GRAPHICS: [&str; 13] = [
            "desc",
            "title",
            "metadata",
            "script",
            "style",
            "animate",
            "animateMotion",
            "animateTransform",
            "set",
            "discard",
            "mpath",
            "stop",
            "view",
        ];
        const TEXTS: [&str; 4] = ["text", "tspan", "textPath", "a"];
        const TOKENS: [&str; 5] = ["mi", "mn", "mo", "ms", "mtext"];
        let States { store, mem } = self.states;
        let is_one = |name: QName, names: &[&str]| {
            names.contains(&&store.text(name.local()).to_string()[..])
        };
        let Some(around) = self.flats().parent(r).filter(|r| self.flats().element(*r)) else {
            return false;
        };
        let (own, around) = (mem.get(r), mem.get(around).name());
        let space = own.is_a(Kind::Element).then(|| own.name().space());
        match around.space() {
            Space::Svg if is_one(around, &["foreignObject"]) => false,
            Space::Svg => match space {
                Some(Space::Svg) => is_one(own.name(), &NO_GRAPHICS),
                Some(_) => true,
                None => !is_one(around, &TEXTS),
            },
            Space::MathMl => space != Some(Space::MathMl) && !is_one(around, &TOKENS),
            _ => false,
        }
    }

    /// Whether it is in an element that shows nothing of what is in it.
    fn is_in_control(&self, r: Ref<Node>) -> bool {
        let of = self.flats().parent(r);
        of.is_some_and(|of| {
            self.is(
                of,
                &[
                    "select", "optgroup", "option", "textarea", "input", "iframe", "video",
                ],
            ) || self.view_hides(of)
        })
    }

    fn view_hides(&self, r: Ref<Node>) -> bool {
        self.flats().element(r) && (self.view.style)(r).hides()
    }

    /// Text::TextLayoutObjectIsNeeded.
    fn has_text_box(&self, r: Ref<Node>) -> bool {
        let id = Id::Own(r);
        let units = self.draft.text(id);
        if units.is_empty() {
            return false;
        }
        if !units.iter().all(|unit| is_space(*unit)) {
            return true;
        }
        let Some(parent) = self.flats().parent(r).filter(|r| self.flats().element(*r)) else {
            return false;
        };
        let style = (self.view.style)(parent);
        let display = word(&style, "display");
        let is_of_table =
            display.starts_with("table") && !matches!(display, "table-cell" | "table-caption");
        if is_of_table || matches!(display, "flex" | "inline-flex" | "grid" | "inline-grid") {
            return false;
        }
        if word(&style, "white-space-collapse") != "collapse" {
            return true;
        }
        // Of texts of spaces in a row the first alone can have one, by what is before all of them.
        let mut before = self.states.mem.get(r).previous().some();
        while let Some(of) = before {
            if self.is_text(of) {
                let units = self.draft.text(Id::Own(of));
                if units.iter().any(|unit| !is_space(*unit)) {
                    return units.last().is_some_and(|unit| !is_space(*unit));
                }
                if !units.is_empty() {
                    return false;
                }
            } else if self.flats().element(of) && self.has_element_box(of) {
                let style = (self.view.style)(of);
                let is_out = word(&style, "float") != "none"
                    || matches!(word(&style, "position"), "absolute" | "fixed");
                if !is_out {
                    return !self.is_block(of) && !self.is(of, &["br"]);
                }
            }
            before = self.states.mem.get(of).previous().some();
        }
        !self.is_block(parent)
    }

    /// IsEnclosingBlock.
    fn is_block(&self, r: Ref<Node>) -> bool {
        if !self.flats().element(r) || !(self.view.style)(r).makes_box() {
            return false;
        }
        let style = (self.view.style)(r);
        let display = word(&style, "display");
        !display.starts_with("inline") && !display.starts_with("ruby")
    }

    fn is_table_part(&self, r: Ref<Node>) -> bool {
        const PARTS: [&str; 9] = [
            "td", "th", "caption", "col", "colgroup", "tbody", "thead", "tfoot", "tr",
        ];
        self.is(r, &PARTS)
    }

    fn has_only_a_break(&self, r: Ref<Node>) -> bool {
        let of = self.states.mem.get(r);
        of.first()
            .some()
            .is_some_and(|first| self.is(first, &["br"]) && of.last() == first)
    }

    /// CanHaveChildrenForEditing.
    fn holds(&self, r: Ref<Node>) -> bool {
        const HOLD_NONE: [&str; 16] = [
            "hr", "br", "img", "button", "input", "textarea", "object", "iframe", "embed",
            "applet", "select", "datalist", "option", "optgroup", "video", "audio",
        ];
        !self.is_text(r) && !self.is(r, &HOLD_NONE)
    }

    /// ShouldSerializeUnrenderedElement.
    fn is_written_unseen(&self, r: Ref<Node>) -> bool {
        let is_so = |r: Ref<Node>| word(&(self.view.style)(r), "display") == "contents";
        // A frame of what `sanitized` reads shows nothing.
        self.is_staged && self.is(r, &["iframe"])
            || self.flats().element(r) && is_so(r)
            || self
                .flats()
                .nearest(r, |r| self.is(r, &["select"]))
                .is_some()
    }

    /// Whether a node cannot be selected, nor anything in it.
    fn is_shut(&self, r: Ref<Node>) -> bool {
        let is_off = |r: Ref<Node>| {
            let of = match self.flats().element(r) {
                true => Some(r),
                false => self.flats().parent(r).filter(|r| self.flats().element(*r)),
            };
            of.is_some_and(|of| word(&(self.view.style)(of), "user-select") == "none")
        };
        if !self.has_box(r) || !is_off(r) {
            return false;
        }
        let end = self.flats().behind(r);
        let mut inside = std::iter::successors(self.flats().first(r), |r| self.flats().after(*r));
        let mut inside = inside.by_ref().take_while(|of| Some(*of) != end);
        inside.all(is_off)
    }

    /// StyledMarkupTraverser::Traverse, a node or a piece of a text at a time. Whether it is over.
    fn goes_on(&mut self) -> bool {
        let Some(r) = self.next.filter(|r| Some(*r) != self.past) else {
            while let Some(of) = self.open.pop() {
                self.ends_tag(of);
                self.last = Some(of);
            }
            return true;
        };
        let flats = self.flats();
        let mut next = flats.after(r);
        let is_last = next == self.past;
        // An empty block that is not all in what is copied is not written.
        if is_last
            && self.is_block(r)
            && self.holds(r)
            && !self.has_only_a_break(r)
            && !self.is_table_part(r)
        {
            self.next = next;
            return false;
        }
        if (self.has_box(r) || self.is_written_unseen(r)) && !self.is_shut(r) {
            if !self.starts(r) {
                return false;
            }
            if flats.first(r).is_some() {
                match next {
                    Some(only) if is_last && self.has_only_a_break(r) => {
                        self.starts(only);
                        self.ends_tag(only);
                        self.last = Some(only);
                    }
                    _ => self.open.push(r),
                }
                self.next = next;
                return false;
            }
            self.ends_tag(r);
            self.last = Some(r);
        } else {
            next = flats.behind(r);
            if self.past.is_some_and(|past| flats.is_in(past, r)) {
                next = self.past;
            }
        }
        self.next = next;
        if next != self.past && flats.sibling(r).is_some() {
            return false;
        }
        let until = next
            .filter(|_| next != self.past)
            .and_then(|next| flats.parent(next));
        let mut from = r;
        while let Some(of) = self
            .open
            .last()
            .copied()
            .filter(|of| Some(*of) != until || next == self.past)
        {
            // Those that go on around the next node stay open.
            if until.is_some_and(|until| flats.is_in(until, of)) {
                break;
            }
            self.open.pop();
            self.ends_tag(of);
            self.last = Some(of);
            from = of;
        }
        if next == self.past || Some(r) == until {
            return false;
        }
        let mut around = flats.parent(from);
        while let Some(of) = around.filter(|of| Some(*of) != until) {
            if self.has_box(of) {
                self.wraps(of, false);
                self.last = Some(of);
            }
            around = flats.parent(of);
        }
        false
    }

    /// Whether the look is said at a node: ShouldApplyWrappingStyle.
    fn is_outermost(&self, r: Ref<Node>) -> bool {
        let flats = self.flats();
        let anchor = self.anchor.filter(|_| self.look.is_some());
        anchor.is_some_and(|anchor| flats.parent(anchor) == flats.parent(r))
    }

    /// Writes what a node begins with. Whether that is all of it, which a long text is not.
    fn starts(&mut self, r: Ref<Node>) -> bool {
        if self.is_dry {
            return true;
        }
        if self.is_text(r) {
            return self.text(r);
        }
        if self.flats().element(r) {
            let tag = self.start_tag(r, false);
            self.out.extend(tag);
        }
        true
    }

    fn ends_tag(&mut self, r: Ref<Node>) {
        let of = self.states.mem.get(r);
        if self.is_dry || !of.is_a(Kind::Element) || markup::is_void(of.name()) {
            return;
        }
        self.says("</");
        self.names(r);
        self.says(">");
    }

    fn says(&mut self, text: &str) {
        self.out.extend(text.encode_utf16());
    }

    fn names(&mut self, r: Ref<Node>) {
        let States { store, mem } = self.states;
        let name = node::written(store, mem, r).qualified(store);
        self.out.extend(store.text(name).units());
    }

    /// Puts an element around all that is written. `is_above`: it is around what is copied, so how it stands beside others is not said.
    fn wraps(&mut self, r: Ref<Node>, is_above: bool) {
        if self.is_dry || !self.flats().element(r) {
            return;
        }
        let tag = self.start_tag(r, is_above);
        self.before.push(tag);
        self.ends_tag(r);
    }

    fn start_tag(&mut self, r: Ref<Node>, is_above: bool) -> Vec<u16> {
        let States { store, mem } = self.states;
        let is_html = mem.get(r).name().is_html();
        let is_outermost = self.is_outermost(r);
        let block = (is_html || is_outermost).then(|| self.style(r, is_outermost, is_above));
        let kept = std::mem::take(&mut self.out);
        self.says("<");
        self.names(r);
        let style = QName::plain(Name::STYLE);
        if shadow::folded_as(mem, r) == Some(Fold::Content) {
            // What the slot has in Chrome 159's own tree of a `details` element.
            self.says(" id=\"details-content\" pseudo=\"details-content\"");
        }
        for (name, value) in Attributes::all(mem, node::attributes(mem, r)) {
            if name == style && block.is_some() {
                continue;
            }
            self.says(" ");
            let written = store.text(markup::attribute_name(store, name)).units();
            self.out.extend(written);
            self.says("=\"");
            let value = text::whole(store, mem, value);
            let own = self.address(r, name, &value.to_string());
            match own {
                Some(own) => self.escapes(own.encode_utf16(), Escapes::Attribute),
                None => self.escapes(value.units(), Escapes::Attribute),
            }
            self.says("\"");
        }
        if let Some(text) = block
            .map(|block| block.css_text(store))
            .filter(|text| !text.is_empty())
        {
            self.says(" style=\"");
            self.escapes(text.into_iter(), Escapes::Attribute);
            self.says("\"");
        }
        self.says(">");
        std::mem::replace(&mut self.out, kept)
    }

    fn escapes(&mut self, units: impl Iterator<Item = u16>, by: Escapes) {
        self.out
            .extend(units.flat_map(|unit| markup::written(unit, by)));
    }

    /// An attribute that is an address, whole: MarkupFormatter::ResolveURLIfNeeded.
    fn address(&self, r: Ref<Node>, name: QName, value: &str) -> Option<String> {
        let store = self.states.store;
        if self.is_staged || name != QName::plain(name.local()) || value.is_empty() {
            return None;
        }
        let name = store.text(name.local()).to_string();
        renderer_dom::attributes::is_address(&self.states.html_name(r), &name)
            .then(|| Url::parse(value, self.base))
            .flatten()
            .map(|url| url.to_string())
    }

    /// The declarations of an element: StyledMarkupTraverser::CreateInlineStyle.
    fn style(&self, r: Ref<Node>, is_outermost: bool, is_above: bool) -> Block {
        let States { store, mem } = self.states;
        let said = (self.view.said)(r);
        let mut own = Block::default();
        if let Some(look) = self.look.as_ref().filter(|_| is_outermost) {
            own = look.clone();
            for of in said.by_browser {
                own.remove(of);
            }
            let parent = self.states.parent(r);
            for name in LOOK.into_iter().chain([GROUND, LINE]) {
                // RemoveStyleConflictingWithStyleOfElement.
                if parent.is_some_and(|parent| {
                    (self.view.text)(r, name) != (self.view.text)(parent, name)
                }) {
                    own.remove(of(name));
                }
            }
        }
        if let Some(text) = renderer_dom::attributes::style(store, mem, r) {
            let text = text::whole(store, mem, text);
            own.takes(&renderer_css::block::read(
                store,
                &text,
                self.view.is_quirky,
            ));
        }
        if !mem.get(r).name().is_html() {
            return own;
        }
        // MergeStyleFromRulesForSerialization.
        let mut all = said.by_page;
        all.takes(&own);
        let mut computed = Vec::new();
        for Declaration {
            of,
            value,
            important,
        } in &all.declarations
        {
            let Of::Property(property) = of else { continue };
            let is_share = match all.values.get(*value) {
                [item] => all
                    .values
                    .number(*item)
                    .is_some_and(|of| of.1 == Unit::Percent),
                _ => false,
            };
            let waits = matches!(
                all.values.get(*value),
                [Item::Shorthand(..) | Item::Tokens(..)]
            );
            if is_share || waits {
                let ends = if *important { " !important" } else { "" };
                computed.push(format!(
                    "{}: {}{ends}",
                    property.name(),
                    (self.view.text)(r, property.name())
                ));
            }
        }
        if !computed.is_empty() {
            all.takes(&read(store, &computed.join("; ")));
        }
        if shadow::folded_as(mem, r) == Some(Fold::Content) {
            all.takes(&read(store, "display: block"));
        }
        if is_above {
            all.remove(of("float"));
        }
        all
    }

    /// EditingStyleUtilities::CreateWrappingStyleForAnnotatedSerialization: what a node has from this element.
    fn look_of(&self, r: Ref<Node>) -> Block {
        let view = self.view;
        let style = (view.style)(r);
        let mut all = Vec::new();
        for name in LOOK {
            let is_own = |value: &str| !matches!(value, "auto" | "currentcolor");
            let value = match name {
                "font-size" => style
                    .size_word()
                    .map_or_else(|| (view.text)(r, name), str::to_owned),
                "-webkit-text-fill-color" | "-webkit-text-stroke-color" | "caret-color" => {
                    match is_own(word(&style, name)) {
                        true => (view.text)(r, name),
                        false => continue,
                    }
                }
                name => (view.text)(r, name),
            };
            all.push(format!("{name}: {value}"));
        }
        let around = std::iter::successors(Some(r), |r| {
            renderer_layout::tree::around(self.states.store, self.states.mem, *r).next()
        });
        let is_seen =
            |value: &String| crate::editing::style::channels(value).is_none_or(|of| of[3] > 0);
        let ground = around.map(|r| (view.text)(r, GROUND)).find(is_seen);
        all.extend(ground.map(|ground| format!("{GROUND}: {ground}")));
        all.push(match &(view.text)(r, LINES)[..] {
            "none" => "text-decoration-thickness: initial; text-decoration-style: initial; text-decoration-color: initial".to_owned(),
            lines => format!("text-decoration: {lines}"),
        });
        let mut look = read(self.states.store, &all.join("; "));
        let is_mail = |r: Ref<Node>| self.is_mail(r);
        let mail = std::iter::once(r)
            .chain(self.flats().above(r))
            .find(|r| is_mail(*r));
        // RemoveStyleAddedByElement.
        if let Some((mail, parent)) = mail.and_then(|r| Some((r, self.states.parent(r)?))) {
            for name in LOOK.into_iter().chain([GROUND, LINE]) {
                let own = (view.text)(mail, name);
                if own != (view.text)(parent, name) && own == (view.text)(r, name) {
                    look.remove(of(name));
                }
            }
        }
        look
    }

    fn is_mail(&self, r: Ref<Node>) -> bool {
        self.is(r, &["blockquote"])
            && self.draft.attribute(Id::Own(r), "type").as_deref() == Some("cite")
    }

    /// AppendTextWithInlineStyle. Whether the text is written to its end.
    fn text(&mut self, r: Ref<Node>) -> bool {
        let id = Id::Own(r);
        let units = self.draft.text(id);
        let at = |end: End| end.filter(|of| of.0 == r).map(|of| of.1);
        let (first, last) = (at(self.ends[0]), at(self.ends[1]));
        let (start, end) = (
            first.unwrap_or(0),
            last.unwrap_or(units.len() as u32).min(units.len() as u32),
        );
        if self
            .flats()
            .nearest(r, |r| self.is(r, &["select"]))
            .is_some()
        {
            let units = units[start.min(end) as usize..end as usize].to_vec();
            self.escapes(units.into_iter(), Escapes::XmlText);
            return true;
        }
        let from = self.from.max(start);
        let look = self
            .look
            .as_ref()
            .filter(|_| self.is_outermost(r) && !self.is_foreign(r));
        let is_wrapped = look.is_some();
        if let Some(look) = look.filter(|_| from == start) {
            let mut text = look.css_text(self.states.store);
            // What a page says of `span` is not to change it.
            text.extend(" display: inline !important; float: none;".encode_utf16());
            self.says("<span style=\"");
            self.escapes(text.into_iter(), Escapes::Attribute);
            self.says("\">");
        }
        let (collapses, keeps_lines) = self.draft.spaces(id);
        let is_shown = self
            .flats()
            .parent(r)
            .is_none_or(|r| word(&(self.view.style)(r), "visibility") == "visible");
        let is_seen = |at: u32| self.draft.is_seen(id, at);
        let to = end.min(from.saturating_add(PIECE as u32));
        let mut written: Vec<u16> = Vec::new();
        for at in from..to {
            let unit = units[at as usize];
            if !is_shown {
                break;
            }
            if !collapses || !is_space(unit) {
                written.extend(markup::written(unit, Escapes::XmlText));
                continue;
            }
            if !is_seen(at) {
                continue;
            }
            // ConvertHtmlTextToInterchangeFormat: a space at an edge of the copy would go where it is pasted.
            let is_edge = first.is_some() && !(start..at).any(is_seen)
                || last.is_some() && !(at + 1..end).any(is_seen);
            match is_edge && !keeps_lines && !self.is_staged {
                true => written.extend("<span>\u{a0}</span>".encode_utf16()),
                false => written.push(0x20),
            }
        }
        self.out.extend(written);
        if to < end {
            self.from = to;
            return false;
        }
        self.from = 0;
        if is_wrapped {
            self.says("</span>");
        }
        true
    }

    /// IsInForeignContentForSerialization: in MathML, or in SVG.
    fn is_foreign(&self, r: Ref<Node>) -> bool {
        let is_so =
            |r: Ref<Node>| self.flats().element(r) && !self.states.mem.get(r).name().is_html();
        self.flats().above(r).any(is_so)
    }

    /// Where the walk begins and ends, for what is selected between two places: the beginning of StyledMarkupSerializer::CreateMarkup and
    /// CreateMarkup of blink/renderer/core/editing/serializers/serialization.cc.
    fn finds(&self, [start, end]: [Point; 2]) -> Option<Found> {
        let draft = &self.draft;
        let given = [start, end].map(|at| draft.spot(at));
        let [start, end] = given.map(|at| draft.canonical(at));
        // What a caret does not come to is of a document that `sanitized` reads too.
        let mut ends = match (start, end) {
            _ if self.is_staged => given,
            (Some(start), Some(end)) if draft.is_before(start, end) => {
                [draft.downstream(start), draft.upstream(end)]
            }
            _ => return None,
        };
        // The beginning of a line is behind what ends the one before it, and not in the text that is there.
        if !self.is_staged && draft.is_start_of_paragraph(ends[1]) {
            ends[1] = match draft.goes_back(ends[1]) {
                Some((Meet::Into(id), _)) => draft.start_of(id),
                Some((Meet::Out(id) | Meet::Atom(id, _) | Meet::Break(id, None), _)) => {
                    draft.behind(id)
                }
                _ => ends[1],
            };
        }
        let own = |id: Id| match id {
            Id::Own(r) => r,
            Id::New(_) => unreachable!("nothing is made here"),
        };
        let flats = self.flats();
        // NodeAsRangeFirstNode and NodeAsRangePastLastNode.
        let first = match ends[0] {
            Spot::Text(id, _) => Some(own(id)),
            Spot::Gap(_, Some(id)) => Some(own(id)),
            Spot::Gap(id, None) if flats.first(own(id)).is_none() => Some(own(id)),
            Spot::Gap(id, None) => flats.behind(own(id)),
        };
        let past = match ends[1] {
            Spot::Gap(_, Some(id)) => Some(own(id)),
            Spot::Text(id, _) | Spot::Gap(id, None) => flats.behind(own(id)),
        };
        let text = |spot: Spot| match spot {
            Spot::Text(id, at) => Some((own(id), at)),
            Spot::Gap(..) => None,
        };
        let mut found = Found {
            begins_line: false,
            ends_line: end.is_some_and(|end| {
                let before = self.previous(end);
                before.is_some_and(|before| self.is_line_between(before, end))
            }),
            nodes: Some([first, past]),
            ends: ends.map(text),
            top: self.top(ends, first, own),
        };
        let next = start.and_then(|start| {
            let next = self.next_place(start)?;
            self.is_line_between(start, next).then_some(next)
        });
        if let Some(next) = next {
            found.begins_line = true;
            let first = match draft.downstream(next) {
                Spot::Text(id, _) | Spot::Gap(_, Some(id)) | Spot::Gap(id, None) => own(id),
            };
            let is_past = past.is_some_and(|past| {
                first == past
                    || !draft.is_before(draft.before(Id::Own(first)), draft.before(Id::Own(past)))
            });
            let is_end = end.is_some_and(|end| draft.is_same(next, end));
            found.nodes = (!is_end && !is_past).then_some([Some(first), past]);
        }
        Some(found)
    }

    /// The caret's place behind this one, and that before it.
    fn next_place(&self, at: Spot) -> Option<Spot> {
        let mut from = at;
        while let Some((_, behind)) = self.draft.goes_on(from) {
            let found = self.draft.canonical(behind);
            if let Some(found) = found.filter(|found| self.draft.is_before(at, *found)) {
                return Some(found);
            }
            from = behind;
        }
        None
    }

    fn previous(&self, at: Spot) -> Option<Spot> {
        let mut from = at;
        while let Some((_, before)) = self.draft.goes_back(from) {
            let found = self.draft.canonical(before);
            if let Some(found) = found.filter(|found| self.draft.is_before(*found, at)) {
                return Some(found);
            }
            from = before;
        }
        None
    }

    /// NeedInterchangeNewlineAfter: whether a paragraph ends between two places beside each other, which no `br` says.
    fn is_line_between(&self, one: Spot, next: Spot) -> bool {
        let draft = &self.draft;
        if !draft.is_end_of_paragraph(one) || !draft.is_start_of_paragraph(next) {
            return false;
        }
        // Before a thing that is a line by itself its line begins, and behind it that ends.
        let is_thing = |of: Option<(Meet, Spot)>| matches!(of, Some((Meet::Atom(_, true), _)));
        if draft.is_start_of_paragraph(one) && is_thing(draft.goes_on(one))
            || draft.is_end_of_paragraph(next) && is_thing(draft.goes_back(next))
        {
            return false;
        }
        !matches!(draft.goes_on(one), Some((Meet::Break(_, None), behind)) if draft.is_same(behind, next))
    }

    /// HighestAncestorToWrapMarkup.
    fn top(
        &self,
        ends: [Spot; 2],
        first: Option<Ref<Node>>,
        own: impl Fn(Id) -> Ref<Node>,
    ) -> Option<Ref<Node>> {
        let flats = self.flats();
        let [start, end] = ends.map(|end| own(self.draft.holder(end)));
        let with = |r: Ref<Node>| std::iter::once(r).chain(flats.above(r));
        let common = with(start).find(|r| *r == end || flats.is_in(end, *r))?;
        let is_block = |r| self.is_block(r);
        let mut top = flats.nearest(common, is_block).and_then(|block| match () {
            () if self.is(block, &["tbody", "tr"]) => with(block).find(|r| self.is(*r, &["table"])),
            () if self.is(
                block,
                &[
                    "listing", "ol", "pre", "table", "ul", "xmp", "h1", "h2", "h3", "h4", "h5",
                ],
            ) =>
            {
                Some(block)
            }
            () => None,
        });
        if let Some(first) = first {
            let is_item = |r| word(&(self.view.style)(r), "display").contains("list-item");
            if let Some(item) = flats.nearest(first, is_item) {
                let all = [
                    self.draft.start_of(Id::Own(item)),
                    self.draft.end_of(Id::Own(item)),
                ];
                let is_all = (0..2).all(|at| self.draft.is_same(all[at], ends[at]));
                if is_all {
                    top = flats.above(item).find(|r| self.is(*r, &["ul", "ol", "dl"]));
                }
            }
            let outermost =
                |is_it: &dyn Fn(Ref<Node>) -> bool| with(first).filter(|r| is_it(*r)).last();
            top = outermost(&|r| self.is_mail(r)).or(top);
            let math = QName::math(self.states.store.name("math"));
            top = outermost(&|r| self.states.mem.get(r).name() == math).or(top);
        }
        let from = top.unwrap_or(common);
        if self.has_box(from) {
            let until = flats.nearest(from, is_block);
            let inside = with(from).take_while(|r| Some(*r) != until);
            let last = inside
                .filter(|r| self.is(*r, &["u", "s", "strike", "i", "em", "b", "strong"]))
                .last();
            top = last.or(top);
        }
        let link = flats.nearest(top.unwrap_or(common), |r| self.is(r, &["a"]));
        link.or(top)
    }

    /// DetermineParentTagAndUpdateLastClosed: what the last node that ended stands in for, and whether that is written around all.
    fn anchors(&self, last: Option<Ref<Node>>) -> (Option<Ref<Node>>, bool) {
        const LOOKS: [&str; 7] = ["u", "s", "strike", "i", "em", "b", "strong"];
        let flats = self.flats();
        let Some(r) = last else { return (None, false) };
        let parent = self.states.parent(r);
        if let Some(parent) = parent.filter(|parent| self.is_text(r) && self.is(*parent, &LOOKS)) {
            return (Some(parent), true);
        }
        let above = |names: &[&str]| flats.above(r).find(|r| self.is(*r, names));
        let around = match () {
            () if self.is_table_part(r) => above(&["table"]),
            () if self.is(r, &["li", "dd", "dt"]) => above(&["ul", "ol", "dl"]),
            () => None,
        };
        (around.or(last), around.is_some())
    }
}

fn of(name: &str) -> Of {
    let property = renderer_css::properties::Property::of(name);
    Of::Property(property.expect("it is in the table"))
}

fn read(store: &Store, text: &str) -> Block {
    renderer_css::block::read(store, &renderer_base::Text::from(text), false)
}

/// Asks `does` with a writer over the document of what is copied, as the machine left it.
fn with<R>(s: &mut Step<'_, '_>, does: impl FnOnce(&mut Writer<'_>) -> R) -> Early<R> {
    let store: &Store = s.interpreter.store;
    let document = s.mem.get(s.object(A)).owner();
    let is_staged = document != window::document(s.interpreter, s.mem);
    let node = |value: Value| node::of_value(value).some();
    let ends = rows(s.mem, s.at(ENDS));
    let end = |at: usize| Some((node(*ends.get(at)?)?, ends[at + 1].as_number()? as u32));
    let (ends, open) = ([end(0), end(2)], rows(s.mem, s.at(OPEN)));
    let nodes = [NEXT, PAST, LAST, ANCHOR].map(|cell| node(s.at(cell)));
    let written = |cell: usize| Some(s.at(cell)).filter(|of| text::is_text(*of));
    let [look, base] = [LOOKS, BASE].map(|cell| Some(text::whole(store, s.mem, written(cell)?)));
    let base = base.and_then(|base| Url::parse(&base.to_string(), None));
    let from = Some(s.at(FROM)).filter(|of| *of != Value::HOLE);
    let from = from.map_or(0, |_| s.number(FROM) as u32);
    let mut work = 0;
    let ask = |mem: &Mem, view: &Looks<'_>| {
        let states = States { store, mem };
        let root = crate::node::document_element(mem, document);
        let [next, past, last, anchor] = nodes;
        let mut writer = Writer {
            view,
            is_staged,
            states,
            draft: Draft::new(states, view.style, view.height, root),
            base: base.as_ref(),
            past,
            ends,
            anchor,
            look: look.map(|look| renderer_css::block::read(store, &look, false)),
            is_dry: false,
            next,
            from,
            last,
            open: open.into_iter().filter_map(node).collect(),
            out: Vec::new(),
            before: Vec::new(),
        };
        let found = does(&mut writer);
        work = writer.draft.work.get();
        found
    };
    let found = match is_staged {
        true => {
            let styled = sheets::staged(s.interpreter, s.mem, document);
            Ok(boxes::looks_of(store, s.mem, &styled, |view| {
                ask(s.mem, view)
            }))
        }
        false => asked(s, document, |view| {
            let looks = Looks {
                style: &|r| view.style(r),
                said: &|r| view.said(r),
                text: &|r, name| view.text(r, name),
                height: &|r| view.rect(r)[3],
                is_quirky: view.is_quirky(),
            };
            ask(view.mem(), &looks)
        })
        .map(|found| found.expect("what is selected is in the page's document")),
    };
    s.work.charge(work);
    found
}

pub(super) fn rows(mem: &Mem, of: Value) -> Vec<Value> {
    match of {
        Value::HOLE => Vec::new(),
        of => mem.get(Row::at(of)).cells.iter(mem).collect(),
    }
}

pub(super) fn row(mem: &mut Mem, all: impl IntoIterator<Item = Value>) -> Value {
    let all = List::default().extend(mem, all);
    Row::value(Row::of(mem, all))
}

/// What a step of the walk leaves for the next.
struct Kept {
    is_over: bool,
    next: Option<Ref<Node>>,
    last: Option<Ref<Node>>,
    from: u32,
    open: Vec<Ref<Node>>,
    out: Vec<u16>,
    before: Vec<Vec<u16>>,
}

impl Kept {
    fn of(writer: &mut Writer<'_>, is_over: bool) -> Kept {
        Kept {
            is_over,
            next: writer.next,
            last: writer.last,
            from: writer.from,
            open: std::mem::take(&mut writer.open),
            out: std::mem::take(&mut writer.out),
            before: std::mem::take(&mut writer.before),
        }
    }

    fn stays(self, s: &mut Step<'_, '_>) -> Result<(), Next> {
        let value = |r: Option<Ref<Node>>| r.map_or(Value::NULL, Value::object);
        s.set(NEXT, value(self.next));
        s.set(LAST, value(self.last));
        s.set_number(FROM, f64::from(self.from));
        let open = row(s.mem, self.open.into_iter().map(Value::object));
        s.set(OPEN, open);
        if !self.before.is_empty() {
            let mut before = rows(s.mem, s.at(BEFORE));
            before.extend(self.before.iter().map(|tag| text::of_units(s.mem, tag)));
            let before = row(s.mem, before);
            s.set(BEFORE, before);
        }
        s.work.charge((self.out.len() / 16) as u64);
        markup::settle(s, &self.out, false)
    }
}

/// The markup of what is selected from the node in `A` and the offset in `B` on to those in `C` and `D`, or an empty text for nothing.
pub fn write(s: &mut Step<'_, '_>) -> Next {
    let value = |r: Option<Ref<Node>>| r.map_or(Value::NULL, Value::object);
    let store: &Store = s.interpreter.store;
    match s.stage() {
        0 => {
            let point = |s: &Step<'_, '_>, cell: usize| -> Point {
                (s.object(cell), s.number(cell + 1) as u32)
            };
            let selected = [point(s, A), point(s, C)];
            let Some(found) = need!(with(s, |writer| writer.finds(selected))) else {
                return Next::Return(Value::name(Name::EMPTY.0));
            };
            let document = window::document(s.interpreter, s.mem);
            let base = address::base(s.interpreter, s.mem, document).0;
            s.set(BASE, base);
            let flat = Flat::begin(s.mem);
            s.set(FLAT, Value::handle::<{ tag::STATE }, _>(flat));
            let ends = found.ends.into_iter().flat_map(|end| {
                let (r, at) = end.unzip();
                [value(r), Value::int(at.unwrap_or(0) as i32)]
            });
            let ends = row(s.mem, ends);
            s.set(ENDS, ends);
            s.set(ENDS_LINE, Value::boolean(found.ends_line));
            s.set(TOP, value(found.top));
            s.set(ANCHOR, value(found.top));
            if found.begins_line {
                let line: Vec<u16> = NEW_LINE.encode_utf16().collect();
                need!(markup::settle(s, &line, false));
            }
            let Some([first, past]) = found.nodes else {
                return ends_here(s);
            };
            s.set(FIRST, value(first));
            s.set(NEXT, value(first));
            s.set(PAST, value(past));
            s.to(if found.top.is_some() { LOOKED } else { DRY })
        }
        DRY => {
            let (kept, anchor) = need!(with(s, |writer| {
                writer.is_dry = true;
                let is_over = (0..PIECE).any(|_| writer.goes_on());
                let anchor = is_over.then(|| writer.anchors(writer.last));
                (Kept::of(writer, is_over), anchor)
            }));
            need!(kept.stays(s));
            let Some((anchor, wraps)) = anchor else {
                return s.to(DRY);
            };
            s.set(ANCHOR, value(anchor));
            s.set(WRAPS, Value::boolean(wraps));
            s.set(NEXT, s.at(FIRST));
            s.set(LAST, Value::NULL);
            s.to(LOOKED)
        }
        LOOKED => {
            let look = need!(with(s, |writer| {
                let around = writer.anchor.and_then(|r| writer.flats().parent(r));
                let around = around.filter(|r| writer.flats().element(*r));
                around.map(|r| {
                    let mut look = writer.look_of(r);
                    // StripUAStyleRulesForMarkupSanitization: the document has no family of its own.
                    let family = "font-family";
                    let above = writer.flats().above(r);
                    let root = above.filter(|r| writer.flats().element(*r)).last();
                    let root = root.unwrap_or(r);
                    let own = |r| (writer.view.text)(r, family);
                    if writer.is_staged && own(r) == own(root) {
                        look.remove(of(family));
                    }
                    look.css_text(store)
                })
            }));
            let look = look.map_or(Value::NULL, |look| text::of_units(s.mem, &look));
            s.set(LOOKS, look);
            s.to(WRITES)
        }
        WRITES => {
            let kept = need!(with(s, |writer| {
                let mut goes = |_| writer.out.len() >= PIECE || writer.goes_on();
                let ended = (0..PIECE).any(&mut goes);
                let is_over = ended && writer.is_over();
                Kept::of(writer, is_over)
            }));
            let is_over = kept.is_over;
            need!(kept.stays(s));
            s.to(if is_over { AROUND } else { WRITES })
        }
        _ => {
            let top = node::of_value(s.at(TOP)).some();
            let is_wrapped = s.at(WRAPS) == Value::TRUE;
            let ends_line = s.at(ENDS_LINE) == Value::TRUE;
            let kept = need!(with(s, |writer| {
                match (top, writer.last) {
                    (Some(top), Some(last)) => {
                        let above: Vec<_> = writer.flats().above(last).collect();
                        let until = above.iter().position(|r| *r == top);
                        for r in &above[..until.map_or(0, |at| at + 1)] {
                            writer.wraps(*r, true);
                        }
                    }
                    (None, _) if is_wrapped => {
                        let anchor = writer.anchor.expect("it is written for that");
                        writer.wraps(anchor, false);
                    }
                    _ => {}
                }
                if ends_line && !writer.last.is_some_and(|r| writer.is(r, &["br"])) {
                    writer.says(NEW_LINE);
                }
                Kept::of(writer, true)
            }));
            need!(kept.stays(s));
            ends_here(s)
        }
    }
}

/// All that is written, as one text.
fn ends_here(s: &mut Step<'_, '_>) -> Next {
    need!(markup::settle(s, &[], true));
    let mut whole = s.at(DONE);
    for tag in rows(s.mem, s.at(BEFORE)) {
        whole = need!(s.join(tag, whole));
    }
    Next::Return(whole)
}
