//! Lays out each page of `cases/` and expects each element where Chrome had it: `places.mjs --cases` asked it.

mod common;

#[path = "common/ahem.rs"]
mod ahem;

use ahem::Ahem;

fn check(name: &str, html: &str, expected: &str) {
    let css = html.split("<style>").nth(1).expect("a sheet");
    let css = css.split("</style>").next().expect("a part");
    let mut faces = Ahem::read();
    let expected: Vec<&str> = expected.lines().skip(1).collect();
    for piece in [1000, 1] {
        let found = common::places(html, css, &mut faces, piece);
        let mut gaps = found
            .gaps
            .iter()
            .filter(|gap| !gap.starts_with("a transform"));
        assert!(gaps.next().is_none(), "{name}: {:?}", found.gaps);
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
    flex,
    lines,
    margins,
    positions,
    sizes,
}
