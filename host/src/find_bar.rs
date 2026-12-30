//! Find in page: the bar over the corner of the page's area, as Chrome 159's, and the search behind it (Chromium's FindRequestManager). Each
//! renderer of the tab searches the documents that it has and says how many places there are; the zone puts them in the order of the windows,
//! and has the next renderer go on where one is at its end. The bar shows the person's own words and numbers alone.
//!
//! Residual. Not covered: what is selected in the page as the first words of the bar, the marks beside the scroll bar at the height of each
//! place, and a page that has more since it was searched. The next diffs build: the marks from the frame's picture; and the search once more as
//! the page is loaded. Absence shows as: a long page without the marks that Chrome has at its right side.

use raster::path::{Area, Path, Point, Rect};

use crate::edit_line::{EditLine, Field};
use crate::lettering::{Sheet, plain};
use crate::own_text::OwnTexts;
use crate::page_view::Place;
use crate::screen::{BLUE, FAINT, INK, MUTED, PAPER};
use crate::solving::Root;
use crate::text_edit::TextEdit;

/// What the window shows of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub field: TextEdit,
    pub has_keys: bool,
    /// Which place the person is at and how many there are, once that was looked for.
    pub said: Option<[u32; 2]>,
}

/// What a press in it is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Field,
    /// To the next place, or to the one before.
    Goes(bool),
    Closes,
}

/// What a renderer is to do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ToNext {
    pub root: Root,
    pub number: u32,
    pub is_on: bool,
    /// From the end of its documents, and not from where the person is there.
    pub is_anew: bool,
    pub wraps: bool,
}

/// The documents of a renderer, by the root that they are in.
struct Documents {
    root: Root,
    /// How many places they have, once it said so.
    count: Option<u32>,
}

/// The bar of a tab with its search.
#[derive(Default)]
pub struct Find {
    pub field: TextEdit,
    pub has_keys: bool,
    /// By this the answers to the search name it, which goes on through all of them.
    number: u32,
    all: Vec<Documents>,
    /// Where the person is: in which of them, and at which of its places from 1 on.
    at: Option<(usize, u32)>,
    /// Which of them was asked for the next place, whether on, and how many were.
    asked: Option<(usize, bool, usize)>,
}

impl Find {
    pub fn new(text: &str) -> Find {
        Find {
            field: TextEdit::of_all(text),
            has_keys: true,
            ..Find::default()
        }
    }

    /// They look for the text of the field in these. What to do first once each was told of it.
    pub fn searches(&mut self, number: u32, roots: Vec<Root>) -> Option<ToNext> {
        self.number = number;
        let documents = |root| Documents { root, count: None };
        self.all = roots.into_iter().map(documents).collect();
        self.at = None;
        self.asked = None;
        self.goes(true)
    }

    /// Nothing is looked for.
    pub fn rests(&mut self) {
        (self.all, self.at, self.asked) = (Vec::new(), None, None);
    }

    pub fn is_at_rest(&self) -> bool {
        self.all.is_empty()
    }

    /// To the next place, or to the one before.
    pub fn goes(&mut self, is_on: bool) -> Option<ToNext> {
        let last = self.all.len().checked_sub(1)?;
        let of = match self.at {
            Some((of, _)) => of,
            None if is_on => 0,
            None => last,
        };
        self.asks(of, is_on, 1)
    }

    fn asks(&mut self, of: usize, is_on: bool, count: usize) -> Option<ToNext> {
        let documents = self.all.get(of)?;
        self.asked = Some((of, is_on, count));
        Some(ToNext {
            root: documents.root,
            number: self.number,
            is_on,
            is_anew: count > 1,
            wraps: self.all.len() == 1,
        })
    }

    /// The documents of a root have so many places, and the person is at that one. What is to be done for it.
    pub fn found(&mut self, root: Root, number: u32, [active, count]: [u32; 2]) -> Option<ToNext> {
        let of = self.all.iter().position(|of| of.root == root)?;
        if number != self.number {
            return None;
        }
        // The first that each says is how many there are.
        self.all[of].count.replace(count)?;
        let (_, is_on, tried) = self.asked.take_if(|(asked, ..)| *asked == of)?;
        if active != 0 {
            self.at = Some((of, active));
            return None;
        }
        self.at = None;
        let all = self.all.len();
        let next = match is_on {
            true => (of + 1) % all,
            false => (of + all - 1) % all,
        };
        // Once around, and the first one from its other end.
        (tried <= all && all > 1).then(|| self.asks(next, is_on, tried + 1))?
    }

    /// The root whose place is selected as the bar goes, and all of them.
    pub fn ends(&self) -> impl Iterator<Item = (Root, bool)> {
        let at = self.at.map(|(of, _)| of);
        let all = self.all.iter().enumerate();
        all.map(move |(of, documents)| (documents.root, Some(of) == at))
    }

    pub fn shown(&self) -> Shown {
        let count = |of: &Documents| of.count.unwrap_or(0);
        let whole: u32 = self.all.iter().map(count).sum();
        let at = self.at.map_or(0, |(of, active)| {
            self.all[..of].iter().map(count).sum::<u32>() + active
        });
        let is_said = !self.all.is_empty() && self.all.iter().all(|of| of.count.is_some());
        Shown {
            field: self.field.clone(),
            has_keys: self.has_keys,
            said: is_said.then_some([at, whole]),
        }
    }
}

/// The bar laid out.
pub struct Layout {
    sheet: Sheet,
    frame: Rect,
    parts: Vec<(Rect, Part)>,
    pub line: Option<EditLine>,
}

const WIDTH: f32 = 436.0;
const HEIGHT: f32 = 54.0;
const PAD: f32 = 16.0;
const BUTTON: f32 = 40.0;
/// How far it covers the toolbar, and stands off the page's right side.
const OVER: f32 = 5.0;
const APART: f32 = 24.0;

impl Layout {
    pub fn of(shown: &Shown, page: Place, scale: f64, texts: &mut OwnTexts) -> Layout {
        let by = scale as f32;
        let side = |v: u32| v as f32;
        let right = (side(page.left + page.width) - APART * by).round();
        let left = (right - WIDTH * by).max(side(page.left)).round();
        let top = (side(page.top) - OVER * by).round();
        let frame = Rect {
            left,
            top,
            right,
            bottom: (top + HEIGHT * by).round(),
        };
        let mut sheet = Sheet::of(texts.is_dark);
        sheet.fill_round(frame, [8.0 * by; 2], PAPER);
        sheet.frame_round(frame, 8.0 * by, by, FAINT);
        let mut parts = Vec::new();
        let middle = (frame.top + frame.bottom) / 2.0;
        let signs: [(Part, &[[f32; 2]]); 3] = [
            (Part::Closes, &[[-1.0, -1.0], [1.0, 1.0]]),
            (Part::Goes(true), &[[-1.0, -0.5], [0.0, 0.5], [1.0, -0.5]]),
            (Part::Goes(false), &[[-1.0, 0.5], [0.0, -0.5], [1.0, 0.5]]),
        ];
        let mut from = frame.right - 8.0 * by;
        for (part, line) in signs {
            let place = Rect {
                left: from - BUTTON * by,
                right: from,
                ..frame
            };
            let center = (place.left + place.right) / 2.0;
            let mut draws = |turned: f32| {
                let mut path = Path::new();
                for (k, [across, down]) in line.iter().enumerate() {
                    let at = [
                        center + across * turned * 5.0 * by,
                        middle + down * 5.0 * by,
                    ];
                    match k {
                        0 => path.move_to(Point::new(at[0], at[1])),
                        _ => path.line_to(Point::new(at[0], at[1])),
                    }
                }
                sheet.line(path, 1.6 * by, INK);
            };
            draws(1.0);
            if part == Part::Closes {
                draws(-1.0);
            }
            parts.push((place, part));
            from = place.left;
        }
        let line = Rect {
            left: from - 4.0 * by,
            top: middle - 11.0 * by,
            right: from - 3.0 * by,
            bottom: middle + 11.0 * by,
        };
        sheet.fill(line, FAINT);
        let own = plain(14.0 * by);
        let small = plain(12.5 * by);
        let mut until = line.left - PAD * by;
        if let Some([at, whole]) = shown.said {
            let said = format!("{at}/{whole}");
            let from = until - small.width(&said);
            sheet.text(
                small,
                [from, small.baseline(frame.top, frame.bottom)],
                &said,
                MUTED,
            );
            until = from - 8.0 * by;
        }
        let field = Rect {
            left: frame.left + PAD * by,
            right: until,
            ..frame
        };
        let line = (field.right > field.left).then(|| {
            let text = [(&shown.field.text[..], INK)];
            let edit = if shown.has_keys {
                Ok(&shown.field)
            } else {
                Err(&text[..])
            };
            EditLine::draw(Field::Find, (&mut sheet, texts), (own, by), field, edit)
        });
        if shown.has_keys && !texts.is_behind {
            let below = Rect {
                left: field.left,
                top: frame.bottom - 10.0 * by,
                right: field.right,
                bottom: frame.bottom - 9.0 * by,
            };
            sheet.fill(below, BLUE);
        }
        parts.push((field, Part::Field));
        Layout {
            sheet,
            frame,
            parts,
            line,
        }
    }

    pub fn holds(&self, at: (f64, f64)) -> bool {
        holds(&self.frame, at)
    }

    pub fn at(&self, at: (f64, f64)) -> Option<Part> {
        let on = self.parts.iter().find(|(area, _)| holds(area, at));
        on.map(|(_, part)| *part)
    }

    /// Draws it over a window so many pixels wide.
    pub fn paint(&self, target: &mut [u32], width: u32) {
        let height = target.len() as u32 / width.max(1);
        let side = |v: f32, most: u32| (v.round().max(0.0) as u32).min(most) as i32;
        let whole = Area {
            left: side(self.frame.left, width),
            top: side(self.frame.top, height),
            right: side(self.frame.right, width),
            bottom: side(self.frame.bottom, height),
        };
        self.sheet.draw(target, width, whole);
    }
}

fn holds(area: &Rect, (x, y): (f64, f64)) -> bool {
    (f64::from(area.left)..f64::from(area.right)).contains(&x)
        && (f64::from(area.top)..f64::from(area.bottom)).contains(&y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solving::{DOCUMENT, PageId};

    fn roots(count: u64) -> Vec<Root> {
        (1..=count)
            .map(|of| (PageId::for_test(of), DOCUMENT))
            .collect()
    }

    #[test]
    fn one_renderer_goes_round_by_itself() {
        let [root] = roots(1)[..] else { unreachable!() };
        let mut of = Find::new("one");
        assert!(of.goes(true).is_none() && of.shown().said.is_none());
        let first = of.searches(7, vec![root]).expect("the first place");
        assert!(first.wraps && !first.is_anew && first.is_on);
        assert_eq!(of.found(root, 7, [0, 3]), None);
        assert_eq!(of.shown().said, Some([0, 3]));
        assert_eq!(of.found(root, 7, [2, 3]), None);
        assert_eq!(of.shown().said, Some([2, 3]));
        // One to a search before it.
        assert_eq!(of.found(root, 6, [1, 9]), None);
        assert_eq!(of.shown().said, Some([2, 3]));
        assert_eq!(of.ends().collect::<Vec<_>>(), [(root, true)]);
    }

    #[test]
    fn behind_the_last_place_of_a_renderer_comes_the_next_one() {
        let all = roots(3);
        let mut of = Find::new("one");
        of.searches(1, all.clone());
        for (root, count) in all.iter().zip([2, 0, 1]) {
            assert_eq!(of.found(*root, 1, [0, count]), None);
        }
        assert_eq!(of.found(all[0], 1, [2, 2]), None);
        let asks = of.goes(true).expect("it asks where the person is");
        assert_eq!(
            (asks.root, asks.is_anew, asks.wraps),
            (all[0], false, false)
        );
        let next = of.found(all[0], 1, [0, 2]).expect("the one behind");
        assert_eq!((next.root, next.is_anew), (all[1], true));
        let next = of.found(all[1], 1, [0, 0]).expect("the one behind that");
        assert_eq!(next.root, all[2]);
        assert_eq!(of.found(all[2], 1, [1, 1]), None);
        assert_eq!(of.shown().said, Some([3, 3]));
        // Back again.
        let back = of.goes(false).expect("where the person is");
        assert_eq!((back.root, back.is_on), (all[2], false));
        assert_eq!(of.found(all[2], 1, [0, 1]).map(|of| of.root), Some(all[1]));
    }

    #[test]
    fn it_ends_where_nothing_is_found_anywhere() {
        let all = roots(2);
        let mut of = Find::new("one");
        of.searches(1, all.clone());
        for root in &all {
            assert_eq!(of.found(*root, 1, [0, 0]), None);
        }
        let mut next = Some(all[0]);
        let mut count = 0;
        while let Some(root) = next {
            next = of.found(root, 1, [0, 0]).map(|of| of.root);
            count += 1;
        }
        assert_eq!((count, of.shown().said), (3, Some([0, 0])));
    }

    #[test]
    fn a_window_of_any_size_has_one() {
        let shown = Shown {
            field: TextEdit::of("words"),
            has_keys: true,
            said: Some([6, 7]),
        };
        for (width, scale) in [(900, 1.0), (300, 1.0), (40, 2.0)] {
            let page = Place {
                left: 0,
                top: 80,
                width,
                height: 200,
            };
            let of = Layout::of(&shown, page, scale, &mut OwnTexts::default());
            of.paint(&mut vec![0; width as usize * 300], width);
        }
        let page = Place {
            left: 0,
            top: 80,
            width: 900,
            height: 200,
        };
        let of = Layout::of(&shown, page, 1.0, &mut OwnTexts::default());
        for (x, part) in [
            (480.0, Part::Field),
            (848.0, Part::Closes),
            (808.0, Part::Goes(true)),
            (768.0, Part::Goes(false)),
        ] {
            assert_eq!(of.at((x, 100.0)), Some(part), "{x}");
        }
        assert!(!of.holds((100.0, 100.0)));
    }
}
