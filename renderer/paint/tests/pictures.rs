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

/// `off`: by how much a component may be another.
fn check(name: &str, html: &str, expected: &str, off: u8) {
    let css = html.split("<style>").nth(1).expect("a sheet");
    let css = css.split("</style>").next().expect("a part");
    let ahem = include_bytes!("../../layout/tests/Ahem.ttf");
    let expected: Vec<Vec<[u8; 3]>> = expected.lines().skip(1).map(row).collect();
    for piece in [1000, 1] {
        let machine = Machine::new(Some(ahem.to_vec()));
        let (pixels, gaps) = draw::draw(html, css, &machine, SIZE, piece);
        assert!(gaps.is_empty(), "{name}: {gaps:?}");
        let mut wrong = Vec::new();
        for (y, (ours, theirs)) in pixels.chunks(SIZE[0] as usize).zip(&expected).enumerate() {
            for (x, (ours, theirs)) in ours.iter().zip(theirs).enumerate() {
                let is_one = |(a, b): (&u8, &u8)| a.abs_diff(*b) <= off;
                if !ours.iter().zip(theirs).all(is_one) {
                    wrong.push(format!("{x},{y}: {ours:?}, not {theirs:?}"));
                }
            }
        }
        let first = wrong[..wrong.len().min(20)].join("\n");
        assert!(wrong.is_empty(), "{name}: {} pixels\n{first}", wrong.len());
    }
}

macro_rules! cases {
    ($($name:ident $(within $off:literal)?,)*) => { $(
        #[test]
        fn $name() {
            let name = stringify!($name);
            check(name, include_str!(concat!("cases/", stringify!($name), ".html")), include_str!(concat!("cases/", stringify!($name), ".txt")), 0 $(+ $off)?);
        }
    )* };
}

cases! {
    attachments within 1,
    bars,
    // Chrome 159 blends one of them, `color-burn`, in floating point, and steps stand for the curves of its gradients here.
    blends within 1,
    borders,
    // A dash that ends in a round corner has pixels of its own there in Chrome, by how its two clips are made.
    border_curves within 36,
    border_lines,
    border_sides within 1,
    backdrops within 4,
    backdrops_mixed within 3,
    clip within 0,
    clip_paths within 2,
    colors within 1,
    columns,
    inline_groups,
    effects,
    ellipses,
    filtered_root,
    filter_areas within 1,
    filters within 2,
    flex,
    focus_rings,
    gradients,
    images,
    layers,
    lines,
    lists,
    mask_elements,
    masks,
    order,
    outlines,
    // The curves of a rounded one, whose clips meet its lines.
    outline_lines within 2,
    placed,
    planes within 2,
    // Chrome mixes nothing into the pixels at the right and the lower side of a plane in the space of others.
    plane_sides within 96,
    spaces within 96,
    shadows,
    spread,
    text_grounds within 1,
    svg,
    svg_dashes within 5,
    svg_images within 1,
    // The corners of a marker that is turned, which its clip cuts.
    svg_contexts within 1,
    svg_filters within 6,
    svg_lines within 1,
    svg_markers within 7,
    svg_patterns within 2,
    svg_foreign within 2,
    // The corner of the line around a letter, and letters that are turned.
    svg_text within 64,
    tables,
    text,
    triangles,
}
