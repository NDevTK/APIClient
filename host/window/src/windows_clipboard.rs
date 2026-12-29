//! The clipboard of Windows (Win32, "Clipboard Functions"), as Chromium's ui/base/clipboard/clipboard_win.cc uses it.

use std::io;
use std::ptr::{null, null_mut};
use std::time::Duration;

use windows_sys::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_MESSAGE};
use windows_sys::w;

use super::{
    Contents, Done, MOST, MOST_CUSTOM, MOST_MARKUP, MOST_PICTURE, Picture, Selection, Stamp,
    cf_html, dib,
};

/// winuser.h's.
const CF_UNICODETEXT: u32 = 13;
const CF_DIB: u32 = 8;
const CF_DIBV5: u32 = 17;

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

/// "HTML Format" and "PNG", by the names that they have for every program. None where the system has no more numbers.
fn html_format() -> Option<u32> {
    // SAFETY: the name is a constant with a NUL.
    let format = unsafe { RegisterClipboardFormatW(w!("HTML Format")) };
    (format != 0).then_some(format)
}

/// Of all Chromium's browsers.
fn custom_format() -> Option<u32> {
    // SAFETY: as above.
    let format = unsafe { RegisterClipboardFormatW(w!("Chromium Web Custom MIME Data Format")) };
    (format != 0).then_some(format)
}

fn png_format() -> Option<u32> {
    // SAFETY: as above.
    let format = unsafe { RegisterClipboardFormatW(w!("PNG")) };
    (format != 0).then_some(format)
}

/// A block of memory with this in it, which is the caller's to free.
pub fn block(all: &[u8]) -> Result<HGLOBAL, String> {
    // SAFETY: the block has room for all of it, and nobody else knows it yet.
    unsafe {
        let block = GlobalAlloc(GMEM_MOVEABLE, all.len());
        if block.is_null() {
            return Err(failed("no memory for the clipboard"));
        }
        let to = GlobalLock(block).cast::<u8>();
        assert!(!to.is_null(), "a block just made is locked");
        to.copy_from_nonoverlapping(all.as_ptr(), all.len());
        GlobalUnlock(block);
        Ok(block)
    }
}

/// Puts this there, which ends in a NUL where it is a text.
fn put(_open: &Open, format: u32, all: &[u8]) -> Result<(), String> {
    let block = block(all)?;
    // SAFETY: the block is this one's until SetClipboardData took it.
    unsafe {
        if SetClipboardData(format, block as HANDLE).is_null() {
            let why = failed("the clipboard took nothing");
            GlobalFree(block);
            return Err(why);
        }
    }
    Ok(())
}

/// What has its forms as blocks of memory: the clipboard, or what is dragged over a window (windows_drops.rs).
pub trait Blocks {
    /// Has `does` read the block of this form, if there is one, which stands for so long.
    fn read(&self, format: u32, does: &mut dyn FnMut(HGLOBAL));
}

impl Blocks for Open {
    fn read(&self, format: u32, does: &mut dyn FnMut(HGLOBAL)) {
        // SAFETY: the clipboard is open, and keeps the block while it is.
        let block = unsafe { GetClipboardData(format) };
        if !block.is_null() {
            does(block);
        }
    }
}

/// What is there up to a NUL. None where there is nothing in this form, or more than `most` of it.
pub fn units<T: Copy + Default + PartialEq>(
    of: &dyn Blocks,
    format: u32,
    most: usize,
) -> Option<Vec<T>> {
    let mut all = all::<T>(of, format, most + 1)?;
    let end = all.iter().position(|unit| *unit == T::default());
    let is_whole = end.is_some() || all.len() <= most;
    all.truncate(end.unwrap_or(all.len()));
    is_whole.then_some(all)
}

/// The first units that are there, no more than `most`.
fn all<T: Copy>(of: &dyn Blocks, format: u32, most: usize) -> Option<Vec<T>> {
    let mut found = None;
    of.read(format, &mut |block| {
        // SAFETY: the block stands for this call, and is read within the size that the system says. Each pattern of bits is a T, which is a byte or
        // a unit of UTF-16.
        unsafe {
            let count = GlobalSize(block) / size_of::<T>();
            let from = GlobalLock(block).cast::<T>();
            if !from.is_null() {
                found = Some(std::slice::from_raw_parts(from, count.min(most)).to_vec());
                GlobalUnlock(block);
            }
        }
    });
    found
}

/// The text there, the markup, and the types of a site's own.
pub fn contents(of: &dyn Blocks) -> Contents {
    // A unit is a byte of UTF-8 at least.
    let text = units(of, CF_UNICODETEXT, MOST);
    let text = text.map(|units: Vec<u16>| String::from_utf16_lossy(&units));
    let html = html_format().and_then(|format| units::<u8>(of, format, MOST_MARKUP));
    let html = html.and_then(|bytes| cf_html::read(&bytes));
    let custom = custom_format().and_then(|format| all::<u8>(of, format, MOST_CUSTOM + 1));
    Contents {
        text: text.filter(|text| text.len() <= MOST),
        html: html.filter(|html| html.text.len() <= MOST_MARKUP),
        picture: None,
        custom: custom.filter(|of| of.len() <= MOST_CUSTOM),
    }
}

/// Blink's ReplaceNewlinesWithWindowsStyleNewlines, which SystemClipboard::WritePlainText asks for here.
fn with_line_ends(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\n', "\r\n")
}

/// All but its picture, each by its format. The text is there without the others too.
pub fn forms(of: &Contents) -> Vec<(u32, Vec<u8>)> {
    let mut all = Vec::new();
    if let Some(text) = &of.text {
        let units = with_line_ends(text);
        let units = units.encode_utf16().chain([0]);
        all.push((CF_UNICODETEXT, units.flat_map(u16::to_ne_bytes).collect()));
    }
    if let Some((html, format)) = of.html.as_ref().zip(html_format()) {
        let mut bytes = cf_html::write(&html.text);
        bytes.push(0);
        all.push((format, bytes));
    }
    if let Some((custom, format)) = of.custom.as_ref().zip(custom_format()) {
        all.push((format, custom.clone()));
    }
    all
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
    for (format, bytes) in forms(&contents) {
        put(&open, format, &bytes)?;
    }
    // As in Chromium the file is before the bitmap, for programs that take the first that they know.
    if let Some(picture) = contents.picture {
        if let Some(format) = png_format() {
            put(&open, format, &picture.file)?;
        }
        if let Some((size, pixels)) = picture.bitmap {
            put(&open, CF_DIBV5, &dib::write(size, &pixels))?;
        }
    }
    Ok(())
}

/// The file of a program that puts one there, or the bitmap of any other, which the system has as CF_DIB whichever way it was put.
fn picture(open: &Open) -> Option<Picture> {
    let read = |format| {
        let bytes = all::<u8>(open, format, MOST_PICTURE + 1)?;
        (bytes.len() <= MOST_PICTURE && !bytes.is_empty()).then_some(bytes)
    };
    let file = png_format().and_then(read);
    let file = file.or_else(|| dib::file(read(CF_DIB)?))?;
    Some(Picture { file, bitmap: None })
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
            contents = Contents {
                picture: picture(&open),
                ..self::contents(&open)
            };
        }
        done(contents);
    };
    let thread = std::thread::Builder::new().name("clipboard".to_owned());
    thread.spawn(found).expect("a thread");
}
