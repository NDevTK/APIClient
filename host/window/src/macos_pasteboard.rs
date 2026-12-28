//! macOS's general pasteboard (AppKit, NSPasteboard), as Chromium's ui/base/clipboard/clipboard_mac.mm uses it. objc2-app-kit has the
//! declarations that winit already links.

use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
use objc2_foundation::NSString;

use super::{Contents, Done, MOST, Selection, Stamp};

pub fn write(on: Selection, contents: Contents) -> Result<(), String> {
    let (Selection::Clipboard, Some(text)) = (on, contents.text) else {
        return Err("there is no such clipboard".to_owned());
    };
    autoreleasepool(|_| {
        // SAFETY: any thread may use the general pasteboard, and its type is a constant of AppKit's.
        let is_there = unsafe {
            let board = NSPasteboard::generalPasteboard();
            board.clearContents();
            board.setString_forType(&NSString::from_str(&text), NSPasteboardTypeString)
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
            contents.text = autoreleasepool(|_| {
                // SAFETY: as in `write`.
                let text = unsafe {
                    NSPasteboard::generalPasteboard().stringForType(NSPasteboardTypeString)
                };
                let text = text.filter(|text| text.len() <= MOST);
                text.map(|text| text.to_string())
            });
        }
        done(contents);
    };
    let thread = std::thread::Builder::new().name("clipboard".to_owned());
    thread.spawn(found).expect("a thread");
}
