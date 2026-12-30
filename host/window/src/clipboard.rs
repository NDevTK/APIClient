//! The system's clipboard and, on X11, its primary selection: what the person's copy puts on one, and what is read for their paste. What
//! another program put there is untrusted bytes, so a read checks each form's length and encoding and answers what holds, or nothing.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

/// Which of the system's holders.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Selection {
    /// What a copy puts there and a paste reads.
    Clipboard,
    /// The text selected last on X11 and Wayland, which a middle click pastes. Other systems have none.
    Primary,
}

/// One thing in each form that who put it there gave. A new form is a member.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Contents {
    pub text: Option<String>,
    pub html: Option<Markup>,
    pub picture: Option<Picture>,
    /// What Chromium's browsers have of the types of a site's own, all of them in one form, which nobody but a renderer reads.
    pub custom: Option<Vec<u8>>,
}

/// A picture: what is read is a file as the program that put it there made it, which nobody but a renderer reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picture {
    /// A PNG where it is written, and that or a BMP where it is read.
    pub file: Vec<u8>,
    /// Its size and its pixels, multiplied by their alpha, where it is written on a system that `HAS_BITMAPS`.
    pub bitmap: Option<([u32; 2], Vec<[u8; 4]>)>,
}

/// Whether the system's programs ask for a picture as a bitmap, and not as a file alone.
pub const HAS_BITMAPS: bool = cfg!(windows);

/// Markup as the program that put it there wrote it: nobody but a renderer reads what is in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Markup {
    pub text: String,
    /// From which unit of UTF-16 to which it was copied, with what is around that for its looks. None for all of it.
    pub part: Option<[u32; 2]>,
}

impl Contents {
    pub fn of_text(text: impl Into<String>) -> Contents {
        Contents {
            text: Some(text.into()),
            ..Contents::default()
        }
    }
}

/// The most bytes of UTF-8 that a text written or read here has, and that markup has.
pub const MOST: usize = 1 << 20;
pub const MOST_MARKUP: usize = 1 << 22;
/// The most bytes that the file of a picture has which is read here.
pub const MOST_PICTURE: usize = 1 << 27;
/// The most bytes of the types of a site's own.
pub const MOST_CUSTOM: usize = 1 << 23;

/// Which contents a holder had as this was made. None where the system does not say.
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
    let longest = |of: Option<usize>, most| of.is_some_and(|length| length > most);
    let html = contents.html.as_ref().map(|html| html.text.len());
    if longest(contents.text.as_ref().map(String::len), MOST) || longest(html, MOST_MARKUP) {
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

/// Markup of any program, as Chrome reads it from UTF-8, or by the mark of UTF-16 at its beginning, which older programs write.
#[cfg(target_os = "linux")]
pub(crate) fn markup(bytes: &[u8]) -> String {
    let text = match bytes {
        [0xFF, 0xFE, units @ ..] => {
            let units = units.as_chunks().0.iter().map(|of| u16::from_le_bytes(*of));
            String::from_utf16_lossy(&units.collect::<Vec<_>>())
        }
        _ => String::from_utf8_lossy(bytes).into_owned(),
    };
    text.trim_end_matches('\0').to_owned()
}

/// Who takes what is read.
type Done = Box<dyn FnOnce(Contents) + Send>;

#[cfg(any(windows, test))]
#[path = "cf_html.rs"]
mod cf_html;

#[cfg(any(windows, test))]
#[path = "dib.rs"]
mod dib;

#[cfg(target_os = "linux")]
#[path = "linux_clipboard.rs"]
mod system;

#[cfg(target_os = "linux")]
#[path = "wayland_selection.rs"]
mod wayland_selection;

#[cfg(target_os = "linux")]
#[path = "x11_selection.rs"]
mod x11_selection;

/// See `linux_clipboard::follow`.
#[cfg(target_os = "linux")]
pub(crate) use system::{follow, link as wayland_link};

#[cfg(target_os = "macos")]
#[path = "macos_pasteboard.rs"]
mod system;

#[cfg(windows)]
#[path = "windows_clipboard.rs"]
mod system;

#[cfg(windows)]
pub(crate) use system::{Blocks, block, contents, forms, units};
