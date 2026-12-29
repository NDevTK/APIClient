//! HTML §15.5 Widgets: what stands in the box of a field, and how large that is where the style does not say.
//!
//! Residual. Not covered: a meter, the options of a list box beyond their text, `field-sizing`, and a text that
//! is longer than its field, which shows its beginning wherever the caret is. The next diffs build: the parts of a meter; and
//! the text as what its field scrolls. Absence shows as: a meter that is not there, and a caret that is out of sight.

use crate::store::BoxId;
use crate::style::{
    BoxStyle, ClipBox, ClipEdge, Collapse, Length, LineHeight, Overflow, TextStyle, word,
};
use crate::tree::{Natural, Pictured};
use crate::unit::LayoutUnit;
use renderer_base::Text;
use renderer_css::counter_style::Mark;
use renderer_css::pseudo::Element as Pseudo;
use renderer_css::resolver::{above_zero, rows};
use renderer_css::style::Style;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, QName, Tree, attributes};
use renderer_heap::{Mem, Ref};
use renderer_js::store::Store;
use renderer_js::text;
use std::sync::Arc;

/// How large the inside of a field is by itself. A box of it is a block with this one box in it, which has the text, and that of a `button`
/// has what is in the element.
#[derive(Clone, PartialEq, Eq, Hash, Default, Debug)]
pub struct Field {
    pub wide: Wide,
    pub rows: Rows,
    /// The text stands in the middle of its height.
    pub is_middle: bool,
}

/// How wide the inside of a field is by itself.
#[derive(Clone, PartialEq, Eq, Hash, Default, Debug)]
pub enum Wide {
    /// As its text.
    #[default]
    Own,
    /// So many characters.
    Columns(u32),
    /// As this box.
    As(BoxId),
    /// As the first at least, and as the label behind the button.
    File {
        least: BoxId,
        label: BoxId,
        button: Option<BoxId>,
    },
    /// As all of these beside each other, and so many pixels, a whole number of them: DateTimeEditElement::CustomStyleForLayoutObject.
    Row(Arc<[BoxId]>, LayoutUnit),
}

/// How high it is by itself.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub enum Rows {
    /// As its text.
    #[default]
    Own,
    /// So many lines.
    Lines(u32),
    /// So many of the items of a list box: see `BoxStyle::is_row`.
    Items(u32),
    /// The letters of its font without the gap between two lines, and so many pixels: MenuListIntrinsicBlockSize.
    Letters(u32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Drawn {
    Button,
    /// Of one line or of several.
    Field,
    Select,
    Checkbox,
    Radio,
    Range,
    Progress,
    /// The signs of a date and of a time.
    Calendar,
    Clock,
}

/// GetWebThemeState: what the control's colours go by.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Touch {
    None,
    Hovered,
    Pressed,
    Disabled,
}

/// What a control is to be drawn as, where its box says no more than how large it is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub kind: Drawn,
    pub is_on: bool,
    /// Neither on nor off.
    pub is_mixed: bool,
    pub touch: Touch,
    /// Its picker is open.
    pub is_open: bool,
    /// How far a range or a progress is, of 1, or none for one that does not say it.
    pub share: Option<f32>,
}

/// A pseudo-element, and what it is called where that is not one of a standard.
pub type PartName = (Pseudo, &'static str);

/// A box that the browser has in a control.
pub struct Part {
    /// That of the pseudo-element whose style it has.
    pub name: PartName,
    /// Which one of the control's it is, for who asks what is at a point and in which state it is. 0 for one that nobody asks for.
    pub number: u32,
    pub drawn: Option<Drawn>,
    /// Declarations of its own, as an element has them in its `style`.
    pub own: Option<Text>,
    /// See `Wide::Row`: each of these is as wide as the widest of its texts.
    pub wide: Option<(Vec<Vec<Vec<u16>>>, u32)>,
    pub holds: Vec<Held>,
}

impl Part {
    /// One that holds these.
    pub fn new(name: PartName, holds: Vec<Held>) -> Part {
        Part {
            name,
            number: 0,
            drawn: None,
            own: None,
            wide: None,
            holds,
        }
    }
}

pub enum Held {
    Part(Part),
    Text(Vec<u16>),
    /// What an item of a list has before its text, `inside`.
    Mark(Mark),
}

/// The `DataListIndicatorElement` of Blink's text_field_input_type.cc: the arrow in a field that has suggestions.
///
/// Residual. Not covered: the buttons behind it that count a number up and down. The next diff builds: Blink's SpinButtonElement as a part of
/// a field, with its presses. Absence shows as: an arrow of a number that stands further to its end than in Chrome.
pub fn arrow() -> Vec<Held> {
    let own = "display: list-item; block-size: 1em";
    let name = (Pseudo::Webkit, "-webkit-calendar-picker-indicator");
    vec![Held::Part(Part {
        number: 1,
        own: Some(Text::from(own)),
        ..Part::new(name, vec![Held::Mark(Mark::Open)])
    })]
}

/// ColorInputType::CreateShadowSubtree: what is in a field of a colour, which has this value.
pub fn swatch(value: &str) -> Vec<Held> {
    let own = format!("background-color: {value}");
    let swatch = Part {
        own: Some(Text::from(&own[..])),
        ..Part::new((Pseudo::Webkit, "-webkit-color-swatch"), Vec::new())
    };
    let name = (Pseudo::Webkit, "-webkit-color-swatch-wrapper");
    vec![Held::Part(Part::new(name, vec![Held::Part(swatch)]))]
}

/// What a control has in its box.
pub enum Control {
    /// This text, or its placeholder where there is none.
    Text { units: Vec<u16>, field: Field },
    /// One of these is the text, and it is as wide as the widest.
    Choice(Vec<Vec<u16>>),
    /// A button and what stands behind it.
    File { button: Part, names: Vec<u16> },
    /// Boxes of the browser's: see `Source::holds`.
    Parts,
    /// Something that no box is made of yet.
    Other(Natural),
}

pub(crate) fn attribute(store: &Store, mem: &Mem, r: Ref<Node>, name: &str) -> Option<String> {
    let value = attributes::get(mem, r, QName::plain(store.name(name)))?;
    Some(text::whole(store, mem, value).to_string())
}

fn count(store: &Store, mem: &Mem, r: Ref<Node>, name: &str) -> Option<u32> {
    above_zero(&attribute(store, mem, r, name)?)
}

/// What the element is by its attributes, if it is a control that is made of no element of the page. `value`: what stands in it.
pub fn control(
    store: &Store,
    mem: &Mem,
    r: Ref<Node>,
    value: impl FnOnce() -> Vec<u16>,
) -> Option<Control> {
    let name = mem.get(r).name();
    if !name.is_html() {
        return None;
    }
    let line = |wide: Wide, units: Vec<u16>| Control::Text {
        units,
        field: Field {
            wide,
            is_middle: true,
            ..Field::default()
        },
    };
    let kind = attribute(store, mem, r, "type").unwrap_or_default();
    let kind = kind.to_ascii_lowercase();
    // What a control has that the page gave a look of its own is drawn by nobody.
    let whole = |sides: [i32; 2], what: &'static str| Natural {
        shows: Pictured::Unbuilt(what),
        ..Natural::of(sides.map(|side| Some(LayoutUnit::whole(side))))
    };
    // Chrome 159 has these stand on the line without their margins.
    let standing = |sides: [i32; 2], what: &'static str| Natural {
        above: Some(LayoutUnit::ZERO),
        ..whole(sides, what)
    };
    Some(match &store.text(name.local()).to_string()[..] {
        "input" => match &kind[..] {
            // Its size is that of an image, as an `img` has one.
            "image" => return None,
            "checkbox" | "radio" => {
                Control::Other(standing([13; 2], "a check box or a radio button"))
            }
            "range" => Control::Other(standing([129, 16], "a slider")),
            "file" => {
                let is_several = attribute(store, mem, r, "multiple").is_some();
                let label = if is_several {
                    "Choose Files"
                } else {
                    "Choose File"
                };
                Control::File {
                    button: Part {
                        number: 1,
                        drawn: Some(Drawn::Button),
                        ..Part::new(
                            (Pseudo::FileSelectorButton, ""),
                            vec![Held::Text(label.encode_utf16().collect())],
                        )
                    },
                    names: value(),
                }
            }
            "color" | "date" | "datetime-local" | "month" | "time" | "week" => Control::Parts,
            "submit" | "reset" | "button" => {
                let said = attribute(store, mem, r, "value");
                let label = said.unwrap_or_else(|| {
                    let label = match &kind[..] {
                        "submit" => "Submit",
                        "reset" => "Reset",
                        _ => "",
                    };
                    label.to_owned()
                });
                line(Wide::Own, label.encode_utf16().collect())
            }
            _ => {
                let mut units = value();
                if kind == "password" {
                    units.fill(0x2022);
                }
                line(
                    Wide::Columns(count(store, mem, r, "size").unwrap_or(20)),
                    units,
                )
            }
        },
        "textarea" => Control::Text {
            units: value(),
            field: Field {
                wide: Wide::Columns(count(store, mem, r, "cols").unwrap_or(20)),
                rows: Rows::Lines(count(store, mem, r, "rows").unwrap_or(2)),
                ..Field::default()
            },
        },
        "select" => {
            if rows(store, mem, r).is_some() {
                return None;
            }
            let mut all = vec![value()];
            let mut at = r;
            while let Some((next, _)) = node::after(mem, r, at) {
                at = next;
                let own = mem.get(at);
                if own.is_a(Kind::Element) && own.name() == QName::html(store.name("option")) {
                    all.push(label(store, mem, at));
                }
            }
            if attribute(store, mem, r, "multiple").is_some() {
                let said = format!("{} selected", all.len() - 1);
                all.push(said.encode_utf16().collect());
            }
            Control::Choice(all)
        }
        "meter" => Control::Other(whole([0; 2], "a `meter`")),
        "progress" => Control::Other(whole([0; 2], "a `progress` with a look of its own")),
        _ => return None,
    })
}

/// HTML §4.10.10 `label`, with the spaces of its text collapsed.
pub fn label(store: &Store, mem: &Mem, option: Ref<Node>) -> Vec<u16> {
    let said = attribute(store, mem, option, "label").filter(|label| !label.is_empty());
    let whole = said.unwrap_or_else(|| {
        let mut whole = String::new();
        let mut at = option;
        while let Some((next, _)) = node::after(mem, option, at) {
            at = next;
            if mem.get(at).is_a(Kind::Text) {
                whole += &text::whole(store, mem, mem.get(at).data()).to_string();
            }
        }
        whole
    });
    let words: Vec<&str> = whole.split_ascii_whitespace().collect();
    words.join(" ").encode_utf16().collect()
}

/// The placeholder that is seen in the field where nothing stands in it.
pub fn placeholder(store: &Store, mem: &Mem, r: Ref<Node>) -> Option<Vec<u16>> {
    let said = attribute(store, mem, r, "placeholder").filter(|said| !said.is_empty())?;
    let is_area = mem.get(r).name() == QName::html(store.name("textarea"));
    let said = if is_area {
        said
    } else {
        said.replace(['\r', '\n'], "")
    };
    Some(said.encode_utf16().collect())
}

/// How a text is laid out in a field of one line.
pub fn in_line(style: &TextStyle) -> TextStyle {
    TextStyle {
        collapse: Collapse::Preserve,
        wraps: false,
        ..style.clone()
    }
}

/// How a text is laid out that is written in a field of one line. As in Chrome 159 a line that is no higher than the letters are large
/// has the height of its face, by a size that is rounded and a height that is cut.
pub fn written(style: &TextStyle) -> TextStyle {
    let size = f64::from(style.font.size.get());
    let height = match style.line_height {
        LineHeight::Normal => return in_line(style),
        LineHeight::Of(height) => height.pixels(),
        LineHeight::Times(times) => size * f64::from(times.get()),
    };
    TextStyle {
        line_height: match (size + 0.5).floor() >= height.floor() {
            true => LineHeight::Normal,
            false => style.line_height,
        },
        ..in_line(style)
    }
}

/// Beside the text of a select, as Chrome 159 has it: the arrow stands at its end, where the page leaves it its look.
pub fn of_choice(style: &Style) -> BoxStyle {
    let has_look = word(style, "appearance") != "none";
    let [right, left] = match word(style, "direction") {
        "rtl" => [4.0, 16.0],
        _ => [16.0, 4.0],
    };
    let whole = |side: f32| {
        let side = if has_look { side } else { 0.0 };
        Length::Of(LayoutUnit::of(side * style.zoom as f32))
    };
    BoxStyle {
        padding: [whole(1.0), whole(right), whole(1.0), whole(left)],
        // Its text may be higher than it where the page has its own look and line for the select, whose content box cuts it then.
        overflow: match has_look {
            true => [Overflow::Clip; 2],
            false => [Overflow::Clip, Overflow::Visible],
        },
        clip_edge: ClipEdge {
            of: ClipBox::Content,
            ..ClipEdge::default()
        },
        ..BoxStyle::anonymous()
    }
}
