//! A page of the browser's own holds what the browser says, and a link in it says what the person did; and the document that the browser
//! writes for a picture does what the person does to it.

use renderer_faces::Shared;
use renderer_page::ImageFile;
use renderer_solver::{
    Act, Did, Edit, Explorer, Happened, Input, Keys, Noted, Picture, Pointer, Shown, Visit, Waits,
    Window,
};
use std::ops::Range;

fn click(at: [f64; 2]) -> [Input; 2] {
    let act = |act, buttons| {
        Input::Pointer(
            0,
            Pointer {
                number: 0,
                act,
                at,
                screen: at,
                moved: [0.0; 2],
                buttons,
                keys: Keys::default(),
            },
        )
    };
    [act(Act::Press(0, 1), 1), act(Act::Release(0, 1), 0)]
}

fn runs(page: &mut Explorer<'_>, at: &mut f64) -> Option<Picture> {
    let mut last = None;
    // Frames follow on what changes, a few of them.
    for _ in 0..8 {
        *at += 100.0;
        page.clock(*at);
        while matches!(page.turn(100_000), Waits::New) {}
        while let Some((.., shown)) = page.picture() {
            if let Shown::Page(picture) = shown {
                last = Some(*picture);
            }
        }
    }
    last
}

#[test]
fn it_holds_what_it_is_given() {
    let store = renderer_page::asked_store();
    let sources = [
        ("location.href", "https://panel.invalid/"),
        ("window.name", ""),
    ];
    let visit = Visit {
        is_plain: true,
        window: Window {
            view: [300, 200],
            ..Window::default()
        },
        ..Visit::of(&sources)
    };
    let own = "<!doctype html><style>body { margin: 0 } a { display: block; height: 50px }</style><body><div id=list></div>";
    let mut page = Explorer::new(&store, own, &visit);
    let faces = Shared::default();
    page.measures_with(Box::new(faces.clone()));
    page.paints_with(faces);
    let mut at = 0.0;
    runs(&mut page, &mut at);
    let links = |rows: Range<u32>| {
        let rows = rows.map(|k| format!("<a id=r{k} href='#{k}'></a>"));
        rows.collect::<String>()
    };
    let edit = |at, drops, puts: &str| Edit {
        of: "list".to_owned(),
        at,
        drops,
        puts: puts.to_owned(),
    };
    let content = |edits, seen: &str| Input::Content {
        edits,
        seen: seen.to_owned(),
    };
    page.does(at, content(vec![edit(0, 0, &links(0..3))], ""));
    let picture = runs(&mut page, &mut at).expect("it was filled");
    assert_eq!(picture.scrolled, [0, 0]);
    for act in click([10.0, 60.0]) {
        page.does(at, act);
    }
    // The first two go one after the other, and come again with those behind them. The second has the focus then, which is no reason for a frame
    // without end.
    let edits = vec![
        edit(0, 1, ""),
        edit(0, 1, &links(0..2)),
        edit(3, 0, &links(3..100)),
    ];
    page.does(at, content(edits, "r9"));
    let picture = runs(&mut page, &mut at).expect("it was filled again");
    assert_eq!(
        picture.scrolled,
        [0, 300],
        "the tenth row is at the window's lower edge"
    );
    assert!(!matches!(page.turn(100_000), Waits::Time(_)));
    let entries: Vec<String> = page
        .did
        .drain(..)
        .filter_map(|(_, did)| match did {
            Did::Here(Noted {
                what: Happened::Entry { address, .. },
                ..
            }) => Some(address),
            _ => None,
        })
        .collect();
    assert_eq!(entries, ["https://panel.invalid/#1"]);
    assert!(page.threw.is_empty());
}

/// The link under the pointer stays where it is as others come above it, in a list that is shorter than the window too, and what is pressed then is that one.
#[test]
fn what_is_under_the_pointer_stays_there() {
    let store = renderer_page::asked_store();
    let sources = [
        ("location.href", "https://panel.invalid/"),
        ("window.name", ""),
    ];
    let visit = Visit {
        is_plain: true,
        window: Window {
            view: [300, 200],
            ..Window::default()
        },
        ..Visit::of(&sources)
    };
    let own = "<!doctype html><style>body { margin: 0 } a { display: block; height: 50px }</style><body><div id=list></div>";
    let mut page = Explorer::new(&store, own, &visit);
    let faces = Shared::default();
    page.measures_with(Box::new(faces.clone()));
    page.paints_with(faces);
    let mut at = 0.0;
    runs(&mut page, &mut at);
    let content = |at, drops, rows: &[&str]| Input::Content {
        edits: vec![Edit {
            of: "list".to_owned(),
            at,
            drops,
            puts: rows
                .iter()
                .map(|of| format!("<a href='#{of}'></a>"))
                .collect(),
        }],
        seen: String::new(),
    };
    page.does(at, content(0, 0, &["one", "two"]));
    runs(&mut page, &mut at);
    let [down, up] = click([10.0, 60.0]);
    let Input::Pointer(window, pressed) = &down else {
        unreachable!()
    };
    let comes = Pointer {
        act: Act::Move,
        buttons: 0,
        ..pressed.clone()
    };
    let comes = Input::Pointer(*window, comes);
    page.does(at, comes);
    runs(&mut page, &mut at);
    // Two come above, and the one under the pointer is written anew.
    page.does(at, content(0, 2, &["new", "newer", "one", "two"]));
    let picture = runs(&mut page, &mut at).expect("others came");
    assert_eq!(picture.scrolled, [0, 100]);
    for act in [down, up] {
        page.does(at, act);
    }
    runs(&mut page, &mut at);
    let went = page.did.drain(..).find_map(|(_, did)| match did {
        Did::Here(Noted {
            what: Happened::Entry { address, .. },
            ..
        }) => Some(address),
        _ => None,
    });
    assert_eq!(went.as_deref(), Some("https://panel.invalid/#two"));
}

/// As in Chrome 159, whose window of this size shows the same place.
#[test]
fn a_picture_fits_the_window_until_it_is_clicked() {
    let store = renderer_page::asked_store();
    let sources = [
        ("location.href", "https://a.test/of%20it.png"),
        ("window.name", ""),
    ];
    let visit = Visit {
        is_plain: true,
        kind: "image/png",
        file: b"its bytes",
        window: Window {
            view: [800, 600],
            ..Window::default()
        },
        ..Visit::of(&sources)
    };
    let mut page = Explorer::new(&store, "", &visit);
    let faces = Shared::default();
    page.measures_with(Box::new(faces.clone()));
    page.paints_with(faces);
    let read = |file: Vec<u8>, _: Option<&str>| {
        (file == b"its bytes").then(|| ImageFile::of([2000, 1500], 1))
    };
    page.reads_images_with(Box::new(read));
    let mut at = 0.0;
    let picture = runs(&mut page, &mut at).expect("it was opened");
    assert_eq!((picture.size, picture.scrolled), ([800, 600], [0, 0]));
    for (size, scrolled) in [([2000, 1500], [100, 75]), ([800, 600], [0, 0])] {
        for act in click([200.0, 150.0]) {
            page.does(at, act);
        }
        let picture = runs(&mut page, &mut at).expect("it was clicked");
        assert_eq!((picture.size, picture.scrolled), (size, scrolled));
    }
    let titles = page.did.drain(..).filter_map(|(_, did)| match did {
        Did::Here(Noted {
            what: Happened::Title(title),
            ..
        }) => Some(title),
        _ => None,
    });
    assert!(titles.eq(["of it.png (2000\u{d7}1500)"]));
    assert_eq!(page.asks().len(), 0, "nobody is asked for it again");
}
