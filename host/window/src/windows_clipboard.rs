//! The clipboard of Windows (Win32, "Clipboard Functions"), as Chromium's ui/base/clipboard/clipboard_win.cc uses it.

use std::io;
use std::ptr::{null, null_mut};
use std::time::Duration;

use windows_sys::Win32::Foundation::{GlobalFree, HANDLE, HWND};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard,
    SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_MESSAGE};
use windows_sys::w;

use super::{Contents, Done, MOST, Selection, Stamp};

/// winuser.h's.
const CF_UNICODETEXT: u32 = 13;

/// ScopedClipboard::Acquire's kMaxAttemptsToOpenClipboard, with its pause between two: another program may hold it for a moment.
const ATTEMPTS: u32 = 5;
const PAUSE: Duration = Duration::from_millis(5);

fn failed(what: &str) -> String {
    format!("{what}: {}", io::Error::last_os_error())
}

/// The clipboard while this process has it open.
struct Open;

impl Open {
    fn by(window: HWND) -> Result<Open, String> {
        for at in 0..ATTEMPTS {
            if at > 0 {
                std::thread::sleep(PAUSE);
            }
            // SAFETY: the window is this thread's, or none.
            if unsafe { OpenClipboard(window) } != 0 {
                return Ok(Open);
            }
        }
        Err(failed("another program holds the clipboard"))
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: this thread opened it.
        unsafe { CloseClipboard() };
    }
}

/// A window that no one sees, for the time of a write: what is put on a clipboard that was emptied by no window is refused.
struct Owner(HWND);

impl Owner {
    fn new() -> Result<Owner, String> {
        // SAFETY: STATIC is a class of the system's, and a window below HWND_MESSAGE takes no other argument.
        let window = unsafe {
            CreateWindowExW(
                0,
                w!("STATIC"),
                null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                null_mut(),
                null(),
            )
        };
        match window.is_null() {
            true => Err(failed("no window for the clipboard")),
            false => Ok(Owner(window)),
        }
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        // SAFETY: this thread made it. What it put on the clipboard is the system's and stays.
        unsafe { DestroyWindow(self.0) };
    }
}

/// Puts units with a NUL behind them there.
fn put(_open: &Open, format: u32, units: &[u16]) -> Result<(), String> {
    let count = units.len() + 1;
    // SAFETY: the block has room for all units and the NUL, nobody else knows it until SetClipboardData, and whoever has it then frees it.
    unsafe {
        let block = GlobalAlloc(GMEM_MOVEABLE, count * size_of::<u16>());
        if block.is_null() {
            return Err(failed("no memory for the clipboard"));
        }
        let to = GlobalLock(block).cast::<u16>();
        assert!(!to.is_null(), "a block just made is locked");
        to.copy_from_nonoverlapping(units.as_ptr(), units.len());
        to.add(units.len()).write(0);
        GlobalUnlock(block);
        if SetClipboardData(format, block as HANDLE).is_null() {
            let why = failed("the clipboard took nothing");
            GlobalFree(block);
            return Err(why);
        }
    }
    Ok(())
}

/// The units there up to a NUL. None where there are none in this form, or more than any text that is taken has.
fn units(_open: &Open, format: u32) -> Option<Vec<u16>> {
    // SAFETY: the clipboard keeps the block while it is open, and it is read within the size that the system says.
    unsafe {
        let block = GetClipboardData(format);
        if block.is_null() {
            return None;
        }
        let count = GlobalSize(block) / size_of::<u16>();
        let from = GlobalLock(block).cast::<u16>();
        if from.is_null() {
            return None;
        }
        // A unit is a byte of UTF-8 at least.
        let all = std::slice::from_raw_parts(from, count.min(MOST + 1));
        let end = all.iter().position(|unit| *unit == 0);
        let is_whole = end.is_some() || count <= MOST;
        let found = is_whole.then(|| all[..end.unwrap_or(count)].to_vec());
        GlobalUnlock(block);
        found
    }
}

/// Blink's ReplaceNewlinesWithWindowsStyleNewlines, which SystemClipboard::WritePlainText asks for here.
fn with_line_ends(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\n', "\r\n")
}

pub fn write(on: Selection, contents: Contents) -> Result<(), String> {
    let (Selection::Clipboard, Some(text)) = (on, contents.text) else {
        return Err("there is no such clipboard".to_owned());
    };
    let text: Vec<u16> = with_line_ends(&text).encode_utf16().collect();
    let owner = Owner::new()?;
    let open = Open::by(owner.0)?;
    // SAFETY: this thread has it open.
    if unsafe { EmptyClipboard() } == 0 {
        return Err(failed("the clipboard was not emptied"));
    }
    put(&open, CF_UNICODETEXT, &text)
}

/// The system's own count of changes, or none where this process may not have it.
pub fn stamp(on: Selection) -> Option<u64> {
    // SAFETY: it takes nothing.
    let count = unsafe { GetClipboardSequenceNumber() };
    (on == Selection::Clipboard && count != 0).then(|| count.into())
}

/// Who holds it may make a form only as it is asked for, in its own time, which counts as a change too.
pub fn read(on: Selection, of: Stamp, done: Done) {
    let found = move || {
        let mut contents = Contents::default();
        if on == Selection::Clipboard
            && let Ok(open) = Open::by(null_mut())
            // Nobody changes it while it is open here.
            && of.stands(Stamp(stamp(on)))
        {
            let text = units(&open, CF_UNICODETEXT);
            let text = text.map(|units| String::from_utf16_lossy(&units));
            contents.text = text.filter(|text| text.len() <= MOST);
        }
        done(contents);
    };
    let thread = std::thread::Builder::new().name("clipboard".to_owned());
    thread.spawn(found).expect("a thread");
}
