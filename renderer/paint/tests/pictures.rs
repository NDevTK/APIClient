//! Draws each page of `cases/` and expects every pixel that Chrome had: `pictures.mjs --cases` asked it.

#[path = "../../layout/tests/common/mod.rs"]
#[allow(dead_code, reason = "layout's own tests ask for more")]
mod common;
#[path = "common/draw.rs"]
mod draw;
#[path = "common/faces.rs"]
mod faces;

use faces::Machine;

/// As large as `pictures.mjs` has them.
const SIZE: [i32; 2] = [200, 240];

/// The pixels of a row in Chrome's picture: each colour with how often it comes.
fn row(text: &str) -> Vec<[u8; 3]> {
    let runs = text.split(' ').flat_map(|run| {
        let (color, count) = run.split_once('*').unwrap_or((run, "1"));
        let color = u32::from_str_radix(color, 16).expect("a colour");
        let [_, r, g, b] = color.to_be_bytes();
        std::iter::repeat_n([r, g, b], count.parse().expect("a count"))
    });
    runs.collect()
}

fn check(name: &str, html: &str, expected: &str) {
    let css = html.split("<style>").nth(1).expect("a sheet");
    let css = css.split("</style>").next().expect("a part");
    let ahem = include_bytes!("../../layout/tests/Ahem.ttf");
    let expected: Vec<Vec<[u8; 3]>> = expected.lines().skip(1).map(row).collect();
    for piece in [1000, 1] {
        let machine = Machine::new(Some(ahem.to_vec()));
        let (pixels, gaps) = draw::draw(html, css, &machine, SIZE, piece);
        // What layout says of its rectangles, which are not of the picture.
        let gaps = gaps.iter().filter(|gap| !gap.starts_with("a transform,"));
        assert_eq!(gaps.count(), 0, "{name}");
        let mut wrong = Vec::new();
        for (y, (ours, theirs)) in pixels.chunks(SIZE[0] as usize).zip(&expected).enumerate() {
            for (x, (ours, theirs)) in ours.iter().zip(theirs).enumerate() {
                if ours[..3] != theirs[..] {
                    wrong.push(format!("{x},{y}: {ours:?}, not {theirs:?}"));
                }
            }
        }
        let first = wrong[..wrong.len().min(20)].join("\n");
        assert!(wrong.is_empty(), "{name}: {} pixels\n{first}", wrong.len());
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
    borders,
    effects,
    flex,
    layers,
    lines,
    order,
    placed,
    text,
}
