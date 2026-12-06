//! The zone's UI: the state of the host's window, kept on the window's event loop thread. The session runs
//! on the zone's own thread and hands this side each frame of the person's world as a checked `Frame`, the
//! chrome thread each frame of the chrome, and the panel thread each frame of the solver panel (chrome.rs); this
//! side composites the chrome's band above the page's area and, while the zone docks it, the panel at that
//! area's right, and routes the person's input to the session as the person's acts. It holds no page bytes and
//! decodes nothing: a frame is pixels a sandboxed process painted, checked for shape.

use std::sync::mpsc::{Receiver, Sender};

use apiclient_compositor::{Frame, Layer, compose, split};
use apiclient_sandbox::pump::Waker;
use apiclient_window::{Button, Display, Input, Rect, Shell};

use crate::chrome::ChromeInput;
use crate::chrome_document::ChromeState;
use crate::panel_document::{self, Panel};
use crate::{chrome_document, environment};

/// The height of the chrome's band across the window's top, in logical pixels; the page's area is below it.
const CHROME_HEIGHT: u32 = chrome_document::HEIGHT;

/// CSS Color 4's `white`, the canvas a page's transparent pixels show.
const CANVAS: u32 = 0x00ff_ffff;

/// An act the person performed in the page's area, which the session hands the instance presenting the
/// person's world. Points are in CSS pixels: `client` from the viewport's origin, `screen` in the coordinate
/// space the platform places monitors in, as CSSOM View's MouseEvent members report them.
#[derive(Clone, Debug, PartialEq)]
pub enum PersonAct {
    /// A primary-button click: pressed and released over the page's area.
    Click {
        client: (f64, f64),
        screen: (f64, f64),
    },
    /// Text the person typed, as the platform's input method composed it.
    Text(String),
    /// A key with no text pressed, by its UI Events `KeyboardEvent.key` value.
    Key(String),
}

/// The zone's end of the window: where its acts arrive, and the waker the zone hands back so the window's
/// thread can wake the session's loop after handing it an act.
pub struct ActLink {
    pub acts: Sender<PersonAct>,
    pub zone: Receiver<Waker>,
}

/// The person's environment as the window opened (environment.rs's lines): the page's, whose viewport is the
/// page's area, the chrome's, whose viewport is the chrome's band, and the panel's, whose viewport is the area
/// the panel docks in, with the number of row slots its height holds.
pub struct Environments {
    pub page: String,
    pub chrome: String,
    pub panel: String,
    pub panel_slots: usize,
}

/// The window's end of the solver panel: its frames, the zone's word on whether it is docked, and where the
/// person's clicks on it go.
pub struct PanelLink {
    pub frames: Receiver<Frame>,
    pub docked: Receiver<bool>,
    pub acts: Sender<ChromeInput<Panel>>,
}

pub struct Ui {
    /// The person's world's frames, or None while it has none to show (a crashed tab).
    pages: Receiver<Option<Frame>>,
    chromes: Receiver<Frame>,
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
    /// The panel's width in logical pixels, as the window opened.
    panel_width: f64,
    /// The session's waker, once the zone has handed it over.
    zone: Option<Waker>,
    /// The person's world and the chrome as each was last painted; kept until a newer frame arrives.
    page: Option<Frame>,
    chrome: Option<Frame>,
    /// Window pixels per logical pixel, as the window opened.
    scale: f64,
    /// The window's inner area, in logical pixels, as the window opened.
    inner: Option<Rect>,
    /// The pointer's last position, in window pixels, and where the primary button went down, if it is down.
    pointer: Option<(f64, f64)>,
    pressed: Option<(f64, f64)>,
}

impl Ui {
    pub fn new(
        pages: Receiver<Option<Frame>>,
        chromes: Receiver<Frame>,
        environment: Sender<Environments>,
        acts: ActLink,
        chrome_acts: Sender<ChromeInput<ChromeState>>,
        panel_link: PanelLink,
    ) -> Ui {
        Ui {
            pages,
            chromes,
            environment: Some(environment),
            acts,
            chrome_acts,
            panel_link,
            docked: false,
            panel: None,
            panel_width: 0.0,
            zone: None,
            page: None,
            chrome: None,
            scale: 1.0,
            inner: None,
            pointer: None,
            pressed: None,
        }
    }

    /// The width of the page's area in logical pixels: the window's, less the panel's while it is docked.
    fn page_width(&self, inner: &Rect) -> f64 {
        inner.width - if self.docked { self.panel_width } else { 0.0 }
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

    /// The window pixel (x, y) as a point of the chrome's viewport, in CSS pixels, when it lies over the chrome's
    /// band.
    fn chrome_point(&self, (x, y): (f64, f64)) -> Option<(f64, f64)> {
        let inner = self.inner?;
        let (cx, cy) = (x / self.scale, y / self.scale);
        (cx >= 0.0 && cy >= 0.0 && cx < inner.width && cy < f64::from(CHROME_HEIGHT))
            .then_some((cx, cy))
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
    /// A primary press and release over the page's area is a click at the release's point, the press and the
    /// release being one act (core/input/mouse_event_manager.c's residual: press and release as two tasks); over
    /// the chrome's band it is the chrome's. Typed text and keys go to the session, which owns the omnibox's edit.
    fn input(&mut self, input: Input) {
        match input {
            Input::PointerMoved { x, y } => self.pointer = Some((x, y)),
            Input::PointerLeft => {
                self.pointer = None;
                self.pressed = None;
            }
            Input::PointerButton {
                button: Button::Primary,
                pressed: true,
                ..
            } => {
                self.pressed = self.pointer.filter(|&p| {
                    self.page_point(p).is_some()
                        || self.chrome_point(p).is_some()
                        || self.panel_point(p).is_some()
                })
            }
            Input::PointerButton {
                button: Button::Primary,
                pressed: false,
                modifiers,
            } => {
                let (Some(down), Some(at)) = (self.pressed.take(), self.pointer) else {
                    return;
                };
                let Some(inner) = self.inner else { return };
                if let (Some(_), Some(client)) = (self.chrome_point(down), self.chrome_point(at)) {
                    // A chrome thread that has ended takes nothing.
                    let _ = self.chrome_acts.send(ChromeInput::Click {
                        client,
                        screen: (inner.x + client.0, inner.y + client.1),
                        modifiers,
                    });
                    return;
                }
                if let (Some(_), Some(client)) = (self.panel_point(down), self.panel_point(at)) {
                    let left = self.page_width(&inner);
                    let band = f64::from(CHROME_HEIGHT);
                    // A panel thread that has ended takes nothing.
                    let _ = self.panel_link.acts.send(ChromeInput::Click {
                        client,
                        screen: (inner.x + left + client.0, inner.y + band + client.1),
                        modifiers,
                    });
                    return;
                }
                let (Some(_), Some(client)) = (self.page_point(down), self.page_point(at)) else {
                    return;
                };
                let band = f64::from(CHROME_HEIGHT);
                self.act(PersonAct::Click {
                    client,
                    screen: (inner.x + client.0, inner.y + band + client.1),
                });
            }
            Input::Text(t) => self.act(PersonAct::Text(t)),
            Input::Key { key, pressed: true } => self.act(PersonAct::Key(key)),
            Input::PointerButton { .. } | Input::Key { .. } => {}
        }
    }

    /// The page's area is the window's inner area below the chrome's band: the top-level traversable's
    /// viewport. Named residual: not covered, a resize after open, and the panel docking, which narrows the
    /// page's area, both of which CSSOM View §13.1's resize steps would observe; the next diff states the new
    /// size to the person's instance at its next rendering opportunity; its absence shows as a page laid out for
    /// the size the window opened at, its right part under the docked panel. The panel's area is the page's
    /// area's right part, at most half the window's width.
    fn opened(&mut self, display: Display) {
        self.scale = display.scale_factor;
        self.inner = Some(display.inner);
        let band = f64::from(CHROME_HEIGHT);
        let viewport = Rect {
            x: display.inner.x,
            y: display.inner.y + band,
            width: display.inner.width,
            height: display.inner.height - band,
        };
        let chrome = Rect {
            height: band,
            ..display.inner
        };
        self.panel_width = f64::from(panel_document::WIDTH)
            .min((display.inner.width / 2.0).floor())
            .max(1.0);
        let panel = Rect {
            x: display.inner.x + display.inner.width - self.panel_width,
            width: self.panel_width,
            ..viewport
        };
        let to = self
            .environment
            .take()
            .expect("the window opens once, so its environment is stated once");
        // The zone waits for this before its first instance; a zone that has ended takes nothing.
        let _ = to.send(Environments {
            page: environment::lines(&display, viewport),
            chrome: environment::lines(&display, chrome),
            panel: environment::lines(&display, panel),
            panel_slots: panel_document::slots(viewport.height.floor() as u32),
        });
    }

    fn woken(&mut self) -> bool {
        let mut any = false;
        while let Ok(f) = self.pages.try_recv() {
            self.page = f;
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
        while let Ok(d) = self.panel_link.docked.try_recv() {
            self.docked = d;
            // A press that began on an area the layout has since moved lands nowhere.
            self.pressed = None;
            any = true;
        }
        any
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
    }

    /// The person's close is their stop: the session writes its frontier down and prints its result.
    fn closed(&mut self) {
        apiclient_sandbox::platform::raise_stop();
    }
}
