//! HTML §15.5 Widgets: the boxes that the browser has in a control, each with the style of a pseudo-element.

use super::{Builder, Filled, How, Item, Open, Source};
use crate::fields::{Drawn, Field, Held, Part, Wide};
use crate::store::{BoxId, Contents};
use crate::style::{BoxStyle, Inner, Length, Outer, Styled, TextStyle};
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
        self.open_part(r, (style, styled), None, r);
        self.hold((source, contents), held);
        self.close_part((source, contents), r, None);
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
        self.open_part(r, (style, &cut), None, r);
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
            let own = contents.styles.own(BoxStyle::anonymous());
            self.lines_of(contents, own, &text, &[&units], shown).0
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

    /// Begins with the box of the control or of a part of it. `of`: the control, where the box is its own.
    fn open_part(
        &mut self,
        r: Ref<Node>,
        (style, styled): (&Arc<Style>, &Styled),
        drawn: Option<Drawn>,
        of: Ref<Node>,
    ) {
        let shown = self.show(Some(style), r);
        self.set_drawn(shown, drawn);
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
        let mut left = vec![held.into_iter()];
        while let Some(own) = left.last_mut() {
            let Some(held) = own.next() else {
                left.pop();
                if !left.is_empty() {
                    self.close_part((source, contents), Ref::NONE, None);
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
                Held::Part(part) => {
                    let style = source.part(r, part.name, &around);
                    let mut styled = contents.styles.of(source.store(), &style);
                    if part.name.0 == Pseudo::OptgroupLabel {
                        contents.styles.row(&mut styled);
                    }
                    if styled.own.outer != Outer::None {
                        self.open_part(r, (&style, &styled), part.drawn, Ref::NONE);
                        left.push(part.holds.into_iter());
                    }
                }
            }
        }
    }
}
