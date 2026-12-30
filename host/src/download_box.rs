//! What the window says of the downloads and of what the solver panel copied: a box over the corner of the page's area and the edge of the toolbar, where no page can draw, with a line
//! for each and a sign that ends it or puts the line away. The page below it goes on, and hears of nothing that is done in the box.

use raster::path::{Area, Path, Point, Rect};

use crate::downloads::Line;
use crate::lettering::{Sheet, plain};
use crate::own_text::{OwnTexts, Writer};
use crate::page_view::Place;
use crate::screen::{FAINT, INK, MUTED, PAPER};

pub struct Layout {
    sheet: Sheet,
    frame: Rect,
    /// `Line::number` of the one that each ends.
    signs: Vec<(Rect, Option<u32>)>,
}

const WIDTH: f32 = 360.0;
const PAD: f32 = 14.0;
const LINE: f32 = 46.0;
/// How far it covers the toolbar, and stands off the page's right side.
const OVER: f32 = 5.0;
const APART: f32 = 12.0;
/// So many lines are seen at the most.
const MOST: usize = 4;

impl Layout {
    pub fn of(all: &[Line], page: Place, scale: f64, texts: &mut OwnTexts) -> Option<Layout> {
        if all.is_empty() {
            return None;
        }
        let by = scale as f32;
        let side = |v: u32| v as f32;
        let right = side(page.left + page.width) - APART * by;
        let left = (right - WIDTH * by).max(side(page.left)).round();
        let top = (side(page.top) - OVER * by).round();
        let more = all.len().saturating_sub(MOST);
        let shown = &all[..all.len() - more];
        let rest = if more == 0 { 0.0 } else { 24.0 };
        let high = shown.len() as f32 * LINE + rest + 12.0;
        let frame = Rect {
            left,
            top,
            right: right.round(),
            bottom: (top + high * by).round(),
        };
        let mut sheet = Sheet::of(texts.is_dark);
        sheet.fill_round(frame, [8.0 * by; 2], PAPER);
        sheet.frame_round(frame, 8.0 * by, by, FAINT);
        let (own, small) = (plain(14.0 * by), plain(12.0 * by));
        let from = left + PAD * by;
        let room = (frame.right - from - 44.0 * by).max(1.0);
        let mut signs = Vec::new();
        let mut at = top + 6.0 * by;
        for line in shown {
            let within = Rect {
                left: from,
                top: at,
                right: from + room,
                bottom: at + 26.0 * by,
            };
            let name = (&line.name[..], INK);
            texts.says((&mut sheet, own), Writer::Page, within, name);
            let said = small.cut(&line.said, room);
            let below = [from, small.baseline(at + 22.0 * by, at + 42.0 * by)];
            sheet.text(small, below, &said, MUTED);
            let sign = Rect {
                left: frame.right - 40.0 * by,
                top: at + 7.0 * by,
                right: frame.right - 8.0 * by,
                bottom: at + 39.0 * by,
            };
            let middle = [
                (sign.left + sign.right) / 2.0,
                (sign.top + sign.bottom) / 2.0,
            ];
            for down in [-1.0, 1.0] {
                let end = |along: f32| {
                    let along = along * 5.0 * by;
                    Point::new(middle[0] + along, middle[1] + along * down)
                };
                let mut path = Path::new();
                path.move_to(end(-1.0));
                path.line_to(end(1.0));
                sheet.line(path, 1.6 * by, INK);
            }
            signs.push((sign, line.number));
            at += LINE * by;
        }
        if more != 0 {
            let said = format!("and {more} more");
            sheet.text(
                small,
                [from, small.baseline(at, at + 20.0 * by)],
                &said,
                MUTED,
            );
        }
        Some(Layout {
            sheet,
            frame,
            signs,
        })
    }

    pub fn width(&self) -> u32 {
        (self.frame.right - self.frame.left) as u32
    }

    pub fn holds(&self, at: (f64, f64)) -> bool {
        holds(&self.frame, at)
    }

    /// `Line::number` of the one whose sign is at this place.
    pub fn at(&self, at: (f64, f64)) -> Option<Option<u32>> {
        let on = self.signs.iter().find(|(area, _)| holds(area, at));
        on.map(|(_, number)| *number)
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

    #[test]
    fn each_line_has_a_sign_of_its_own() {
        let page = Place {
            left: 0,
            top: 80,
            width: 900,
            height: 500,
        };
        let line = |number| Line {
            number,
            name: "a name that is longer than the box is wide, which is cut.txt".to_owned(),
            said: "1.0 KB".to_owned(),
            is_running: true,
        };
        assert!(Layout::of(&[], page, 1.0, &mut OwnTexts::default()).is_none());
        for (count, seen) in [(1, 1), (4, 4), (9, 4)] {
            let all: Vec<Line> = (1..=count).map(Some).map(line).collect();
            let of = Layout::of(&all, page, 1.0, &mut OwnTexts::default()).expect("there are some");
            let on = |k: usize| {
                let (area, _) = &of.signs[k];
                of.at((f64::from(area.left + 9.0), f64::from(area.top + 9.0)))
            };
            let numbers: Vec<_> = (0..of.signs.len()).filter_map(on).collect();
            assert_eq!(numbers, (1..=seen).map(Some).collect::<Vec<Option<u32>>>());
            assert!(of.holds((700.0, 90.0)) && !of.holds((100.0, 90.0)));
            let mut target = vec![0; 900 * 600];
            of.paint(&mut target, 900);
            assert_eq!(target[900 * 90 + 700], PAPER.seen(false));
        }
    }
}
