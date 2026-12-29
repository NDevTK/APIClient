//! Another program that has things dragged over a window: windows_drops.ps1, as Windows Forms does it through OLE.

use std::path::PathBuf;
use std::process::{Command, Stdio};

use apiclient_window::{Input, effect};

use crate::{Heard, Said};

/// What it drags falls on this point of the screen, where the window is.
pub fn falls(at: [i32; 2], heard: &mut Heard) {
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/system/windows_drops.ps1"
    );
    let source = Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script])
        .args(at.map(|of| of.to_string()))
        .stdout(Stdio::piped())
        .spawn();
    let source = source.expect("the system has it");
    let of = heard.until("something is over it", |said| match said {
        Said::Hears(_, Input::Carries(Some(of))) => Some(of.clone()),
        _ => None,
    });
    assert_eq!(of.contents.text.as_deref(), Some("\u{e9}"));
    let html = of.contents.html.as_ref().expect("it has markup");
    assert!(html.text.contains("<b>x</b>"), "{}", html.text);
    assert_eq!(of.address.as_deref(), Some("https://a.test/"));
    assert_eq!(of.files, [r"C:\a b", r"C:\c"].map(PathBuf::from));
    assert_eq!(of.allowed, effect::COPY | effect::LINK);
    let first = heard.until("with the pointer", |said| match said {
        Said::Hears(_, Input::PointerMoved { x, .. }) => Some(*x),
        _ => None,
    });
    heard.until("and goes with it", |said| match said {
        Said::Hears(_, Input::PointerMoved { x, .. }) => (*x != first).then_some(()),
        _ => None,
    });
    heard.until("until it is let go", |said| {
        matches!(said, Said::Hears(_, Input::Falls)).then_some(())
    });
    let said = source.wait_with_output().expect("it ends").stdout;
    // As the shell of the window says.
    assert_eq!(String::from_utf8_lossy(&said).trim(), "Link");
    println!("and its program hears what became of it");
}
