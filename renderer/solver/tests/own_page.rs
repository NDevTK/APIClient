//! A page of the browser's own holds what the browser says, and a link in it says what the person did.

use renderer_faces::Shared;
use renderer_solver::{
    Act, Did, Explorer, Happened, Input, Keys, Noted, Picture, Pointer, Visit, Waits, Window,
};

fn click(at: [f64; 2]) -> [Input; 2] {
    let act = |act, buttons| {
        Input::Pointer(Pointer {
            act,
            at,
            screen: at,
            moved: [0.0; 2],
            buttons,
            keys: Keys::default(),
        })
    };
    [act(Act::Press(0, 1), 1), act(Act::Release(0, 1), 0)]
}

fn runs(page: &mut Explorer<'_>, at: &mut f64) -> Option<Picture> {
    let mut last = None;
    // Frames follow on what changes, a few of them.
    for _ in 0..5 {
        *at += 100.0;
        page.clock(*at);
        while matches!(page.turn(100_000), Waits::New) {}
        while page.is_painting() {
            last = page.paint(1_000_000).map(|(_, picture)| picture).or(last);
        }
    }
    last
}

#[test]
fn it_holds_what_it_is_given() {
    let store = renderer_page::store();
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
    let own =
        "<!doctype html><style>body { margin: 0 } a { display: block; height: 50px }</style><body>";
    let mut page = Explorer::new(&store, own, &visit);
    let faces = Shared::default();
    page.measures_with(Box::new(faces.clone()));
    page.paints_with(faces);
    let mut at = 0.0;
    runs(&mut page, &mut at);
    let links = |rows: u32| {
        let rows = (0..rows).map(|k| format!("<a id=r{k} href='#{k}'></a>"));
        rows.collect::<String>()
    };
    let content = |markup: String, seen: &str| Input::Content {
        markup,
        seen: seen.to_owned(),
    };
    page.does(at, content(links(3), ""));
    let picture = runs(&mut page, &mut at).expect("it was filled");
    assert_eq!(picture.scrolled, [0, 0]);
    for act in click([10.0, 60.0]) {
        page.does(at, act);
    }
    page.does(at, content(links(100), "r9"));
    let picture = runs(&mut page, &mut at).expect("it was filled again");
    assert_eq!(
        picture.scrolled,
        [0, 300],
        "the tenth row is at the window's lower edge"
    );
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
