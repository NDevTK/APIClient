//! The browser's own menu over a page, as Chrome 159's RenderViewContextMenu has it on Linux, with what this browser can do of it. Its words
//! are the product's alone: nothing that a page wrote is read in it, so a page can have none of them say what they do not do. What a page
//! says of the place under the pointer only chooses which rows there are, and each acts as a key or a click of the person's there would.
//!
//! Residual. Not covered: rows for a file that is kept, a print, a search, the source and the frame, of which this browser has none yet; that a paste is offered where there is nothing to paste; letters that choose a row; and a menu in the panel and in
//! the address bar. The next diffs build: each row with what it does, and the clipboard's word on whether it has a text. Absence shows as: a
//! menu that is shorter than Chrome's.

use std::time::{Duration, Instant};

use raster::path::{Area, Rect};

use apiclient_messages::visit::{Choice, Menu};

use crate::accelerators::Command;
use crate::embeds::TabView;
use crate::lettering::{Color, Sheet, plain};
use crate::screen::{FAINT, INK, MUTED, PAPER};
use crate::solving::Root;

/// What a row does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Does {
    Browser(Command),
    CopiesLink,
    CopiesImageAddress,
    /// The page does it itself.
    Asks(Choice),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Row {
    label: &'static str,
    /// The keys that do it as well.
    keys: &'static str,
    does: Does,
    is_on: bool,
}

/// The rows for a place, with a line for each `None`. `ways`: whether there is something to go back and forward to.
pub fn rows(asked: &Menu, ways: [bool; 2]) -> Vec<Option<Row>> {
    let row = |label, keys, does, is_on| {
        Some(Row {
            label,
            keys,
            does,
            is_on,
        })
    };
    let on = |label, does| row(label, "", does, true);
    let copy = |is_on| row("Copy", "Ctrl+C", Does::Asks(Choice::Copies), is_on);
    let mut parts: Vec<Vec<Option<Row>>> = Vec::new();
    if asked.link.is_some() {
        let opens = Does::Asks(Choice::OpensLink);
        let apart = Does::Asks(Choice::OpensLinkApart);
        parts.push(vec![
            on("Open link in new tab", opens),
            on("Open link in new window", apart),
        ]);
        parts.push(vec![on("Copy link address", Does::CopiesLink)]);
    }
    if asked.image.is_some() {
        parts.push(vec![
            on("Open image in new tab", Does::Asks(Choice::OpensImage)),
            on("Copy image", Does::Asks(Choice::CopiesImage)),
            on("Copy image address", Does::CopiesImageAddress),
        ]);
    }
    if let Some(has_any) = asked.field {
        let cut = Does::Asks(Choice::Cuts);
        let all = Does::Asks(Choice::SelectsAll);
        parts.push(vec![
            row("Cut", "Ctrl+X", cut, asked.has_text),
            copy(asked.has_text),
            row("Paste", "Ctrl+V", Does::Browser(Command::Paste), true),
            row("Select all", "Ctrl+A", all, has_any),
        ]);
    } else if asked.has_text {
        parts.push(vec![copy(true)]);
    }
    if parts.is_empty() {
        let [back, forward] = ways;
        parts.push(vec![
            row("Back", "Alt+Left Arrow", Does::Browser(Command::Back), back),
            row(
                "Forward",
                "Alt+Right Arrow",
                Does::Browser(Command::Forward),
                forward,
            ),
            row("Reload", "Ctrl+R", Does::Browser(Command::Reload), true),
        ]);
    }
    parts.join(&None)
}

/// A menu for a page, which the window has a place for.
#[derive(Clone, PartialEq, Debug)]
pub struct Offer {
    /// By this the person's choice names it.
    pub number: u32,
    /// The document of the tab that it stands over.
    pub top: Root,
    /// Where a key asked for it, in the window of this document. Else it stands where the pointer is.
    pub at: Option<(Root, (f64, f64))>,
    /// See `LATE`.
    pub is_late: bool,
    pub rows: Vec<Option<Row>>,
}

/// The one that is open in a window.
pub struct Open {
    pub number: u32,
    rows: Vec<Option<Row>>,
    /// Where each row is, and the whole.
    places: Vec<Rect>,
    frame: Rect,
    scale: f32,
    /// The row that the pointer or the keys are on.
    on: Option<usize>,
    /// The pointer came to a row or pressed one, so that a button that is let go there chooses it: the press that asked for the menu may
    /// still be down as it opens.
    is_taken: bool,
    /// When it opened, where that was late.
    late: Option<Instant>,
}

/// A menu that opens so long behind the press that asked for it is late, for a page has it open when it likes. A button does nothing in such a
/// one for a moment: the press may be for what stood there before.
pub const LATE: Duration = Duration::from_millis(250);
const EARLY: Duration = Duration::from_millis(500);

/// What an act comes to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Came {
    Stays,
    /// It is closed, by this choice or none.
    Closes(Option<Does>),
}

const ROW: f32 = 30.0;
const LINE: f32 = 17.0;
const PAD: f32 = 4.0;
/// How far the words are from the sides, and a row's keys from its words.
const SIDE: f32 = 20.0;
const APART: f32 = 24.0;
const LETTERS: f32 = 13.5;
/// Chrome's: below the row that is chosen, the line between two, and a row's keys.
const UNDER: Color = Color(0x00ee_eeee, 0x0036_3635);
const RULE: Color = Color(0x00d3_e3fd, 0x005e_5e5e);
const KEYS: Color = Color(0x0047_4747, 0x00c7_c7c7);

impl Open {
    /// Gives it a place in this tab, in a window that is so large, whose pointer is there.
    pub fn new(
        offer: Offer,
        tab: &TabView,
        (pointer, window): ((f64, f64), [u32; 2]),
        scale: f64,
    ) -> Option<Open> {
        let at = match offer.at {
            None => pointer,
            Some((root, (x, y))) => {
                let [left, top] = [x, y].map(|side| (side * scale).round() as i32);
                let place = Area {
                    left,
                    top,
                    right: left,
                    bottom: top,
                };
                let area = tab.area_of(root, place)?;
                (area.left.into(), area.top.into())
            }
        };
        let window = window.map(|side| side as f32);
        Some(Open::at(
            (offer.number, offer.rows, offer.is_late),
            [at.0 as f32, at.1 as f32],
            window,
            scale as f32,
        ))
    }

    fn at(
        (number, rows, is_late): (u32, Vec<Option<Row>>, bool),
        at: [f32; 2],
        window: [f32; 2],
        scale: f32,
    ) -> Open {
        let own = plain(LETTERS * scale);
        let widths = rows.iter().flatten().map(|row| {
            let apart = if row.keys.is_empty() {
                0.0
            } else {
                APART * scale
            };
            own.width(row.label) + apart + own.width(row.keys)
        });
        let wide = widths.fold(0.0, f32::max) + 2.0 * SIDE * scale;
        let highs: Vec<f32> = { rows.iter() }
            .map(|row| if row.is_some() { ROW } else { LINE } * scale)
            .collect();
        let high = highs.iter().sum::<f32>() + 2.0 * PAD * scale;
        // Beside the place, on its other side where there is no room, and within the window in any case.
        let side = |axis: usize, size: f32| {
            let (at, room) = (at[axis], window[axis]);
            let from = if at + size <= room { at } else { at - size };
            from.min(room - size).max(0.0).round()
        };
        let (left, top) = (side(0, wide), side(1, high));
        let frame = Rect {
            left,
            top,
            right: (left + wide).round(),
            bottom: (top + high).round(),
        };
        let mut from = frame.top + PAD * scale;
        let places = { highs.iter() }
            .map(|high| {
                let place = Rect {
                    top: from,
                    bottom: from + high,
                    ..frame
                };
                from += high;
                place
            })
            .collect();
        Open {
            number,
            rows,
            places,
            frame,
            scale,
            on: None,
            is_taken: false,
            late: is_late.then(Instant::now),
        }
    }

    fn can(&self, at: usize) -> Option<Does> {
        let row = self.rows.get(at)?.as_ref()?;
        row.is_on.then_some(row.does)
    }

    fn row_at(&self, (x, y): (f64, f64)) -> Option<usize> {
        let (x, y) = (x as f32, y as f32);
        let holds =
            |of: &Rect| (of.left..of.right).contains(&x) && (of.top..of.bottom).contains(&y);
        let at = self.places.iter().position(holds)?;
        self.can(at).map(|_| at)
    }

    pub fn holds(&self, (x, y): (f64, f64)) -> bool {
        let Rect {
            left,
            top,
            right,
            bottom,
        } = self.frame;
        (left..right).contains(&(x as f32)) && (top..bottom).contains(&(y as f32))
    }

    /// The pointer goes there. Whether another row looks chosen.
    pub fn moves(&mut self, at: (f64, f64)) -> bool {
        let was = self.on;
        self.on = self.row_at(at);
        self.is_taken |= self.on.is_some();
        was != self.on
    }

    /// A button goes down there, or up.
    pub fn button(&mut self, at: (f64, f64), is_down: bool) -> Came {
        let row = self.row_at(at);
        match (is_down, self.holds(at)) {
            (true, false) => Came::Closes(None),
            _ if self.late.is_some_and(|at| at.elapsed() < EARLY) => Came::Stays,
            (true, true) => {
                self.is_taken = true;
                Came::Stays
            }
            (false, _) => match row.filter(|_| self.is_taken).and_then(|at| self.can(at)) {
                Some(does) => Came::Closes(Some(does)),
                None => Came::Stays,
            },
        }
    }

    /// A key goes down, by its name.
    pub fn key(&mut self, key: &str) -> Came {
        let count = self.rows.len();
        let can: Vec<usize> = (0..count).filter(|at| self.can(*at).is_some()).collect();
        let now = self.on.and_then(|on| can.iter().position(|at| *at == on));
        let to = match key {
            "Escape" | "Tab" | "Alt" | "F10" => return Came::Closes(None),
            "Enter" | " " => {
                return match self.on.and_then(|at| self.can(at)) {
                    Some(does) => Came::Closes(Some(does)),
                    None => Came::Stays,
                };
            }
            "ArrowDown" => now.map_or(0, |now| (now + 1) % can.len()),
            "ArrowUp" => now.map_or(can.len().wrapping_sub(1), |now| {
                (now + can.len() - 1) % can.len()
            }),
            "Home" | "PageUp" => 0,
            "End" | "PageDown" => can.len().wrapping_sub(1),
            _ => return Came::Stays,
        };
        self.on = can.get(to).copied();
        Came::Stays
    }

    pub fn paint(&self, target: &mut [u32], width: u32, is_dark: bool) {
        let by = self.scale;
        let mut sheet = Sheet::of(is_dark);
        sheet.fill(self.frame, PAPER);
        let edge = by.round().max(1.0);
        for (at, (row, place)) in self.rows.iter().zip(&self.places).enumerate() {
            let Some(row) = row else {
                let middle = ((place.top + place.bottom - edge) / 2.0).round();
                let line = Rect {
                    top: middle,
                    bottom: middle + edge,
                    ..*place
                };
                sheet.fill(line, RULE);
                continue;
            };
            if self.on == Some(at) {
                sheet.fill(*place, UNDER);
            }
            let own = plain(LETTERS * by);
            let baseline = own.baseline(place.top, place.bottom);
            let (ink, faint) = match row.is_on {
                true => (INK, KEYS),
                false => (MUTED, MUTED),
            };
            sheet.text(own, [place.left + SIDE * by, baseline], row.label, ink);
            let keys = place.right - SIDE * by - own.width(row.keys);
            sheet.text(own, [keys, baseline], row.keys, faint);
        }
        sheet.frame_round(self.frame, 0.0, edge, FAINT);
        let height = target.len() as u32 / width.max(1);
        let side = |v: f32, most: u32| (v.max(0.0) as u32).min(most) as i32;
        let whole = Area {
            left: side(self.frame.left, width),
            top: side(self.frame.top, height),
            right: side(self.frame.right, width),
            bottom: side(self.frame.bottom, height),
        };
        sheet.draw(target, width, whole);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_messages::visit::Place as At;

    fn asked() -> Menu {
        Menu {
            at: At(0.0, 0.0),
            is_by_key: false,
            link: None,
            image: None,
            has_text: false,
            field: None,
        }
    }

    fn labels(asked: &Menu) -> Vec<&'static str> {
        let rows = rows(asked, [true, false]);
        { rows.iter() }
            .map(|row| row.as_ref().map_or("-", |row| row.label))
            .collect()
    }

    #[test]
    fn it_has_the_rows_for_what_is_there() {
        assert_eq!(labels(&asked()), ["Back", "Forward", "Reload"]);
        let address = apiclient_messages::Str::new("https://a.test/");
        let mut of = Menu {
            link: address,
            has_text: true,
            ..asked()
        };
        let link = [
            "Open link in new tab",
            "Open link in new window",
            "-",
            "Copy link address",
            "-",
            "Copy",
        ];
        assert_eq!(labels(&of), link);
        of.link = None;
        of.field = Some(true);
        assert_eq!(labels(&of), ["Cut", "Copy", "Paste", "Select all"]);
    }

    fn open(at: [f32; 2], is_late: bool) -> Open {
        Open::at(
            (1, rows(&asked(), [true, false]), is_late),
            at,
            [900.0, 600.0],
            1.0,
        )
    }

    #[test]
    fn it_stands_beside_its_place_and_in_the_window() {
        for at in [[10.0, 10.0], [890.0, 590.0], [890.0, 10.0], [10.0, 599.0]] {
            let of = open(at, false).frame;
            assert!(of.left >= 0.0 && of.right <= 900.0, "{of:?}");
            assert!(of.top >= 0.0 && of.bottom <= 600.0, "{of:?}");
        }
        assert_eq!(open([10.0, 10.0], false).frame.left, 10.0);
        assert_eq!(open([890.0, 590.0], false).frame.right, 890.0);
        let mut small = vec![0; 40 * 30];
        Open::at(
            (1, rows(&asked(), [true; 2]), false),
            [5.0; 2],
            [40.0, 30.0],
            1.0,
        )
        .paint(&mut small, 40, false);
    }

    #[test]
    fn a_row_is_chosen_by_the_pointer_and_by_the_keys() {
        let mut of = open([10.0, 10.0], true);
        let on = |row: usize| (40.0, 14.0 + 30.0 * row as f64 + 15.0);
        // The second press of a double click, over which it opened.
        assert!(of.moves(on(0)));
        for is_down in [true, false] {
            assert_eq!(of.button(on(0), is_down), Came::Stays);
        }
        of.late = Instant::now().checked_sub(EARLY);
        of.is_taken = false;
        assert!(of.moves((10.0, 10.0)));
        // The button that asked for it goes up.
        assert_eq!(of.button((10.0, 10.0), false), Came::Stays);
        assert!(of.moves(on(0)));
        assert_eq!(
            of.button(on(0), false),
            Came::Closes(Some(Does::Browser(Command::Back)))
        );
        // There is nothing to go forward to.
        assert_eq!(of.button(on(1), true), Came::Stays);
        assert_eq!(of.button(on(1), false), Came::Stays);
        assert_eq!(of.button((500.0, 500.0), true), Came::Closes(None));

        let mut of = open([10.0, 10.0], false);
        assert_eq!(of.key("Enter"), Came::Stays);
        assert_eq!(of.key("ArrowDown"), Came::Stays);
        assert_eq!(of.key("ArrowDown"), Came::Stays);
        assert_eq!(
            of.key("Enter"),
            Came::Closes(Some(Does::Browser(Command::Reload)))
        );
        assert_eq!(of.key("ArrowDown"), Came::Stays);
        assert_eq!(
            of.key(" "),
            Came::Closes(Some(Does::Browser(Command::Back)))
        );
        assert_eq!(of.key("Escape"), Came::Closes(None));
    }
}
