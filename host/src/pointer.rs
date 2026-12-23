//! The person's mouse over the window: the moves, presses and releases the platform reports, as the acts each of the
//! window's areas (the page, the chrome's band, the docked panel) is handed. An area is told when the pointer leaves
//! it; from a press until every button is up the area it began in keeps the pointer, as a platform's implicit grab and
//! Chromium's RenderWidgetHostInputEventRouter keep a drag's.

use std::time::{Duration, Instant};

use apiclient_engine::protocol::{PersonPointer, PointerKind};
use apiclient_window::{Button, Modifiers};

use crate::session::modifier_bits;

/// The longest time between two presses of one double click and the farthest apart they are along either axis, in
/// window pixels: Chromium's defaults on Linux (ui::kDoubleClickTimeMs, and half of ui's 4-pixel click rectangle).
const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(500);
const DOUBLE_CLICK_DISTANCE: f64 = 2.0;

/// An act of the person's mouse in an area, whose points are in CSS pixels: `client` from the area's viewport's origin,
/// `screen` in the coordinate space the platform places monitors in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerInput {
    pub kind: PointerKind,
    pub client: (f64, f64),
    pub screen: (f64, f64),
    /// A move's distance on the screen from the act before it.
    pub movement: (f64, f64),
    /// UI Events' `button` of a press or release, and `buttons` after the act.
    pub button: u32,
    pub buttons: u32,
    pub modifiers: Modifiers,
    /// The click count of a press, and of its release.
    pub clicks: u32,
}

impl PointerInput {
    /// The act as the engine is handed it, the zone's `number`-th.
    pub fn person(&self, number: u32) -> PersonPointer {
        PersonPointer {
            kind: self.kind,
            client: self.client,
            screen: self.screen,
            movement: self.movement,
            button: self.button,
            buttons: self.buttons,
            modifiers: modifier_bits(&self.modifiers),
            clicks: self.clicks,
            act: number,
        }
    }

    /// Whether this act, a move, is one move with `later`, which followed it: Chromium's MainThreadEventQueue
    /// coalesces the moves a renderer has not taken.
    pub fn coalesces(&self, later: &PointerInput) -> bool {
        self.kind == PointerKind::Move
            && later.kind == PointerKind::Move
            && self.buttons == later.buttons
            && self.modifiers == later.modifiers
    }

    /// `later`, with the way this move had come.
    pub fn coalesce(&mut self, later: PointerInput) {
        debug_assert!(
            self.coalesces(&later),
            "two acts that are not one move were coalesced"
        );
        let way = (
            self.movement.0 + later.movement.0,
            self.movement.1 + later.movement.1,
        );
        *self = PointerInput {
            movement: way,
            ..later
        };
    }
}

/// The part of the window a pointer act goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Page,
    Chrome,
    Panel,
    /// The docked panel's left edge, which the window's own shell drags.
    Edge,
}

/// The newest press, which the next one within its time and distance goes on counting.
#[derive(Clone, Copy, Debug)]
struct Press {
    when: Instant,
    at: (f64, f64),
    button: Button,
    clicks: u32,
}

/// The window's pointer.
#[derive(Default)]
pub struct Pointer {
    /// The last position the platform reported, in window pixels, and whether it is inside the window.
    at: Option<(f64, f64)>,
    inside: bool,
    /// The area the last act went to, and while a button is down the area the press began in, or None for a press over
    /// no area.
    over: Option<Area>,
    grab: Option<Option<Area>>,
    buttons: u32,
    press: Option<Press>,
    /// The screen point of the last act.
    screen: Option<(f64, f64)>,
}

/// One act and the area it goes to, its points still in window pixels (`client`) for the window to place.
pub type Routed = (Area, PointerInput);

/// UI Events' `button` and its bit in `buttons`; None for a button Chrome fires no event of a page's click for.
fn button_of(b: Button) -> Option<(u32, u32)> {
    match b {
        Button::Primary => Some((0, 1)),
        Button::Auxiliary => Some((1, 4)),
        Button::Secondary => Some((2, 2)),
        Button::Back | Button::Forward => None,
    }
}

impl Pointer {
    /// Where the pointer is, in window pixels, while it is over the window.
    pub fn at(&self) -> Option<(f64, f64)> {
        self.at.filter(|_| self.inside)
    }

    /// The area the pointer is over, or the one a press in progress keeps it in; `area_at` as `moved`'s.
    pub fn area(&self, area_at: impl Fn((f64, f64)) -> Option<Area>) -> Option<Area> {
        self.grab.unwrap_or_else(|| self.at().and_then(area_at))
    }

    fn act(&mut self, area: Area, kind: PointerKind, modifiers: Modifiers, scale: f64) -> Routed {
        let at = self
            .at
            .expect("an act of a pointer whose place the platform reported");
        let screen = (at.0 / scale, at.1 / scale);
        let last = self.screen.replace(screen).unwrap_or(screen);
        let movement = match kind {
            PointerKind::Move => (screen.0 - last.0, screen.1 - last.1),
            _ => (0.0, 0.0),
        };
        (
            area,
            PointerInput {
                kind,
                client: at,
                screen,
                movement,
                button: 0,
                buttons: self.buttons,
                modifiers,
                clicks: 0,
            },
        )
    }

    /// The pointer is over `area` now, None for no area or outside the window: the area it left is told.
    fn enter(
        &mut self,
        area: Option<Area>,
        modifiers: Modifiers,
        scale: f64,
        out: &mut Vec<Routed>,
    ) {
        if let Some(old) = self.over.filter(|&o| Some(o) != area) {
            out.push(self.act(old, PointerKind::Leave, modifiers, scale));
            self.screen = None;
        }
        self.over = area;
        if let Some(a) = area {
            out.push(self.act(a, PointerKind::Move, modifiers, scale));
        }
    }

    /// The pointer moved to window pixel `to`; `area_at` answers the area a window pixel lies over.
    pub fn moved(
        &mut self,
        to: (f64, f64),
        modifiers: Modifiers,
        scale: f64,
        area_at: impl Fn((f64, f64)) -> Option<Area>,
    ) -> Vec<Routed> {
        let mut out = Vec::new();
        self.at = Some(to);
        self.inside = true;
        let area = self.grab.unwrap_or_else(|| area_at(to));
        self.enter(area, modifiers, scale, &mut out);
        out
    }

    /// The pointer left the window. A grabbing press keeps it until its release.
    pub fn left(&mut self, modifiers: Modifiers, scale: f64) -> Vec<Routed> {
        let mut out = Vec::new();
        self.inside = false;
        if self.grab.is_none() && self.at.is_some() {
            self.enter(None, modifiers, scale, &mut out);
        }
        out
    }

    /// A button went down or up at `now`.
    pub fn button(
        &mut self,
        button: Button,
        pressed: bool,
        modifiers: Modifiers,
        scale: f64,
        now: Instant,
        area_at: impl Fn((f64, f64)) -> Option<Area>,
    ) -> Vec<Routed> {
        let mut out = Vec::new();
        let (Some((number, bit)), Some(at)) = (button_of(button), self.at) else {
            return out;
        };
        if pressed {
            let area = *self.grab.get_or_insert_with(|| area_at(at));
            let again = self.press.filter(|p| {
                p.button == button
                    && now.saturating_duration_since(p.when) <= DOUBLE_CLICK_TIME
                    && (p.at.0 - at.0).abs() <= DOUBLE_CLICK_DISTANCE
                    && (p.at.1 - at.1).abs() <= DOUBLE_CLICK_DISTANCE
            });
            // A third click begins again after it, as Chromium counts them.
            let clicks = again.map_or(1, |p| p.clicks % 3 + 1);
            self.press = Some(Press {
                when: now,
                at,
                button,
                clicks,
            });
            self.buttons |= bit;
            if let Some(a) = area {
                let (a, mut p) = self.act(a, PointerKind::Press, modifiers, scale);
                (p.button, p.clicks) = (number, clicks);
                out.push((a, p));
            }
            return out;
        }
        // A press this window was not told of, or one whose area was taken away under it.
        if self.buttons & bit == 0 {
            return out;
        }
        self.buttons &= !bit;
        if let Some(Some(a)) = self.grab {
            let clicks = self
                .press
                .filter(|p| p.button == button)
                .map_or(0, |p| p.clicks);
            let (a, mut p) = self.act(a, PointerKind::Release, modifiers, scale);
            (p.button, p.clicks) = (number, clicks);
            out.push((a, p));
        }
        if self.buttons == 0 {
            self.grab = None;
            let area = area_at(at).filter(|_| self.inside);
            if area != self.over {
                self.enter(area, modifiers, scale, &mut out);
            }
        }
        out
    }

    /// A press in progress lands nowhere: a surface came over the window, or the areas moved. The page learns of it by
    /// the next move, which holds no button.
    pub fn dropped(&mut self) {
        self.buttons = 0;
        self.grab = None;
        self.press = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Modifiers = Modifiers {
        shift: false,
        control: false,
        alt: false,
        meta: false,
        alt_graph: false,
        caps_lock: false,
        num_lock: false,
    };

    /// The chrome above 100, the page below.
    fn areas(p: (f64, f64)) -> Option<Area> {
        Some(if p.1 < 100.0 {
            Area::Chrome
        } else {
            Area::Page
        })
    }

    fn kinds(v: &[Routed]) -> Vec<(Area, PointerKind)> {
        v.iter().map(|(a, p)| (*a, p.kind)).collect()
    }

    #[test]
    fn an_area_is_told_when_the_pointer_leaves_it() {
        let mut p = Pointer::default();
        use {Area::*, PointerKind::*};
        assert_eq!(
            kinds(&p.moved((5.0, 5.0), NONE, 1.0, areas)),
            [(Chrome, Move)]
        );
        let v = p.moved((5.0, 105.0), NONE, 1.0, areas);
        assert_eq!(kinds(&v), [(Chrome, Leave), (Page, Move)]);
        assert_eq!(
            v[1].1.movement,
            (0.0, 0.0),
            "the page knows no place before this one"
        );
        let v = p.moved((8.0, 109.0), NONE, 1.0, areas);
        assert_eq!(v[0].1.movement, (3.0, 4.0));
        assert_eq!(kinds(&p.left(NONE, 1.0)), [(Page, Leave)]);
        assert!(p.left(NONE, 1.0).is_empty());
    }

    #[test]
    fn a_press_keeps_the_pointer_until_every_button_is_up() {
        use {Area::*, PointerKind::*};
        let mut p = Pointer::default();
        let now = Instant::now();
        p.moved((5.0, 200.0), NONE, 1.0, areas);
        let v = p.button(Button::Primary, true, NONE, 1.0, now, areas);
        assert_eq!((v[0].0, v[0].1.buttons, v[0].1.clicks), (Page, 1, 1));
        assert_eq!(
            kinds(&p.moved((5.0, 50.0), NONE, 1.0, areas)),
            [(Page, Move)]
        );
        assert!(p.left(NONE, 1.0).is_empty());
        let v = p.button(Button::Secondary, true, NONE, 1.0, now, areas);
        assert_eq!((v[0].1.button, v[0].1.buttons), (2, 3));
        let v = p.button(Button::Primary, false, NONE, 1.0, now, areas);
        assert_eq!((v[0].1.kind, v[0].1.buttons), (Release, 2));
        let v = p.button(Button::Secondary, false, NONE, 1.0, now, areas);
        assert_eq!(kinds(&v), [(Page, Release), (Page, Leave)]);
        assert!(
            p.button(Button::Secondary, false, NONE, 1.0, now, areas)
                .is_empty()
        );
    }

    #[test]
    fn the_panels_edge_keeps_the_pointer_that_took_hold_of_it() {
        use {Area::*, PointerKind::*};
        /// The page, the panel's edge from 600 to 604, and the panel right of it.
        fn docked(p: (f64, f64)) -> Option<Area> {
            Some(match p.0 {
                x if x < 600.0 => Page,
                x if x <= 604.0 => Edge,
                _ => Panel,
            })
        }
        let mut p = Pointer::default();
        let now = Instant::now();
        p.moved((602.0, 200.0), NONE, 1.0, docked);
        let v = p.button(Button::Primary, true, NONE, 1.0, now, docked);
        assert_eq!(kinds(&v), [(Edge, Press)]);
        // A drag either way, over the page and over the panel, is the edge's until the button is up.
        for x in [400.0, 900.0] {
            let v = p.moved((x, 200.0), NONE, 1.0, docked);
            assert_eq!(kinds(&v), [(Edge, Move)]);
            assert_eq!((v[0].1.client.0, v[0].1.buttons), (x, 1));
        }
        let v = p.button(Button::Primary, false, NONE, 1.0, now, docked);
        assert_eq!(kinds(&v), [(Edge, Release), (Edge, Leave), (Panel, Move)]);
        // One dropped under the button goes to what it lies over, with no button held.
        p.moved((602.0, 200.0), NONE, 1.0, docked);
        p.button(Button::Primary, true, NONE, 1.0, now, docked);
        p.dropped();
        let v = p.moved((400.0, 200.0), NONE, 1.0, docked);
        assert_eq!(kinds(&v), [(Edge, Leave), (Page, Move)]);
        assert_eq!(v[1].1.buttons, 0);
        assert!(
            p.button(Button::Primary, false, NONE, 1.0, now, docked)
                .is_empty()
        );
    }

    #[test]
    fn presses_close_together_count_up() {
        let mut p = Pointer::default();
        let now = Instant::now();
        p.moved((5.0, 200.0), NONE, 1.0, areas);
        let mut click = |ms: u64| {
            let t = now + Duration::from_millis(ms);
            let n = p.button(Button::Primary, true, NONE, 1.0, t, areas)[0]
                .1
                .clicks;
            let r = p.button(Button::Primary, false, NONE, 1.0, t, areas)[0]
                .1
                .clicks;
            assert_eq!(n, r, "a release states its press's count");
            n
        };
        assert_eq!(
            [click(0), click(400), click(800), click(1000), click(1600)],
            [1, 2, 3, 1, 1]
        );
    }

    #[test]
    fn moves_not_yet_taken_are_one() {
        let mut p = Pointer::default();
        p.moved((0.0, 200.0), NONE, 1.0, areas);
        let mut a = p.moved((3.0, 200.0), NONE, 1.0, areas)[0].1;
        let b = p.moved((9.0, 205.0), NONE, 1.0, areas)[0].1;
        assert!(a.coalesces(&b));
        a.coalesce(b);
        assert_eq!((a.client, a.movement), ((9.0, 205.0), (9.0, 5.0)));
        let press = p.button(Button::Primary, true, NONE, 1.0, Instant::now(), areas)[0].1;
        assert!(!a.coalesces(&press));
    }
}
