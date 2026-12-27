//! The system's clipboard and, on X11, its primary selection: a text put on one by the person's copy, and read for their
//! paste. What another program put there is untrusted bytes, so a read answers text alone, of at most MAX_TEXT bytes, or
//! nothing.
//!
//! Named residual. Not covered: Windows, macOS, and a Wayland session with no X server. Next diff builds: SetClipboardData
//! and GetClipboardData, NSPasteboard, and wl_data_device's selection here. Absence shows as: a detail with no Copy buttons,
//! or one saying why the text was not copied, and a paste that enters nothing.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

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

/// What a window with no screen has in the system's place, whose clipboard is a person's.
static OWN: OnceLock<Mutex<HashMap<Selection, String>>> = OnceLock::new();

/// From now on this process has a clipboard of its own.
pub(crate) fn is_apart() {
    OWN.get_or_init(Mutex::default);
}

/// Whether this build can put a text on the clipboard.
pub const AVAILABLE: bool = cfg!(target_os = "linux");

/// Puts `text` on `on`, or says why it could not; what was there stays then.
pub fn write_text(on: Selection, text: &str) -> Result<(), String> {
    if text.len() > MAX_TEXT {
        return Err("the text is too long".to_owned());
    }
    if let Some(own) = OWN.get() {
        own.lock()
            .expect("no one panicked")
            .insert(on, text.to_owned());
        return Ok(());
    }
    system::write_text(on, text)
}

/// Hands `done` the text on `on`, or None where it holds no text this can read, on a thread of the clipboard's own: the
/// program that holds it answers in its own time.
pub fn read_text(on: Selection, done: impl FnOnce(Option<String>) + Send + 'static) {
    if let Some(own) = OWN.get() {
        let text = own.lock().expect("no one panicked").get(&on).cloned();
        return done(text);
    }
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
