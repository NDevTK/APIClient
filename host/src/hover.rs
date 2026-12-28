//! What the window says of the place under the pointer: where a link leads, in the lower corner of the page's area as Chrome's StatusBubble,
//! and the words that the page has for it, beside the pointer.
//!
//! Residual. Not covered: words in a script that the browser's own faces lack, which are not shown. The next diff builds: them, as the titles of
//! tabs, by a process that has nothing else (title_page.rs). Absence shows as: a page in Japanese whose signs say nothing.

use raster::path::{Area, Rect};

use crate::lettering::{self, Sheet, plain};
use crate::page_view::Place;
use crate::screen::{FAINT, INK, PAPER};

/// How high a line is, how far the letters are from the edges, and how wide the words are at the most.
const LINE: f32 = 18.0;
const PAD: f32 = 8.0;
const WIDTH: f32 = 420.0;
/// How many lines there are at the most.
const MOST: usize = 10;
/// How far below the pointer the words stand.
const BELOW: f32 = 20.0;

/// Both laid out.
#[derive(Default)]
pub struct Layout {
    all: Vec<(Sheet, Rect)>,
}

impl Layout {
    /// `said`: where the link leads, and the words.
    pub fn of(
        [link, words]: [Option<&str>; 2],
        (page, pointer): (Place, (f64, f64)),
        scale: f64,
    ) -> Layout {
        let by = scale as f32;
        let own = plain(12.5 * by);
        let [left, top] = [page.left, page.top].map(|v| v as f32);
        let [right, bottom] = [page.left + page.width, page.top + page.height].map(|v| v as f32);
        let mut all = Vec::new();
        let around = 2.0 * PAD * by;
        let mut boxed = |lines: &[String], at: &dyn Fn([f32; 2]) -> [f32; 2]| {
            let wide = lines.iter().map(|line| own.width(line)).fold(0.0, f32::max);
            let size = [
                (wide + around).ceil(),
                (lines.len() as f32 * LINE * by + PAD * by).ceil(),
            ];
            let [x, y] = at(size).map(f32::round);
            let area = Rect {
                left: x,
                top: y,
                right: x + size[0],
                bottom: y + size[1],
            };
            let mut sheet = Sheet::default();
            sheet.fill_round(area, [4.0 * by; 2], PAPER);
            sheet.frame_round(area, 4.0 * by, by, FAINT);
            for (at, line) in lines.iter().enumerate() {
                let high = y + (PAD / 2.0 + at as f32 * LINE) * by;
                let baseline = own.baseline(high, high + LINE * by);
                sheet.text(own, [x + PAD * by, baseline], line, INK);
            }
            all.push((sheet, area));
        };
        let room = right - left - around;
        if let Some(link) = link.filter(|_| room > 0.0) {
            let line = own.cut(link, room * 0.8);
            boxed(&[line], &|[_, high]| [left, bottom - high]);
        }
        let words = words.filter(|words| lettering::draws(&words.replace('\n', " ")));
        if let Some(words) = words.filter(|_| room > 0.0) {
            let lines = words.lines();
            let lines = lines.flat_map(|line| own.lines(line.trim(), room.min(WIDTH * by)));
            let lines: Vec<String> = lines.take(MOST).collect();
            let [x, y] = [pointer.0, pointer.1].map(|v| v as f32);
            boxed(&lines, &|[wide, high]| {
                let is_above = y + BELOW * by + high > bottom;
                let over = if is_above {
                    -high - PAD * by
                } else {
                    BELOW * by
                };
                [x.min(right - wide).max(left), (y + over).max(top)]
            });
        }
        Layout { all }
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// Draws them over a window so many pixels wide.
    pub fn paint(&self, target: &mut [u32], width: u32) {
        let height = target.len() as u32 / width.max(1);
        let side = |v: f32, most: u32| (v.round().max(0.0) as u32).min(most) as i32;
        for (sheet, area) in &self.all {
            let whole = Area {
                left: side(area.left, width),
                top: side(area.top, height),
                right: side(area.right, width),
                bottom: side(area.bottom, height),
            };
            sheet.draw(target, width, whole);
        }
    }
}
