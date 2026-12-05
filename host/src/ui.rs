//! The zone's UI: the state of the host's window, kept on the window's event loop thread. The session runs
//! on the zone's own thread and hands this side each frame of the person's world as a checked `Frame`; this
//! side composites the frames into the window and routes the person's input. It holds no page bytes and
//! decodes nothing: a frame is pixels a sandboxed process painted, checked for shape.

use std::sync::mpsc::{Receiver, Sender};

use apiclient_compositor::{Frame, Layer, compose, split};
use apiclient_window::{Display, Input, Rect, Shell};

use crate::environment;

/// The height of the chrome's band across the window's top, in logical pixels; the page's area is below it.
const CHROME_HEIGHT: u32 = 0;

/// CSS Color 4's `white`, the canvas a page's transparent pixels show.
const CANVAS: u32 = 0x00ff_ffff;

pub struct Ui {
    pages: Receiver<Frame>,
    /// Where the person's environment goes once the window has opened: the zone, which states it to every
    /// instance before the first starts.
    environment: Option<Sender<String>>,
    /// The person's world as it was last painted; kept until a newer frame arrives.
    page: Option<Frame>,
    /// Window pixels per logical pixel, as the window opened.
    scale: f64,
}

impl Ui {
    pub fn new(pages: Receiver<Frame>, environment: Sender<String>) -> Ui {
        Ui {
            pages,
            environment: Some(environment),
            page: None,
            scale: 1.0,
        }
    }
}

impl Shell for Ui {
    fn input(&mut self, _: Input) {}

    /// The page's area is the window's inner area below the chrome's band: the top-level traversable's
    /// viewport. Named residual: not covered, a resize after open, which CSSOM View §13.1's resize steps would
    /// observe; the next diff states the new size to the person's instance at its next rendering opportunity;
    /// its absence shows as a page laid out for the size the window opened at.
    fn opened(&mut self, display: Display) {
        self.scale = display.scale_factor;
        let band = f64::from(CHROME_HEIGHT);
        let viewport = Rect {
            x: display.inner.x,
            y: display.inner.y + band,
            width: display.inner.width,
            height: display.inner.height - band,
        };
        let to = self
            .environment
            .take()
            .expect("the window opens once, so its environment is stated once");
        // The zone waits for this before its first instance; a zone that has ended takes nothing.
        let _ = to.send(environment::lines(&display, viewport));
    }

    fn woken(&mut self) -> bool {
        let mut any = false;
        while let Ok(f) = self.pages.try_recv() {
            self.page = Some(f);
            any = true;
        }
        any
    }

    fn paint(&mut self, target: &mut [u32], width: u32, height: u32) {
        let band = (f64::from(CHROME_HEIGHT) * self.scale).round() as u32;
        let (_, page) = split(width, height, band);
        let layers: Vec<Layer<'_>> = self
            .page
            .iter()
            .map(|frame| Layer { frame, at: page })
            .collect();
        compose(target, width, height, CANVAS, &layers);
    }

    /// The person's close is their stop: the session writes its frontier down and prints its result.
    fn closed(&mut self) {
        apiclient_sandbox::platform::raise_stop();
    }
}
