//! The zone's UI: the state of the host's window, kept on the window's event loop thread. The session runs
//! on the zone's own thread and hands this side each frame of the person's world as a checked `Frame`; this
//! side composites the frames into the window and routes the person's input. It holds no page bytes and
//! decodes nothing: a frame is pixels a sandboxed process painted, checked for shape.

use std::sync::mpsc::Receiver;

use apiclient_compositor::{Frame, Layer, compose, split};
use apiclient_window::{Input, Shell};

/// The window's inner size before the person resizes it: the top-level traversable's viewport
/// (engine/host/browser/core/frame/viewport.c's VIEWPORT_TOP_WIDTH and VIEWPORT_TOP_HEIGHT).
pub const PAGE_WIDTH: u32 = 1280;
pub const PAGE_HEIGHT: u32 = 720;

/// CSS Color 4's `white`, the canvas a page's transparent pixels show.
const CANVAS: u32 = 0x00ff_ffff;

pub struct Ui {
    pages: Receiver<Frame>,
    /// The person's world as it was last painted; kept until a newer frame arrives.
    page: Option<Frame>,
}

impl Ui {
    pub fn new(pages: Receiver<Frame>) -> Ui {
        Ui { pages, page: None }
    }
}

impl Shell for Ui {
    fn input(&mut self, _: Input) {}

    fn woken(&mut self) -> bool {
        let mut any = false;
        while let Ok(f) = self.pages.try_recv() {
            self.page = Some(f);
            any = true;
        }
        any
    }

    fn paint(&mut self, target: &mut [u32], width: u32, height: u32) {
        let (_, page) = split(width, height, 0);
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
