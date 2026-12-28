//! A line of the browser's own that the person writes in, as it is drawn: the address, the words of the find bar and the fields of a dialog.

use raster::path::Rect;

use crate::lettering::{Sheet, Type};
use crate::screen::{BLUE, INK};
use crate::text_edit::TextEdit;

const SELECTED: u32 = 0x00b9_d6fb;

/// Which of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    Address,
    Find,
    /// Of the dialog over the page, by its place.
    Dialog(usize),
}

/// Where the chars of a line are.
pub struct EditLine {
    pub field: Field,
    own: Type,
    left: f32,
    text: String,
    /// The place of the caret, where the line has the keys.
    pub caret: Option<Rect>,
}

impl EditLine {
    /// Draws the text of a field in a place of the sheet. `edit`: with what is selected or the caret, around which it is seen, or none for a
    /// text without.
    pub fn draw(
        field: Field,
        (sheet, scale): (&mut Sheet, f32),
        own: Type,
        within: Rect,
        edit: Result<&TextEdit, &[(&str, u32)]>,
    ) -> EditLine {
        let baseline = own.baseline(within.top, within.bottom);
        sheet.keep_in(Some(within));
        let mut caret = None;
        let line = match edit {
            Ok(edit) => {
                let within = ([within.left, baseline], within);
                let (left, at) = edited(sheet, scale, own, within, edit);
                caret = Some(at);
                (left, edit.text.clone())
            }
            Err(parts) => {
                let mut x = within.left;
                for (part, ink) in parts {
                    x = sheet.text(own, [x, baseline], part, *ink);
                }
                (within.left, parts.iter().map(|(part, _)| *part).collect())
            }
        };
        sheet.keep_in(None);
        EditLine {
            field,
            own,
            left: line.0,
            text: line.1,
            caret,
        }
    }

    /// Where the caret goes for a press there: before the char whose middle is behind it.
    pub fn at(&self, x: f64) -> usize {
        let mut from = f64::from(self.left);
        let mut letters = [0; 4];
        let is_before = |c: char| {
            let wide = f64::from(self.own.width(c.encode_utf8(&mut letters)));
            let middle = from + wide / 2.0;
            from += wide;
            middle <= x
        };
        self.text
            .chars()
            .map(is_before)
            .take_while(|is| *is)
            .count()
    }
}

/// Draws it with what is selected, or the caret, and the line below what an input method has under way. Answers where the text begins, and the
/// caret.
fn edited(
    sheet: &mut Sheet,
    scale: f32,
    own: Type,
    ([left, baseline], within): ([f32; 2], Rect),
    edit: &TextEdit,
) -> (f32, Rect) {
    let (before, _) = edit.halves();
    let caret = own.width(before);
    let edge = (1.5 * scale).round().max(1.0);
    let room = within.right - within.left - edge;
    let left = left - (caret - room).max(0.0);
    let middle = (within.top + within.bottom) / 2.0;
    let half = own.size * 0.65;
    let mark = |left: f32, right: f32| Rect {
        left: left.round(),
        top: (middle - half).round(),
        right: right.round(),
        bottom: (middle + half).round(),
    };
    let [first, chosen, rest] = edit.parts();
    let from = left + own.width(first);
    if edit.has_selected() {
        sheet.fill(mark(from, from + own.width(chosen)), SELECTED);
    }
    let mut x = left;
    for part in [first, chosen, rest] {
        x = sheet.text(own, [x, baseline], part, INK);
    }
    if let Some([before, composed]) = edit.under_way() {
        let from = left + own.width(before);
        let below = mark(from, from + own.width(composed));
        let top = below.bottom - scale.round().max(1.0);
        sheet.fill(Rect { top, ..below }, INK);
    }
    let at = mark(left + caret, left + caret + edge);
    if !edit.has_selected() {
        sheet.fill(at, BLUE);
    }
    (left, at)
}
