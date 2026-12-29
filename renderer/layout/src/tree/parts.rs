//! HTML §15.5 Widgets: the boxes that the browser has in a control, each with the style of a pseudo-element.

use super::{Builder, Filled, How, Item, Open, ShownId, Source};
use crate::fields::{self, Drawn, Field, Held, Part, Rows, Wide};
use crate::lists;
use crate::store::{BoxId, Contents, One};
use crate::style::{BoxStyle, Inner, Length, Outer, Styled, TextStyle};
use crate::unit::LayoutUnit;
use renderer_css::pseudo::Element as Pseudo;
use renderer_css::style::Style;
use renderer_dom::Node;
use renderer_heap::Ref;
use std::sync::Arc;

/// An element that has parts, with its style.
type Around<'a> = (Ref<Node>, &'a Arc<Style>, &'a Styled);

impl Builder {
    /// The box of a control with what it holds.
    pub(super) fn parts(
        &mut self,
        (source, contents): (&mut dyn Source, &mut Contents),
        (r, style, styled): Around<'_>,
        held: Vec<Held>,
    ) {
        // LayoutBox::SizesLogicalWidthToFitContent: a control is as wide as what is in it, be it a block or not.
        let is_control = !styled.own.is_row;
        self.open_part(r, (style, styled), (None, 0), r);
        self.hold((source, contents), held);
        let field = is_control.then(|| Field {
            is_middle: true,
            ..Field::default()
        });
        self.close_part((source, contents), r, field);
    }

    /// A field with parts beside what is written in it: Blink's `-webkit-textfield-decoration-container`.
    pub(super) fn beside(
        &mut self,
        (source, contents): (&mut dyn Source, &mut Contents),
        (r, style, styled): Around<'_>,
        (units, field): (Vec<u16>, Field),
        held: Vec<Held>,
    ) {
        self.open_part(r, (style, styled), (None, 0), r);
        let name = "-webkit-textfield-decoration-container";
        let row = Part::new((Pseudo::Webkit, name), Vec::new());
        let row = source.part(r, &row, style);
        let own = contents.styles.of(source.store(), &row);
        self.open_part(r, (&row, &own), (None, 0), Ref::NONE);
        let of = self.editing((source, contents), (r, style, styled), units, &field);
        let (new, held_style) = (of.lines.0, of.placeholder);
        let inside = self.show(held_style.as_ref(), r);
        self.set_kids(inside, of.lines.1);
        let editor = contents.get(new).style.clone();
        let editor = Styled {
            own: editor,
            ..styled.clone()
        };
        self.put_box(contents, new, &editor, inside, Ref::NONE);
        self.hold((source, contents), held);
        self.close_part((source, contents), Ref::NONE, None);
        // It is no higher for its parts, which stand over its ends where they are.
        let field = Field {
            rows: Rows::Lines(1),
            ..field
        };
        self.close_part((source, contents), r, Some(field));
    }

    /// HTML §15.5.12 The input element as a file upload control: a button with the names of the files behind it.
    pub(super) fn file(
        &mut self,
        (source, contents): (&mut dyn Source, &mut Contents),
        (r, style, styled): Around<'_>,
        (button, names): (Part, Vec<u16>),
    ) {
        let mut cut = styled.clone();
        contents.styles.block(&mut cut);
        contents.styles.cut_middle(&mut cut);
        self.open_part(r, (style, &cut), (None, 0), r);
        let shown = self.stack.last().expect("it is open").shown;
        self.delivered = None;
        self.hold((source, contents), vec![Held::Part(button)]);
        let button = self.delivered.take();
        self.hold((source, contents), vec![Held::Text(names)]);
        // FileUploadControlIntrinsicInlineSize asks for these texts whatever files there are.
        let text = contents.styles.text(TextStyle {
            indent: Length::ZERO,
            ..TextStyle::clone(&styled.text)
        });
        let mut alone = |said: &str| -> BoxId {
            let units: Vec<u16> = said.encode_utf16().collect();
            self.apart(contents, &text, &[units], shown)
        };
        let wide = Wide::File {
            least: alone(&"0".repeat(34)),
            label: alone("No file chosen"),
            button,
        };
        let field = Field {
            wide,
            ..Field::default()
        };
        self.close_part((source, contents), r, Some(field));
    }

    /// A box that nobody sees, as wide as the widest of these texts.
    fn apart(
        &mut self,
        contents: &mut Contents,
        text: &One<TextStyle>,
        all: &[Vec<u16>],
        shown: ShownId,
    ) -> BoxId {
        let own = contents.styles.own(BoxStyle::anonymous());
        let all: Vec<&[u16]> = all.iter().map(Vec::as_slice).collect();
        self.lines_of(contents, own, text, &all, shown).0
    }

    /// Begins with the box of the control or of a part of it. `of`: the control, where the box is its own.
    fn open_part(
        &mut self,
        r: Ref<Node>,
        (style, styled): (&Arc<Style>, &Styled),
        (drawn, number): (Option<Drawn>, u32),
        of: Ref<Node>,
    ) {
        let shown = self.show(Some(style), r);
        self.is_part(shown, drawn, number);
        let own = &styled.own;
        let how = match own.outer {
            Outer::Contents => How::Nothing,
            Outer::Inline if own.inner == Inner::Flow && !self.stack.is_empty() => {
                let run = self.run();
                run.put(
                    Item::Open(own.clone(), styled.text.clone()),
                    Some(shown),
                    of,
                );
                run.depth += 1;
                How::Inline
            }
            _ => How::Fills(Box::new(Filled::new(styled, &mut self.boxes.gaps))),
        };
        self.stack.push(Open {
            element: r,
            style: style.clone(),
            next: None,
            listed: None,
            how,
            shown,
            begun: self.counters.begin(),
            met: self.met,
            outer: self.seeks.take(),
            is_sought: false,
        });
    }

    /// `of`: the control, where the box is its own.
    fn close_part(
        &mut self,
        (source, contents): (&mut dyn Source, &mut Contents),
        of: Ref<Node>,
        field: Option<Field>,
    ) {
        let open = self.stack.pop().expect("it is open");
        self.passed = self.counters.end(open.begun, self.depth());
        self.seeks = open.outer;
        match open.how {
            How::Inline => {
                let run = self.run();
                run.put(Item::Close, None, Ref::NONE);
                run.depth -= 1;
            }
            How::Fills(filled) => {
                let shown = (open.element, &*open.style, open.shown);
                self.fill(source, contents, shown, (*filled, of), field);
            }
            How::Nothing | How::Draws(_) => {}
        }
    }

    /// Puts these into the box on top.
    pub(super) fn hold(
        &mut self,
        (source, contents): (&mut dyn Source, &mut Contents),
        held: Vec<Held>,
    ) {
        let r = self.stack.last().expect("the control is open").element;
        // What is left of each part that is open, the innermost last.
        let mut left = vec![(held.into_iter(), None)];
        while let Some((own, field)) = left.last_mut() {
            let Some(held) = own.next() else {
                let field = field.take();
                left.pop();
                if !left.is_empty() {
                    self.close_part((source, contents), Ref::NONE, field);
                }
                continue;
            };
            let open = self.stack.last().expect("the control or a part of it");
            let (around, shown) = (open.style.clone(), open.shown);
            match held {
                Held::Text(units) => {
                    let text = contents.styles.of(source.store(), &around).text;
                    let mut run = std::mem::take(self.run());
                    let to = (&around, &text, shown);
                    self.text_into(&mut run, (source, contents), &units, to, Ref::NONE);
                    *self.run() = run;
                }
                Held::Mark(mark) => {
                    let text = contents.styles.of(source.store(), &around).text;
                    let own = lists::inside(Some(mark), &text);
                    let own = contents.styles.own(own);
                    let run = self.run();
                    run.put(Item::Open(own, text.clone()), Some(shown), Ref::NONE);
                    run.put_marker(&lists::Shows::Mark(mark), &text, shown);
                    run.put(Item::Close, None, Ref::NONE);
                }
                Held::Part(part) => {
                    let style = source.part(r, &part, &around);
                    let mut styled = contents.styles.of(source.store(), &style);
                    if part.name.0 == Pseudo::OptgroupLabel {
                        contents.styles.row(&mut styled);
                    }
                    if styled.own.outer != Outer::None {
                        let own = (part.drawn, part.number);
                        self.open_part(r, (&style, &styled), own, Ref::NONE);
                        let field = part.wide.map(|(all, more)| {
                            let shown = self.stack.last().expect("it is open").shown;
                            // Residual. Not covered: Chrome 159 has these pixels larger with the page and not by a style's `zoom`. The next
                            // diff builds: the page's own zoom in a style. Absence shows as: a date field with a `zoom` a pixel wider.
                            let more = LayoutUnit::of(more as f32 * style.zoom as f32);
                            let text = contents.styles.text(fields::in_line(&styled.text));
                            let each = all.iter();
                            let each = each.map(|texts| self.apart(contents, &text, texts, shown));
                            Field {
                                wide: Wide::Row(each.collect(), more),
                                ..Field::default()
                            }
                        });
                        left.push((part.holds.into_iter(), field));
                    }
                }
            }
        }
    }
}
