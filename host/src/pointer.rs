//! The person's mouse over the window: the moves, presses and releases the platform reports, as the acts each of the
//! window's areas (the page, and what the browser draws around it) is handed. An area is told when the pointer leaves
//! it; from a press until every button is up the area it began in keeps the pointer, as a platform's implicit grab and
//! Chromium's RenderWidgetHostInputEventRouter keep a drag's.

use std::time::{Duration, Instant};

use apiclient_messages::visit::{self, Act, Keys, Place};
use apiclient_window::{Button, Modifiers};

/// The longest time between two presses of one double click and the farthest apart they are along either axis, in
/// window pixels: Chromium's defaults on Linux (ui::kDoubleClickTimeMs, and half of ui's 4-pixel click rectangle).
const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(500);
const DOUBLE_CLICK_DISTANCE: f64 = 2.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PointerKind {
    Move,
    /// It left the area.
    Leave,
    Press,
    Release,
    Wheel,
}

/// An act of the person's mouse in an area: `client` is where in the window, in its pixels, and `screen` the same in those of CSS.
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
    /// How far the wheel turned, in CSS pixels.
    pub turned: (f64, f64),
}

impl PointerInput {
    /// The act as the page is told it, without a number, whose area's corner is at `corner` of the window in its pixels, which has `scale` to one of CSS and
    /// stands at `origin` of the screen in those of CSS.
    pub fn person(&self, corner: (f64, f64), scale: f64, origin: (f64, f64)) -> visit::Pointer {
        let Modifiers {
            alt,
            control,
            meta,
            shift,
            ..
        } = self.modifiers;
        let (button, clicks) = (self.button, self.clicks);
        visit::Pointer {
            number: 0,
            act: match self.kind {
                PointerKind::Move => Act::Move,
                PointerKind::Leave => Act::Leave,
                PointerKind::Press => Act::Press { button, clicks },
                PointerKind::Release => Act::Release { button, clicks },
                PointerKind::Wheel => Act::Wheel {
                    by: Place(self.turned.0, self.turned.1),
                },
            },
            at: Place(
                (self.client.0 - corner.0) / scale,
                (self.client.1 - corner.1) / scale,
            ),
            screen: Place(origin.0 + self.screen.0, origin.1 + self.screen.1),
            moved: Place(self.movement.0, self.movement.1),
            buttons: self.buttons,
            keys: Keys {
                alt,
                control,
                meta,
                shift,
            },
        }
    }
}

/// The part of the window a pointer act goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Page,
    /// The solver panel, which is a document as the page is.
    Panel,
    /// The picker of a field, over the page.
    Picker,
    /// What the browser draws itself.
    Browser,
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

/// One act and the area it goes to.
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
                turned: (0.0, 0.0),
            },
        )
    }

    /// The wheel turned with the pointer at window pixel `at`, by `delta` CSS pixels.
    pub fn wheel(
        &mut self,
        at: (f64, f64),
        delta: (f64, f64),
        modifiers: Modifiers,
        scale: f64,
    ) -> PointerInput {
        self.at = Some(at);
        let (_, act) = self.act(Area::Page, PointerKind::Wheel, modifiers, scale);
        PointerInput {
            turned: delta,
            ..act
        }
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

    /// A picker opens over the page, which hears of this pointer no more until that is closed: the one of the picker, whose buttons are down as
    /// they are.
    pub fn handed(&mut self) -> Pointer {
        let given = Pointer {
            at: self.at,
            inside: self.inside,
            over: None,
            grab: (self.buttons != 0).then_some(Some(Area::Picker)),
            buttons: self.buttons,
            press: self.press,
            screen: None,
        };
        self.dropped();
        given
    }

    /// A press closed the picker and was nobody's: what lies there hears of the pointer, and of the release. Chrome 159 on Linux.
    pub fn after_picker(
        &mut self,
        at: (f64, f64),
        button: Button,
        modifiers: Modifiers,
        scale: f64,
        now: Instant,
        area: Area,
    ) -> Vec<Routed> {
        let mut out = Vec::new();
        (self.at, self.inside) = (Some(at), true);
        if let Some((_, bit)) = button_of(button) {
            self.buttons |= bit;
            self.grab = Some(Some(area));
            self.press = Some(Press {
                when: now,
                at,
                button,
                clicks: 1,
            });
        }
        self.enter(Some(area), modifiers, scale, &mut out);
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

    /// The toolbar above 100, the page below.
    fn areas(p: (f64, f64)) -> Option<Area> {
        Some(if p.1 < 100.0 {
            Area::Browser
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
            [(Browser, Move)]
        );
        let v = p.moved((5.0, 105.0), NONE, 1.0, areas);
        assert_eq!(kinds(&v), [(Browser, Leave), (Page, Move)]);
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
}
