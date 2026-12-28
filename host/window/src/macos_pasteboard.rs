//! macOS's general pasteboard (AppKit, NSPasteboard), as Chromium's ui/base/clipboard/clipboard_mac.mm uses it. objc2-app-kit has the
//! declarations that winit already links.
//!
//! Residual. Not covered: a picture that a program puts there as a TIFF alone, which is another program's bytes and so nothing for this process to
//! decode. The next diff builds: a decoder of TIFF beside those of `host/images`. Absence shows as: such a picture that is pasted into nothing.

use objc2::rc::autoreleasepool;
use objc2_app_kit::{
    NSPasteboard, NSPasteboardTypeHTML, NSPasteboardTypePNG, NSPasteboardTypeString,
};
use objc2_foundation::{NSData, NSString};

use super::{
    Contents, Done, MOST, MOST_CUSTOM, MOST_MARKUP, MOST_PICTURE, Markup, Picture, Selection, Stamp,
};

/// What Chrome writes before the markup, for those who read it as Latin-1.
const CHARSET: &str = "<meta charset='utf-8'>";

/// kUTTypeChromiumDataTransferCustomData
const CUSTOM: &str = "org.chromium.web-custom-data";

pub fn write(on: Selection, contents: Contents) -> Result<(), String> {
    if on != Selection::Clipboard {
        return Err("there is no such clipboard".to_owned());
    }
    autoreleasepool(|_| {
        // SAFETY: any thread may use the general pasteboard, and its type is a constant of AppKit's.
        let is_there = unsafe {
            let board = NSPasteboard::generalPasteboard();
            board.clearContents();
            let puts = |text: &str, form| board.setString_forType(&NSString::from_str(text), form);
            let html = contents.html.map(|html| format!("{CHARSET}{}", html.text));
            html.is_none_or(|html| puts(&html, NSPasteboardTypeHTML))
                && (contents.text).is_none_or(|text| puts(&text, NSPasteboardTypeString))
                && (contents.picture).is_none_or(|picture| {
                    let file = NSData::with_bytes(&picture.file);
                    board.setData_forType(Some(&file), NSPasteboardTypePNG)
                })
                && (contents.custom).is_none_or(|custom| {
                    let custom = NSData::with_bytes(&custom);
                    board.setData_forType(Some(&custom), &NSString::from_str(CUSTOM))
                })
        };
        match is_there {
            true => Ok(()),
            false => Err("another program has the pasteboard".to_owned()),
        }
    })
}

/// How often somebody took the pasteboard.
pub fn stamp(on: Selection) -> Option<u64> {
    // SAFETY: as in `write`.
    let count = || unsafe { NSPasteboard::generalPasteboard().changeCount() };
    (on == Selection::Clipboard).then(|| autoreleasepool(|_| count()) as u64)
}

/// The owner may be asked for a promised form as it is read, which takes that program's own time.
pub fn read(on: Selection, of: Stamp, done: Done) {
    let found = move || {
        let mut contents = Contents::default();
        if on == Selection::Clipboard && of.stands(Stamp(stamp(on))) {
            autoreleasepool(|_| {
                // SAFETY: as in `write`.
                let (forms, file, custom) = unsafe {
                    let board = NSPasteboard::generalPasteboard();
                    let forms = [NSPasteboardTypeString, NSPasteboardTypeHTML];
                    let forms = forms.map(|form| board.stringForType(form));
                    let custom = board.dataForType(&NSString::from_str(CUSTOM));
                    (forms, board.dataForType(NSPasteboardTypePNG), custom)
                };
                let custom = custom.filter(|of| of.len() <= MOST_CUSTOM);
                contents.custom = custom.map(|of| of.bytes().to_vec());
                let file = file.filter(|file| (1..=MOST_PICTURE).contains(&file.len()));
                contents.picture = file.map(|file| Picture {
                    file: file.bytes().to_vec(),
                    bitmap: None,
                });
                let [text, html] = forms;
                let text = text.filter(|text| text.len() <= MOST);
                contents.text = text.map(|text| text.to_string());
                let html = html.filter(|html| html.len() <= MOST_MARKUP);
                contents.html = html.map(|html| Markup {
                    text: html.to_string(),
                    part: None,
                });
            });
        }
        done(contents);
    };
    let thread = std::thread::Builder::new().name("clipboard".to_owned());
    thread.spawn(found).expect("a thread");
}
