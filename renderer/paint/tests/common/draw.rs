//! Paints a page and draws a corner of it.

use super::common::laid_out;
use super::faces::Machine;
use raster::list::Picture;
use raster::path::{Area, Rect};
use raster::{Pixel, Tile};
use renderer_base::Work;
use renderer_paint::{Page, Painter};
use std::collections::BTreeSet;
use std::task::Poll;

/// The pixels of a page so wide and so high, and what was left out. It rests after `piece` units of work each.
pub fn draw(
    html: &str,
    css: &str,
    machine: &Machine,
    size: [i32; 2],
    piece: u32,
) -> (Vec<Pixel>, BTreeSet<&'static str>) {
    laid_out(html, css, &mut machine.clone(), piece, |page, _, _| {
        let laid = page.laid;
        let page = Page {
            laid,
            body: page.body,
            canvas: Rect::new(0.0, 0.0, size[0] as f32, size[1] as f32),
        };
        let mut painter = Painter::new(page);
        let painted = loop {
            let step = machine.with(|faces| painter.step(page, faces, &mut Work::new(piece)));
            if let Poll::Ready(done) = step {
                break done;
            }
        };
        let area = Area {
            left: 0,
            top: 0,
            right: size[0],
            bottom: size[1],
        };
        let mut tile = Tile::new(area);
        tile.pixels.fill([255; 4]);
        Picture::new(&painted.list, area).draw(&mut tile);
        let mut gaps = painted.gaps;
        gaps.extend(laid.boxes.gaps.iter().copied());
        (tile.pixels, gaps)
    })
}
