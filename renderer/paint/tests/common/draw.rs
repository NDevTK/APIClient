//! Paints a page and draws a corner of it.

use super::common::{bitmap, laid_out};
use super::faces::Machine;
use raster::image::{Album, Pixels};
use raster::list::Picture;
use raster::path::{Area, Rect};
use raster::{Pixel, Tile};
use renderer_base::Work;
use renderer_paint::{Page, Painter, Parts};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::task::Poll;

/// The images that stand in a page's own text.
fn album(html: &str) -> Arc<Album> {
    let all = html.split('"').filter_map(bitmap::read);
    let all: HashMap<u32, Pixels> = all
        .map(|bitmap| (bitmap.name, Pixels::of(bitmap.size, bitmap.pixels)))
        .collect();
    Arc::new(Album::new(Box::new(move |image| all.get(&image).cloned())))
}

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
            is_lit: true,
            selected: None,
            image: &|_, _| None,
            pictured: 0,
            pictures: &|_| None,
            look: &|_, _| None,
            moves: &|_| None,
            canvas: Rect::new(0.0, 0.0, size[0] as f32, size[1] as f32),
            canvases: &HashMap::new(),
            around: None,
        };
        let mut parts = Parts::default();
        let mut paint = || {
            let mut painter = Painter::new(page);
            loop {
                let work = &mut Work::new(piece);
                let step = machine.with(|faces| painter.step(page, &mut parts, faces, work));
                if let Poll::Ready(done) = step {
                    parts.turn();
                    return done;
                }
            }
        };
        // The second one is made of the parts of the first.
        let (first, painted) = (paint(), paint());
        assert!(
            first.list == painted.list && first.gaps == painted.gaps,
            "nothing changed"
        );
        let area = Area {
            left: 0,
            top: 0,
            right: size[0],
            bottom: size[1],
        };
        let mut tile = Tile::new(area);
        tile.pixels.fill([255; 4]);
        Picture::with_images(&painted.list, area, album(html)).draw(&mut tile);
        let mut gaps = painted.gaps;
        gaps.extend(laid.boxes.gaps.iter().copied());
        (tile.take(), gaps)
    })
}
