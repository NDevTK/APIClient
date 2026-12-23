//! The context menu open in the window. Its words are a part of the chrome document below the toolbar, which the window
//! places at the pointer; which row the pointer or an arrow key is on, and what is chosen, are the window's own, so
//! neither waits for an engine.

use apiclient_compositor::Rect;

use crate::context_menu::{Item, Menu};

/// The menu's measures in CSS pixels, which the chrome document's style draws it by: its border box, the padding above
/// and below its rows, and a row, with what a line above a row adds.
pub const WIDTH: u32 = 268;
pub const BORDER: u32 = 1;
pub const PADDING: u32 = 6;
pub const ROW: u32 = 28;
pub const PARTED: u32 = 9;
/// The most height a menu has: every row, and a line above all but the first.
pub const MOST_HEIGHT: u32 = 2 * (BORDER + PADDING)
    + crate::context_menu::MOST_ROWS as u32 * ROW
    + (crate::context_menu::MOST_ROWS as u32 - 1) * PARTED;

/// Each row's top and bottom from the menu's own top, in CSS pixels, and the menu's height.
fn measure(menu: &Menu) -> (Vec<(u32, u32)>, u32) {
    let mut y = BORDER + PADDING;
    let rows = menu
        .rows
        .iter()
        .map(|r| {
            y += if r.parted { PARTED } else { 0 };
            y += ROW;
            (y - ROW, y)
        })
        .collect();
    (rows, y + PADDING + BORDER)
}

/// What the person's input did to an open menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It stands, and `true` where it looks different.
    Open(bool),
    Closed,
    Chosen(Item),
}

pub struct Shown {
    pub menu: Menu,
    /// Where it stands, in window pixels, and window pixels per CSS pixel.
    pub at: Rect,
    scale: f64,
    rows: Vec<(u32, u32)>,
    /// The row the pointer or the arrow keys are on.
    pub on: Option<usize>,
}

impl Shown {
    /// `menu` with its corner at `pointer`, on the side of it where it fits in a window of `width` by `height`.
    pub fn new(menu: Menu, pointer: (f64, f64), (width, height): (u32, u32), scale: f64) -> Shown {
        let (rows, tall) = measure(&menu);
        let px = |css: u32| (f64::from(css) * scale).round() as u32;
        let (w, h) = (px(WIDTH), px(tall));
        let place = |at: f64, size: u32, room: u32| {
            let at = at.max(0.0) as u32;
            if at + size <= room {
                at
            } else {
                at.saturating_sub(size).min(room.saturating_sub(size))
            }
        };
        Shown {
            at: Rect {
                x: place(pointer.0, w, width),
                y: place(pointer.1, h, height),
                width: w,
                height: h,
            },
            menu,
            scale,
            rows,
            on: None,
        }
    }

    /// The rectangle of row `k` in window pixels.
    pub fn row(&self, k: usize) -> Rect {
        let px = |css: u32| (f64::from(css) * self.scale).round() as u32;
        let (top, bottom) = self.rows[k];
        Rect {
            x: self.at.x + px(BORDER),
            y: self.at.y + px(top),
            width: self.at.width - 2 * px(BORDER),
            height: px(bottom) - px(top),
        }
    }

    fn enabled(&self, k: usize) -> bool {
        self.menu.rows[k].enabled
    }

    fn at_point(&self, p: (f64, f64)) -> Option<usize> {
        (0..self.rows.len()).find(|&k| self.enabled(k) && self.row(k).contains(p.0, p.1))
    }

    pub fn moved(&mut self, to: Option<(f64, f64)>) -> Outcome {
        let on = to.and_then(|p| self.at_point(p));
        Outcome::Open(std::mem::replace(&mut self.on, on) != on)
    }

    /// A button pressed at `at`: one outside the menu closes it and does nothing else.
    pub fn press(&self, at: (f64, f64)) -> Outcome {
        if self.at.contains(at.0, at.1) {
            Outcome::Open(false)
        } else {
            Outcome::Closed
        }
    }

    /// A button released at `at` chooses the row under it, the one that opened the menu dragged there too.
    pub fn release(&self, at: (f64, f64)) -> Outcome {
        self.at_point(at)
            .map_or(Outcome::Open(false), |k| self.chosen(k))
    }

    fn chosen(&self, k: usize) -> Outcome {
        Outcome::Chosen(self.menu.rows[k].item)
    }

    /// A pressed key, by its key value.
    pub fn key(&mut self, key: &str) -> Outcome {
        let n = self.rows.len();
        let step = |from: Option<usize>, by: usize| {
            let first = from.map_or(if by == 1 { 0 } else { n - 1 }, |k| (k + by) % n);
            (0..n)
                .map(|k| (first + k * by) % n)
                .find(|&k| self.enabled(k))
        };
        let on = match key {
            "Escape" | "Tab" => return Outcome::Closed,
            "Enter" | " " => {
                return self.on.map_or(Outcome::Open(false), |k| self.chosen(k));
            }
            "ArrowDown" => step(self.on, 1),
            "ArrowUp" => step(self.on, n - 1),
            _ => return Outcome::Open(false),
        };
        Outcome::Open(std::mem::replace(&mut self.on, on) != on)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context_menu::Place;

    fn field() -> Menu {
        let p = Place {
            editable: true,
            can_paste: true,
            can_select_all: true,
            ..Place::default()
        };
        Menu {
            number: 1,
            rows: p.rows(false, false),
        }
    }

    #[test]
    fn a_menu_stands_where_it_fits() {
        let at = |p| Shown::new(field(), p, (1000, 800), 1.0).at;
        let a = at((10.0, 20.0));
        assert_eq!((a.x, a.y, a.width), (10, 20, WIDTH));
        // Two groups of two and five rows.
        assert_eq!(a.height, 2 * (BORDER + PADDING) + 7 * ROW + PARTED);
        let b = at((990.0, 790.0));
        assert_eq!((b.x, b.y), (990 - a.width, 790 - a.height));
        let c = Shown::new(field(), (5.0, 5.0), (100, 100), 1.0).at;
        assert_eq!((c.x, c.y), (0, 0), "a window too small shows its top left");
    }

    #[test]
    fn the_pointer_chooses_a_row_that_does_something() {
        let mut s = Shown::new(field(), (0.0, 0.0), (1000, 800), 2.0);
        let middle = |r: Rect| (f64::from(r.x + 5), f64::from(r.y + r.height / 2));
        let paste = middle(s.row(4));
        assert_eq!(s.moved(Some(paste)), Outcome::Open(true));
        assert_eq!(
            (s.on, s.moved(Some(paste))),
            (Some(4), Outcome::Open(false))
        );
        assert_eq!(s.press(paste), Outcome::Open(false));
        let chosen = Outcome::Chosen(Item::Command("Paste"));
        assert_eq!(s.release(paste), chosen);
        let undo = middle(s.row(0));
        assert_eq!(
            s.release(undo),
            Outcome::Open(false),
            "Undo has nothing to undo"
        );
        assert_eq!(s.moved(Some(undo)), Outcome::Open(true));
        assert_eq!(s.on, None);
        assert_eq!(s.press((900.0, 700.0)), Outcome::Closed);
    }

    #[test]
    fn the_arrow_keys_pass_over_rows_that_do_nothing() {
        let mut s = Shown::new(field(), (0.0, 0.0), (1000, 800), 1.0);
        assert_eq!(s.key("Enter"), Outcome::Open(false), "no row is chosen yet");
        s.key("ArrowDown");
        assert_eq!(s.on, Some(4), "Paste is the first that does something");
        s.key("ArrowUp");
        assert_eq!(s.on, Some(6), "round the top to Select all");
        s.key("ArrowDown");
        assert_eq!(s.on, Some(4));
        assert_eq!(s.key("Enter"), Outcome::Chosen(Item::Command("Paste")));
        assert_eq!(s.key("Escape"), Outcome::Closed);
    }
}
