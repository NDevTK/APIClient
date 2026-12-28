//! The system's clipboard and, on X11, its primary selection: what the person's copy puts on one, and what is read for their paste. What
//! another program put there is untrusted bytes, so a read checks each form's length and encoding and answers what holds, or nothing.
//!
//! Residual. Not covered: a Wayland session with no X server. The next diff builds: wl_data_device's selection. Absence shows as: a
//! copy that says that no X server is there, and a paste that enters nothing.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

/// Which of the system's holders.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Selection {
    /// What a copy puts there and a paste reads.
    Clipboard,
    /// X11's text selected last, which a middle click pastes. Other systems have none.
    Primary,
}

/// One thing in each form that who put it there gave. A new form is a member.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Contents {
    pub text: Option<String>,
}

impl Contents {
    pub fn of_text(text: impl Into<String>) -> Contents {
        Contents {
            text: Some(text.into()),
        }
    }
}

/// The most bytes of UTF-8 that a form written or read here has.
pub const MOST: usize = 1 << 20;

/// Which contents a holder has: another number each time that somebody puts something there. None where the system does not say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stamp(Option<u64>);

impl Stamp {
    /// Whether what is there now may still be what this one was of.
    pub(crate) fn stands(self, now: Stamp) -> bool {
        self.0.is_none() || self == now
    }
}

/// What a window with no screen has in the system's place, whose clipboard is a person's, and how often something was put there.
#[derive(Default)]
struct Own(HashMap<Selection, Contents>, u64);

static OWN: Mutex<Option<Own>> = Mutex::new(None);

/// From now on this process has a clipboard of its own, or the system's again.
pub(crate) fn is_apart(is_apart: bool) {
    let mut own = OWN.lock().unwrap_or_else(PoisonError::into_inner);
    *own = is_apart.then(Own::default);
}

/// Has `on` hold this and nothing else, or says why it could not; what was there stays then.
pub fn write(on: Selection, contents: Contents) -> Result<(), String> {
    if contents.text.as_ref().is_some_and(|text| text.len() > MOST) {
        return Err("the text is too long".to_owned());
    }
    let mut own = OWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(own) = &mut *own {
        own.0.insert(on, contents);
        own.1 += 1;
        return Ok(());
    }
    drop(own);
    system::write(on, contents)
}

/// Which contents `on` has now, for a `read` that may come later.
pub fn stamp(on: Selection) -> Stamp {
    let own = OWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(own) = &*own {
        return Stamp(Some(own.1));
    }
    drop(own);
    Stamp(system::stamp(on))
}

/// Hands `done` what is on `on`, with the forms that can be read, on a thread of the clipboard's own: the program that holds it answers in
/// its own time. Nothing where somebody put something else there since `of`.
pub fn read(on: Selection, of: Stamp, done: impl FnOnce(Contents) + Send + 'static) {
    let own = OWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(own) = &*own {
        let found = own.0.get(&on).filter(|_| of.stands(Stamp(Some(own.1))));
        return done(found.cloned().unwrap_or_default());
    }
    drop(own);
    system::read(on, of, Box::new(done));
}

/// Who takes what is read.
type Done = Box<dyn FnOnce(Contents) + Send>;

#[cfg(target_os = "linux")]
#[path = "x11_selection.rs"]
mod system;

#[cfg(target_os = "macos")]
#[path = "macos_pasteboard.rs"]
mod system;

#[cfg(windows)]
#[path = "windows_clipboard.rs"]
mod system;
