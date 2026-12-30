//! Chromium's CHECK and DCHECK (base/check.h) in Rust. `debug_assert!` is DCHECK, `assert!` and `panic!` are CHECK, and `dfail!` is DFAIL:
//! fatal in dev, and in release a record that its site was reached, after which the code beneath it goes on.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

/// Where control came that should never have, or what is not built: file, line and message.
pub type Site = (&'static str, u32, Cow<'static, str>);

static CROSSED: Mutex<BTreeSet<Site>> = Mutex::new(BTreeSet::new());

#[cold]
pub fn reached(file: &'static str, line: u32, message: impl Into<Cow<'static, str>>) {
    let mut crossed = CROSSED.lock().unwrap_or_else(PoisonError::into_inner);
    crossed.insert((file, line, message.into()));
}

/// The sites that a release run crossed since this was asked last. Who runs a page asks behind each turn, since a sealed process has
/// nowhere else to say it.
pub fn crossed() -> BTreeSet<Site> {
    std::mem::take(&mut *CROSSED.lock().unwrap_or_else(PoisonError::into_inner))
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

#[cfg(test)]
mod tests {
    #[test]
    fn a_site_is_said_once_each_time_it_is_asked_for() {
        let site = ("a.rs", 7, "not built".into());
        super::reached(site.0, site.1, "not built");
        super::reached(site.0, site.1, "not built");
        assert_eq!(super::crossed().into_iter().collect::<Vec<_>>(), [site]);
        assert!(super::crossed().is_empty());
    }
}
