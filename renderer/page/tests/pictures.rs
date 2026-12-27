//! Draws each page of `pictures/` with its frames and its canvases and expects the pixels that Chrome had: renderer/paint/tests/pictures.mjs asked it.
//! What is drawn here is written to the file that the environment names `PICTURE`, to be looked at beside Chrome's.

use raster::Tile;
use raster::list::{List, Picture};
use raster::path::Area;
use renderer_base::Work;
use renderer_faces::{Ask, Font, Question, Shared};
use renderer_heap::{Value, World};
use renderer_html::Parser;
use renderer_js::interpret;
use renderer_js::store::Store;
use renderer_page::picture::{Painting, Parts};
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

/// A page that is opened, and its faces.
struct Opened<'s> {
    pages: Pages<'s>,
    world: World,
    faces: Shared,
    parts: Parts,
}

impl<'s> Opened<'s> {
    fn new(store: &'s Store, markup: &str) -> Opened<'s> {
        let mut pages = Pages::new(store);
        let faces = Shared::default();
        pages.measures_with(Box::new(faces.clone()));
        let mut world = World::new(&renderer_page::heap(1 << 32));
        pages.open(&mut world, &Visit::of(&[]));
        let parser = Pages::parser(&world);
        Parser::feed(&mut world.mem, parser, Value::name(store.name(markup).0));
        Parser::close(&mut world.mem, parser);
        Opened {
            pages,
            world,
            faces,
            parts: Parts::default(),
        }
    }

    /// Goes on until the page has nothing to do now.
    fn run(&mut self, store: &Store) {
        let Opened {
            pages,
            world,
            faces,
            ..
        } = self;
        loop {
            match pages.run(world, &mut Work::new(1 << 20)) {
                Rest::Quantum | Rest::Script(interpret::Rest::Quantum) => {}
                Rest::Full | Rest::Script(interpret::Rest::Full) => world.collect(),
                Rest::Script(interpret::Rest::Missing(code)) => {
                    renderer_js::make(store, code, u32::MAX).expect("built")
                }
                Rest::Script(interpret::Rest::Read { text, entry, .. }) => {
                    renderer_js::read(store, world, text, entry, u32::MAX).expect("built")
                }
                Rest::Script(interpret::Rest::Outside) => answer(faces),
                // What comes later is no part of the picture.
                Rest::Done | Rest::Waits { requests: 0, .. } => break,
                rest => panic!("{rest:?}"),
            }
        }
    }

    /// Its picture, painted in steps of so much work.
    fn painted(&mut self, quantum: u32) -> List {
        let Opened {
            pages,
            world,
            faces,
            parts,
        } = self;
        let next = world.fork();
        let old = world.switch(next);
        let mut painting = Painting::default();
        painting.parts = std::mem::take(parts);
        let shown = loop {
            let work = &mut Work::new(quantum);
            match pages.paint(world, &mut painting, faces, work) {
                Poll::Pending => {}
                Poll::Ready(None) => {
                    answer(faces);
                    let parts = std::mem::take(&mut painting.parts);
                    painting = Painting::default();
                    painting.parts = parts;
                }
                Poll::Ready(Some(shown)) => break shown,
            }
        };
        *parts = std::mem::take(&mut painting.parts);
        world.switch(old);
        assert!(shown.painted.gaps.is_empty(), "{:?}", shown.painted.gaps);
        shown.painted.list.clone()
    }
}

/// Each colour is off by so much at most.
fn check(markup: &str, expected: &str, most: u8) {
    let store = renderer_page::asked_store();
    let mut opened = Opened::new(&store, markup);
    opened.run(&store);
    for quantum in [1 << 20, 1] {
        let area = Area {
            left: 0,
            top: 0,
            right: SIZE[0],
            bottom: SIZE[1],
        };
        let mut tile = Tile::new(area);
        tile.pixels.fill([255; 4]);
        Picture::new(&opened.painted(quantum), area).draw(&mut tile);
        let mut wrong = Vec::new();
        let rows = tile.pixels.chunks(SIZE[0] as usize);
        for (y, (ours, theirs)) in rows.zip(expected.lines().skip(1)).enumerate() {
            for (x, (ours, theirs)) in ours.iter().zip(row(theirs)).enumerate() {
                if (0..3).any(|i| ours[i].abs_diff(theirs[i]) > most) {
                    wrong.push(format!("{x},{y}: {ours:?}, not {theirs:?}"));
                }
            }
        }
        if let Some(to) = std::env::var_os("PICTURE") {
            let bytes: Vec<u8> = tile.pixels.iter().flat_map(|of| of[..3].to_vec()).collect();
            let head = format!("P6 {} {} 255\n", SIZE[0], SIZE[1]).into_bytes();
            std::fs::write(to, [head, bytes].concat()).expect("written");
        }
        let first = wrong[..wrong.len().min(20)].join("\n");
        assert!(wrong.is_empty(), "{} pixels\n{first}", wrong.len());
    }
}

/// A focus that moves changes the tiles that its ring leaves and those that it comes to, and no other.
#[test]
fn a_focus_that_moves_draws_two_rings_again() {
    const TILE: i32 = 20;
    let markup = "<!doctype html><style>body { margin: 0; font: 10px/1 Ahem } button { position: absolute; width: 40px; height: 20px; border: 0 }</style>
        <p>xxxx xxxx xxxx</p><button id=a style='left: 41px; top: 41px'>a</button><button id=b style='left: 141px; top: 161px'>b</button>
        <script>a.focus({ focusVisible: true }); setTimeout(() => b.focus({ focusVisible: true }), 50)</script>";
    let store = renderer_page::asked_store();
    let mut opened = Opened::new(&store, markup);
    opened.run(&store);
    let old = opened.painted(1 << 20);
    opened.pages.pass(&mut opened.world, 100.0);
    opened.run(&store);
    let new = opened.painted(1 << 20);
    let window = Area {
        left: 0,
        top: 0,
        right: SIZE[0],
        bottom: SIZE[1],
    };
    let [old, new] = [&old, &new].map(|list| (Picture::new(list, window), 0..list.runs.len()));
    let changes = new.0.changes(&new.1, (&old.0, &old.1));
    let mut changed = Vec::new();
    for (row, column) in (0..12).flat_map(|row| (0..10).map(move |column| (row, column))) {
        let tile = Area {
            left: column * TILE,
            top: row * TILE,
            right: (column + 1) * TILE,
            bottom: (row + 1) * TILE,
        };
        if new.0.is_changed(&old.0, &changes, tile) {
            changed.push([column, row]);
        }
    }
    // Each ring goes two pixels around its button.
    let around = |[left, top]: [i32; 2]| {
        let rows = (top - 2) / TILE..=(top + 21) / TILE;
        let columns = (left - 2) / TILE..=(left + 41) / TILE;
        rows.flat_map(move |row| columns.clone().map(move |column| [column, row]))
    };
    let expected: Vec<[i32; 2]> = around([41, 41]).chain(around([141, 161])).collect();
    assert_eq!(changed, expected);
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
fn controls_are_drawn_in_both_schemes() {
    let markup = include_str!("pictures/controls.html");
    // The edges of their round corners, and those of a field that is not enabled.
    check(markup, include_str!("pictures/controls.txt"), 14);
}

#[test]
fn ranges_and_progresses_are_drawn_in_both_schemes() {
    let markup = include_str!("pictures/gauges.html");
    // Their round ends.
    check(markup, include_str!("pictures/gauges.txt"), 28);
}

#[test]
fn a_fieldset_has_its_legend_in_its_border() {
    let markup = include_str!("pictures/fieldsets.html");
    // Two corners where sides of two shades meet.
    check(markup, include_str!("pictures/fieldsets.txt"), 20);
}

#[test]
fn the_text_of_a_field_is_cut_while_it_has_no_focus() {
    let markup = include_str!("pictures/cut-fields.html");
    check(markup, include_str!("pictures/cut-fields.txt"), 0);
}

#[test]
fn a_font_without_a_bold_or_slanted_face_gets_one() {
    let markup = include_str!("pictures/made-faces.html");
    // The ends of one that is slanted.
    check(markup, include_str!("pictures/made-faces.txt"), 7);
}

#[test]
fn a_dark_scheme_has_a_dark_ground() {
    let markup = include_str!("pictures/schemes.html");
    // See raster/src/scroll_bar.rs for the round ends of a thumb.
    check(markup, include_str!("pictures/schemes.txt"), 5);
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
