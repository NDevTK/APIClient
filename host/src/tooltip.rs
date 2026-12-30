//! The words that a page has for the place under the pointer, beside that: Chrome's tooltip, from ui/views/corewm/{tooltip_aura,tooltip_view_aura,
//! tooltip_controller}.cc. It stands inside of the page's area, where Chrome's may reach over the window's edge.

use std::time::Duration;

use raster::path::{Area, Rect};

use crate::lettering::{self, Color, Sheet, Type, plain};
use crate::own_text::{Found, OwnTexts, Writer};
use crate::page_view::Place;

/// `kDefaultShowTooltipDelay` and `kDefaultHideTooltipDelay`: how long the pointer rests before it comes, and how long it stays.
pub const COMES: Duration = Duration::from_millis(500);
pub const STAYS: Duration = Duration::from_secs(10);

/// In logical pixels: how large a letter is, how high a line, how far the letters are from the edges (clockwise from the upper one), how wide it is
/// at the most, and how far it is from the pointer.
const LETTER: f32 = 12.0;
const LINE: f32 = 17.0;
const PADS: [f32; 4] = [4.0, 8.0, 5.0, 8.0];
const WIDTH: f32 = 800.0;
const BESIDE: [f32; 2] = [10.0, 15.0];

/// kColorTooltipBackground and kColorTooltipForeground, by ui/color/ui_color_mixer.cc in a light system, and by ui/linux/fallback_linux_ui.cc.
const COLOURS: [Color; 2] = match cfg!(target_os = "linux") {
    true => [Color::one(0), Color::one(0x00ff_ffff)],
    false => [
        Color(0x00ff_ffff, 0x001f_1f1f),
        Color(0x003d_3e40, 0x00e3_e3e3),
    ],
};

/// It laid out.
#[derive(Default)]
pub struct Layout {
    all: Option<(Sheet, Rect)>,
}

/// The lines of a text, of which none is wider than the room: a word that is goes on in the next.
fn lines(own: Type, text: &str, room: f32) -> Vec<String> {
    let mut all = Vec::new();
    for line in text.lines().flat_map(|line| own.lines(line, room)) {
        let mut rest = line.as_str();
        while own.width(rest) > room {
            let ends = rest.char_indices().map(|(at, c)| at + c.len_utf8());
            let ends = ends.take_while(|end| own.width(&rest[..*end]) <= room);
            // One letter at least, or it would never end.
            let first = rest.chars().next().map_or(0, char::len_utf8);
            let (own, more) = rest.split_at(ends.last().unwrap_or(first));
            all.push(own.to_owned());
            rest = more;
        }
        all.push(rest.to_owned());
    }
    all
}

impl Layout {
    pub fn of(
        words: Option<&str>,
        (page, pointer): (Place, (f64, f64)),
        scale: f64,
        texts: &mut OwnTexts,
    ) -> Layout {
        let by = scale as f32;
        let own = plain(LETTER * by);
        let [paper, ink] = COLOURS;
        let [above, right, below, left] = PADS.map(|pad| pad * by);
        let sides = [
            [page.left, page.left + page.width],
            [page.top, page.top + page.height],
        ];
        let [across, down] = sides.map(|of| of.map(|side| side as f32));
        let room = (across[1] - across[0] - left - right).min(WIDTH * by);
        let high = LINE * by;
        let most = ((down[1] - down[0] - above - below) / high).floor();
        let Some(words) = words.filter(|_| room > 0.0 && most >= 1.0) else {
            return Layout::default();
        };
        let words = words.replace('\t', "        ");
        let found = match lettering::draws(&words.replace('\n', " ")) {
            true => Found::Never,
            false => texts.lines(
                own,
                Writer::Page,
                (&words, ink),
                [high, room],
                most as usize,
            ),
        };
        let (lines, drawn) = match &found {
            Found::There(line) => (Vec::new(), Some(line)),
            // They are said once they are drawn.
            Found::Comes => return Layout::default(),
            Found::Never => {
                let mut lines = lines(own, &words, room);
                lines.truncate(most as usize);
                (lines, None)
            }
        };
        let wide = lines.iter().map(|line| own.width(line)).fold(0.0, f32::max);
        let inner = match drawn {
            Some(line) => line.size.map(|side| side as f32),
            None => [wide, lines.len() as f32 * high],
        };
        let size = [inner[0] + left + right, inner[1] + above + below].map(f32::ceil);
        let [x, y] = [pointer.0, pointer.1].map(|v| v as f32);
        let from = (x + BESIDE[0] * by).min(across[1] - size[0]).max(across[0]);
        let under = y + BESIDE[1] * by;
        let top = match under + size[1] > down[1] {
            true => (y - size[1]).max(down[0]),
            false => under,
        };
        let [from, top] = [from, top].map(f32::round);
        let area = Rect::new(from, top, from + size[0], top + size[1]);
        let line = by.round().max(1.0);
        let mut sheet = Sheet::of(texts.is_dark);
        sheet.fill(area, ink);
        sheet.fill(
            Rect::new(
                area.left + line,
                area.top + line,
                area.right - line,
                area.bottom - line,
            ),
            paper,
        );
        for (at, text) in (0..).zip(&lines) {
            let start = top + above + at as f32 * high;
            let baseline = own.baseline(start, start + high);
            sheet.text(own, [from + left, baseline], text, ink);
        }
        if let Some(line) = drawn {
            line.draw(&mut sheet, [from + left, top + above]);
        }
        Layout {
            all: Some((sheet, area)),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_none()
    }

    /// Draws it over a window so many pixels wide.
    pub fn paint(&self, target: &mut [u32], width: u32) {
        let height = target.len() as u32 / width.max(1);
        let side = |v: f32, most: u32| (v.round().max(0.0) as u32).min(most) as i32;
        if let Some((sheet, area)) = &self.all {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_of_the_words_are_there_and_beside_the_pointer() {
        let page = Place {
            left: 0,
            top: 80,
            width: 400,
            height: 300,
        };
        let of = |words: &str, pointer| {
            let texts = &mut OwnTexts::default();
            let layout = Layout::of(Some(words), (page, pointer), 1.0, texts);
            let area = layout.all.expect("it is laid out").1;
            [area.left, area.top, area.right, area.bottom]
        };
        let [left, top, _, bottom] = of("one\ntwo", (20.0, 100.0));
        assert_eq!([left, top, bottom], [30.0, 115.0, 158.0]);
        // One word that is longer than the page is in several lines, and no more of them than there is room for.
        let long = "w".repeat(3000);
        let [left, top, right, bottom] = of(&long, (300.0, 200.0));
        assert!(left >= 0.0 && right <= 400.0 && top >= 80.0 && bottom <= 380.0);
        assert_eq!(bottom - top, 17.0 * 17.0 + 9.0);
        let lines = lines(plain(12.0), &long, 380.0);
        assert_eq!(lines.concat(), long);
    }
}
