//! The clipboard of Windows (Win32, "Clipboard Functions"), as Chromium's ui/base/clipboard/clipboard_win.cc uses it.

use std::io;
use std::ptr::{null, null_mut};
use std::time::Duration;

use windows_sys::Win32::Foundation::{GlobalFree, HANDLE, HWND};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_MESSAGE};
use windows_sys::w;

use super::{Contents, Done, MOST, MOST_MARKUP, Selection, Stamp, cf_html};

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

/// "HTML Format", by the name that it has for every program. None where the system has no more numbers.
fn html_format() -> Option<u32> {
    // SAFETY: the name is a constant with a NUL.
    let format = unsafe { RegisterClipboardFormatW(w!("HTML Format")) };
    (format != 0).then_some(format)
}

/// Puts what ends in a NUL there.
fn put<T: Copy>(_open: &Open, format: u32, all: &[T]) -> Result<(), String> {
    // SAFETY: the block has room for all of it, nobody else knows it until SetClipboardData, and whoever has it then frees it.
    unsafe {
        let block = GlobalAlloc(GMEM_MOVEABLE, size_of_val(all));
        if block.is_null() {
            return Err(failed("no memory for the clipboard"));
        }
        let to = GlobalLock(block).cast::<T>();
        assert!(!to.is_null(), "a block just made is locked");
        to.copy_from_nonoverlapping(all.as_ptr(), all.len());
        GlobalUnlock(block);
        if SetClipboardData(format, block as HANDLE).is_null() {
            let why = failed("the clipboard took nothing");
            GlobalFree(block);
            return Err(why);
        }
    }
    Ok(())
}

/// What is there up to a NUL. None where there is nothing in this form, or more than `most` of it.
fn units<T: Copy + Default + PartialEq>(_open: &Open, format: u32, most: usize) -> Option<Vec<T>> {
    // SAFETY: the clipboard keeps the block while it is open, and it is read within the size that the system says. Each pattern of bits is a T,
    // which is a byte or a unit of UTF-16.
    unsafe {
        let block = GetClipboardData(format);
        if block.is_null() {
            return None;
        }
        let count = GlobalSize(block) / size_of::<T>();
        let from = GlobalLock(block).cast::<T>();
        if from.is_null() {
            return None;
        }
        let all = std::slice::from_raw_parts(from, count.min(most + 1));
        let end = all.iter().position(|unit| *unit == T::default());
        let is_whole = end.is_some() || count <= most;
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
    if on != Selection::Clipboard {
        return Err("there is no such clipboard".to_owned());
    }
    let owner = Owner::new()?;
    let open = Open::by(owner.0)?;
    // SAFETY: this thread has it open.
    if unsafe { EmptyClipboard() } == 0 {
        return Err(failed("the clipboard was not emptied"));
    }
    if let Some(text) = contents.text {
        let units = with_line_ends(&text);
        let units: Vec<u16> = units.encode_utf16().chain([0]).collect();
        put(&open, CF_UNICODETEXT, &units)?;
    }
    // The text is there without it too.
    if let Some((html, format)) = contents.html.zip(html_format()) {
        let mut bytes = cf_html::write(&html.text);
        bytes.push(0);
        put(&open, format, &bytes)?;
    }
    Ok(())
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
            // A unit is a byte of UTF-8 at least.
            let text = units(&open, CF_UNICODETEXT, MOST);
            let text = text.map(|units: Vec<u16>| String::from_utf16_lossy(&units));
            contents.text = text.filter(|text| text.len() <= MOST);
            let html = html_format().and_then(|format| units::<u8>(&open, format, MOST_MARKUP));
            let html = html.and_then(|bytes| cf_html::read(&bytes));
            contents.html = html.filter(|html| html.text.len() <= MOST_MARKUP);
        }
        done(contents);
    };
    let thread = std::thread::Builder::new().name("clipboard".to_owned());
    thread.spawn(found).expect("a thread");
}
