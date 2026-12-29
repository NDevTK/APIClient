//! The connection that winit's windows have to a Wayland compositor. What winit does not ask for goes over it too, each on a queue and a thread of
//! its own: the selections (wayland_selection.rs), and the rim of a window that the compositor does not frame (wayland_rim.rs).

use wayland_client::Connection;
use wayland_client::backend::Backend;
use winit::event_loop::OwnedDisplayHandle;
use winit::raw_window_handle::{
    HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
};
use winit::window::Window;

use crate::files_over::Said;

/// Tells the loop of the windows what is dragged over them.
pub type Tells = Box<dyn Fn(Said) + Send + Sync>;

/// The surface of a window by its address, as `Said` has it.
pub fn surface(window: &Window) -> Option<usize> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Wayland(of) => Some(of.surface.as_ptr() as usize),
        _ => None,
    }
}

/// Listens on the connection of this display, if a Wayland compositor has it. No window is there yet.
pub fn follow(display: OwnedDisplayHandle, tells: Tells) {
    let raw = display.display_handle().map(|handle| handle.as_raw());
    let Ok(RawDisplayHandle::Wayland(raw)) = raw else {
        return;
    };
    // The threads that read from it end with the process.
    std::mem::forget(display);
    // SAFETY: the display is winit's, and lives as long as the handle to it, which is never dropped.
    let backend = unsafe { Backend::from_foreign_display(raw.display.as_ptr().cast()) };
    let connection = Connection::from_backend(backend);
    crate::clipboard::follow(connection.clone(), tells);
    crate::wayland_rim::follow(&connection);
}
