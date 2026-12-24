//! Paints a page: `picture <page.html> <sheet.css> <width>x<height> [<font of all texts>]` writes its pixels, four bytes each, and what was
//! left out to its error stream. `tests/pictures.mjs` compares them with Chrome's.

#[path = "../../layout/tests/common/mod.rs"]
#[allow(dead_code, reason = "layout's own tests ask for more")]
mod common;
#[path = "../tests/common/draw.rs"]
mod draw;
#[path = "../tests/common/faces.rs"]
mod faces;

use faces::Machine;
use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let read = |path: &String| std::fs::read(path).expect("a file");
    let [html, css] = [0, 1].map(|at| String::from_utf8_lossy(&read(&args[at])).into_owned());
    let size = args[2].split_once('x').expect("a width and a height");
    let size = [size.0, size.1].map(|number| number.parse().expect("a number"));
    let machine = Machine::new(args.get(3).map(read));
    let (pixels, gaps) = draw::draw(&html, &css, &machine, size, 1000);
    eprintln!("{gaps:?}");
    let pixels: Vec<u8> = pixels.into_iter().flatten().collect();
    std::io::stdout()
        .write_all(&pixels)
        .expect("whoever reads this");
}
