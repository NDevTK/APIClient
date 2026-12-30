//! The clipboard of a Linux session: Wayland's where the windows are its, which X11's programs reach through the compositor, and X11's else.

use wayland_client::Connection;

use super::wayland_selection as wayland;
pub use super::wayland_selection::link;
use super::x11_selection as x11;
use super::{Contents, Done, Selection, Stamp};
use crate::drag_over::Tells;

/// The windows have this connection to a Wayland compositor.
pub fn follow(connection: Connection, tells: Tells) {
    wayland::follow(connection, tells);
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
