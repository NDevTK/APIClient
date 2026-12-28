//! The picker of a colour, and the swatches that a `datalist` gives it, as Blink's color_picker.js and color_suggestion_picker.js have them.
//!
//! Residual. Not covered: the pipette, by which a person takes a colour from the screen: its place is empty. The next diff builds: the pixels
//! of the window under the pointer, enlarged, as something of the host's. Absence shows as: a gap left of the round colour.

use super::Then;
use super::dates::parted;
use crate::visit::Keys;
use renderer_base::Work;
use renderer_heap::{List, Mem, Value, record};
use renderer_js::store::Store;
use renderer_js::text;

/// What has the focus.
pub mod part {
    pub const NONE: u32 = 0;
    pub const WELL: u32 = 1;
    pub const HUE: u32 = 2;
    /// The fields: the one of all six digits, then red, green and blue, and then hue, saturation and lightness.
    pub const FIELDS: u32 = 3;
    pub const FORMAT: u32 = 10;
    pub const OTHER: u32 = 11;
    /// The first of the swatches.
    pub const SWATCHES: u32 = 12;
}

/// What the pointer has while its button is down.
const WELL: u32 = 1;
const HUE: u32 = 2;
const TEXT: u32 = 3;

/// How the fields show the colour.
const HEX: u32 = 0;
const RGB: u32 = 1;
const HSL: u32 = 2;

/// How large the two areas are that a ring goes over, and where they begin in the window of the picker.
const WIDE: i32 = 232;
const HIGH: i32 = 138;
const HUES: i32 = 130;
const WELL_AT: [i32; 2] = [1, 1];
const HUES_AT: i32 = 89;

const IN_ROW: usize = 5;
const ROWS: usize = 3;

/// DefaultColorPalette.
pub const PALETTE: [i32; 15] = [
    0x000000, 0x404040, 0x808080, 0xc0c0c0, 0xffffff, 0x980000, 0xff0000, 0xff9900, 0xffff00,
    0x00ff00, 0x00ffff, 0x4a86e8, 0x0000ff, 0x9900ff, 0xff00ff,
];

record! {
    /// How the picker stands.
    pub struct Colours = 167 {
        /// 1 while an act goes on to the field that has the focus, as one in a page does.
        pub passes: u16,
        /// One of `part`.
        pub focus: u32,
        /// `HEX`, `RGB` or `HSL`.
        format: u32,
        /// What is dragged.
        drag: u32,
        /// 1 where the swatches are shown and not the picker itself.
        has_list: u32,
        /// The colour that is selected and the one from before, each as its red, green and blue and as its hue, saturation and lightness.
        selected: [i32; 3],
        in_hsl: [i32; 3],
        opened: [i32; 3],
        opened_hsl: [i32; 3],
        /// The hue whose saturation and lightness were read from the well at first, and the one that it has.
        base_hue: i32,
        hue: i32,
        /// The colour that this was filled with, and the one below its ring.
        fill: [i32; 3],
        below: [i32; 3],
        /// Where the two rings are, and the hue that the second stands for.
        ring: [i32; 2],
        hue_ring: i32,
        slider: i32,
        /// What the fields stand for.
        channels: [i32; 7],
        /// The text of the field that is written in, or a hole where it is as its channel says.
        typed: Value,
        /// The swatches, each the number that its six digits are.
        swatches: List,
    }
}

/// Blink's `Color`: which numbers it was made of decides the others.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shade {
    rgb: [i32; 3],
    hsl: [i32; 3],
}

/// `Math.round`.
fn round(of: f64) -> i32 {
    (of + 0.5).floor() as i32
}

impl Shade {
    pub fn of_number(of: i32) -> Shade {
        Shade::of_rgb([of >> 16, of >> 8, of].map(|part| part & 255))
    }

    /// `Color.rgbToHSL`.
    fn of_rgb(rgb: [i32; 3]) -> Shade {
        let [red, green, blue] = rgb.map(|part| f64::from(part) / 255.0);
        let (most, least) = (red.max(green).max(blue), red.min(green).min(blue));
        let light = (most + least) / 2.0;
        let mut hsl = [0, 0, round(light * 100.0)];
        if most != least {
            let by = most - least;
            let hue = if most == red {
                (green - blue) / by
            } else if most == green {
                (blue - red) / by + 2.0
            } else {
                (red - green) / by + 4.0
            };
            let hue = round(hue * 60.0);
            hsl[0] = if hue < 0 { hue + 360 } else { hue };
            hsl[1] = round(by / (1.0 - (2.0 * light - 1.0).abs()) * 100.0);
        }
        Shade { rgb, hsl }
    }

    /// `Color.hslToRGB`.
    fn of_hsl(hsl: [i32; 3]) -> Shade {
        let hue = f64::from(hsl[0]) / 60.0;
        let [full, light] = [hsl[1], hsl[2]].map(|part| f64::from(part) / 100.0);
        let mut parts = [light; 3];
        if full != 0.0 {
            let most = (1.0 - (2.0 * light - 1.0).abs()) * full;
            let next = most * (1.0 - (hue % 2.0 - 1.0).abs());
            let least = light - most / 2.0;
            let of = match hue {
                hue if hue <= 1.0 => [most, next, 0.0],
                hue if hue <= 2.0 => [next, most, 0.0],
                hue if hue <= 3.0 => [0.0, most, next],
                hue if hue <= 4.0 => [0.0, next, most],
                hue if hue <= 5.0 => [next, 0.0, most],
                _ => [most, 0.0, next],
            };
            parts = of.map(|part| part + least);
        }
        let rgb = parts.map(|part| round(part * 255.0));
        Shade { rgb, hsl }
    }

    fn number(self) -> i32 {
        self.rgb[0] << 16 | self.rgb[1] << 8 | self.rgb[2]
    }
}

fn digits(of: [i32; 3]) -> String {
    let [red, green, blue] = of;
    format!("#{red:02x}{green:02x}{blue:02x}")
}

/// By how much of a step Skia changes a gradient at a pixel, SkRasterPipeline's `dither`: the colours are read from pixels.
fn dither(x: i32, y: i32) -> f64 {
    let y = x ^ y;
    let of =
        (y & 1) << 5 | (x & 1) << 4 | (y & 2) << 2 | (x & 2) << 1 | (y & 4) >> 1 | (x & 4) >> 2;
    f64::from(of) * 2.0 / 128.0 - 63.0 / 128.0
}

/// Which share of its first colour a gradient from 1% to 99% has at a pixel.
fn share(at: i32, of: i32) -> f64 {
    let at = (f64::from(at) + 0.5) / f64::from(of);
    1.0 - ((at - 0.01) / 0.98).clamp(0.0, 1.0)
}

/// The pixel of a well of this colour: white over it from the left on, and black over both from below.
fn shade_at([x, y]: [i32; 2], fill: [i32; 3]) -> Shade {
    let more = dither(x, y) / 255.0;
    let white = share(x, WIDE);
    let black = share(HIGH - 1 - y, HIGH);
    Shade::of_rgb(fill.map(|part| {
        let own = (white + more).clamp(0.0, white) + f64::from(part) / 255.0 * (1.0 - white);
        let own = f64::from(round(own * 255.0)) / 255.0;
        round((more.clamp(0.0, black) + own * (1.0 - black)) * 255.0)
    }))
}

/// The pixel of the strip of hues, in its first row.
fn hue_at(x: i32) -> Shade {
    const STOPS: [(f64, [f64; 3]); 7] = [
        (0.01, [255.0, 0.0, 0.0]),
        (0.17, [255.0, 0.0, 255.0]),
        (0.33, [0.0, 0.0, 255.0]),
        (0.5, [0.0, 255.0, 255.0]),
        (0.67, [0.0, 255.0, 0.0]),
        (0.83, [255.0, 255.0, 0.0]),
        (0.99, [255.0, 0.0, 0.0]),
    ];
    let at = (f64::from(x) + 0.5) / f64::from(HUES);
    let at = at.clamp(STOPS[0].0, STOPS[6].0);
    let next = STOPS.iter().skip(1).position(|(end, _)| at <= *end);
    let next = next.expect("the last is the end") + 1;
    let ((from, first), (to, last)) = (STOPS[next - 1], STOPS[next]);
    let share = (at - from) / (to - from);
    let part = |i: usize| first[i] + (last[i] - first[i]) * share + dither(x, 0);
    Shade::of_rgb([0, 1, 2].map(|i| round(part(i).clamp(0.0, 255.0))))
}

/// The colour of the ring there, which is made of the pixel's hue, saturation and lightness.
fn turned(x: i32) -> Shade {
    Shade::of_hsl(hue_at(x).hsl)
}

/// The first pixel of the strip that is the nearest to a hue.
fn nearest_hue(hue: i32) -> i32 {
    let all = (0..HUES).min_by_key(|x| (hue_at(*x).hsl[0] - hue).abs());
    all.expect("there are some")
}

/// Which field shows a channel, by its number from 0 on, is one of a format.
fn format_of(field: usize) -> u32 {
    match field {
        0 => HEX,
        1..=3 => RGB,
        _ => HSL,
    }
}

impl Colours {
    pub fn begins(&mut self, value: i32, work: &mut Work) {
        let own = Shade::of_number(value);
        self.format = RGB;
        self.typed = Value::HOLE;
        (self.selected, self.in_hsl) = (own.rgb, own.hsl);
        (self.opened, self.opened_hsl) = (own.rgb, own.hsl);
        (self.base_hue, self.hue, self.slider) = (own.hsl[0], own.hsl[0], own.hsl[0]);
        self.fill = Shade::of_hsl([own.hsl[0], 100, 50]).rgb;
        if hue_at(0).hsl[0] != own.hsl[0] {
            self.hue_ring = nearest_hue(own.hsl[0]);
            self.slider = hue_at(self.hue_ring).hsl[0];
        }
        self.below = own.rgb;
        self.ring = self.nearest(own, work);
        if self.ring != [0, 0] {
            self.below = self.under(self.ring).rgb;
        }
        self.shows(own);
        self.focus = part::WELL;
    }

    /// The field has a list: these are its swatches, or Blink's own where it has none that the field lets in.
    pub fn lists(&mut self, all: List) {
        (self.has_list, self.focus) = (1, part::NONE);
        self.swatches = all;
    }

    /// `colorAtPoint`: the saturation and the lightness are those that were read at first.
    fn under(&self, at: [i32; 2]) -> Shade {
        let fill = Shade::of_hsl([self.base_hue, 100, 50]).rgb;
        let [_, full, light] = shade_at(at, fill).hsl;
        Shade::of_hsl([self.hue, full, light])
    }

    /// The first pixel of the well that is the nearest to a colour, by its hue, saturation and lightness.
    fn nearest(&self, to: Shade, work: &mut Work) -> [i32; 2] {
        work.charge((WIDE * HIGH) as u64 / 8);
        let fill = Shade::of_hsl([self.base_hue, 100, 50]).rgb;
        let all = (0..HIGH).flat_map(|y| (0..WIDE).map(move |x| [x, y]));
        // The hue is the same in all of it.
        let found = all.min_by_key(|at| {
            let [_, full, light] = shade_at(*at, fill).hsl;
            (full - to.hsl[1]).pow(2) + (light - to.hsl[2]).pow(2)
        });
        found.expect("there are some")
    }

    /// Has the fields show a colour. What was typed stays where its field has that already.
    fn shows(&mut self, new: Shade) {
        let [red, green, blue] = new.rgb;
        let [hue, full, light] = new.hsl;
        let all = [new.number(), red, green, blue, hue, full, light];
        if let Some(at) = self.field().filter(|at| self.channels[*at] != all[*at]) {
            debug_assert!(at < all.len(), "a field has a channel");
            self.typed = Value::HOLE;
        }
        self.channels = all;
    }

    /// Which of the fields has the focus.
    pub fn field(&self) -> Option<usize> {
        let fields = part::FIELDS..part::FORMAT;
        fields
            .contains(&self.focus)
            .then(|| (self.focus - part::FIELDS) as usize)
    }

    /// `onVisualColorChange_`. Whether another colour is selected.
    fn sees(&mut self, new: Shade) -> bool {
        if new.rgb == self.selected {
            return false;
        }
        let new = Shade::of_rgb(new.rgb);
        (self.selected, self.in_hsl) = (new.rgb, new.hsl);
        self.shows(new);
        true
    }

    /// The ring of the well goes there. `is_typed`: after a colour that the fields say, which stays the one that is selected.
    fn goes_to(&mut self, to: [i32; 2], is_typed: bool) -> bool {
        self.ring != to && {
            self.ring = to;
            self.follows(is_typed)
        }
    }

    fn follows(&mut self, is_typed: bool) -> bool {
        let new = self.under(self.ring);
        self.below = new.rgb;
        !is_typed && self.sees(new)
    }

    /// The same of the ring of the hues.
    fn turns_to(&mut self, x: i32, is_typed: bool) -> bool {
        if self.hue_ring == x {
            return false;
        }
        self.hue_ring = x;
        let new = turned(x);
        self.slider = new.hsl[0];
        if new.rgb == self.fill {
            return false;
        }
        (self.fill, self.hue) = (new.rgb, new.hsl[0]);
        self.follows(is_typed)
    }

    /// `onManualColorChange_`.
    fn says(&mut self, new: Shade, work: &mut Work) -> bool {
        self.shows(new);
        if new.rgb == self.selected {
            return false;
        }
        (self.selected, self.in_hsl) = (new.rgb, new.hsl);
        if self.slider != new.hsl[0] {
            self.slider = new.hsl[0];
            if hue_at(self.hue_ring).hsl[0] != new.hsl[0] {
                self.turns_to(nearest_hue(new.hsl[0]), true);
            }
        }
        if self.below != new.rgb {
            self.below = new.rgb;
            let to = self.nearest(new, work);
            self.goes_to(to, true);
        }
        true
    }

    fn after(&self, is_other: bool) -> Then {
        match is_other {
            true => Then::Sets(digits(self.selected)),
            false => Then::Draws,
        }
    }

    pub fn size(&self) -> [u32; 2] {
        if self.has_list == 0 {
            return [WIDE as u32 + 2, 252];
        }
        let count = self.swatches.len() as usize;
        let rows = count.div_ceil(IN_ROW).min(ROWS) as u32;
        let bar = if count > IN_ROW * ROWS { 4 } else { 0 };
        [156 + bar, 44 + 26 * rows]
    }

    fn turns_format(&mut self, by: u32) -> Then {
        self.format = (self.format + by) % 3;
        Then::Draws
    }

    pub fn key(&mut self, key: &str, keys: Keys, work: &mut Work) -> Then {
        if self.has_list != 0 {
            return self.list_key(key);
        }
        let by = if keys.control { 20 } else { 1 };
        match (key, self.focus) {
            ("Enter", _) => Then::Closes,
            ("Escape", _) if self.selected == self.opened => Then::Closes,
            ("Escape", _) => {
                let opened = Shade {
                    rgb: self.opened,
                    hsl: self.opened_hsl,
                };
                let is_other = self.says(opened, work);
                self.after(is_other)
            }
            ("Tab", _) => {
                let fields = 0..self.channels.len();
                let fields = fields.filter(|at| format_of(*at) == self.format);
                let mut stops = vec![part::WELL, part::HUE];
                stops.extend(fields.map(|at| part::FIELDS + at as u32));
                stops.push(part::FORMAT);
                let (at, count) = (stops.iter().position(|of| *of == self.focus), stops.len());
                let next = match (at, keys.shift) {
                    (None, false) => 0,
                    (None | Some(0), true) => count - 1,
                    (Some(at), true) => at - 1,
                    (Some(at), false) => (at + 1) % count,
                };
                self.focuses(stops[next]);
                Then::Draws
            }
            ("ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown", part::WELL | part::HUE) => {
                let by = if matches!(key, "ArrowLeft" | "ArrowUp") {
                    -by
                } else {
                    by
                };
                let is_across = matches!(key, "ArrowLeft" | "ArrowRight");
                let is_other = match (self.focus, is_across) {
                    (part::HUE, true) => {
                        self.turns_to((self.hue_ring + by).clamp(0, HUES - 1), false)
                    }
                    (part::HUE, false) => return Then::Nothing,
                    (_, true) => {
                        let x = (self.ring[0] + by).clamp(0, WIDE - 1);
                        self.goes_to([x, self.ring[1]], false)
                    }
                    (_, false) => {
                        let y = (self.ring[1] + by).clamp(0, HIGH - 1);
                        self.goes_to([self.ring[0], y], false)
                    }
                };
                self.after(is_other)
            }
            ("ArrowUp", part::FORMAT) => self.turns_format(2),
            ("ArrowDown" | " ", part::FORMAT) => self.turns_format(1),
            _ if self.field().is_some() => Then::Passes,
            _ => Then::Nothing,
        }
    }

    /// ColorSuggestionPicker's `handleKeyDown_`.
    fn list_key(&mut self, key: &str) -> Then {
        let last = self.swatches.len() as i32 - 1;
        let at = self.focus as i32 - part::SWATCHES as i32;
        let to = match (key, self.focus) {
            ("Escape", _) => return Then::Closes,
            ("ArrowRight" | "ArrowUp", part::OTHER) => last,
            ("ArrowLeft" | "ArrowDown", part::OTHER) => return Then::Nothing,
            ("ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown", part::NONE) => 0,
            ("ArrowLeft", _) => at - 1,
            ("ArrowRight", _) => at + 1,
            ("ArrowUp", _) => at - IN_ROW as i32,
            ("ArrowDown", _) => at + IN_ROW as i32,
            _ => return Then::Nothing,
        };
        self.focus = match to {
            to if to > last => part::OTHER,
            to => part::SWATCHES + to.max(0) as u32,
        };
        Then::Draws
    }

    fn focuses(&mut self, part: u32) {
        if self.focus != part {
            (self.focus, self.typed) = (part, Value::HOLE);
        }
    }

    /// The button of the pointer went down on what has this name, at this place of the window.
    pub fn goes_down(&mut self, on: &str, at: [i32; 2]) -> Then {
        match parted(on).0 {
            what @ ("well" | "hue") => {
                let is_well = what == "well";
                self.focuses(if is_well { part::WELL } else { part::HUE });
                self.drag = if is_well { WELL } else { HUE };
                self.moves(on, at)
            }
            "field" => {
                self.drag = TEXT;
                Then::Passes
            }
            "format" | "swatch" => Then::Nothing,
            "other" => {
                self.focuses(part::OTHER);
                Then::Draws
            }
            _ => {
                self.focuses(part::NONE);
                Then::Draws
            }
        }
    }

    /// The pointer goes over what has this name.
    pub fn moves(&mut self, on: &str, [x, y]: [i32; 2]) -> Then {
        let is_other = match self.drag {
            WELL => {
                let x = (x - WELL_AT[0]).clamp(0, WIDE - 1);
                let y = (y - WELL_AT[1]).clamp(0, HIGH - 1);
                self.goes_to([x, y], false)
            }
            HUE => self.turns_to((x - HUES_AT).clamp(0, HUES - 1), false),
            TEXT => return Then::Passes,
            _ => {
                let (what, number) = parted(on);
                let part = part::SWATCHES + number as u32;
                if what != "swatch" || self.focus == part {
                    return Then::Nothing;
                }
                self.focus = part;
                false
            }
        };
        self.after(is_other)
    }

    /// The swatch of this name.
    pub fn swatch(&self, on: Option<&str>, mem: &Mem) -> Option<i32> {
        let ("swatch", at) = parted(on?) else {
            return None;
        };
        self.swatches.get(mem, at as u32)?.as_int()
    }

    /// The button went up. `on`: the name of what it was pressed on too, and `swatch` which that is.
    pub fn goes_up(&mut self, on: Option<&str>, swatch: Option<i32>) -> Then {
        let drag = std::mem::take(&mut self.drag);
        match parted(on.unwrap_or_default()).0 {
            _ if drag == TEXT => Then::Passes,
            "format" => {
                self.focuses(part::FORMAT);
                self.turns_format(1)
            }
            "swatch" => {
                let of = Shade::of_number(swatch.expect("one that is shown"));
                Then::Takes(digits(of.rgb))
            }
            "other" => {
                self.has_list = 0;
                self.focuses(part::WELL);
                Then::Resizes
            }
            _ => Then::Nothing,
        }
    }

    /// What stands in the field of this number, which has the focus, by what the person did in it.
    pub fn reads(&mut self, field: usize, said: &str, typed: Value, work: &mut Work) -> Then {
        self.focus = part::FIELDS + field as u32;
        if said == self.text(field) {
            self.typed = Value::HOLE;
            return Then::Nothing;
        }
        self.typed = typed;
        let limits = [0, 255, 255, 255, 359, 100, 100];
        let is_number = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
        let read = match field {
            0 => {
                // Large letters are read behind a `#` alone, as in Chrome 159.
                let own = said.strip_prefix('#');
                let is_digit = |b: u8| match own {
                    Some(_) => b.is_ascii_hexdigit(),
                    None => b.is_ascii_hexdigit() && !b.is_ascii_uppercase(),
                };
                let own = own.unwrap_or(said);
                let is_one = !own.is_empty() && own.bytes().all(is_digit);
                let last = own.len().saturating_sub(6);
                is_one
                    .then(|| i32::from_str_radix(&own[last..], 16).ok())
                    .flatten()
            }
            _ => {
                let said = if field > 4 {
                    said.strip_suffix('%').unwrap_or(said)
                } else {
                    said
                };
                let read = is_number(said).then(|| said.parse::<i32>().ok()).flatten();
                read.filter(|read| *read <= limits[field])
            }
        };
        if let Some(read) = read {
            self.channels[field] = read;
        }
        let [hex, red, green, blue, hue, full, light] = self.channels;
        let new = match format_of(field) {
            HEX => Shade::of_number(hex),
            RGB => Shade::of_rgb([red, green, blue]),
            _ => Shade::of_hsl([hue, full, light]),
        };
        match self.says(new, work) {
            true => Then::Sets(digits(self.selected)),
            false => Then::Nothing,
        }
    }

    fn text(&self, field: usize) -> String {
        let of = self.channels[field];
        match field {
            0 => digits(Shade::of_number(of).rgb),
            5 | 6 => format!("{of}%"),
            _ => of.to_string(),
        }
    }
}

/// What an element of its document is to be.
pub enum Has {
    Style(String),
    Class(&'static str),
    /// The value of a field.
    Text(String),
}

/// What its document is written of.
impl Colours {
    /// The `id` of the element that all of it is in.
    pub fn root(&self) -> &'static str {
        if self.has_list != 0 { "list" } else { "picker" }
    }

    pub fn markup(&self, mem: &Mem) -> String {
        const FORMATS: [&[&str]; 3] = [&["HEX"], &["R", "G", "B"], &["H", "S", "L"]];
        if self.has_list != 0 {
            let count = self.swatches.len();
            let class = if count as usize > IN_ROW * ROWS {
                "long"
            } else {
                ""
            };
            let mut out = format!("<div id=list><div id=swatches class='{class}'>");
            for at in 0..count {
                let of = self.swatches.get(mem, at).and_then(Value::as_int);
                let of = digits(Shade::of_number(of.expect("it was given it")).rgb);
                let part = part::SWATCHES + at;
                out += &format!(
                    "<button id=p{part} class=swatch data-on='swatch {at}' style='background-color: {of}'></button>"
                );
            }
            return out
                + &format!(
                    "</div><button id=p{} class=other data-on=other>Other\u{2026}</button></div>",
                    part::OTHER
                );
        }
        let mut out = format!(
            "<div id=picker><div class=visual><div id=well data-on=well><div id=shades></div><div id=p{} class=ring tabindex=0></div></div>\
             <div id=strip><div id=pipette></div><div id=seen></div>\
             <div id=hue data-on=hue><div id=hues></div><div id=p{} class=ring tabindex=0></div></div></div></div><div class=manual>",
            part::WELL,
            part::HUE
        );
        let mut field = 0;
        for (format, labels) in FORMATS.iter().enumerate() {
            out += &format!("<div id=values{format}>");
            for _ in *labels {
                let most = [7, 3, 3, 3, 3, 4, 4][field];
                let part = part::FIELDS + field as u32;
                out += &format!(
                    "<input id=p{part} type=text maxlength={most} data-on='field {field}'>"
                );
                field += 1;
            }
            out += "</div>";
        }
        out += &format!(
            "<div id=p{} class=format tabindex=0 data-on=format>",
            part::FORMAT
        );
        for (format, labels) in FORMATS.iter().enumerate() {
            out += &format!("<div id=label{format}>");
            for label in *labels {
                out += &format!("<div>{label}</div>");
            }
            out += "</div>";
        }
        out + "<span class=icon><svg width=6 height=8 viewBox='0 0 6 8' fill=none><path d='M1.18359 3.18359L0.617188 2.61719L3 0.234375L5.38281 \
               2.61719L4.81641 3.18359L3 1.36719L1.18359 3.18359ZM4.81641 4.81641L5.38281 5.38281L3 7.76562L0.617188 5.38281L1.18359 4.81641L3 \
               6.63281L4.81641 4.81641Z' fill=black /></svg></span></div></div></div>"
    }

    /// What of that is otherwise as it stands now, by the `id` of each.
    pub fn changes(&self, store: &Store, mem: &Mem) -> Vec<(String, Has)> {
        if self.has_list != 0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut has = |id: String, what: Has| out.push((id, what));
        let of = |shade: [i32; 3]| digits(shade);
        has(
            "shades".to_owned(),
            Has::Style(format!(
                "background: linear-gradient(to top, #000 1%, rgba(0, 0, 0, 0) 99%), \
                 linear-gradient(to right, #fff 1%, rgba(255, 255, 255, 0) 99%), {}",
                of(self.fill)
            )),
        );
        let [x, y] = self.ring;
        has(
            format!("p{}", part::WELL),
            Has::Style(format!(
                "top: {}px; left: {}px; background-color: {}",
                y - 6,
                x - 6,
                of(self.under(self.ring).rgb)
            )),
        );
        has(
            format!("p{}", part::HUE),
            Has::Style(format!(
                "top: -2px; left: {}px; background-color: {}",
                self.hue_ring - 8,
                of(turned(self.hue_ring).rgb)
            )),
        );
        has(
            "seen".to_owned(),
            Has::Style(format!("background-color: {}", of(self.selected))),
        );
        for format in 0..3 {
            let is_shown = format == self.format;
            let class = |own| if is_shown { own } else { "gone" };
            has(format!("values{format}"), Has::Class(class("values")));
            has(format!("label{format}"), Has::Class(class("label")));
        }
        for field in 0..self.channels.len() {
            let typed =
                (self.field() == Some(field) && self.typed != Value::HOLE).then_some(self.typed);
            let text = match typed {
                Some(typed) => text::whole(store, mem, typed).to_string(),
                None => self.text(field),
            };
            has(format!("p{}", part::FIELDS + field as u32), Has::Text(text));
        }
        out
    }
}

pub const SHEET: &str = include_str!("colours.css");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_have_the_numbers_of_blinks() {
        let shade = Shade::of_number(0x3366cc);
        assert_eq!(shade.hsl, [220, 60, 50]);
        assert_eq!(Shade::of_hsl([220, 60, 50]).rgb, shade.rgb);
        assert_eq!(Shade::of_number(0xffffff).hsl, [0, 0, 100]);
        // Chrome 159 reads these from its canvas.
        assert_eq!(
            [1, 24, 46, 85, 125].map(|x| hue_at(x).rgb),
            [
                [255, 0, 3],
                [225, 0, 255],
                [0, 41, 255],
                [0, 255, 19],
                [255, 40, 0]
            ]
        );
    }
}
