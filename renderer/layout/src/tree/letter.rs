//! css-pseudo-4 §2.2 `::first-letter`: which part of a text is the first letter with its punctuation, and the box around that.
//!
//! What a text has is as Chrome 159 has it, measured for each character: all punctuation and spaces before the letter, then one
//! character with what combines with it, then punctuation that opens nothing and is no dash. A text of punctuation alone is it where
//! another one with a letter comes on the same line.
//!
//! Residual. Not covered: `initial-letter`, and the letter combinations of a language. The next diff builds: the size and the place of a
//! drop cap by the lines beside it. Absence shows as: a large letter that says how many lines it takes, and stands in the first alone.
//!
//! Residual. Not covered: the place in the text that a point on a letter which floats is at. The next diff builds: the node beside the lines
//! of such a box. Absence shows as: a selection from a drop cap that begins before the paragraph.

use super::{BoxNode, Builder, Content, Item, Owned, Run, SPACE, ShownId, Source, transformed};
use crate::store::{Contents, One};
use crate::style::{BoxStyle, Collapse, Inner, Outer, Part, TextStyle};
use renderer_css::style::Style;
use renderer_dom::node::Node;
use renderer_heap::Ref;
use std::sync::Arc;
use unicode::character::{Category, category};
use unicode::segment::{Kind, Segment};

/// What a text has at its beginning.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Begins {
    /// Nothing but spaces.
    Nothing,
    /// Nothing but punctuation and spaces.
    Marks,
    /// The first letter with what belongs to it, so many units.
    Letter(usize),
    /// A line ends before any letter.
    Ends,
}

/// Of a text whose line feeds are kept or are spaces.
pub fn begins(units: &[u16], keeps_breaks: bool) -> Begins {
    let mut characters = Characters { units, at: 0 };
    let mut has_marks = false;
    loop {
        let from = characters.at;
        let Some(first) = characters.next() else {
            return match has_marks {
                true => Begins::Marks,
                false => Begins::Nothing,
            };
        };
        match first {
            0x0A | 0x0D if keeps_breaks => return Begins::Ends,
            c if is_space(c) => {}
            c if is_mark(c) => has_marks = true,
            _ => {
                debug_assert!(characters.at > from, "a character has units");
                break;
            }
        }
    }
    let mut end = characters.at;
    while let Some(first) = characters.next() {
        if !is_mark(first) || matches!(category(first), Category::Ps | Category::Pd) {
            break;
        }
        end = characters.at;
    }
    Begins::Letter(end)
}

fn is_mark(c: u32) -> bool {
    use Category::*;
    matches!(category(c), Pc | Pd | Pe | Pf | Pi | Po | Ps)
}

/// A space of Chrome's: what is white space in a text of two directions, and U+00A0, which U+202F is not.
fn is_space(c: u32) -> bool {
    match c {
        0x09..=0x0D | 0x20 | 0xA0 => true,
        0x202F => false,
        _ => c == 0x2028 || category(c) == Category::Zs,
    }
}

/// The grapheme clusters of a text, each by its first code point.
pub(crate) struct Characters<'a> {
    units: &'a [u16],
    /// How many units were gone by.
    pub at: usize,
}

impl Characters<'_> {
    pub fn of(units: &[u16]) -> Characters<'_> {
        Characters { units, at: 0 }
    }
}

impl Iterator for Characters<'_> {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        let rest = &self.units[self.at..];
        let mut segment = Segment::new(Kind::Grapheme, false);
        let mut first = None;
        for c in char::decode_utf16(rest.iter().copied()) {
            let c = c.map_or_else(|half| half.unpaired_surrogate().into(), u32::from);
            let ends = segment.push(c).expect("a character is found without words");
            if ends.is_some() {
                break;
            }
            first = first.or(Some(c));
        }
        self.at += segment.end() as usize;
        first
    }
}

/// Whose `::first-letter` the text has that comes next in the lines, or in the first block that comes there.
pub(super) struct Seeks {
    of: Ref<Node>,
    marks: Option<Marks>,
}

/// The text of punctuation that stands before it, the item that it is in its lines, and the style that is around it.
struct Marks {
    item: usize,
    units: Vec<u16>,
    around: Arc<Style>,
}

/// A text as it is put into lines: the style of what it is in, and what it shows.
pub(super) type Around<'a> = (&'a Arc<Style>, &'a One<TextStyle>, ShownId);

impl Builder {
    /// §2.2.2 Finding the First-Letter Text, where the box of `r` begins, or that of a pseudo-element, which is of none: gives what is sought
    /// behind it again, and whether an element around seeks in it.
    pub(super) fn seeks_in(
        &mut self,
        source: &mut dyn Source,
        own: &BoxStyle,
        r: Ref<Node>,
    ) -> (Option<Seeks>, bool) {
        let outer = self.seeks.take();
        let is_aside = own.is_floating() || own.is_out_of_flow();
        // In an inline box a block is in no line of the element around.
        let is_first = outer.is_some() && self.run().depth == 0;
        let is_flow = matches!(own.inner, Inner::Flow | Inner::FlowRoot);
        let is_container = is_flow || matches!(own.inner, Inner::Part(Part::Cell | Part::Caption));
        if is_container && !r.is_none() && source.has_letter(r) {
            self.seeks = Some(Seeks { of: r, marks: None });
        } else if is_flow && !is_aside && own.outer == Outer::Block {
            self.seeks = outer.filter(|of| is_first && of.marks.is_none());
            return (None, self.seeks.is_some());
        }
        (outer.filter(|_| is_aside), false)
    }

    /// Puts a text into lines, the first letter of it in a box of its own where one is sought. `of`: the node that it is of, if any.
    pub(super) fn text_into(
        &mut self,
        run: &mut Run,
        (source, contents): (&mut dyn Source, &mut Contents),
        units: &[u16],
        (around, style, shown): Around<'_>,
        of: Ref<Node>,
    ) {
        let behind = run.lines.units.last().copied().unwrap_or(SPACE);
        let all = transformed(units, style.case(), behind);
        self.boxes.wants.text(style, &all);
        let begins = match &self.seeks {
            Some(_) => begins(units, style.collapse != Collapse::Collapse),
            None => Begins::Nothing,
        };
        let (mut letter, mut is_marks) = (None, false);
        match begins {
            Begins::Nothing => {}
            Begins::Ends => self.seeks = None,
            Begins::Marks => {
                is_marks = self.seeks.as_ref().is_some_and(|of| of.marks.is_none());
            }
            Begins::Letter(count) => {
                let seeks = self.seeks.take().expect("it was asked for one");
                match seeks.marks {
                    Some(marks) => self.wrap(run, (source, contents), seeks.of, &marks),
                    None => letter = Some((seeks.of, count)),
                }
            }
        }
        let first = run.lines.items.len() as u32;
        let mut before = 0;
        if let Some((element, count)) = letter {
            before = transformed(&units[..count], style.case(), behind).len();
            let made = self.letter((source, contents), (element, around), &units[..count]);
            run.append(made);
        }
        run.put_text(&all[before..], style, shown);
        let last = run.lines.items.len() as u32;
        if is_marks {
            let mut items = run.lines.items[first as usize..].iter();
            let at = items.position(|item| matches!(item, Item::Text(..)));
            let marks = at.map(|at| Marks {
                item: first as usize + at,
                units: units.to_vec(),
                around: around.clone(),
            });
            self.seeks.as_mut().expect("it was asked for one").marks = marks;
        }
        if first < last && !of.is_none() {
            run.of.push(Owned {
                items: (first, last),
                of,
                inner: None,
            });
        }
    }

    /// §2.2.3: the box of `::first-letter` with its text, as the lines have it: an inline one, or one that floats.
    fn letter(
        &mut self,
        (source, contents): (&mut dyn Source, &mut Contents),
        (element, around): (Ref<Node>, &Arc<Style>),
        units: &[u16],
    ) -> Run {
        let style = source.letter(element, around);
        let styled = contents.styles.of(source.store(), &style);
        let units = transformed(units, styled.text.case(), SPACE);
        self.boxes.wants.text(&styled.text, &units);
        let shown = self.show(Some(&style), element);
        let mut run = Run::default();
        if !styled.own.is_floating() {
            let item = Item::Open(styled.own.clone(), styled.text.clone());
            run.put(item, Some(shown), Ref::NONE);
            run.put_text(&units, &styled.text, shown);
            run.put(Item::Close, None, Ref::NONE);
            return run;
        }
        let mut inner = Run::default();
        inner.put_text(&units, &styled.text, shown);
        self.set_kids(shown, std::mem::take(&mut inner.shown));
        self.made += 1;
        let new = contents.put(BoxNode {
            style: styled.own,
            text: styled.text,
            content: self.lines(inner.lines),
            field: None,
            span: None,
        });
        debug_assert!(matches!(contents.get(new).content, Content::Lines(_)));
        self.boxes.lines.push(new);
        run.put(Item::Aside(new), Some(shown), Ref::NONE);
        run
    }

    /// Has a text of punctuation that stands in the lines be the first letter, since another text with one came behind it.
    fn wrap(
        &mut self,
        run: &mut Run,
        (source, contents): (&mut dyn Source, &mut Contents),
        element: Ref<Node>,
        marks: &Marks,
    ) {
        let made = self.letter((source, contents), (element, &marks.around), &marks.units);
        let at = marks.item;
        let Item::Text(start, end, _) = run.lines.items[at] else {
            unreachable!("the item of a text");
        };
        let (count, more) = (
            made.lines.units.len() as u32,
            made.lines.items.len() as u32 - 1,
        );
        let units = start as usize..end as usize;
        run.lines.units.splice(units, made.lines.units);
        for item in &mut run.lines.items[at + 1..] {
            if let Item::Text(from, to, _) = item {
                (*from, *to) = (*from + count - (end - start), *to + count - (end - start));
            }
        }
        let own = made.lines.items.into_iter().map(|item| match item {
            Item::Text(from, to, style) => Item::Text(from + start, to + start, style),
            item => item,
        });
        run.lines.items.splice(at..=at, own);
        run.shown.splice(at..=at, made.shown);
        for Owned { items, .. } in &mut run.of {
            let is_behind = items.0 > at as u32;
            items.0 += if is_behind { more } else { 0 };
            items.1 += if items.1 > at as u32 { more } else { 0 };
        }
    }
}

impl Run {
    /// Puts what was made beside these lines behind them.
    fn append(&mut self, other: Run) {
        let units = self.lines.units.len() as u32;
        self.lines.units.extend(other.lines.units);
        let items = other.lines.items.into_iter().map(|item| match item {
            Item::Text(from, to, style) => Item::Text(from + units, to + units, style),
            item => item,
        });
        self.lines.items.extend(items);
        self.shown.extend(other.shown);
        // A box that floats is not there for the spaces of the lines.
        if other.is_filled {
            (self.is_filled, self.ends_with_space) = (true, other.ends_with_space);
        }
    }
}

/// How many units of a node's text are in the box of a first letter, by the items that the node has in its lines: none where it has none.
pub fn count(items: &[Item], units: &[u16], style: &TextStyle) -> usize {
    let has_one = |item: &Item| matches!(item, Item::Open(..) | Item::Aside(_));
    match begins(units, style.collapse != Collapse::Collapse) {
        _ if !items.iter().any(has_one) => 0,
        Begins::Letter(count) => count,
        _ => units.len(),
    }
}
