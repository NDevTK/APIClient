//! What the shell has dragged, over the window of another program: windows_drags.ps1, as Windows Forms takes it through OLE.

use apiclient_window::clipboard::{Contents, Markup};
use apiclient_window::{Button, Carried, Input, Waker, effect};

use crate::windows_drops::Other;
use crate::{Heard, Said};

/// The pointer drags from this point of the screen, where the window is.
pub fn goes(at: [i32; 2], waker: &Waker, heard: &mut Heard) {
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/system/windows_drags.ps1"
    );
    let target = Other::runs(script, at);
    let html = Markup {
        text: "<b>x</b>".to_owned(),
        part: None,
    };
    let carried = Carried {
        contents: Contents {
            html: Some(html),
            ..Contents::of_text("\u{e9}")
        },
        address: Some("https://a.test/".to_owned()),
        files: Vec::new(),
        allowed: effect::COPY | effect::LINK,
    };
    let button = |wanted: bool| {
        move |said: &Said| match said {
            Said::Hears(
                _,
                Input::PointerButton {
                    button, pressed, ..
                },
            ) => {
                assert_eq!((*button, *pressed), (Button::Primary, wanted));
                Some(())
            }
            Said::Hears(_, Input::Falls | Input::Carries(_)) => {
                panic!("it is the shell's own")
            }
            _ => None,
        }
    };
    let outside = |wanted: Option<u32>| {
        move |said: &Said| match said {
            Said::Hears(_, Input::Outside(of)) => (*of == wanted).then_some(()),
            _ => None,
        }
    };
    heard.until("the button is down", button(true));
    waker.drags(Some(carried.clone()));
    heard.until("the link leaves the window", outside(Some(0)));
    heard.until(
        "another program made a copy of it",
        outside(Some(effect::COPY)),
    );
    heard.until("and the button goes up", button(false));

    heard.until("the button is down again", button(true));
    waker.drags(Some(carried));
    heard.until("the link leaves the window", outside(Some(0)));
    heard.until("and comes back", outside(None));
    heard.until("with the pointer", |said| {
        matches!(said, Said::Hears(_, Input::PointerMoved { .. })).then_some(())
    });
    heard.until("until it is let go there", button(false));
    assert_eq!(target.ends(), "e9 True https://a.test/");
    println!("and the other program had each of its forms");
}
