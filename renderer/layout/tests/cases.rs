//! Lays out each page of `cases/` and expects each element where Chrome had it: `places.mjs --cases` asked it.

mod common;

#[path = "common/ahem.rs"]
mod ahem;

use ahem::Ahem;
use renderer_layout::hit::Places;

fn check(name: &str, html: &str, expected: &str) {
    let css = html.split("<style>").nth(1).expect("a sheet");
    let css = css.split("</style>").next().expect("a part");
    let mut faces = Ahem::read();
    let expected: Vec<&str> = expected.lines().skip(1).collect();
    for piece in [1000, 1] {
        let found = common::places(html, css, &mut faces, piece);
        assert!(found.gaps.is_empty(), "{name}: {:?}", found.gaps);
        assert_eq!(found.lines.len(), expected.len(), "elements of {name}");
        let wrong = expected.iter().zip(&found.lines).enumerate();
        let wrong = wrong.filter(|(_, (theirs, ours))| theirs != ours);
        let wrong = wrong.map(|(i, (theirs, ours))| format!("{i}: {ours}\n  not {theirs}\n"));
        let wrong: String = wrong.collect();
        assert!(wrong.is_empty(), "{name}:\n{wrong}");
    }
}

macro_rules! cases {
    ($($name:ident,)*) => { $(
        #[test]
        fn $name() {
            let name = stringify!($name);
            check(name, include_str!(concat!("cases/", stringify!($name), ".html")), include_str!(concat!("cases/", stringify!($name), ".txt")));
        }
    )* };
}

cases! {
    aligned,
    fields,
    flex,
    lines,
    generated,
    lists,
    margins,
    positions,
    sizes,
    subgrid,
}

/// A list of the boxes outlives a change of the styles that `Style::is_placed_as` leaves out, so that what each path pays for it may not go by
/// these: else a path that has another's list pays something else than one that makes its own.
#[test]
fn a_look_for_what_is_under_a_point_costs_the_same_by_any_colour() {
    let html = "<!doctype html><body><p>a <b>word <i>of</i></b> it</p><div><p>x</p></div><ul><li>y</li></ul>";
    let work = |css: &str| {
        let mut faces = Ahem::read();
        common::laid_out(html, css, &mut faces, u32::MAX, |page, _, _| {
            Places::new(page.laid).work()
        })
    };
    let plain = work("");
    for css in [
        "p, b, li { outline: 2px solid red }",
        "div { outline: auto }",
        "p { background: red; box-shadow: 1px 1px 2px; border: 0 solid lime }",
        "b, ul { color: red; text-decoration: underline; visibility: hidden; cursor: text }",
    ] {
        assert_eq!(work(css), plain, "{css}");
    }
}
