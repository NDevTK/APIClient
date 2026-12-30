//! The tab strip and the toolbar: each page's title on its tab, and below them back, forward, reload or stop, the address, and what the solver
//! has. The host lays them out and draws them itself, so that they stand and say the truth whatever a page's process does.

use apiclient_window::{Buttons, Frame};
use raster::path::{Path, Point, Rect, Step};

use url::Url;

use crate::edit_line::{EditLine, Field};
use crate::lettering::{Color, Sheet, Type, plain};
use crate::marker;
use crate::own_text::{OwnTexts, Writer};
use crate::panel_state::Solver;
use crate::record_row::counted;
use crate::screen::{
    Above, Act, BAR, BLUE, CHOSEN, FAINT, INK, MUTED, RED, Shown, Sound, TabShown,
};
use crate::signs::{CROSS, GLOBE, LOUD, PLUS, SILENT};
use crate::window_frame::{self, Part};
use crate::zoom_levels::Zooms;

/// The ground of the strip, in the window that the person writes in and in one behind it.
pub const STRIP: [Color; 2] = [
    Color(0x00d3_e3fd, 0x001f_2020),
    Color(0x00dd_e3e9, 0x002b_2b2b),
];
/// The line below the toolbar.
const BELOW: Color = Color(0x00dd_e2e9, 0x0044_4746);
/// The line along the upper edge of a window of Windows, which the system draws along the others alone (`BrowserFrameViewWin::PaintTitlebar`), and what is
/// shown of the button that closes with the pointer on it (`kColorCaptionCloseButtonBackgroundHovered`).
const TOP_LINE: [(u32, u8); 2] = [(0x0026_2626, 0xa8), (0x0055_5555, 0x80)];
const CLOSES: u32 = 0x00e8_1123;
const WHITE: u32 = 0x00ff_ffff;
/// The ground of the address.
const FIELD: Color = Color(0x00ed_f1f7, 0x0028_2828);
/// The ground of what the solver has, once it proved something.
const ALARM: Color = Color(0x00fc_e8e6, 0x008c_1d18);

/// In logical pixels: how high the strip and the toolbar are, and how far a button is from the next.
pub const STRIP_HEIGHT: f32 = 40.0;
const BAR_HEIGHT: f32 = 44.0;
const STEP: f32 = 34.0;

/// Chromium's tab_style.cc and layout_constants.cc, in logical pixels: how wide a tab is with all the room that it can use, how far it is from the next,
/// how far below the window's upper edge, how round it is above, and how far its foot reaches out below, in the arc of a circle.
const TAB_WIDTH: f32 = 232.0;
const APART: f32 = 6.0;
const ABOVE: f32 = 6.0;
const ROUND: f32 = 10.0;
const FOOT: f32 = 12.0;
/// The middle of what stands on a tab and beside it.
const MIDDLE: f32 = 20.0;
/// The line between two tabs that stand behind.
const LINE: [f32; 2] = [2.0, 16.0];
/// How far what a tab has is from its sides, how large its signs are, and how far those are from the title. The one that closes is pressed in a square that is
/// wider at each side.
const INSIDE: f32 = 8.0;
const SIGN: f32 = 16.0;
const BESIDE: f32 = 8.0;
const AROUND: f32 = 4.0;
/// The least that a tab is given, and as wide as one has to be for its cross where it does not stand before the person.
const LEAST_TAB: f32 = 30.0;
const WITH_CROSS: f32 = 84.0;
/// The button that opens a tab.
const NEW_TAB: f32 = 28.0;

/// The size of a title's letters: Chrome's 12 of the system's face are as high.
const TITLE: f32 = 12.5;
/// A title that stands behind with its cross, and the line there (`kColorTabForegroundInactiveFrameActive` and `GetTabSeparatorColor`).
/// The sign of what cannot be done.
const UNABLE: Color = Color(0x00bd_c1c6, 0x007b_7b7b);
const BEHIND: Color = Color(0x0047_4747, 0x00c7_c7c7);
const BETWEEN: Color = Color(0x00a8_c7fa, 0x003c_3c3c);

/// How high the address of a popup is, in logical pixels. Chrome 159 on Linux has as much above its page, and so an engine takes it for a window
/// that nobody has seen yet.
pub const POPUP: u32 = 34;

/// How high what is above the page is, in window pixels.
pub fn height(above: Above, scale: f64) -> u32 {
    let own = match above {
        Above::Tabs => f64::from(STRIP_HEIGHT + BAR_HEIGHT),
        Above::Address => f64::from(POPUP),
        Above::Nothing => 0.0,
    };
    (own * scale).round() as u32
}

/// How far each of so many tabs is from the next in a window so wide, in logical pixels: beside them is room for the button that opens one.
fn wide(width: f32, count: usize) -> f32 {
    let room = width - FOOT - NEW_TAB - 2.0 * APART;
    (room / count.max(1) as f32).clamp(LEAST_TAB + APART, TAB_WIDTH + APART)
}

/// The left and the right side of the tab at a place among so many.
fn tab(width: f32, (at, count): (usize, usize)) -> [f32; 2] {
    let own = wide(width, count);
    let left = FOOT + at as f32 * own;
    [left, (left + own - APART).min(width - FOOT).max(left)]
}

pub fn tab_at(width: u32, scale: f64, x: f64, count: usize) -> usize {
    let own = wide((f64::from(width) / scale) as f32, count);
    let at = ((x / scale) as f32 - FOOT + APART / 2.0) / own;
    (at.max(0.0) as usize).min(count.saturating_sub(1))
}

/// Where on the strip something is let go: on the tab at that place, or before it, which behind the last one is another place. The way of
/// tab_strip.cc's `GetDropBounds`: near its sides a tab is not meant itself.
pub fn drop_at(width: u32, scale: f64, x: f64, count: usize) -> (usize, bool) {
    const SIDE: f32 = 10.0;
    let width = (f64::from(width) / scale) as f32;
    let x = (x / scale) as f32;
    for at in 0..count {
        let [left, right] = tab(width, (at, count));
        let side = SIDE.min((right - left) / 4.0);
        if x < left + side {
            return (at, false);
        }
        if x < right - side {
            return (at, true);
        }
    }
    (count, false)
}

/// How much of a window so wide has the buttons of its frame, in window pixels.
pub fn buttons(frame: Frame, scale: f64) -> u32 {
    match frame {
        Frame::System => 0,
        Frame::Shell { buttons, .. } => {
            (f64::from(window_frame::buttons(buttons)) * scale).round() as u32
        }
    }
}

/// What is laid out: where an act on it asks something, the last one uppermost, the lines that are written in, and the parts of the window's frame, of
/// which the grip is what nothing else has.
#[derive(Default)]
pub struct Laid {
    pub places: Vec<(Rect, Act)>,
    pub lines: Vec<EditLine>,
    pub frame: Vec<(Rect, Part)>,
}

struct Bar<'s> {
    sheet: &'s mut Sheet,
    texts: &'s mut OwnTexts,
    laid: Laid,
    scale: f32,
}

/// The signs of the buttons, which are lines in a square from -1 to 1.
type Sign = &'static [&'static [[f32; 2]]];
const BACK: Sign = &[
    &[[0.95, 0.0], [-0.95, 0.0]],
    &[[0.0, -0.95], [-0.95, 0.0], [0.0, 0.95]],
];
const FORWARD: Sign = &[
    &[[-0.95, 0.0], [0.95, 0.0]],
    &[[0.0, -0.95], [0.95, 0.0], [0.0, 0.95]],
];
const STOP: Sign = &[
    &[[-0.75, -0.75], [0.75, 0.75]],
    &[[0.75, -0.75], [-0.75, 0.75]],
];
const LESS: Sign = &[&[[-1.0, 0.9], [1.0, 0.9]]];
const LARGE: Sign = &[&[
    [-1.0, -1.0],
    [1.0, -1.0],
    [1.0, 1.0],
    [-1.0, 1.0],
    [-1.0, -1.0],
]];
/// One before another.
const BOTH: Sign = &[
    &[
        [-0.95, -0.35],
        [0.35, -0.35],
        [0.35, 0.95],
        [-0.95, 0.95],
        [-0.95, -0.35],
    ],
    &[
        [-0.35, -0.35],
        [-0.35, -0.95],
        [0.95, -0.95],
        [0.95, 0.35],
        [0.35, 0.35],
    ],
];
/// How wide the sign of the button for the page's site is, with the room behind it.
const SITE_SIGN: f32 = 20.0;
/// Two sliders.
const SITE: Sign = &[
    &[[-1.0, -0.55], [0.1, -0.55]],
    &[
        [0.9, -0.95],
        [0.9, -0.15],
        [0.3, -0.15],
        [0.3, -0.95],
        [0.9, -0.95],
    ],
    &[[1.0, 0.55], [-0.1, 0.55]],
    &[
        [-0.9, 0.95],
        [-0.9, 0.15],
        [-0.3, 0.15],
        [-0.3, 0.95],
        [-0.9, 0.95],
    ],
];
/// A shield, for a site that no other one reaches.
const WALLED: Sign = &[
    &[
        [0.0, -1.0],
        [0.8, -0.7],
        [0.8, 0.0],
        [0.55, 0.55],
        [0.0, 1.0],
        [-0.55, 0.55],
        [-0.8, 0.0],
        [-0.8, -0.7],
        [0.0, -1.0],
    ],
    &[[-0.35, 0.0], [-0.05, 0.3], [0.4, -0.3]],
];
/// A label on a string.
const NO_MARKER: Sign = &[
    &[
        [-0.9, -0.65],
        [0.25, -0.65],
        [0.95, 0.0],
        [0.25, 0.65],
        [-0.9, 0.65],
        [-0.9, -0.65],
    ],
    &[[0.25, -0.05], [0.25, 0.05]],
];
/// How wide each side of what has the zoom is.
const SIDE: f32 = 26.0;
const MINUS: Sign = &[&[[-1.0, 0.0], [1.0, 0.0]]];
const MORE: Sign = &[&[[0.0, -1.0], [0.0, 1.0]], &[[-1.0, 0.0], [1.0, 0.0]]];
/// The head of the arrow that goes around.
const HEAD: Sign = &[&[[0.95, -0.95], [0.95, -0.3], [0.3, -0.3]]];

/// The window that both are laid out over.
#[derive(Clone, Copy)]
pub struct Over {
    pub width: u32,
    pub frame: Frame,
    pub pointed: Option<(Part, bool)>,
    pub is_behind: bool,
}

/// So much of a colour over another one.
fn blend((color, alpha): (u32, u8), under: u32) -> u32 {
    let alpha = u32::from(alpha);
    [16, 8, 0].into_iter().fold(0, |all, by| {
        let of = |of: u32| of >> by & 0xff;
        all | (((of(color) * alpha + of(under) * (255 - alpha) + 127) / 255) << by)
    })
}

/// Lays both out over it.
pub fn lay_out(
    shown: &Shown,
    over: Over,
    scale: f64,
    sheet: &mut Sheet,
    texts: &mut OwnTexts,
) -> Laid {
    let mut bar = Bar {
        sheet,
        texts,
        laid: Laid::default(),
        scale: scale as f32,
    };
    let Over { width, frame, .. } = over;
    let right = width as f32 / bar.scale;
    let beside = width.saturating_sub(buttons(frame, scale)) as f32 / bar.scale;
    if shown.above() == Above::Nothing {
        return bar.laid;
    }
    if shown.above() == Above::Address {
        bar.origin(shown, [beside, right]);
        bar.frame(over, [right, POPUP as f32]);
        return bar.laid;
    }
    let bottom = STRIP_HEIGHT + BAR_HEIGHT;
    bar.fill([0.0, 0.0, right, STRIP_HEIGHT], bar.strip());
    bar.fill([0.0, STRIP_HEIGHT, right, bottom], BAR);
    bar.tabs(shown, beside);
    bar.frame(over, [right, STRIP_HEIGHT]);
    bar.buttons(shown);
    let left = bar.solver(shown, right);
    let left = bar.zoom(shown.zoom, left);
    bar.address(shown, [8.0 + 3.0 * STEP + 4.0, left - 8.0]);
    bar.fill([0.0, bottom - 1.0, right, bottom], BELOW);
    bar.laid
}

impl Bar<'_> {
    fn strip(&self) -> Color {
        STRIP[usize::from(self.texts.is_behind)]
    }

    /// So much of a colour over the strip.
    fn blend(&self, (color, alpha): (Color, u8)) -> Color {
        let is_dark = self.texts.is_dark;
        let on = self.strip().seen(is_dark);
        Color::one(blend((color.seen(is_dark), alpha), on))
    }

    fn area(&self, sides: [f32; 4]) -> Rect {
        let [left, top, right, bottom] = sides.map(|side| (side * self.scale).round());
        Rect {
            left,
            top,
            right: right.max(left),
            bottom: bottom.max(top),
        }
    }

    fn of(&self, size: f32) -> Type {
        plain(size * self.scale)
    }

    fn fill(&mut self, sides: [f32; 4], color: Color) {
        let area = self.area(sides);
        self.sheet.fill(area, color);
    }

    fn act(&mut self, sides: [f32; 4], act: Act) {
        let area = self.area(sides);
        self.laid.places.push((area, act));
    }

    /// The frame of a window that has this as its upper end.
    fn frame(&mut self, over: Over, [right, bottom]: [f32; 2]) {
        let Frame::Shell { is_large, buttons } = over.frame else {
            return;
        };
        let grip = self.area([0.0, 0.0, right, bottom]);
        self.laid.frame.push((grip, Part::Grip));
        let wide = window_frame::button(buttons);
        if let Buttons::Windows { is_round } = buttons {
            for (at, part) in [
                (3.0, Part::Minimises),
                (2.0, Part::Enlarges),
                (1.0, Part::Closes),
            ] {
                let left = right - at * wide;
                let area = self.area([left, 0.0, left + wide, bottom]);
                self.windows_button(area, part, (is_large, is_round), over);
                self.laid.frame.push((area, part));
            }
            if !is_large {
                let line = self.scale.floor() / self.scale;
                let (color, alpha) = TOP_LINE[usize::from(over.is_behind)];
                let color = self.blend((Color::one(color), alpha));
                self.fill([0.0, 0.0, right, line], color);
            }
            return;
        }
        let enlarges = if is_large { BOTH } else { LARGE };
        for (at, part, sign) in [
            (3.0, Part::Minimises, LESS),
            (2.0, Part::Enlarges, enlarges),
            (1.0, Part::Closes, STOP),
        ] {
            let left = right - at * wide;
            // The last one goes to the window's edge.
            let area = self.area([left, 0.0, left + wide, bottom]);
            self.sign([left + wide / 2.0, bottom / 2.0], 5.0, sign, 1.3, MUTED);
            self.laid.frame.push((area, part));
        }
    }

    /// A button as `WindowsCaptionButton` and `Windows11IconPainter` paint it, in whole pixels of the window.
    fn windows_button(
        &mut self,
        area: Rect,
        part: Part,
        (is_large, is_round): (bool, bool),
        over: Over,
    ) {
        let pointed = over.pointed.filter(|(on, _)| *on == part);
        let is_closes = part == Part::Closes;
        // The pixel before it is none of what is shown of it.
        let gap = if part == Part::Minimises {
            0.0
        } else {
            self.scale.round()
        };
        let sign = Color(0, WHITE);
        let ground = pointed.map(|(_, is_down)| {
            let of = match (is_closes, is_down) {
                (true, false) => (Color::one(CLOSES), 0xff),
                (true, true) => (Color::one(CLOSES), 0x98),
                (false, false) => (sign, 0x1a),
                (false, true) => (sign, 0x33),
            };
            self.blend(of)
        });
        let own = Rect {
            left: area.left + gap,
            ..area
        };
        if let Some(ground) = ground {
            self.sheet.fill(own, ground);
        }
        let color = match pointed {
            Some(_) if is_closes => Color::one(WHITE),
            None if over.is_behind => self.blend((sign, 0x66)),
            _ => sign,
        };
        let (side, line) = ((10.0 * self.scale).round(), self.scale.round());
        let left = ((own.left + own.right - side) / 2.0).floor();
        let top = ((own.top + own.bottom - side) / 2.0).floor();
        let square = |left: f32, top: f32, side: f32| Rect {
            left,
            top,
            right: left + side,
            bottom: top + side,
        };
        let radius = if is_round {
            (1.5 * self.scale).floor()
        } else {
            0.0
        };
        match part {
            Part::Minimises => {
                let top = top + (side / 2.0).floor();
                let area = Rect {
                    left,
                    top,
                    right: left + side,
                    bottom: top + line,
                };
                self.sheet.fill(area, color);
            }
            Part::Enlarges if is_large => {
                let apart = (2.0 * self.scale).floor();
                let front = square(left, top + apart, side - apart);
                self.sheet.frame_round(front, radius, line, color);
                // Of the one behind it the upper and the right side.
                let (half, right) = (line / 2.0, left + side - line / 2.0);
                let mut path = Path::new();
                path.move_to(Point::new(left + apart + half, top + half));
                path.line_to(Point::new(right - 2.0 * radius, top + half));
                path.line_to(Point::new(right, top + half + 2.0 * radius));
                path.line_to(Point::new(right, top + side - apart - half));
                self.sheet.line(path, line, color);
            }
            Part::Enlarges => {
                let whole = square(left, top, side);
                self.sheet.frame_round(whole, radius, line, color);
            }
            Part::Closes => {
                let mut path = Path::new();
                for (from, to) in [(left, left + side), (left + side, left)] {
                    path.move_to(Point::new(from, top));
                    path.line_to(Point::new(to, top + side));
                }
                self.sheet.line(path, 1.05 * line, color);
            }
            Part::Grip => unreachable!("it is no button"),
        }
    }

    fn tabs(&mut self, shown: &Shown, right: f32) {
        let count = shown.tabs.len();
        for (at, of) in shown.tabs.iter().enumerate() {
            let sides = tab(right, (at, count));
            let is_front = |of: &TabShown| of.id == shown.active;
            // One beside that before the person has no line there.
            if !is_front(of) && !shown.tabs.get(at + 1).is_some_and(is_front) {
                let [wide, high] = LINE;
                let left = sides[1] + (APART - wide) / 2.0;
                let area = [left, MIDDLE - high / 2.0, left + wide, MIDDLE + high / 2.0];
                let (area, radius) = (self.area(area), wide / 2.0 * self.scale);
                self.sheet.fill_round(area, [radius; 2], BETWEEN);
            }
            self.tab(of, is_front(of), sides);
        }
        let left = tab(right, (count - 1, count))[1] + APART;
        self.icon([left + NEW_TAB / 2.0, MIDDLE], &PLUS, BEHIND);
        let from = left - APART / 2.0;
        self.act([from, 0.0, left + NEW_TAB, STRIP_HEIGHT], Act::NewTab);
    }

    /// The ground of the tab before the person, which goes over into the toolbar below it (`HorizontalTabStyleViews::GetPath`).
    fn ground(&mut self, sides: [f32; 2]) {
        /// The weight of the conic that is a quarter of a circle.
        const QUARTER: f32 = std::f32::consts::FRAC_1_SQRT_2;
        let [left, to] = sides;
        let round = ROUND.min((to - left + 2.0 * (FOOT - ROUND)) / 3.0) * self.scale;
        let area = self.area([left, ABOVE, to, STRIP_HEIGHT]);
        let foot = FOOT * self.scale;
        let Rect { top, bottom, .. } = area;
        let mut path = Path::new();
        path.move_to(Point::new(area.left - foot, bottom));
        let mut corner = |line: [f32; 2], around: [f32; 2], to: [f32; 2]| {
            let [line, around, to] = [line, around, to].map(|[x, y]| Point::new(x, y));
            path.line_to(line);
            path.go(Step::Conic([around, to], QUARTER));
        };
        let (left, right) = (area.left, area.right);
        corner([left - foot, bottom], [left, bottom], [left, bottom - foot]);
        corner([left, top + round], [left, top], [left + round, top]);
        corner([right - round, top], [right, top], [right, top + round]);
        corner(
            [right, bottom - foot],
            [right, bottom],
            [right + foot, bottom],
        );
        path.close();
        self.sheet.fill_path(path, BAR);
    }

    /// The title of a tab's page, or its address where it has none, behind a mark while a document is on its way.
    ///
    /// Residual. Not covered: the pointer over a tab that stands behind, which has a ground of its own in Chrome. The next diff builds: the tab under the
    /// pointer told to `lay_out`. Absence shows as: a tab that does not change before it is pressed.
    fn tab(&mut self, of: &TabShown, is_front: bool, [left, to]: [f32; 2]) {
        if is_front {
            self.ground([left, to]);
        }
        let ink = if is_front { INK } else { BEHIND };
        let half = APART / 2.0;
        self.act([left - half, 0.0, to + half, STRIP_HEIGHT], Act::Tab(of.id));
        let closes = to - INSIDE - SIGN / 2.0;
        let around = |at: f32| {
            let around = SIGN / 2.0 + AROUND;
            [at - around, MIDDLE - around, at + around, MIDDLE + around]
        };
        // Where what stands at the right side begins.
        let mut ends = to - INSIDE;
        if is_front || to - left >= WITH_CROSS {
            self.icon([closes, MIDDLE], &CROSS, ink);
            self.act(around(closes), Act::CloseTab(of.id));
            ends = closes - SIGN / 2.0 - BESIDE;
        }
        let sign = match of.sound {
            Sound::None => None,
            Sound::Loud => Some(&LOUD[..]),
            Sound::Silent => Some(&SILENT[..]),
        };
        if let Some(sign) = sign.filter(|_| ends - left >= INSIDE + SIGN) {
            let at = ends - SIGN / 2.0;
            self.icon([at, MIDDLE], sign, ink);
            self.act(around(at), Act::Silences(of.id));
            ends = at - SIGN / 2.0 - BESIDE;
        }
        if to - left < 2.0 * (INSIDE + SIGN) {
            return;
        }
        let middle = [left + INSIDE + SIGN / 2.0, MIDDLE];
        match (of.is_loading, of.marker) {
            (true, _) => self.turning(middle, 5.5, BLUE),
            (false, Some(colour)) => {
                let [x, y] = middle;
                let disc = self.area([x - 5.5, y - 5.5, x + 5.5, y + 5.5]);
                let radius = (disc.bottom - disc.top) / 2.0;
                self.sheet.fill_round(disc, [radius; 2], colour.strong());
            }
            (false, None) => self.icon(middle, &GLOBE, MUTED),
        }
        let address = of.address.as_ref().map_or("", Url::as_str);
        let title = match (&of.title[..], address) {
            ("", "") => "New tab",
            ("", address) => address,
            (title, _) => title,
        };
        let own = self.of(TITLE);
        let from = left + INSIDE + SIGN + BESIDE;
        let sides = [from, ABOVE, ends, 2.0 * MIDDLE - ABOVE];
        let within = self.area(sides);
        let texts = &mut *self.texts;
        texts.says((self.sheet, own), Writer::Page, within, (title, ink));
    }

    /// One of signs.rs around this place.
    fn icon(&mut self, [x, y]: [f32; 2], sign: &[Step], color: Color) {
        let corner = [x, y].map(|at| ((at - SIGN / 2.0) * self.scale).round());
        let place = |p: Point| {
            let [left, top] = corner;
            Point::new(left + p.x * self.scale, top + p.y * self.scale)
        };
        let mut path = Path::new();
        for step in sign {
            match *step {
                Step::Move(p) => path.move_to(place(p)),
                Step::Line(p) => path.line_to(place(p)),
                Step::Cubic(all) => path.go(Step::Cubic(all.map(place))),
                _ => unreachable!("signs.rs has no other"),
            }
        }
        self.sheet.fill_path(path, color);
    }

    /// The most of a circle.
    fn turning(&mut self, [x, y]: [f32; 2], radius: f32, color: Color) {
        const PARTS: u8 = 40;
        let mut path = Path::new();
        for part in 0..=PARTS {
            let turn = (-40.0 - 285.0 * f64::from(part) / f64::from(PARTS)).to_radians();
            let side = |of: f64, from: f32| (from + radius * of as f32) * self.scale;
            let at = Point::new(side(turn.cos(), x), side(turn.sin(), y));
            match part {
                0 => path.move_to(at),
                _ => path.line_to(at),
            }
        }
        self.sheet.line(path, 1.7 * self.scale, color);
    }

    fn sign(&mut self, [x, y]: [f32; 2], by: f32, sign: &[&[[f32; 2]]], width: f32, color: Color) {
        let mut path = Path::new();
        for line in sign {
            for (k, [across, down]) in line.iter().enumerate() {
                let at = Point::new((x + across * by) * self.scale, (y + down * by) * self.scale);
                match k {
                    0 => path.move_to(at),
                    _ => path.line_to(at),
                }
            }
        }
        self.sheet.line(path, width * self.scale, color);
    }

    fn buttons(&mut self, shown: &Shown) {
        let ink = |can: bool| if can { INK } else { UNABLE };
        let middle = STRIP_HEIGHT + BAR_HEIGHT / 2.0;
        let place = |k: u8| 8.0 + STEP * (f32::from(k) + 0.5);
        for (k, sign, can, act) in [
            (0, BACK, shown.can_back, Act::Back),
            (1, FORWARD, shown.can_forward, Act::Forward),
        ] {
            self.sign([place(k), middle], 6.5, sign, 1.7, ink(can));
            self.button(place(k), act);
        }
        let at = [place(2), middle];
        if shown.front_tab().is_loading {
            self.sign(at, 6.5, STOP, 1.7, INK);
            self.button(at[0], Act::Stop);
        } else {
            self.turning(at, 6.0, INK);
            self.sign(at, 6.5, HEAD, 1.7, INK);
            self.button(at[0], Act::Reload);
        }
    }

    fn button(&mut self, middle: f32, act: Act) {
        let (from, to) = (middle - STEP / 2.0, middle + STEP / 2.0);
        self.act([from, STRIP_HEIGHT, to, STRIP_HEIGHT + BAR_HEIGHT], act);
    }

    /// What the solver has, beside the address on every page: the panel says the rest. Its left side.
    fn solver(&mut self, shown: &Shown, right: f32) -> f32 {
        let word = has(shown.findings, shown.requests, shown.solver);
        let (ink, ground) = match shown.findings {
            _ if shown.solver.is_off() => (MUTED, FIELD),
            0 => (BLUE, CHOSEN),
            _ => (RED, ALARM),
        };
        let own = self.of(13.0);
        let wide = own.width(&word) / self.scale + 28.0;
        let sides = [
            right - 8.0 - wide,
            STRIP_HEIGHT + 7.0,
            right - 8.0,
            STRIP_HEIGHT + 37.0,
        ];
        let area = self.area(sides);
        let radius = (area.bottom - area.top) / 2.0;
        self.sheet.fill_round(area, [radius; 2], ground);
        if shown.is_panel_open {
            self.sheet.frame_round(area, radius, 1.5 * self.scale, ink);
        }
        let at = [
            area.left + 14.0 * self.scale,
            own.baseline(area.top, area.bottom),
        ];
        self.sheet.text(own, at, &word, ink);
        self.act(sides, Act::TogglePanel);
        sides[0]
    }

    /// How large the site is, where the person has it larger or smaller than it is by itself, between what does more of either. The word takes
    /// that back. Its left side, or that of what is beside it where there is none.
    fn zoom(&mut self, hundredths: u32, right: f32) -> f32 {
        if hundredths == 100 {
            return right;
        }
        let word = format!("{hundredths}%");
        let own = self.of(13.0);
        let wide = own.width(&word) / self.scale + 12.0;
        let to = right - 8.0;
        let [top, bottom] = [STRIP_HEIGHT + 7.0, STRIP_HEIGHT + 37.0];
        let ends = [to - 2.0 * SIDE - wide, to - SIDE - wide, to - SIDE, to];
        let area = self.area([ends[0], top, ends[3], bottom]);
        let radius = (area.bottom - area.top) / 2.0;
        self.sheet.fill_round(area, [radius; 2], CHOSEN);
        let middle = f32::midpoint(top, bottom);
        for (from, sign, does) in [(ends[0], MINUS, Zooms::Out), (ends[2], MORE, Zooms::In)] {
            self.sign([from + SIDE / 2.0, middle], 4.5, sign, 1.6, BLUE);
            self.act([from, top, from + SIDE, bottom], Act::Zoom(does));
        }
        let at = [
            (ends[1] + 6.0) * self.scale,
            own.baseline(area.top, area.bottom),
        ];
        self.sheet.text(own, at, &word, BLUE);
        self.act([ends[1], top, ends[2], bottom], Act::Zoom(Zooms::Reset));
        ends[0]
    }

    /// Says in Chrome's words, before the address, that the page came by HTTP. What of the area is left for the address, which takes none of
    /// those.
    fn warns(&mut self, shown: &Shown, own: Type, area: Rect) -> Rect {
        const SAID: &str = "Not secure";
        if !shown.front_tab().is_insecure {
            return area;
        }
        let baseline = own.baseline(area.top, area.bottom);
        self.sheet.keep_in(Some(area));
        let end = self.sheet.text(own, [area.left, baseline], SAID, INK);
        self.sheet.keep_in(None);
        let [beside, high] = [8.0 * self.scale, (area.bottom - area.top) / 4.0];
        let left = (end + beside).round();
        let line = Rect {
            left,
            top: (area.top + high).round(),
            right: left + self.scale.round().max(1.0),
            bottom: (area.bottom - high).round(),
        };
        self.sheet.fill(line, FAINT);
        Rect {
            left: (line.right + beside).min(area.right),
            ..area
        }
    }

    /// The marker of the page's origin, before its address, which is `wide`: what of the area is left. It is cut before that is, and has a place that
    /// says so where there is none. One that is written has room whatever becomes of the address.
    fn marker(&mut self, shown: &Shown, wide: f32, area: Rect) -> Rect {
        /// How wide one is at the most, and the least that is one; how wide it is while it is written, and what stands for none.
        const MOST: f32 = 170.0;
        const LEAST: f32 = 14.0;
        const WRITTEN: f32 = 160.0;
        const TAG: f32 = 22.0;
        const PAD: f32 = 8.0;
        let by = self.scale;
        let middle = f32::midpoint(area.top, area.bottom);
        let place = |width: f32| Rect {
            left: area.left,
            top: (middle - 10.0 * by).round(),
            right: (area.left + width).round(),
            bottom: (middle + 10.0 * by).round(),
        };
        let behind = |of: Rect, beside: f32| Rect {
            left: (of.right + beside * by).min(area.right),
            ..area
        };
        let room = area.right - area.left - wide - PAD * by;
        let own = self.of(12.5);
        match &shown.marker {
            None => area,
            Some(marker::Shown::None) if room < TAG * by => area,
            Some(marker::Shown::None) => {
                let place = place(TAG * by);
                let at = [place.left / by + 7.0, middle / by];
                self.sign(at, 6.0, NO_MARKER, 1.3, FAINT);
                self.laid.places.push((place, Act::Marker));
                behind(place, 0.0)
            }
            Some(marker::Shown::Has(of)) => {
                let most = (MOST - 2.0 * PAD) * by;
                let text = (&of.text[..], INK);
                let high = 20.0 * by;
                let words = self.texts.wide(own, Writer::Person, [high, most], text);
                let width = (words.unwrap_or(0.0) + 2.0 * PAD * by).min(room);
                if width < LEAST * by {
                    return area;
                }
                let place = place(width);
                let radius = (place.bottom - place.top) / 2.0;
                let colour = of.colour;
                self.sheet.fill_round(place, [radius; 2], colour.ground());
                self.sheet.frame_round(place, radius, by, colour.strong());
                let inner = Rect {
                    left: place.left + PAD * by,
                    right: place.right - PAD * by,
                    ..place
                };
                if !inner.is_empty() {
                    let within = Rect {
                        right: inner.left + most,
                        ..inner
                    };
                    self.sheet.keep_in(Some(inner));
                    let texts = &mut *self.texts;
                    texts.says((self.sheet, own), Writer::Person, within, text);
                    self.sheet.keep_in(None);
                }
                self.laid.places.push((place, Act::Marker));
                behind(place, PAD)
            }
            Some(marker::Shown::Written(edit, colour)) => {
                let place = place((WRITTEN * by).min(area.right - area.left));
                let radius = (place.bottom - place.top) / 2.0;
                self.sheet.fill_round(place, [radius; 2], colour.ground());
                if !self.texts.is_behind {
                    self.sheet.frame_round(place, radius, 1.5 * by, BLUE);
                }
                self.laid.places.push((place, Act::MarkerField));
                let inner = Rect {
                    left: place.left + PAD * by,
                    right: place.right - PAD * by,
                    ..place
                };
                if !inner.is_empty() {
                    let to = (&mut *self.sheet, &mut *self.texts);
                    let line = EditLine::draw(Field::Marker, to, (own, by), inner, Ok(edit));
                    self.laid.lines.push(line);
                    if edit.text.is_empty() {
                        let baseline = own.baseline(inner.top, inner.bottom);
                        let from = [inner.left + 4.0 * by, baseline];
                        self.sheet.keep_in(Some(inner));
                        self.sheet.text(own, from, "Words for this origin", MUTED);
                        self.sheet.keep_in(None);
                    }
                }
                behind(place, PAD)
            }
        }
    }

    /// The address of a popup, which nobody edits. The end of its host is always there, since that says whose the page is.
    fn origin(&mut self, shown: &Shown, [beside, right]: [f32; 2]) {
        let bottom = POPUP as f32;
        self.fill([0.0, 0.0, right, bottom], BAR);
        self.fill([0.0, bottom - 1.0, right, bottom], BELOW);
        let area = self.area([12.0, 0.0, beside - 12.0, bottom - 1.0]);
        if area.is_empty() {
            return;
        }
        let own = self.of(13.0);
        let begins = area.left;
        let sign = if shown.has_site { SITE_SIGN } else { 0.0 };
        let area = Rect {
            left: (area.left + sign * self.scale).min(area.right),
            ..area
        };
        let area = self.warns(shown, own, area);
        if shown.has_site {
            self.site_sign(shown, [12.0 + 6.0, (bottom - 1.0) / 2.0]);
            let words = (area.left - begins) / self.scale;
            let sides = [6.0, 4.0, 12.0 + words, bottom - 5.0];
            self.act(sides, Act::Site);
        }
        let parts = parts(shown.front_tab().address.as_ref());
        let host: f32 = parts[..2].iter().map(|(part, _)| own.width(part)).sum();
        let area = self.marker(shown, host, area);
        let mut x = area.left.min(area.right - host);
        self.sheet.keep_in(Some(area));
        for (part, ink) in parts {
            x = self
                .sheet
                .text(own, [x, own.baseline(area.top, area.bottom)], part, ink);
        }
        self.sheet.keep_in(None);
    }

    /// The sign of the button for what holds for the page's site.
    fn site_sign(&mut self, shown: &Shown, middle: [f32; 2]) {
        match shown.is_isolated {
            true => self.sign(middle, 6.5, WALLED, 1.8, BLUE),
            false => self.sign(middle, 5.5, SITE, 1.5, MUTED),
        }
    }

    fn address(&mut self, shown: &Shown, [left, right]: [f32; 2]) {
        let sides = [
            left,
            STRIP_HEIGHT + 7.0,
            right.max(left),
            STRIP_HEIGHT + 37.0,
        ];
        let area = self.area(sides);
        let radius = (area.bottom - area.top) / 2.0;
        self.act(sides, Act::Address);
        let own = self.of(14.0);
        let is_edited = shown.editing.is_some();
        let has_keys = is_edited && !self.texts.is_behind;
        self.sheet
            .fill_round(area, [radius; 2], if has_keys { BAR } else { FIELD });
        let has_site = shown.has_site && !is_edited && area.right - area.left > 80.0 * self.scale;
        if has_site {
            self.site_sign(shown, [left + 20.0, f32::midpoint(sides[1], sides[3])]);
        }
        let within = Rect {
            left: area.left + (14.0 + if has_site { SITE_SIGN } else { 0.0 }) * self.scale,
            right: area.right - 14.0 * self.scale,
            ..area
        };
        if has_keys {
            self.sheet.frame_round(area, radius, 2.0 * self.scale, BLUE);
        }
        if within.is_empty() {
            return;
        }
        let begins = within.left;
        let within = match is_edited {
            true => within,
            false => self.warns(shown, own, within),
        };
        if has_site {
            // The words are part of the button, as in Chrome.
            let words = (within.left - begins) / self.scale;
            self.act([left, sides[1], left + 32.0 + words, sides[3]], Act::Site);
        }
        let parts = parts(shown.front_tab().address.as_ref());
        let within = match is_edited {
            true => within,
            false => {
                let address = parts.iter().map(|(part, _)| own.width(part)).sum();
                self.marker(shown, address, within)
            }
        };
        let edit = shown.editing.as_ref().ok_or(&parts[..]);
        let line = EditLine::draw(
            Field::Address,
            (self.sheet, self.texts),
            (own, self.scale),
            within,
            edit,
        );
        self.laid.lines.push(line);
        let baseline = own.baseline(area.top, area.bottom);
        let is_empty = shown.editing.as_ref().is_some_and(|of| of.text.is_empty());
        if let Some(engine) = shown.search.as_ref().filter(|_| is_empty) {
            let hint = format!("Search {engine}");
            let from = [within.left + 6.0 * self.scale, baseline];
            self.sheet.text(own, from, &hint, MUTED);
        }
        if let (false, Some(why)) = (is_edited, &shown.refused) {
            let address: f32 = parts.iter().map(|(part, _)| own.width(part)).sum();
            let from = [within.left + address + 16.0 * self.scale, baseline];
            self.sheet.keep_in(Some(within));
            self.sheet.text(own, from, why, RED);
            self.sheet.keep_in(None);
        }
    }
}

/// What the solver has, in words. Of one that is off no number, which would say that it looked.
fn has(findings: usize, requests: usize, solver: Solver) -> String {
    match solver {
        Solver::Off | Solver::OffHere => return "Solver off".to_owned(),
        Solver::Unsolved => return "Not solved".to_owned(),
        _ => {}
    }
    let requests = counted(requests as u64, "request");
    let ends = if solver.is_early() {
        " \u{B7} ended early"
    } else {
        ""
    };
    format!("{findings} proven \u{B7} {requests}{ends}")
}

/// An address with its host, which says whose the page is, darker than the rest: ASCII alone, as the URL Standard writes it, so that the
/// browser's own faces draw all of it.
///
/// Residual. Not covered: the letters of a host and of a path in another script. The next diff builds: Chromium's IDNSpoofChecker, which says
/// where such a host is shown, and both by own_text.rs. Absence shows as: `xn--` and percent signs where Chrome has the letters.
fn parts(address: Option<&Url>) -> [(&str, Color); 3] {
    let host = address.and_then(|url| Some((url.front(), url.host_str()?)));
    let (from, to) = host.map_or((0, 0), |(front, _)| {
        let from = front.protocol().len() + "//".len();
        (from, from + front.host().len())
    });
    let address = address.map_or("", Url::as_str);
    [
        (&address[..from], MUTED),
        (&address[from..to], INK),
        (&address[to..], MUTED),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_is_the_one_that_the_page_is_of() {
        let parts = |address: &str| {
            let url = Url::parse(address, None).expect("an address");
            parts(Some(&url)).map(|(part, _)| part.to_owned())
        };
        assert_eq!(
            parts("https:\\a.test:8\\  https://b.test/?https://c.test/"),
            [
                "https://",
                "a.test:8",
                "/%20%20https://b.test/?https://c.test/"
            ]
        );
        assert_eq!(
            parts("about:blank?https://b.test/"),
            ["", "", "about:blank?https://b.test/"]
        );
    }

    /// Numbers of a solver that did not run all that it could reach are said to be that.
    #[test]
    fn what_the_solver_has_says_that_it_ended_early() {
        assert_eq!(has(3, 1, Solver::Done), "3 proven \u{B7} 1 request");
        assert_eq!(
            has(3, 1, Solver::Full(1)),
            "3 proven \u{B7} 1 request \u{B7} ended early"
        );
        assert_eq!(has(3, 1, Solver::Off), "Solver off");
    }
}
