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
use apiclient_window::{Button, Cursor, CursorIcon, Display, Input, Key, Modifiers, Rect, Shell};

use crate::chrome::ChromeInput;
use crate::chrome_document::ChromeState;
use crate::confirmation::{Answer, Confirmation, Shown};
use crate::context_menu::{Item, Menu};
use crate::menu_surface::{self, Outcome};
use crate::panel_document::{self, Panel, Room};
use crate::pointer::{Area, Pointer, PointerInput, Routed};
use crate::{bitmap_font, chrome_document, environment, page_cursor};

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
    /// The person chose this row of the context menu of that number, or closed it.
    Menu { number: u32, chosen: Option<Item> },
    /// The page's area changed size or the window moved: the display's reading `call` (environment.rs's
    /// `reading`), whose viewport is the page's area, the person's `call`-th since the window opened.
    Resize { call: u32, reading: String },
}

/// The zone's end of the window: where its acts arrive, and the waker the zone hands back so the window's
/// thread can wake the session's loop after handing it an act.
pub struct ActLink {
    pub acts: Sender<PersonAct>,
    pub zone: Receiver<Waker>,
    pub quit: std::sync::Arc<crate::quit_watch::QuitWatch>,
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

/// The page's, the chrome's and the panel's viewports on a display, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Areas {
    page: Rect,
    chrome: Rect,
    panel: Rect,
}

/// The display's readings one viewer was stated, the page's session or a surface's thread, each numbered on its own.
struct Viewer {
    /// The viewport and the client window of the last.
    viewport: Rect,
    window: Rect,
    /// The readings that followed the one the window opened on.
    readings: u32,
}

impl Viewer {
    /// The reading of `viewport` on `display`, where either changed since the last. One too small to hold a whole CSS
    /// pixel states nothing, and the viewer keeps the last until the window grows.
    fn next(&mut self, display: &Display, viewport: Rect) -> Option<(u32, String)> {
        let whole = |r: Rect| r.width.round() >= 1.0 && r.height.round() >= 1.0;
        let window = display.outer;
        if (self.viewport, self.window) == (viewport, window) || !whole(viewport) || !whole(window)
        {
            return None;
        }
        (self.viewport, self.window) = (viewport, window);
        self.readings += 1;
        let reading = environment::reading(self.readings, display, viewport);
        Some((self.readings, reading))
    }

    /// Whether `frame` is of the last reading: the engine rasterizes a viewport to every pixel it touches.
    fn drew(&self, frame: &Frame, ratio: f64) -> bool {
        let px = |v: f64| (v.round() * ratio).ceil() as u32;
        (frame.width(), frame.height()) == (px(self.viewport.width), px(self.viewport.height))
    }
}

/// The window's viewers.
struct Viewers {
    page: Viewer,
    chrome: Viewer,
    panel: Viewer,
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

/// `target`'s pixels in `r`, `width` pixels to a row, no lighter than the ground of a menu's row the person is on.
fn shade(target: &mut [u32], width: u32, r: apiclient_compositor::Rect) {
    const GROUND: u32 = 0x00e8_f0fe;
    let least = |p: u32| {
        [0x00ff_0000, 0x0000_ff00, 0x0000_00ff]
            .iter()
            .fold(0, |c, m| c | (p & m).min(GROUND & m))
    };
    for row in target
        .chunks_mut(width as usize)
        .skip(r.y as usize)
        .take(r.height as usize)
    {
        let (from, to) = (r.x.min(width) as usize, (r.x + r.width).min(width) as usize);
        for p in &mut row[from..to] {
            *p = least(*p);
        }
    }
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

/// The person's world's frames, the toolbar's, each with the menu it holds the words of, what the window says until the
/// first of those, and what the pointer looks like over an area.
pub type Pictures = (
    Receiver<Option<Page>>,
    Receiver<(Frame, Option<Menu>)>,
    Receiver<&'static str>,
    Receiver<(Area, Cursor)>,
);

/// The person's world's picture, and the word its canvas's colour is, which Chrome too shows beside the picture while a
/// window grows faster than the page draws.
pub struct Page {
    pub frame: Frame,
    pub canvas: u32,
}

pub struct Ui {
    /// The person's world's frames, or None while it has none to show (a crashed tab).
    pages: Receiver<Option<Page>>,
    chromes: Receiver<(Frame, Option<Menu>)>,
    /// What the zone does before the toolbar's first frame, and the last it said.
    starting: Receiver<&'static str>,
    said: &'static str,
    /// What the pointer looks like over each area, as its documents said last.
    cursors: Receiver<(Area, Cursor)>,
    page_cursor: Cursor,
    chrome_cursor: Cursor,
    panel_cursor: Cursor,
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
    page: Option<Page>,
    chrome: Option<Frame>,
    /// The context menu open in the window, the number of the last one opened, and where the secondary button went down
    /// last, in window pixels.
    menu: Option<menu_surface::Shown>,
    opened_menu: u32,
    secondary: (f64, f64),
    /// Window pixels per logical pixel, as the window opened.
    scale: f64,
    /// The window's inner area, in logical pixels, as the platform last reported it.
    inner: Option<Rect>,
    /// The display as the platform last reported it, and what each viewer was stated of it, once the window opened.
    display: Option<Display>,
    viewers: Option<Viewers>,
    pointer: Pointer,
}

impl Ui {
    pub fn new(
        (pages, chromes, starting, cursors): Pictures,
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
            cursors,
            page_cursor: Cursor::Named(CursorIcon::Default),
            chrome_cursor: Cursor::Named(CursorIcon::Default),
            panel_cursor: Cursor::Named(CursorIcon::Default),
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
            menu: None,
            opened_menu: 0,
            secondary: (0.0, 0.0),
            scale: 1.0,
            inner: None,
            display: None,
            viewers: None,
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
                self.state_reading();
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
                height: f64::from(chrome_document::EXTENT),
                ..inner
            },
            panel: Rect {
                x: inner.x + inner.width - self.panel_width,
                width: self.panel_width,
                ..below
            },
        }
    }

    /// The display's next reading, stated to each viewer whose viewport or window changed since its last: CSSOM View
    /// §13.1's resize steps observe each. While the person holds the panel's edge, the page and the panel are each stated
    /// the next once they drew the last, so both follow the edge as fast as they draw and no width waits behind another;
    /// a viewer with no frame, which has nothing to show late, is stated each. The release states the width it left.
    fn state_reading(&mut self) {
        let Some(display) = self.display else {
            return;
        };
        let areas = self.areas(&display);
        let ratio = environment::device_ratio(&display);
        let held = self.dragged.is_some();
        let v = self
            .viewers
            .as_mut()
            .expect("the window's display and its viewers are kept together");
        let ready = |v: &Viewer, f: Option<&Frame>| !held || f.is_none_or(|f| v.drew(f, ratio));
        let page = ready(&v.page, self.page.as_ref().map(|p| &p.frame))
            .then(|| v.page.next(&display, areas.page))
            .flatten();
        let panel = ready(&v.panel, self.panel.as_ref())
            .then(|| v.panel.next(&display, areas.panel))
            .flatten();
        // A chrome or panel thread that has ended takes nothing.
        if let Some((_, reading)) = v.chrome.next(&display, areas.chrome) {
            let _ = self.chrome_acts.send(ChromeInput::Resize(reading));
        }
        if let Some((_, reading)) = panel {
            let _ = self.panel_link.acts.send(ChromeInput::Resize(reading));
            self.act(PersonAct::PanelArea {
                width: areas.panel.width.round() as u32,
                height: areas.panel.height.floor() as u32,
            });
        }
        if let Some((call, reading)) = page {
            self.act(PersonAct::Resize { call, reading });
        }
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

    /// The toolbar's newest picture holds the words of `menu`: one not opened yet opens where the person's press was, and
    /// none closes the one that stands.
    fn menu_drawn(&mut self, menu: Option<Menu>) {
        let Some(m) = menu else {
            self.menu = None;
            return;
        };
        if m.number == self.opened_menu || self.confirming.is_some() {
            return;
        }
        let Some(inner) = self.inner else { return };
        self.opened_menu = m.number;
        let window = (
            (inner.width * self.scale).round() as u32,
            (inner.height * self.scale).round() as u32,
        );
        self.menu = Some(menu_surface::Shown::new(
            m,
            self.secondary,
            window,
            self.scale,
        ));
        // The press that opened it is over for the page.
        self.drop_press();
    }

    /// The open menu gone, with the row the person chose of it.
    fn close_menu(&mut self, chosen: Option<Item>) {
        if let Some(m) = self.menu.take() {
            self.act(PersonAct::Menu {
                number: m.menu.number,
                chosen,
            });
        }
    }

    /// The person's input while the menu is open, which nothing beneath it takes; whether the window looks different.
    fn menu_input(&mut self, input: Input) -> bool {
        if matches!(
            input,
            Input::PointerMoved { .. } | Input::PointerLeft { .. }
        ) {
            let _ = self.pointer_input(&input);
        }
        let at = self.pointer.at();
        let m = self.menu.as_mut().expect("asked while a menu is open");
        let outcome = match (input, at) {
            (Input::PointerMoved { .. } | Input::PointerLeft { .. }, at) => m.moved(at),
            (Input::PointerButton { pressed: true, .. }, Some(at)) => m.press(at),
            (Input::PointerButton { pressed: false, .. }, Some(at)) => m.release(at),
            (Input::Key(k), _) if k.pressed => m.key(&k.key),
            _ => Outcome::Open(false),
        };
        match outcome {
            Outcome::Open(changed) => return changed,
            Outcome::Closed => self.close_menu(None),
            Outcome::Chosen(item) => self.close_menu(Some(item)),
        }
        true
    }

    fn wake_zone(&mut self) {
        if self.zone.is_none() {
            self.zone = self.acts.zone.try_recv().ok();
        }
        if let Some(z) = &self.zone {
            z.wake();
        }
    }

    /// The session's waker, taken once the zone has handed it over.
    fn zone_waker(&mut self) -> Option<&Waker> {
        if self.zone.is_none() {
            self.zone = self.acts.zone.try_recv().ok();
        }
        self.zone.as_ref()
    }

    /// Hands `act` to the session and wakes its loop.
    fn act(&mut self, act: PersonAct) {
        self.zone_waker();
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
        if self.menu.is_some() {
            return self.menu_input(input);
        }
        if let Input::PointerButton {
            button: Button::Secondary,
            pressed: true,
            ..
        } = input
        {
            self.secondary = self.pointer.at().unwrap_or(self.secondary);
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
        let viewer = |viewport| Viewer {
            viewport,
            window: display.outer,
            readings: 0,
        };
        self.viewers = Some(Viewers {
            page: viewer(areas.page),
            chrome: viewer(areas.chrome),
            panel: viewer(areas.panel),
        });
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
        self.close_menu(None);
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
        while let Ok((f, menu)) = self.chromes.try_recv() {
            self.chrome = Some(f);
            self.menu_drawn(menu);
            any = true;
        }
        while let Ok((area, cursor)) = self.cursors.try_recv() {
            match area {
                Area::Page => self.page_cursor = cursor,
                Area::Chrome => self.chrome_cursor = cursor,
                Area::Panel => self.panel_cursor = cursor,
                Area::Edge => {
                    unreachable!("the panel's edge is the window's, which says its own cursor")
                }
            }
        }
        while let Ok(f) = self.panel_link.frames.try_recv() {
            self.panel = Some(f);
            any = true;
        }
        while let Ok(c) = self.confirm_link.asks.try_recv() {
            self.confirming = c.map(|c| Shown::new(c, Instant::now()));
            self.close_menu(None);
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
        let arrow = Cursor::Named(CursorIcon::Default);
        if self.dragged.is_some() {
            return Cursor::Named(CursorIcon::ColResize);
        }
        let (Some(at), Some(inner)) = (self.pointer.at(), &self.inner) else {
            return arrow;
        };
        // The window's own surfaces are drawn over the areas.
        if self.confirming.is_some() || self.menu.is_some() {
            return arrow;
        }
        match self.pointer.area(|p| self.area_at(p)) {
            Some(Area::Edge) => Cursor::Named(CursorIcon::ColResize),
            Some(Area::Page) => {
                let band = f64::from(CHROME_HEIGHT) * self.scale;
                let (width, height) = (self.page_width(inner), inner.height);
                let area = (width * self.scale, height * self.scale - band);
                page_cursor::within(&self.page_cursor, (at.0, at.1 - band), area, self.scale)
            }
            Some(Area::Chrome) => self.chrome_cursor.clone(),
            Some(Area::Panel) => self.panel_cursor.clone(),
            None => arrow,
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
            .map(|frame| Layer::whole(frame, chrome))
            .chain(self.page.iter().map(|p| Layer {
                ground: Some(p.canvas),
                ..Layer::whole(&p.frame, page)
            }))
            .chain(
                self.panel
                    .iter()
                    .filter(|_| docked)
                    .map(|frame| Layer::whole(frame, panel)),
            )
            .chain(self.chrome.iter().zip(&self.menu).map(|(frame, m)| Layer {
                frame,
                from: (
                    0,
                    (f64::from(chrome_document::MENU_TOP) * self.scale).round() as u32,
                ),
                at: m.at,
                ground: None,
            }))
            .collect();
        compose(target, width, height, CANVAS, &layers);
        if let Some(m) = &self.menu
            && let Some(k) = m.on
        {
            shade(target, width, m.row(k));
        }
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
    /// whether each of the person's pages lets it unload, then closes the window, or keeps it open on their Cancel. A
    /// session that is held loses it (quit_watch.rs).
    fn closed(&mut self) {
        apiclient_sandbox::platform::raise_close_request();
        let zone = self.zone_waker().cloned();
        self.acts.quit.watch(move || {
            if let Some(z) = &zone {
                z.wake();
            }
        });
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

    #[test]
    fn a_viewer_is_stated_what_changed_and_drew_what_it_was_stated() {
        let r = |width, height| Rect {
            x: 0.0,
            y: 0.0,
            width,
            height,
        };
        let mut display = Display {
            inner: r(800.0, 600.0),
            outer: r(800.0, 600.0),
            monitor: r(1600.0, 900.0),
            work_area: r(1600.0, 900.0),
            scale_factor: 1.5,
            depth: 24,
        };
        let mut v = Viewer {
            viewport: r(401.0, 500.0),
            window: display.outer,
            readings: 0,
        };
        assert_eq!(v.next(&display, r(401.0, 500.0)), None);
        assert_eq!(v.next(&display, r(0.2, 500.0)), None, "no whole pixel");
        let (call, reading) = v.next(&display, r(301.0, 500.0)).expect("narrower");
        assert_eq!(
            (call, &*reading),
            (1, "viewport-size 1 301,500\nwindow-rect 1 0,0,800,600\n")
        );
        display.outer.x = 5.0;
        assert_eq!(v.next(&display, r(301.0, 500.0)).expect("moved").0, 2);
        let frame =
            |w: u32, h: u32| Frame::new(w, h, vec![0; (w * h * 4) as usize]).expect("whole");
        assert!(v.drew(&frame(452, 750), 1.5));
        assert!(!v.drew(&frame(602, 750), 1.5), "the width before");
    }
}
