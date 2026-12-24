//! Chromium's CHECK and DCHECK (base/check.h) in Rust. `debug_assert!` is DCHECK, `assert!` and `panic!` are CHECK, and `dfail!` is DFAIL:
//! fatal in dev, and in release a record that its site was reached, after which the code beneath it goes on.

use std::sync::OnceLock;

static SINK: OnceLock<fn(&'static str, u32, &'static str)> = OnceLock::new();

/// Says who is told of a site a release run reached: file, line and message. Once a process.
pub fn route(sink: fn(&'static str, u32, &'static str)) {
    assert!(SINK.set(sink).is_ok(), "a process routes its records once");
}

#[cold]
pub fn reached(file: &'static str, line: u32, message: &'static str) {
    match SINK.get() {
        Some(sink) => sink(file, line, message),
        None => eprintln!("@GAP {file}:{line} {message}"),
    }
}

/// A point control should never reach, or a capability not built.
#[macro_export]
macro_rules! dfail {
    ($message:expr) => {
        if cfg!(debug_assertions) {
            panic!("{}", $message);
        } else {
            $crate::check::reached(file!(), line!(), $message);
        }
    };
}
