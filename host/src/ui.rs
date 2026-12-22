//! The zone's UI: the state of the host's window, kept on the window's event loop thread. The session runs
//! on the zone's own thread and hands this side each frame of the person's world as a checked `Frame`, the
//! chrome thread each frame of the chrome, and the panel thread each frame of the solver panel (chrome.rs); this
//! side composites the chrome's band above the page's area and, while the zone docks it, the panel at that
//! area's right, and routes the person's input to the session as the person's acts. It holds no page bytes and
//! decodes nothing: a frame is pixels a sandboxed process painted, checked for shape. An act that carries
//! authority is confirmed on a surface this side draws itself over everything else (confirmation.rs), which
//! takes all input while it is shown.

use std::sync::mpsc::{Receiver, Sender};
use std::time::Instant;

use apiclient_compositor::{Frame, Layer, compose, split};
use apiclient_engine::protocol::PointerKind;
use apiclient_sandbox::pump::Waker;
use apiclient_window::{Button, Cursor, Display, Input, Key, Modifiers, Rect, Shell};

use crate::chrome::ChromeInput;
use crate::chrome_document::ChromeState;
use crate::confirmation::{Answer, Confirmation, Shown};
use crate::panel_document::{self, Panel, Room};
use crate::pointer::{Area, Pointer, PointerInput, Routed};
use crate::{bitmap_font, chrome_document, environment};

/// The height of the chrome's band across the window's top, in logical pixels; the page's area is below it.
const CHROME_HEIGHT: u32 = chrome_document::HEIGHT;

/// CSS Color 4's `white`, the canvas a page's transparent pixels show.
const CANVAS: u32 = 0x00ff_ffff;
/// The ink of what the window says while it starts.
const SAID: u32 = 0x005f_6368;

/// An act the person performed in the page's area, which the session hands the instance presenting the
/// person's world. Points are in CSS pixels: `client` from the viewport's origin, `screen` in the coordinate
/// space the platform places monitors in, as CSSOM View's MouseEvent members report them.
#[derive(Clone, Debug, PartialEq)]
pub enum PersonAct {
    /// The mouse moved, pressed, released or left the page's area.
    Pointer(PointerInput),
    /// The wheel turned by `delta` CSS pixels, with the modifiers held.
    Wheel {
        client: (f64, f64),
        screen: (f64, f64),
        delta: (f64, f64),
        modifiers: Modifiers,
    },
    /// The wheel turned over the solver panel, whose rows the zone moves, by CSS pixels down.
    PanelWheel(f64),
    /// The panel's area is this large now, in CSS pixels.
    PanelArea { width: u32, height: u32 },
    /// The person dragged the panel to this width.
    PanelWidth(u32),
    /// A key pressed or released: the omnibox's while it is edited, the solver panel's where the person clicked in it
    /// last, else the page's focused element's.
    Key(Key),
    /// The page's area changed size or the window moved: the display's reading `call` (environment.rs's
    /// `reading`), whose viewport is the page's area, the person's `call`-th since the window opened.
    Resize { call: u32, reading: String },
}

/// The zone's end of the window: where its acts arrive, and the waker the zone hands back so the window's
/// thread can wake the session's loop after handing it an act.
pub struct ActLink {
    pub acts: Sender<PersonAct>,
    pub zone: Receiver<Waker>,
}

/// The person's environment as the window opened (environment.rs's lines): the page's, whose viewport is the
/// page's area, the chrome's, whose viewport is the chrome's band, and the panel's, whose viewport is the area
/// the panel docks in, with what that area holds and the row slots the monitor's height does.
pub struct Environments {
    pub page: String,
    pub chrome: String,
    pub panel: String,
    pub panel_slots: usize,
    pub panel_room: Room,
    /// Device pixels per CSS pixel, as every line states it: the scale of every picture the zone composes.
    pub ratio: f64,
}

/// The areas of one display reading, in logical pixels: the page's, the chrome's and the panel's viewports, and
/// the client window.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Areas {
    page: Rect,
    chrome: Rect,
    panel: Rect,
    window: Rect,
}

/// The window's end of the solver panel: its frames, the zone's word on whether it is docked, and where the
/// person's clicks on it go.
pub struct PanelLink {
    /// Its width in CSS pixels, as the profile keeps it.
    pub width: u32,
    pub frames: Receiver<Frame>,
    pub docked: Receiver<bool>,
    pub acts: Sender<ChromeInput<Panel>>,
}

/// The window's end of the zone's confirmations: the asks the session hands it (None withdraws the one shown),
/// where the person's answers go, and the window's own waker, which repaints once the surface is gone.
pub struct ConfirmLink {
    pub asks: Receiver<Option<Confirmation>>,
    pub answers: Sender<Answer>,
    pub repaint: apiclient_window::Waker,
}

/// The width of the panel in a window `window` CSS pixels wide where the person gave it `wanted`: it leaves the page as little
/// as the panel itself can be given, or half of a window too narrow for both.
fn panel_width(window: f64, wanted: f64) -> f64 {
    let least = f64::from(panel_document::MIN_WIDTH);
    let most = (window - least).max((window / 2.0).floor()).max(1.0);
    wanted.clamp(least.min(most), most).round()
}

/// How near the panel's left edge the pointer takes hold of it, in CSS pixels to either side.
const EDGE: f64 = 4.0;

pub struct Ui {
    /// The person's world's frames, or None while it has none to show (a crashed tab).
    pages: Receiver<Option<Frame>>,
    chromes: Receiver<Frame>,
    /// What the zone does before the toolbar's first frame, and the last it said.
    starting: Receiver<&'static str>,
    said: &'static str,
    /// Where the person's environment goes once the window has opened: the zone, which states it to every
    /// instance before the first starts.
    environment: Option<Sender<Environments>>,
    acts: ActLink,
    /// Where the person's clicks in the chrome's band go: the chrome thread.
    chrome_acts: Sender<ChromeInput<ChromeState>>,
    panel_link: PanelLink,
    /// Whether the zone docks the panel, and its last frame.
    docked: bool,
    panel: Option<Frame>,
    /// The panel's width in logical pixels, and the one the person gave it, which a narrower window takes from it.
    panel_width: f64,
    wanted_width: f64,
    /// How far right of the panel's left edge the pointer took hold of it, while the person drags it.
    dragged: Option<f64>,
    confirm_link: ConfirmLink,
    /// The confirmation shown, and whether the window owes a repaint since one was answered.
    confirming: Option<Shown>,
    answered: bool,
    /// The session's waker, once the zone has handed it over.
    zone: Option<Waker>,
    /// The person's world and the chrome as each was last painted; kept until a newer frame arrives.
    page: Option<Frame>,
    chrome: Option<Frame>,
    /// Window pixels per logical pixel, as the window opened.
    scale: f64,
    /// The window's inner area, in logical pixels, as the platform last reported it.
    inner: Option<Rect>,
    /// The display as the platform last reported it, the areas the last reading stated (the page's, the
    /// chrome's and the panel's viewports, and the client window), and how many readings followed the first.
    display: Option<Display>,
    stated: Option<Areas>,
    readings: u32,
    pointer: Pointer,
}

impl Ui {
    /// The person's world's frames, the toolbar's, and what the window says until the first of those.
    pub fn new(
        (pages, chromes, starting): (
            Receiver<Option<Frame>>,
            Receiver<Frame>,
            Receiver<&'static str>,
        ),
        environment: Sender<Environments>,
        acts: ActLink,
        chrome_acts: Sender<ChromeInput<ChromeState>>,
        panel_link: PanelLink,
        confirm_link: ConfirmLink,
    ) -> Ui {
        Ui {
            pages,
            chromes,
            starting,
            said: "",
            environment: Some(environment),
            acts,
            chrome_acts,
            docked: false,
            panel: None,
            panel_width: 0.0,
            wanted_width: f64::from(panel_link.width),
            dragged: None,
            panel_link,
            confirm_link,
            confirming: None,
            answered: false,
            zone: None,
            page: None,
            chrome: None,
            scale: 1.0,
            inner: None,
            display: None,
            stated: None,
            readings: 0,
            pointer: Pointer::default(),
        }
    }

    /// The width of the page's area in logical pixels: the window's, less the panel's while it is docked.
    fn page_width(&self, inner: &Rect) -> f64 {
        inner.width - if self.docked { self.panel_width } else { 0.0 }
    }

    /// The area the window pixel `p` lies over.
    fn area_at(&self, p: (f64, f64)) -> Option<Area> {
        self.edge_point(p)
            .map(|_| Area::Edge)
            .or_else(|| self.page_point(p).map(|_| Area::Page))
            .or_else(|| self.chrome_point(p).map(|_| Area::Chrome))
            .or_else(|| self.panel_point(p).map(|_| Area::Panel))
    }

    /// Hands each act of the pointer to its area, its points placed in the area's viewport and on the screen.
    fn pointer_acts(&mut self, acts: Vec<Routed>) {
        let Some(inner) = self.inner else { return };
        let band = f64::from(CHROME_HEIGHT);
        for (area, act) in acts {
            let origin = match area {
                Area::Page | Area::Edge => (0.0, band),
                Area::Chrome => (0.0, 0.0),
                Area::Panel => (self.page_width(&inner), band),
            };
            let at = (act.client.0 / self.scale, act.client.1 / self.scale);
            let act = PointerInput {
                client: (at.0 - origin.0, at.1 - origin.1),
                screen: (inner.x + at.0, inner.y + at.1),
                ..act
            };
            // A chrome or panel thread that has ended takes nothing.
            match area {
                Area::Page => self.act(PersonAct::Pointer(act)),
                Area::Edge => self.edge_act(&inner, &act),
                Area::Chrome => {
                    let _ = self.chrome_acts.send(ChromeInput::Pointer(act));
                }
                Area::Panel => {
                    let _ = self.panel_link.acts.send(ChromeInput::Pointer(act));
                }
            }
        }
    }

    /// The pointer's `input` applied to the window's record of it, and the acts it makes.
    fn pointer_input(&mut self, input: &Input) -> Vec<Routed> {
        let mut pointer = std::mem::take(&mut self.pointer);
        let area_at = |p| self.area_at(p);
        let acts = match *input {
            Input::PointerMoved { x, y, modifiers } => {
                pointer.moved((x, y), modifiers, self.scale, area_at)
            }
            Input::PointerLeft { modifiers } => pointer.left(modifiers, self.scale),
            Input::PointerButton {
                button,
                pressed,
                modifiers,
            } => pointer.button(
                button,
                pressed,
                modifiers,
                self.scale,
                Instant::now(),
                area_at,
            ),
            Input::Wheel { .. } | Input::Key(_) => {
                unreachable!("asked of the pointer's input only")
            }
        };
        self.pointer = pointer;
        acts
    }

    /// The window pixel (x, y) as a point of the page's viewport, in CSS pixels, when it lies over the page's
    /// area; None over the chrome, the docked panel or outside the window.
    fn page_point(&self, (x, y): (f64, f64)) -> Option<(f64, f64)> {
        let inner = self.inner?;
        let band = f64::from(CHROME_HEIGHT);
        let (cx, cy) = (x / self.scale, y / self.scale - band);
        (cx >= 0.0 && cy >= 0.0 && cx < self.page_width(&inner) && cy < inner.height - band)
            .then_some((cx, cy))
    }

    /// The window pixel (x, y) as a point of the panel's viewport, in CSS pixels, when it lies over the docked
    /// panel.
    fn panel_point(&self, (x, y): (f64, f64)) -> Option<(f64, f64)> {
        let inner = self.inner?;
        let band = f64::from(CHROME_HEIGHT);
        let left = self.page_width(&inner);
        let (cx, cy) = (x / self.scale - left, y / self.scale - band);
        (self.docked && cx >= 0.0 && cy >= 0.0 && cx < self.panel_width && cy < inner.height - band)
            .then_some((cx, cy))
    }

    /// How far right of the docked panel's left edge the window pixel (x, y) lies, in CSS pixels, where the pointer
    /// there is near enough to take hold of it.
    fn edge_point(&self, (x, y): (f64, f64)) -> Option<f64> {
        let inner = self.inner?;
        let from = x / self.scale - self.page_width(&inner);
        let below = y / self.scale >= f64::from(CHROME_HEIGHT);
        (self.docked && below && from.abs() <= EDGE).then_some(from)
    }

    /// The pointer's `act` on the panel's edge: the primary button takes hold of it, the panel follows the pointer that
    /// holds it, and the release leaves it there.
    fn edge_act(&mut self, inner: &Rect, act: &PointerInput) {
        let x = act.client.0;
        match (act.kind, self.dragged) {
            (PointerKind::Press, None) if act.button == 0 => {
                self.dragged = Some(x - self.page_width(inner));
            }
            (PointerKind::Move, Some(held)) => {
                self.wanted_width = inner.width - (x - held);
                self.panel_width = panel_width(inner.width, self.wanted_width);
                self.wanted_width = self.panel_width;
            }
            (PointerKind::Release, Some(_)) if act.button == 0 => {
                self.edge_let_go();
                self.state_reading();
            }
            _ => {}
        }
    }

    /// The panel's edge is held no more: its width is the one the profile keeps.
    fn edge_let_go(&mut self) {
        if self.dragged.take().is_some() {
            self.act(PersonAct::PanelWidth(self.panel_width as u32));
        }
    }

    /// A press in progress lands nowhere: a surface came over the window, or the areas moved.
    fn drop_press(&mut self) {
        self.pointer.dropped();
        self.edge_let_go();
    }

    /// The window pixel (x, y) as a point of the chrome's viewport, in CSS pixels, when it lies over the chrome's
    /// band.
    fn chrome_point(&self, (x, y): (f64, f64)) -> Option<(f64, f64)> {
        let inner = self.inner?;
        let (cx, cy) = (x / self.scale, y / self.scale);
        (cx >= 0.0 && cy >= 0.0 && cx < inner.width && cy < f64::from(CHROME_HEIGHT))
            .then_some((cx, cy))
    }

    /// The viewports of the page, the chrome and the panel on `display`, and the client window: the chrome's band
    /// across the inner area's top, the page's area below it, less the panel's at its right while it is docked.
    fn areas(&mut self, display: &Display) -> Areas {
        let inner = display.inner;
        let band = f64::from(CHROME_HEIGHT);
        self.panel_width = panel_width(inner.width, self.wanted_width);
        let below = Rect {
            x: inner.x,
            y: inner.y + band,
            width: inner.width,
            height: inner.height - band,
        };
        Areas {
            page: Rect {
                width: self.page_width(&inner),
                ..below
            },
            chrome: Rect {
                height: band,
                ..inner
            },
            panel: Rect {
                x: inner.x + inner.width - self.panel_width,
                width: self.panel_width,
                ..below
            },
            window: display.outer,
        }
    }

    /// The display's next reading, stated to the person's world, the chrome and the panel when the areas moved
    /// since the last one: CSSOM View §13.1's resize steps observe each viewport that changed. Areas too small to
    /// hold a whole CSS pixel state nothing, and each document keeps the last reading until the window grows.
    /// The panel's edge states where it was let go, and nothing while it is dragged.
    fn state_reading(&mut self) {
        let Some(display) = self.display.filter(|_| self.dragged.is_none()) else {
            return;
        };
        let areas = self.areas(&display);
        let whole = |r: &Rect| r.width.round() >= 1.0 && r.height.round() >= 1.0;
        if self.stated == Some(areas)
            || ![areas.page, areas.chrome, areas.panel, areas.window]
                .iter()
                .all(whole)
        {
            return;
        }
        self.readings += 1;
        let call = self.readings;
        // A chrome or panel thread that has ended takes nothing.
        let _ = self
            .chrome_acts
            .send(ChromeInput::Resize(environment::reading(
                call,
                &display,
                areas.chrome,
            )));
        let _ = self
            .panel_link
            .acts
            .send(ChromeInput::Resize(environment::reading(
                call,
                &display,
                areas.panel,
            )));
        self.act(PersonAct::Resize {
            call,
            reading: environment::reading(call, &display, areas.page),
        });
        self.act(PersonAct::PanelArea {
            width: areas.panel.width.round() as u32,
            height: areas.panel.height.floor() as u32,
        });
        self.stated = Some(areas);
    }

    /// The person's input while a confirmation is shown, which nothing beneath it takes: a click on its Confirm
    /// or Cancel, or Escape, answers it, and the answer goes to the session.
    fn confirming_input(&mut self, input: Input) {
        // The window's record of the pointer goes on, and the area it leaves is told; nothing else beneath is.
        if matches!(
            input,
            Input::PointerMoved { .. } | Input::PointerLeft { .. }
        ) {
            let _ = self.pointer_input(&input);
        }
        let Some(s) = self.confirming.as_mut() else {
            unreachable!("asked while a confirmation is shown")
        };
        let answer = match input {
            Input::PointerButton {
                button: Button::Primary,
                pressed,
                ..
            } => match (self.pointer.at(), pressed) {
                (Some(at), true) => {
                    s.press(at);
                    None
                }
                (Some(at), false) => s.release(at, Instant::now()),
                (None, _) => None,
            },
            Input::Key(k) if k.pressed && k.key == "Escape" => Some(s.escape()),
            Input::Key(k) if k.pressed && k.key == "Enter" => s.enter(),
            Input::PointerMoved { .. } | Input::PointerLeft { .. } => None,
            Input::PointerButton { .. } | Input::Wheel { .. } | Input::Key(_) => None,
        };
        if let Some(a) = answer {
            self.confirming = None;
            self.answered = true;
            // A zone that has ended takes nothing.
            let _ = self.confirm_link.answers.send(a);
            self.wake_zone();
            self.confirm_link.repaint.wake();
        }
    }

    fn wake_zone(&mut self) {
        if self.zone.is_none() {
            self.zone = self.acts.zone.try_recv().ok();
        }
        if let Some(z) = &self.zone {
            z.wake();
        }
    }

    /// Hands `act` to the session and wakes its loop.
    fn act(&mut self, act: PersonAct) {
        if self.zone.is_none() {
            self.zone = self.acts.zone.try_recv().ok();
        }
        // A zone that has ended takes nothing; one that has not yet handed its waker takes the act when it next
        // looks, since it reads its acts at each turn of its loop.
        if self.acts.acts.send(act).is_ok()
            && let Some(z) = &self.zone
        {
            z.wake();
        }
    }
}

impl Shell for Ui {
    /// The pointer's input goes to the area it is over, or a press's until it ends (pointer.rs), and a wheel to the page
    /// or the panel under it. Keys go to the session, which owns the omnibox's edit and hands the rest to the page.
    fn input(&mut self, input: Input) -> bool {
        if self.confirming.is_some() {
            self.confirming_input(input);
            return true;
        }
        match input {
            Input::PointerMoved { .. } | Input::PointerLeft { .. } => {
                let acts = self.pointer_input(&input);
                self.pointer_acts(acts);
                // The window draws nothing of its own for a pointer that only moves, but the panel's edge follows one
                // that holds it; the page's next frame wakes it.
                return self.dragged.is_some();
            }
            Input::PointerButton { .. } => {
                let acts = self.pointer_input(&input);
                self.pointer_acts(acts);
            }
            Input::Wheel { delta, modifiers } => {
                let (Some(at), Some(inner)) = (self.pointer.at(), self.inner) else {
                    return false;
                };
                let band = f64::from(CHROME_HEIGHT);
                if self.panel_point(at).is_some() {
                    self.act(PersonAct::PanelWheel(delta.1));
                } else if let Some(client) = self.page_point(at) {
                    self.act(PersonAct::Wheel {
                        client,
                        screen: (inner.x + client.0, inner.y + band + client.1),
                        delta,
                        modifiers,
                    });
                }
            }
            Input::Key(k) => self.act(PersonAct::Key(k)),
        }
        true
    }

    /// The page's area is the window's inner area below the chrome's band: the top-level traversable's
    /// viewport (`areas`). Each later change of it, by a resize or the panel docking, is a reading of its own
    /// (`state_reading`).
    fn opened(&mut self, display: Display) {
        self.scale = display.scale_factor;
        self.inner = Some(display.inner);
        self.display = Some(display);
        let areas = self.areas(&display);
        self.stated = Some(areas);
        let to = self
            .environment
            .take()
            .expect("the window opens once, so its environment is stated once");
        // The zone waits for this before its first instance; a zone that has ended takes nothing.
        let _ = to.send(Environments {
            page: environment::lines(&display, areas.page),
            chrome: environment::lines(&display, areas.chrome),
            panel: environment::lines(&display, areas.panel),
            // The tallest the window can be on its monitor.
            panel_slots: panel_document::slots(
                display.monitor.height.max(areas.panel.height).ceil() as u32,
            ),
            panel_room: Room::of(
                areas.panel.width.round() as u32,
                areas.panel.height.floor() as u32,
            ),
            ratio: environment::device_ratio(&display),
        });
    }

    /// The window was resized or moved: the page's area follows the inner area, and its new size is a reading.
    /// Named residual. Not covered: a change of the scale factor, which a window moved to another monitor makes;
    /// the next diff states the device pixel ratio's later readings (engine/host/solver/env_record.h's residual)
    /// and paints at the new scale. Absence shows as a debug build crashing here, and a release one compositing
    /// frames at the first monitor's scale.
    fn resized(&mut self, display: Display) {
        debug_assert!(
            display.scale_factor == self.scale,
            "the window's scale factor moved from {} to {}, which no reading states",
            self.scale,
            display.scale_factor
        );
        self.inner = Some(display.inner);
        self.display = Some(display);
        // A press that began on an area the layout has since moved lands nowhere.
        self.drop_press();
        if let Some(s) = &mut self.confirming {
            s.moved(Instant::now());
        }
        self.state_reading();
    }

    fn woken(&mut self) -> bool {
        let mut any = false;
        while let Ok(f) = self.pages.try_recv() {
            self.page = f;
            any = true;
        }
        while let Ok(text) = self.starting.try_recv() {
            self.said = text;
            any = true;
        }
        while let Ok(f) = self.chromes.try_recv() {
            self.chrome = Some(f);
            any = true;
        }
        while let Ok(f) = self.panel_link.frames.try_recv() {
            self.panel = Some(f);
            any = true;
        }
        while let Ok(c) = self.confirm_link.asks.try_recv() {
            self.confirming = c.map(|c| Shown::new(c, Instant::now()));
            // A press that began beneath the surface lands nowhere.
            self.drop_press();
            any = true;
        }
        any |= std::mem::take(&mut self.answered);
        while let Ok(d) = self.panel_link.docked.try_recv() {
            self.docked = d;
            // A press that began on an area the layout has since moved lands nowhere.
            self.drop_press();
            any = true;
        }
        // Docking the panel narrows the page's area, which is a reading as a resize is.
        self.state_reading();
        any
    }

    fn cursor(&self) -> Cursor {
        let over = |p| self.edge_point(p).is_some();
        if self.dragged.is_some()
            || self.confirming.is_none() && self.pointer.at().is_some_and(over)
        {
            Cursor::ColumnResize
        } else {
            Cursor::Default
        }
    }

    fn paint(&mut self, target: &mut [u32], width: u32, height: u32) {
        let band = (f64::from(CHROME_HEIGHT) * self.scale).round() as u32;
        let (chrome, mut page) = split(width, height, band);
        let panel_px = (self.panel_width * self.scale).round() as u32;
        let docked = self.docked && panel_px > 0 && panel_px < width;
        let panel = apiclient_compositor::Rect {
            x: width.saturating_sub(panel_px),
            width: panel_px,
            ..page
        };
        if docked {
            page.width = width - panel_px;
        }
        let layers: Vec<Layer<'_>> = self
            .chrome
            .iter()
            .map(|frame| Layer { frame, at: chrome })
            .chain(self.page.iter().map(|frame| Layer { frame, at: page }))
            .chain(
                self.panel
                    .iter()
                    .filter(|_| docked)
                    .map(|frame| Layer { frame, at: panel }),
            )
            .collect();
        compose(target, width, height, CANVAS, &layers);
        // The toolbar is an engine's picture, so nothing but the window itself can say why there is none yet.
        if self.chrome.is_none() {
            let px = (self.scale * 2.0).round().max(1.0) as u32;
            for (k, line) in self.said.lines().enumerate() {
                let y = (12 + k as u32 * (bitmap_font::ROWS + 6)) * px;
                bitmap_font::draw(target, width, 12 * px, y, px, SAID, line);
            }
        }
        if let Some(s) = &mut self.confirming {
            s.paint(target, width, height, band, self.scale);
        }
    }

    /// The person's close of the window asks to close the browser, as Chrome's window close does: the session checks
    /// whether each of the person's pages lets it unload, then closes the window, or keeps it open on their Cancel.
    fn closed(&mut self) {
        apiclient_sandbox::platform::raise_close_request();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panel_leaves_the_page_room() {
        assert_eq!(panel_width(1400.0, 440.0), 440.0);
        assert_eq!(panel_width(1400.0, 40.0), 320.0);
        assert_eq!(panel_width(1400.0, 1390.0), 1080.0);
        assert_eq!(
            panel_width(500.0, 440.0),
            250.0,
            "a window too narrow for both"
        );
    }
}
