//! Where the link under the pointer leads, in the lower left corner of the page's area: Chrome's StatusBubbleViews, from
//! chrome/browser/ui/views/status_bubble_views.cc. It is a third of the page wide with an address that is cut to that, and as wide as the
//! address once the pointer stays.
//!
//! Residual. Not covered: that it comes and goes by degrees, and grows so. The next diff builds: the opacity and the width as animations of the
//! window. Absence shows as: a bubble that is there at once.

use std::time::{Duration, Instant};

use raster::path::{Area, Rect};
use url::Url;

use crate::elide_url::elided;
use crate::lettering::{self, Color, Sheet, plain};
use crate::page_view::Place;
use crate::screen::Parts;
use crate::toolbar::STRIP;

/// `kShowDelay`, `kHideDelay` and `kExpandHoverDelayMS`.
const COMES: Duration = Duration::from_millis(80);
const GOES: Duration = Duration::from_millis(250);
const GROWS: Duration = Duration::from_millis(1600);

/// In logical pixels: how high it is with its shadow, how far its letters are from its edges, how round it is, how large a letter is, and how near
/// the pointer may come.
const HEIGHT: f32 = 24.0;
const PAD: f32 = 5.0;
const ROUND: f32 = 4.0;
const LETTER: f32 = 12.0;
const NEAR: f32 = 20.0;
/// How wide the scroll bar of a page is, which it leaves free at its widest.
const BAR: f32 = 15.0;

/// kColorStatusBubbleBackgroundFrameActive, which is the ground of the strip, and kColorStatusBubbleForegroundFrameActive, each with that of a
/// window behind another; and the alpha of kColorStatusBubbleShadow.
const INK: Color = Color(0x0047_4747, 0x00c7_c7c7);
const SHADOW: u8 = 0x1e;

/// What of a link the window shows now.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Shown {
    pub address: Url,
    pub is_wide: bool,
}

/// When it is shown, by what the page said of the pointer.
#[derive(Default, Debug)]
pub struct Bubble {
    shown: Option<Shown>,
    /// The link that is to be shown, or none, from this moment on.
    next: Option<(Option<Url>, Instant)>,
    /// When it is to be as wide as it needs.
    grows: Option<Instant>,
}

impl Bubble {
    /// The pointer is over a link that leads there, or over none.
    pub fn points(&mut self, to: Option<Url>, now: Instant) {
        self.passes(now);
        let is_there = self.shown.as_ref().map(|of| &of.address) == to.as_ref();
        let is_next = matches!(&self.next, Some((next, _)) if *next == to);
        if is_next || is_there && self.next.is_none() {
            return;
        }
        match (&mut self.shown, to) {
            (_, None) => {
                self.grows = None;
                self.next = self.shown.as_ref().map(|_| (None, now + GOES));
            }
            // One that is there says at once what is new, and stays as wide as it became.
            (Some(shown), Some(to)) => {
                shown.address = to;
                self.next = None;
                self.grows = (!shown.is_wide).then(|| now + GROWS);
            }
            (None, Some(to)) => {
                self.next = Some((Some(to), now + COMES));
                self.grows = Some(now + GROWS);
            }
        }
    }

    /// What there is to be seen by now.
    pub fn passes(&mut self, now: Instant) -> Option<&Shown> {
        if let Some((next, _)) = self.next.take_if(|(_, at)| *at <= now) {
            self.shown = next.map(|address| Shown {
                address,
                is_wide: false,
            });
        }
        if self.grows.take_if(|at| *at <= now).is_some()
            && let Some(shown) = &mut self.shown
        {
            shown.is_wide = true;
        }
        self.shown.as_ref()
    }

    /// When it is another without the pointer.
    pub fn due(&self) -> Option<Instant> {
        let next = self.next.as_ref().map(|(_, at)| *at);
        next.into_iter().chain(self.grows).min()
    }
}

/// It laid out.
#[derive(Default)]
pub struct Layout {
    sheet: Sheet,
    area: Rect,
    /// Where it would hide what the pointer is on, so that it is at the other side.
    near: Rect,
    is_right: bool,
}

impl Layout {
    pub fn of(
        shown: Option<&Shown>,
        (page, pointer): (Place, (f64, f64)),
        window: Parts,
    ) -> Layout {
        let Some(shown) = shown else {
            return Layout::default();
        };
        let by = window.scale as f32;
        let own = plain(LETTER * by);
        let [left, top] = [page.left, page.top].map(|v| v as f32);
        let [right, bottom] = [page.left + page.width, page.top + page.height].map(|v| v as f32);
        let line = by.floor().max(1.0);
        // With the shadow at both sides, one of which is out of the page.
        let around = 2.0 * (line + PAD * by) + 1.0;
        let whole = right - left;
        let text = |room: f32| {
            let width = |text: &str| own.width(text);
            let text = elided(&shown.address, true, width, room);
            match lettering::draws(&text) {
                true => text,
                false => elided(&shown.address, false, width, room),
            }
        };
        let most = whole - around - BAR * by;
        if most <= 0.0 {
            return Layout::default();
        }
        let widest = text(most);
        let needs = own.width(&widest).ceil() + around;
        let (text, wide) = match shown.is_wide {
            true => (widest, needs.min(most)),
            false => {
                let wide = needs.min((whole / 3.0).floor());
                (text((wide - around).max(1.0)), wide)
            }
        };
        let high = (HEIGHT * by).round();
        let near = Rect::new(
            left,
            bottom + line - high - NEAR * by,
            left - line + wide + NEAR * by,
            bottom,
        );
        let is_right = is_in(near, pointer);
        let from = match is_right {
            true => right + line - wide,
            false => left - line,
        };
        let area = Rect::new(from, bottom + line - high, from + wide, bottom + line);
        let mut sheet = Sheet::of(window.is_dark);
        let round = ROUND * by;
        let corners = |round: f32| match is_right {
            true => [round, 0.0, 0.0, 0.0],
            false => [0.0, round, 0.0, 0.0],
        };
        let inner = Rect::new(
            area.left + line,
            area.top + line,
            area.right - line,
            area.bottom - line,
        );
        sheet.shade(area, corners(round + line / 2.0), SHADOW);
        let ground = STRIP[usize::from(window.is_behind)];
        sheet.fill_corners(inner, corners(round - line / 2.0), ground);
        let baseline = own.baseline(inner.top, inner.bottom);
        sheet.text(own, [inner.left + PAD * by, baseline], &text, INK);
        Layout {
            sheet,
            area: area.meet(Rect::new(left, top, right, bottom)),
            near,
            is_right,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.area.is_empty()
    }

    /// Whether it is to be at the other side by where the pointer went.
    pub fn is_elsewhere(&self, pointer: (f64, f64)) -> bool {
        !self.is_empty() && is_in(self.near, pointer) != self.is_right
    }

    /// Draws it over a window so many pixels wide.
    pub fn paint(&self, target: &mut [u32], width: u32) {
        let height = target.len() as u32 / width.max(1);
        let side = |v: f32, most: u32| (v.round().max(0.0) as u32).min(most) as i32;
        let whole = Area {
            left: side(self.area.left, width),
            top: side(self.area.top, height),
            right: side(self.area.right, width),
            bottom: side(self.area.bottom, height),
        };
        self.sheet.draw(target, width, whole);
    }
}

fn is_in(area: Rect, (x, y): (f64, f64)) -> bool {
    let (x, y) = (x as f32, y as f32);
    x >= area.left && x < area.right && y >= area.top && y < area.bottom
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_comes_grows_and_goes_as_the_pointer_does() {
        let url = |path: &str| Url::parse(&format!("https://a.test/{path}"), None);
        let begin = Instant::now();
        let at = |by: u64| begin + Duration::from_millis(by);
        let mut bubble = Bubble::default();
        let seen = |bubble: &mut Bubble, by: u64| {
            let shown = bubble.passes(at(by));
            shown.map(|of| (of.address.path().to_owned(), of.is_wide))
        };
        bubble.points(url("one"), at(0));
        assert_eq!((seen(&mut bubble, 79), bubble.due()), (None, Some(at(80))));
        assert_eq!(seen(&mut bubble, 80), Some(("/one".into(), false)));
        bubble.points(url("two"), at(1000));
        assert_eq!(seen(&mut bubble, 1700), Some(("/two".into(), false)));
        assert_eq!(seen(&mut bubble, 2600), Some(("/two".into(), true)));
        // It stays for a moment behind the link, and as it is for the next.
        bubble.points(None, at(3000));
        assert_eq!(seen(&mut bubble, 3200), Some(("/two".into(), true)));
        bubble.points(url("three"), at(3210));
        assert_eq!(seen(&mut bubble, 3500), Some(("/three".into(), true)));
        bubble.points(None, at(4000));
        assert_eq!((seen(&mut bubble, 4250), bubble.due()), (None, None));
        // A link that the pointer only crosses is not shown.
        bubble.points(url("four"), at(5000));
        bubble.points(None, at(5050));
        assert_eq!((seen(&mut bubble, 6000), bubble.due()), (None, None));
    }

    #[test]
    fn it_is_where_the_pointer_is_not() {
        let shown = Shown {
            address: Url::parse("https://a.test/", None).expect("an address"),
            is_wide: false,
        };
        let page = Place {
            left: 0,
            top: 80,
            width: 1200,
            height: 720,
        };
        let window = Parts::of([1200, 800], 1.0, None, crate::screen::Above::Tabs);
        let of = |pointer| Layout::of(Some(&shown), (page, pointer), window);
        let far = of((600.0, 300.0));
        assert_eq!((far.area.left, far.area.top), (0.0, 777.0));
        assert!(!far.is_elsewhere((600.0, 799.0)) && far.is_elsewhere((40.0, 770.0)));
        let near = of((40.0, 770.0));
        assert_eq!((near.area.right, near.area.top), (1200.0, 777.0));
        assert!(near.is_elsewhere((600.0, 300.0)));
    }
}
