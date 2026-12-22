//! The system's clipboard and, on X11, its primary selection: a text put on one by the person's copy, and read for their
//! paste. What another program put there is untrusted bytes, so a read answers text alone, of at most MAX_TEXT bytes, or
//! nothing.
//!
//! Named residual. Not covered: Windows, macOS, and a Wayland session with no X server. Next diff builds: SetClipboardData
//! and GetClipboardData, NSPasteboard, and wl_data_device's selection here. Absence shows as: a detail with no Copy buttons,
//! or one saying why the text was not copied, and a paste that enters nothing.

/// Which of the system's holders of a person's text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Selection {
    /// What a copy puts there and a paste reads.
    Clipboard,
    /// X11's text selected last, which a middle click pastes. Other systems have none.
    Primary,
}

/// The most bytes of UTF-8 a text written or read here holds.
pub const MAX_TEXT: usize = 1 << 20;

/// Whether this build can put a text on the clipboard.
pub const AVAILABLE: bool = cfg!(target_os = "linux");

/// Puts `text` on `on`, or says why it could not; what was there stays then.
pub fn write_text(on: Selection, text: &str) -> Result<(), String> {
    if text.len() > MAX_TEXT {
        return Err("the text is too long".to_owned());
    }
    system::write_text(on, text)
}

/// Hands `done` the text on `on`, or None where it holds no text this can read, on a thread of the clipboard's own: the
/// program that holds it answers in its own time.
pub fn read_text(on: Selection, done: impl FnOnce(Option<String>) + Send + 'static) {
    system::read_text(on, Box::new(done));
}

/// Who takes a text read.
type Done = Box<dyn FnOnce(Option<String>) + Send>;

#[cfg(target_os = "linux")]
#[path = "x11_selection.rs"]
mod system;

#[cfg(not(target_os = "linux"))]
mod system {
    use super::{Done, Selection};

    pub fn write_text(_: Selection, _: &str) -> Result<(), String> {
        Err("this system's clipboard is not built".to_owned())
    }

    pub fn read_text(_: Selection, done: Done) {
        done(None);
    }
}
