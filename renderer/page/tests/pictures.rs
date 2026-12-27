//! Draws each page of `pictures/` with its frames and its canvases and expects the pixels that Chrome had: renderer/paint/tests/pictures.mjs asked it.

use raster::Tile;
use raster::list::Picture;
use raster::path::Area;
use renderer_base::Work;
use renderer_faces::{Ask, Font, Question, Shared};
use renderer_heap::{Value, World};
use renderer_html::Parser;
use renderer_js::interpret;
use renderer_page::picture::Painting;
use renderer_page::{Pages, Rest, Visit};
use std::task::Poll;

/// As large as `pictures.mjs` has them, in a window of its size.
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

/// Every question has one answer: the font whose letters are squares.
fn answer(faces: &Shared) {
    let mut table = faces.table();
    for ask in table.asks() {
        match ask {
            Ask::Question(number, question) => {
                let font = Font {
                    file: 0,
                    instance: 0,
                };
                let is_other = matches!(question, Question::Character(..));
                table.answered(number, (!is_other).then_some(font));
            }
            Ask::File(file) => {
                table.came(file, include_bytes!("../../layout/tests/Ahem.ttf"), true)
            }
        }
    }
}

/// Each colour is off by so much at most.
fn check(markup: &str, expected: &str, most: u8) {
    let store = renderer_page::asked_store();
    let mut pages = Pages::new(&store);
    let faces = Shared::default();
    pages.measures_with(Box::new(faces.clone()));
    let mut world = World::new(&renderer_page::heap(1 << 32));
    pages.open(&mut world, &Visit::of(&[]));
    let parser = Pages::parser(&world);
    Parser::feed(&mut world.mem, parser, Value::name(store.name(markup).0));
    Parser::close(&mut world.mem, parser);
    loop {
        match pages.run(&mut world, &mut Work::new(1 << 20)) {
            Rest::Quantum | Rest::Script(interpret::Rest::Quantum) => {}
            Rest::Full | Rest::Script(interpret::Rest::Full) => world.collect(),
            Rest::Script(interpret::Rest::Missing(code)) => {
                renderer_js::make(&store, code, u32::MAX).expect("built")
            }
            Rest::Script(interpret::Rest::Read { text, entry, .. }) => {
                renderer_js::read(&store, &mut world, text, entry, u32::MAX).expect("built")
            }
            // What comes later is no part of the picture.
            Rest::Done | Rest::Waits { requests: 0, .. } => break,
            rest => panic!("{rest:?}"),
        }
    }
    for quantum in [1 << 20, 1] {
        let next = world.fork();
        let old = world.switch(next);
        let mut painting = Painting::default();
        let shown = loop {
            let work = &mut Work::new(quantum);
            match pages.paint(&mut world, &mut painting, &faces, work) {
                Poll::Pending => {}
                Poll::Ready(None) => {
                    answer(&faces);
                    painting = Painting::default();
                }
                Poll::Ready(Some(shown)) => break shown,
            }
        };
        assert!(shown.painted.gaps.is_empty(), "{:?}", shown.painted.gaps);
        let area = Area {
            left: 0,
            top: 0,
            right: SIZE[0],
            bottom: SIZE[1],
        };
        let mut tile = Tile::new(area);
        tile.pixels.fill([255; 4]);
        Picture::new(&shown.painted.list, area).draw(&mut tile);
        let mut wrong = Vec::new();
        let rows = tile.pixels.chunks(SIZE[0] as usize);
        for (y, (ours, theirs)) in rows.zip(expected.lines().skip(1)).enumerate() {
            for (x, (ours, theirs)) in ours.iter().zip(row(theirs)).enumerate() {
                if (0..3).any(|i| ours[i].abs_diff(theirs[i]) > most) {
                    wrong.push(format!("{x},{y}: {ours:?}, not {theirs:?}"));
                }
            }
        }
        let first = wrong[..wrong.len().min(20)].join("\n");
        assert!(wrong.is_empty(), "{} pixels\n{first}", wrong.len());
        world.switch(old);
    }
}

#[test]
fn frames_show_their_documents() {
    let markup = include_str!("pictures/frames.html");
    check(markup, include_str!("pictures/frames.txt"), 0);
}

#[test]
fn frames_and_boxes_have_their_bars_where_their_text_begins() {
    let markup = include_str!("pictures/frame-bars.html");
    // See raster/src/scroll_bar.rs for the round ends of a thumb.
    check(markup, include_str!("pictures/frame-bars.txt"), 5);
}

#[test]
fn canvases_show_what_was_drawn_on_them() {
    let markup = include_str!("pictures/canvas.html");
    // Chrome lays the picture of a canvas on a page by SkRasterPipeline, which rounds the products of what can be seen through otherwise.
    check(markup, include_str!("pictures/canvas.txt"), 1);
}

#[test]
fn the_top_layer_is_painted_over_all_else() {
    let markup = include_str!("pictures/layers.html");
    check(markup, include_str!("pictures/layers.txt"), 0);
}

/// Of a box that a sibling's background is over: what a replaced element shows is in front of that, and its own background is not.
#[test]
fn what_replaced_elements_show_is_before_backgrounds() {
    let markup = include_str!("pictures/front.html");
    check(markup, include_str!("pictures/front.txt"), 0);
}
