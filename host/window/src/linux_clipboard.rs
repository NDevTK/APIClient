//! The clipboard of a Linux session: Wayland's where the windows are its, which X11's programs reach through the compositor, and X11's else.

use winit::event_loop::OwnedDisplayHandle;

use super::wayland_selection::{self as wayland, link};
use super::x11_selection as x11;
use super::{Contents, Done, Selection, Stamp};

/// The windows are on this display from now on.
pub fn follow(display: OwnedDisplayHandle) {
    wayland::follow(display);
}

pub fn write(on: Selection, contents: Contents) -> Result<(), String> {
    match link() {
        Some(link) => link.write(on, contents),
        None => x11::write(on, contents),
    }
}

pub fn stamp(on: Selection) -> Option<u64> {
    match link() {
        Some(link) => link.stamp(),
        None => x11::stamp(on),
    }
}

pub fn read(on: Selection, of: Stamp, done: Done) {
    match link() {
        Some(link) => link.read(on, of, done),
        None => x11::read(on, of, done),
    }
}
