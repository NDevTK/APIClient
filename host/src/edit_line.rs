//! A line of the browser's own that the person writes in, as it is drawn: the address, the words of the find bar and the fields of a dialog.

use raster::path::Rect;

use crate::lettering::{Color, Sheet, Type, draws};
use crate::own_text::{Fits, Line, OwnTexts, Text, Writer};
use crate::screen::{BLUE, INK};
use crate::text_edit::TextEdit;

const SELECTED: Color = Color(0x00b9_d6fb, 0x0000_4a77);

/// Which of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    Address,
    Find,
    /// The marker of the page's origin.
    Marker,
    /// Of the dialog over the page, by its place.
    Dialog(usize),
}

impl Field {
    /// What stands in a dialog is a page's as well: it gives the answer of a prompt that the person changes.
    fn whose(self) -> Writer {
        match self {
            Field::Address | Field::Find | Field::Marker => Writer::Person,
            Field::Dialog(_) => Writer::Page,
        }
    }
}

/// From where to where a char goes, from the left of its text on. One that is part of the letter before it has no width.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Side {
    pub left: f32,
    pub right: f32,
    pub is_rtl: bool,
}

/// Where the letters of a text are.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Shape {
    /// Of each char, or none where a renderer says it that is not to be believed.
    pub sides: Option<Vec<Side>>,
    pub width: f32,
    /// It begins at the right.
    pub is_rtl: bool,
    /// Its picture, where the faces of the browser do not have it.
    pub picture: Option<Line>,
}

impl Shape {
    /// Of a text that the browser's own faces draw.
    pub fn plain(own: Type, text: &str) -> Shape {
        let mut width = 0.0;
        let mut letters = [0; 4];
        let sides = text.chars().map(|c| {
            let left = width;
            width += own.width(c.encode_utf8(&mut letters));
            Side {
                left,
                right: width,
                is_rtl: false,
            }
        });
        Shape {
            sides: Some(sides.collect()),
            width,
            ..Shape::default()
        }
    }

    /// Where the caret stands before each char and behind the last.
    pub fn carets(&self) -> Vec<f32> {
        let Some(sides) = &self.sides else {
            return Vec::new();
        };
        let begins = |of: &Side| if of.is_rtl { of.right } else { of.left };
        let ends = |of: &Side| if of.is_rtl { of.left } else { of.right };
        let begin = if self.is_rtl { self.width } else { 0.0 };
        let end = sides.last().map_or(begin, ends);
        sides.iter().map(begins).chain([end]).collect()
    }

    /// What some of the chars cover, each part once.
    fn covers(&self, [from, to]: [usize; 2]) -> Vec<[f32; 2]> {
        let sides = self.sides.as_ref().and_then(|all| all.get(from..to));
        let sides = sides.unwrap_or_default().iter();
        let mut all: Vec<[f32; 2]> = sides.map(|of| [of.left, of.right]).collect();
        all.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut parts: Vec<[f32; 2]> = Vec::new();
        for [left, right] in all {
            match parts.last_mut().filter(|last| left <= last[1] + 0.5) {
                Some(last) => last[1] = last[1].max(right),
                None => parts.push([left, right]),
            }
        }
        parts
    }
}

/// Where the chars of a line are.
pub struct EditLine {
    pub field: Field,
    left: f32,
    carets: Vec<f32>,
    /// The place of the caret, where the line has the keys.
    pub caret: Option<Rect>,
}

impl EditLine {
    /// Draws the text of a field in a place of the sheet. `edit`: with what is selected or the caret, around which it is seen, or none for a
    /// text without.
    pub fn draw(
        field: Field,
        (sheet, texts): (&mut Sheet, &mut OwnTexts),
        (own, scale): (Type, f32),
        within: Rect,
        edit: Result<&TextEdit, &[(&str, Color)]>,
    ) -> EditLine {
        let mut line = EditLine {
            field,
            left: within.left,
            carets: Vec::new(),
            caret: None,
        };
        sheet.keep_in(Some(within));
        match edit {
            Ok(edit) => line.edited((sheet, texts), (own, scale), within, (edit, true)),
            Err(parts) => {
                let text: String = parts.iter().map(|(part, _)| *part).collect();
                if draws(&text) {
                    let baseline = own.baseline(within.top, within.bottom);
                    let draw = |left: f32, (part, ink): &(&str, Color)| {
                        sheet.text(own, [left, baseline], part, *ink)
                    };
                    parts.iter().fold(within.left, draw);
                    line.carets = Shape::plain(own, &text).carets();
                } else {
                    let edit = TextEdit::from_start(&text);
                    line.edited((sheet, texts), (own, scale), within, (&edit, false));
                }
            }
        }
        sheet.keep_in(None);
        line
    }

    /// Where the caret goes for a press there: to the nearest place of the text.
    pub fn at(&self, x: f64) -> usize {
        let x = x as f32 - self.left;
        let away = self.carets.iter().map(|at| (at - x).abs());
        let near = away.enumerate().min_by(|(_, a), (_, b)| a.total_cmp(b));
        near.map_or(0, |(at, _)| at)
    }

    /// Draws it, and where the person writes in it with what is selected, or the caret, and the line below what an input method has under way.
    fn edited(
        &mut self,
        (sheet, texts): (&mut Sheet, &mut OwnTexts),
        (own, scale): (Type, f32),
        within: Rect,
        (edit, is_written): (&TextEdit, bool),
    ) {
        let whose = self.field.whose();
        if is_written {
            texts.is_open(whose);
        }
        let text = Text {
            // One place for each char, whatever becomes of a control in markup.
            text: edit.text.replace(char::is_control, " "),
            size: own.size,
            high: (within.bottom - within.top).round() as u32,
            room: (within.right - within.left).max(1.0) as u32,
            ink: INK,
            is_dark: texts.is_dark,
            fits: Fits::Written,
            is_address: self.field == Field::Address,
        };
        // Letters that the browser's own faces have, under way in an input method, mostly become others: a dead key's sign is no letter.
        let under = edit
            .under_way()
            .map(|[from, to]| edit.text.chars().skip(from).take(to - from));
        if whose == Writer::Person
            && under.is_some_and(|mut all| all.all(char::is_alphanumeric))
            && draws(&edit.text)
        {
            texts.begins();
        }
        // What the person changed is seen once it is drawn, and what was there until then.
        let (edit, shape) = match texts.shape(own, whose, text) {
            Some(shape) => {
                if is_written {
                    texts.keeps(self.field, edit, &shape);
                }
                (edit.clone(), shape)
            }
            None if is_written => texts.last(self.field).unwrap_or_default(),
            None => return,
        };
        self.carets = shape.carets();
        let edge = (1.5 * scale).round().max(1.0);
        let [begins, ends] = [within.left, within.right - edge];
        let caret = self.carets.get(edit.caret).copied();
        let mut left = match shape.is_rtl {
            true => ends - shape.width,
            false => begins,
        };
        let seen = left + caret.unwrap_or(0.0);
        left += (begins - seen).max(0.0) - (seen - ends).max(0.0);
        self.left = left;
        let middle = (within.top + within.bottom) / 2.0;
        let half = own.size * 0.65;
        let mark = |from: f32, to: f32| Rect {
            left: (left + from).round(),
            top: (middle - half).round(),
            right: (left + to).round(),
            bottom: (middle + half).round(),
        };
        let selected = shape.covers(edit.selected());
        for [from, to] in selected.into_iter().filter(|_| !texts.is_behind) {
            sheet.fill(mark(from, to), SELECTED);
        }
        match &shape.picture {
            Some(line) => line.draw(sheet, [left, within.top]),
            None => {
                let baseline = own.baseline(within.top, within.bottom);
                sheet.text(own, [left, baseline], &edit.text, INK);
            }
        }
        for [from, to] in edit
            .under_way()
            .map_or(Vec::new(), |part| shape.covers(part))
        {
            let below = mark(from, to);
            let top = below.bottom - scale.round().max(1.0);
            sheet.fill(Rect { top, ..below }, INK);
        }
        if !is_written {
            return;
        }
        self.caret = caret.map(|at| Rect {
            right: (left + at).round() + edge,
            ..mark(at, at)
        });
        let is_seen = !edit.has_selected() && !texts.is_behind;
        if let Some(caret) = self.caret.filter(|_| is_seen) {
            sheet.fill(caret, BLUE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A letter from the left, two from the right of which the second is a mark, and one from the left.
    fn mixed() -> Shape {
        let side = |left: f32, right: f32, is_rtl| Side {
            left,
            right,
            is_rtl,
        };
        Shape {
            sides: Some(vec![
                side(0.0, 8.0, false),
                side(18.0, 28.0, true),
                side(18.0, 18.0, true),
                side(8.0, 18.0, true),
                side(28.0, 36.0, false),
            ]),
            width: 36.0,
            ..Shape::default()
        }
    }

    #[test]
    fn a_press_goes_to_the_nearest_place_and_a_selection_covers_each_part_once() {
        let of = mixed();
        assert_eq!(of.carets(), [0.0, 28.0, 18.0, 18.0, 28.0, 36.0]);
        assert_eq!(of.covers([0, 5]), [[0.0, 36.0]]);
        assert_eq!(of.covers([0, 2]), [[0.0, 8.0], [18.0, 28.0]]);
        assert_eq!(of.covers([2, 2]), [[0.0; 2]; 0]);
        let line = EditLine {
            field: Field::Find,
            left: 100.0,
            carets: of.carets(),
            caret: None,
        };
        let at = [0.0, 103.0, 117.0, 135.0, 900.0].map(|x| line.at(x));
        assert_eq!(at, [0, 0, 2, 5, 5]);
        // One that is not to be believed has no place for a caret, and a press goes to its beginning.
        let none = Shape {
            sides: None,
            ..mixed()
        };
        assert!(none.carets().is_empty() && none.covers([0, 5]).is_empty());
    }
}
