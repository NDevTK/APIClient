//! Another program that has things dragged over a window: windows_drops.ps1, as Windows Forms does it through OLE.

use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};

use apiclient_window::{Input, effect};

use crate::{Heard, Said};

/// A program of the system's PowerShell, once its window is shown, which takes as long as the system likes, and what it says from there on.
pub struct Other(Child, BufReader<ChildStdout>);

impl Other {
    pub fn runs(script: &str, at: [i32; 2]) -> Other {
        let mut own = Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script])
            .args(at.map(|of| of.to_string()))
            .stdout(Stdio::piped())
            .spawn()
            .expect("the system has it");
        let mut says = BufReader::new(own.stdout.take().expect("just asked for"));
        let mut line = String::new();
        says.read_line(&mut line).expect("it says something");
        assert_eq!(line.trim(), "shown", "{script}");
        println!("the window of another program is shown");
        Other(own, says)
    }

    /// The rest of what it says, once it ends.
    pub fn ends(mut self) -> String {
        let mut rest = String::new();
        self.1.read_to_string(&mut rest).expect("it ends");
        self.0.wait().expect("it ended");
        rest.trim().to_owned()
    }
}

/// What it drags falls on this point of the screen, where the window is.
pub fn falls(at: [i32; 2], heard: &mut Heard) {
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/system/windows_drops.ps1"
    );
    let source = Other::runs(script, at);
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
    assert_eq!(source.ends(), "Link", "as the shell of the window says");
    println!("and its program hears what became of it");
}
