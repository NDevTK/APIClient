//! Draws each page of `pictures/` with its frames and its canvases and expects the pixels that Chrome had: renderer/paint/tests/pictures.mjs asked it.
//! What is drawn here is written to the file that the environment names `PICTURE`, to be looked at beside Chrome's.

use raster::Tile;
use raster::list::{Item, List, Paint, Picture};
use raster::path::{Area, Rect};
use renderer_base::Work;
use renderer_faces::{Ask, Font, Question, Shared};
use renderer_heap::{Value, World};
use renderer_html::Parser;
use renderer_js::interpret;
use renderer_js::store::Store;
use renderer_page::picture::{Painting, Parts};
use renderer_page::{Answer, Changed, Composes, Happened, ImageFile, Pages, Rest, Visit, Window};
use renderer_paint::Painted;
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
            Ask::File(file) => table.came(
                file,
                Some(include_bytes!("../../layout/tests/Ahem.ttf").into()),
            ),
        }
    }
}

/// A page that is opened, and its faces.
struct Opened<'s> {
    pages: Pages<'s>,
    world: World,
    faces: Shared,
    parts: Parts,
    /// The requests that wait for an answer.
    asks: Vec<u32>,
}

impl<'s> Opened<'s> {
    fn new(store: &'s Store, markup: &str) -> Opened<'s> {
        Opened::at(store, markup, 1.0)
    }

    /// One that the person has so many times as large.
    fn at(store: &'s Store, markup: &str, zoom: f64) -> Opened<'s> {
        let mut pages = Pages::new(store);
        let faces = Shared::default();
        pages.measures_with(Box::new(faces.clone()));
        let mut world = World::new(&renderer_page::heap(1 << 32));
        let window = Window {
            zoom,
            ..Window::default()
        };
        let visit = Visit {
            window,
            ..Visit::of(&[])
        };
        pages.open(&mut world, &visit);
        let parser = Pages::parser(&world);
        Parser::feed(&mut world.mem, parser, Value::name(store.name(markup).0));
        Parser::close(&mut world.mem, parser);
        Opened {
            pages,
            world,
            faces,
            parts: Parts::default(),
            asks: Vec::new(),
        }
    }

    /// Goes on until the page has nothing to do now.
    fn run(&mut self, store: &Store) {
        let Opened {
            pages,
            world,
            faces,
            asks,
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
                Rest::Script(interpret::Rest::Pattern(id)) => {
                    renderer_js::pattern::make(store, id, u32::MAX >> 1)
                }
                Rest::Script(interpret::Rest::Outside) => answer(faces),
                // What comes later is no part of the picture.
                Rest::Done | Rest::Waits { .. } => break,
                Rest::Ask(of) => asks.push(of.id),
                rest => panic!("{rest:?}"),
            }
        }
    }

    /// Its picture, painted in steps of so much work.
    fn painted(&mut self, quantum: u32) -> List {
        self.shown(quantum).0
    }

    /// The same with the place where the next text goes that the person writes.
    fn shown(&mut self, quantum: u32) -> (List, Option<(Rect, Option<u32>)>) {
        let painted = self.with_gaps(quantum);
        assert!(painted.gaps.is_empty(), "{:?}", painted.gaps);
        (painted.list, painted.writes)
    }

    /// All that is painted, whatever was left out.
    fn with_gaps(&mut self, quantum: u32) -> Painted {
        let Opened {
            pages,
            world,
            faces,
            parts,
            ..
        } = self;
        let next = world.fork();
        let old = world.switch(next);
        let mut painting = Painting::default();
        painting.parts = std::mem::take(parts);
        let shown = loop {
            let work = &mut Work::new(quantum);
            match pages.paint(world, 0, &mut painting, faces, work) {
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
        Painted {
            list: shown.painted.list.clone(),
            gaps: shown.painted.gaps.clone(),
            writes: shown.painted.writes,
            ..Painted::default()
        }
    }
}

/// Each colour is off by so much at most.
fn check(markup: &str, expected: &str, most: u8) {
    let wrong = wrong_at(markup, expected, most, 1.0);
    let first = wrong[..wrong.len().min(20)].join("\n");
    assert!(wrong.is_empty(), "{} pixels\n{first}", wrong.len());
}

/// The pixels that are another, of a page that the person has so many times as large.
fn wrong_at(markup: &str, expected: &str, most: u8, zoom: f64) -> Vec<String> {
    let mut wrong = Vec::new();
    let store = renderer_page::asked_store();
    let mut opened = Opened::at(&store, markup, zoom);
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
    }
    wrong
}

/// A page that the person has larger, whose lines end at pixels of the screen and whose controls grow with it. With each picture: how far a
/// color may be from Chrome's, and how many pixels are further. These are edges a pixel or a part of one away, and no more of them may come.
#[test]
fn a_larger_page_is_drawn_as_in_chrome() {
    let read = |name: &str| {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pictures");
        std::fs::read_to_string(folder.join(name)).expect("a case")
    };
    let all = [
        ("canvas", 1, 2160),
        ("colours", 14, 12),
        ("controls", 14, 1324),
        ("cut-fields", 0, 0),
        ("dates", 14, 848),
        ("fieldsets", 20, 0),
        ("frame-bars", 5, 54),
        ("frames", 5, 8),
        ("front", 0, 76),
        ("gauges", 28, 0),
        ("layers", 0, 0),
        ("listed", 14, 0),
        ("made-faces", 7, 2498),
        ("parts", 14, 40),
        ("schemes", 5, 42),
        ("selected", 1, 32),
        ("suggested", 14, 0),
    ];
    let mut others = String::new();
    for (name, most, count) in all {
        let markup = read(&format!("{name}.html"));
        let wrong = wrong_at(&markup, &read(&format!("{name}@1.25.txt")), most, 1.25);
        if wrong.len() > count {
            let first = wrong[..wrong.len().min(12)].join("\n  ");
            others += &format!("{name}: {} pixels, not {count}\n  {first}\n", wrong.len());
        }
    }
    assert!(others.is_empty(), "{others}");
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
        if changes.is_in(tile) {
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

/// Whatever changes, a picture that takes over parts of the one before is the one that is painted anew. A script asks for a size, by which the
/// page has its boxes, and not the world that is forked for a picture.
#[test]
fn parts_of_a_picture_are_those_of_the_next() {
    let changes = [
        "0",
        "a.className = 'on'",
        "a.className = ''",
        "u.style.textDecorationColor = 'red'",
        "u.style.textDecorationLine = 'none'",
        "t.firstChild.data = 'xx'",
        "t.append('x')",
        "document.body.style.color = 'navy'",
        "g.firstElementChild.setAttribute('fill', 'lime')",
        "end.setAttribute('stop-color', 'yellow')",
        "end.style.stopColor = 'blue'",
        "s.firstElementChild.setAttribute('x', '3')",
        "s.append(s.firstElementChild.cloneNode())",
        "s.id = 'other'",
        "c.checked = true",
        "c.focus({ focusVisible: true })",
        "c.disabled = true",
        "f.focus()",
        "f.value = 'xxx'",
        "f.setSelectionRange(1, 1)",
        "f.blur()",
        "scroller.scrollTop = 7",
        "scroller.firstElementChild.textContent = 'x x x'",
        "faded.style.opacity = '.3'",
        "faded.style.opacity = '1'",
        "faded.style.transform = 'rotate(9deg)'",
        "faded.style.clipPath = 'inset(2px)'",
        "faded.style.filter = 'blur(1px)'",
        "wide.style.width = '150px'",
        "wide.style.width = '60px'",
        "wide.style.visibility = 'hidden'",
        "document.styleSheets[0].insertRule('u::before { content: \"x\"; background: lime }')",
        "document.styleSheets[0].insertRule('p { background: linear-gradient(red, blue); border-radius: 3px }')",
        "canvas.getContext('2d').fillRect(0, 0, 5, 5)",
        "canvas.style.background = 'red'",
        "cut.style.cssText = 'background: linear-gradient(red, blue); background-clip: text; color: transparent'",
        "cut.firstChild.data = 'xx '",
        "faded.firstElementChild.style.background = 'text blue'",
        "deep.style.color = 'blue'",
        "deep.style.left = '12px'",
        "held.style.top = '80px'",
        "document.body.style.paddingTop = '4px'",
        "turned.firstChild.firstChild.data = 'xxx'",
        "inner.style.overflow = 'visible'",
        "inner.style.mixBlendMode = 'multiply'",
        "inner.style.mixBlendMode = ''",
        "held.parentNode.style.position = 'relative'",
        "under.style.background = 'blue'",
        "glass.textContent = 'xx'",
        "glass.style.opacity = '.5'",
        "root.style.clipPath = 'inset(1px)'",
        "under.style.background = 'red'",
        "root.style.opacity = '.9'",
        "glass.parentNode.style.zIndex = 1",
        "under.style.background = 'blue'",
        "root.style.cssText = 'will-change: filter'",
        "blended.style.color = 'red'",
        "glass.style.backdropFilter = 'none'",
        "under.style.background = 'red'",
        "glass.style.backdropFilter = 'blur(2px)'",
        "blended.style.mixBlendMode = 'normal'",
        "within.style.transform = 'none'",
        "within.style.transform = 'translate(0)'",
        "turned.style.transform = 'none'",
        "turned.style.zIndex = 'auto'",
        "deep.style.position = 'fixed'",
        "scroller.scrollTop = 9",
        "scroller.style.isolation = 'isolate'",
        "scroller.scrollTop = 5",
        "around.firstChild.style.opacity = '.5'",
        "around.style.overflow = 'auto'",
        "around.querySelector('.in').style.clipPath = 'inset(2px)'",
        "h.focus()",
        "getSelection().collapse(h.firstChild, 1)",
        "getSelection().collapse(e, 0)",
        "getSelection().collapse(h, 2)",
        "f.remove()",
        "over.style.opacity = '.5'",
        "over.style.opacity = ''",
    ];
    let markup = format!(
        "<!doctype html><style>
            body {{ margin: 0; font: 10px/1.2 Ahem; height: 900px }} p {{ margin: 3px; border: 1px solid }} a.on {{ color: red }}
            .q {{ container-type: inline-size; width: 100px }} @container (width > 120px) {{ i {{ color: green }} }}
            .in {{ border: 1px solid; padding: 2px }} #scroller {{ height: 20px; overflow: auto }} #faded {{ opacity: .5; background: silver }}
            #cut {{ width: 40px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap }}
        </style>
        <svg width=0 height=0><symbol id=s viewBox='0 0 9 9'><rect width=5 height=5 fill=url(#grad) /></symbol>
            <linearGradient id=grad><stop stop-color=red /><stop id=end offset=1 stop-color=lime /></linearGradient></svg>
        <p><u id=u>xx <a id=a href=#>x x</a> x<b style='display: inline-block; width: 9px; border: 1px solid'>x</b> x</u> <span id=t>x</span></p>
        <p id=cut>xxxxx <i>xx</i> xx</p>
        <svg id=g width=20 height=20><rect width=9 height=9 /><use href=#s /></svg><svg width=20 height=20><use href=#s /></svg>
        <input type=checkbox id=c><input id=f size=5>
        <div id=scroller><p style='height: 50px'>x</p></div><div id=faded>x <u>x</u></div>
        <div class=q id=wide><i>x x x</i></div><canvas id=canvas width=9 height=9></canvas>
        <div id=h contenteditable>xx<br><div id=e style='height: 9px'></div></div>
        <div id=over style='position: relative; z-index: 1'><p>x</p><b>x</b></div>
        <div id=turned style='position: relative; z-index: 0; transform: translate(3px, 2px) scale(1.5)'><p>x</p>
            <div id=inner style='opacity: .5; overflow: hidden; width: 30px'><b>xx</b>
                <i id=deep style='position: absolute; left: 9px; clip: rect(0 5px 5px 0)'>x</i></div>
            <div style='position: relative; z-index: -1; clip-path: inset(1px)'>x <s>x</s></div></div>
        <div id=root><div id=under style='position: relative; z-index: 0'><p>x</p></div>
            <div style='position: relative; z-index: 0'><p>x</p><p id=glass style='backdrop-filter: invert(1); width: 9px'>x</p></div>
            <div style='position: relative; z-index: 0'><b>x</b><p id=blended style='mix-blend-mode: multiply'>x</p></div></div>
        <div style='overflow: auto; width: 60px; height: 60px'><div id=within style='transform: translate(0)'>
            <p style='background: linear-gradient(red, blue) fixed; width: 40px; height: 200px'></p></div></div>
        <div style='opacity: .9'><b id=held style='position: absolute; top: 90px; left: 5px'>x</b> xx</div>
        <div id=around><div>x<div class=in>x<div class=in>x</div></div><div class=in>x</div></div></div>
        <script>[{}].forEach((change, at) => setTimeout(change, at * 100 + 50))</script>",
        changes.map(|change| format!("() => {{ {change}; document.body.offsetWidth }}")).join(","),
    );
    let store = renderer_page::asked_store();
    let mut opened = Opened::new(&store, &markup);
    opened.run(&store);
    let mut last = List::default();
    for change in changes {
        opened.pages.pass(&mut opened.world, 100.0);
        opened.run(&store);
        let own = opened.painted(1 << 20);
        assert!(own != last, "`{change}` is seen");
        let parts = std::mem::take(&mut opened.parts);
        last = opened.painted(1 << 20);
        opened.parts = parts;
        assert!(own == last, "{change}");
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
fn scroll_bars_are_what_the_page_has_for_them() {
    let markup = include_str!("pictures/own-bars.html");
    // The edges of a round thumb whose radius is that of its width, as `frame-bars` has them.
    check(markup, include_str!("pictures/own-bars.txt"), 6);
    let markup = include_str!("pictures/own-window-bars.html");
    check(markup, include_str!("pictures/own-window-bars.txt"), 6);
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
fn the_parts_of_controls_are_drawn_in_both_schemes() {
    let markup = include_str!("pictures/parts.html");
    check(markup, include_str!("pictures/parts.txt"), 14);
}

#[test]
fn colours_have_their_swatches() {
    let markup = include_str!("pictures/colours.html");
    check(markup, include_str!("pictures/colours.txt"), 14);
}

#[test]
fn dates_and_times_have_their_fields() {
    let markup = include_str!("pictures/dates.html");
    check(markup, include_str!("pictures/dates.txt"), 14);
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
fn what_a_box_or_a_select_cuts_is_cut_where_chrome_does() {
    let markup = include_str!("pictures/clips.html");
    check(markup, include_str!("pictures/clips.txt"), 14);
    let markup = include_str!("pictures/cut-choices.html");
    check(markup, include_str!("pictures/cut-choices.txt"), 14);
}

#[test]
fn what_is_selected_has_the_ground_and_the_colour_of_that() {
    let markup = include_str!("pictures/selected.html");
    // What is half seen, whose group is rounded apart.
    check(markup, include_str!("pictures/selected.txt"), 1);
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

/// An element out of the document asked for the file first, so that the style has no request of its own. The page is painted before that comes,
/// and before the style asks or behind it. A box is masked by it, in a context of its own, and a frame's document has it by the list of the origin.
#[test]
fn a_style_shows_the_image_of_an_element_when_that_comes() {
    let style = |says: &str| format!("<style>div {{ {says}; height: 9px }}</style><div></div>");
    let ground = "background: url(https://a.test/i)";
    let all = [
        style(ground),
        style("mask: url(https://a.test/i); background: red"),
        format!("<iframe srcdoc='{}'></iframe>", style(ground)),
    ];
    for markup in &all {
        for asks_first in [true, false] {
            image_of_an_element(markup, asks_first);
        }
    }
}

fn image_of_an_element(markup: &str, asks_first: bool) {
    let markup = format!(
        "<!doctype html>{markup}<script>for (const crossOrigin of [null, '']) Object.assign(new Image(), {{ crossOrigin }}).src = 'https://a.test/i'</script>"
    );
    let store = renderer_page::asked_store();
    let mut opened = Opened::new(&store, &markup);
    opened.run(&store);
    let frame = |opened: &mut Opened<'_>| {
        opened.pages.pass(&mut opened.world, 17.0);
        opened.run(&store);
    };
    if asks_first {
        frame(&mut opened);
    }
    let images = |opened: &mut Opened<'_>| {
        let list = opened.painted(1 << 20);
        let is_image =
            |of: &(_, &Item)| matches!(of.1.paint, Paint::Image(..) | Paint::Repeated(..));
        list.items().filter(is_image).count()
    };
    assert_eq!(images(&mut opened), 0, "{markup}");
    for id in std::mem::take(&mut opened.asks) {
        let file = Answer::Image(ImageFile::of([200, 9], 1));
        opened.pages.answer(&mut opened.world, id, id, file);
    }
    opened.run(&store);
    if !asks_first {
        frame(&mut opened);
    }
    assert_eq!(images(&mut opened), 1, "{markup}");
}

/// As Chrome 159, whose page is white then.
#[test]
fn a_page_without_a_box_is_blank() {
    let markup = "<!doctype html><style>html { background: red; display: none }</style><p>x";
    let store = renderer_page::asked_store();
    let mut opened = Opened::new(&store, markup);
    opened.run(&store);
    assert_eq!(opened.painted(1 << 20).items().count(), 0);
}

/// What stands far down or across a page is drawn as at its top. Edges are placed in numbers of 16.16 bits by a square of the page, so these places
/// are before, on and behind each length at which such a number has one bit less. A turned or curved edge is worked out where it stands, in
/// numbers of 24 bits, and a gradient has its dither by the pixel's place.
#[test]
fn a_page_is_alike_at_each_place() {
    const FAR: [i32; 4] = [8100, 12_000, 16_300, 33_000];
    let markup = include_str!("pictures/far.html");
    check(markup, include_str!("pictures/far.txt"), 1);
    let store = renderer_page::asked_store();
    let mut opened = Opened::new(&store, markup);
    opened.run(&store);
    let list = opened.painted(1 << 20);
    let page = Area {
        left: 0,
        top: 0,
        right: 40_000,
        bottom: 40_000,
    };
    let picture = Picture::new(&list, page);
    let drawn = |[left, top]: [i32; 2]| {
        let mut tile = Tile::new(Area {
            left,
            top,
            right: left + SIZE[0],
            bottom: top + SIZE[1],
        });
        tile.pixels.fill([255; 4]);
        picture.draw(&mut tile);
        tile.take()
    };
    let near = drawn([0, 0]);
    let across = FAR.map(|at| [at.min(page.right - SIZE[0]), 0]);
    let mut others = String::new();
    for at in FAR
        .map(|at| [0, at])
        .into_iter()
        .chain(across)
        .chain([[33_000; 2]])
    {
        let far = drawn(at);
        let by = |(a, b): (&[u8; 4], &[u8; 4])| (0..3).map(|i| a[i].abs_diff(b[i])).max();
        let by: Vec<u8> = far.iter().zip(&near).filter_map(by).collect();
        let count = by.iter().filter(|by| **by > 8).count();
        if count > 0 {
            others += &format!("{at:?}: {count} pixels, {:?} at most\n", by.iter().max());
        }
    }
    assert!(others.is_empty(), "{others}");
}

/// Of a box that a sibling's background is over: what a replaced element shows is in front of that, and its own background is not.
#[test]
fn what_replaced_elements_show_is_before_backgrounds() {
    let markup = include_str!("pictures/front.html");
    check(markup, include_str!("pictures/front.txt"), 0);
}

/// As Chrome 159's bar goes through a page of these words. Most of a `p` of this font shows the ground.
#[test]
fn the_words_of_a_person_are_found_and_drawn_over() {
    const YELLOW: [u8; 3] = [255, 255, 0];
    const ORANGE: [u8; 3] = [255, 150, 50];
    let markup = "<!doctype html><style>* { margin: 0 } body { font: 10px/16px Ahem; color: #060; width: 200px }</style>
        <p>pox word and pox <i>p\u{f6}x</i> <b>P</b>ox <span style='display: none'>pox</span><s style='visibility: hidden'>pox</s></p>
        <p style='user-select: none'>spoxe</p><p>the last pox<input value='pox x' style='font: inherit; border: 0; padding: 0; width: 60px'></p>
        <p id=below style='margin-top: 900px'>po</p><p>x</p>";
    let store = renderer_page::asked_store();
    let mut opened = Opened::new(&store, markup);
    opened.pages.notes = true;
    opened.run(&store);
    let mut found = |what: Changed<'_>| {
        opened.pages.changed(&mut opened.world, &what);
        opened.run(&store);
        let all = opened.pages.happened(&mut opened.world).into_iter();
        let mut said = all.filter_map(|of| match of.what {
            Happened::Found { count, active, .. } => Some([active, count]),
            _ => None,
        });
        said.next()
    };
    let goes = |is_on, is_anew, wraps| Changed::FindsNext {
        window: 0,
        number: 1,
        how: [is_on, is_anew, wraps],
    };
    let pox = Changed::Finds {
        window: 0,
        number: 1,
        text: "pox",
    };
    assert_eq!(found(pox), Some([0, 7]));
    assert_eq!(found(goes(false, false, false)), Some([7, 7]));
    assert_eq!(found(goes(true, false, false)), Some([0, 7]));
    assert_eq!(found(goes(true, true, false)), Some([1, 7]));
    assert_eq!(found(goes(false, false, true)), Some([7, 7]));
    assert_eq!(found(goes(true, false, true)), Some([1, 7]));
    let list = opened.painted(1 << 20);
    let area = Area {
        left: 0,
        top: 0,
        right: SIZE[0],
        bottom: SIZE[1],
    };
    let mut tile = Tile::new(area);
    tile.pixels.fill([255; 4]);
    Picture::new(&list, area).draw(&mut tile);
    let at = |x: i32, y: i32| {
        let [r, g, b, _] = tile.pixels[(y * SIZE[0] + x) as usize];
        [r, g, b]
    };
    assert_eq!([at(5, 4), at(5, 12), at(35, 8)], [ORANGE, [0; 3], [255; 3]]);
    assert_eq!([at(135, 4), at(135, 1)], [YELLOW, [255; 3]]);
}

/// The rows of the picture of a text that is composed behind the first letter, of letters without a part below the line, from where the lines are
/// in Chrome 159: `#` for its ink. And where the next text goes.
#[test]
fn what_is_composed_has_a_line_below_it() {
    let of = |markup: &str, now: [u32; 2], rows: std::ops::Range<i32>| {
        let head = "<!doctype html><style>* { margin: 0 } body { font: 10px/16px Ahem; color: #060; width: 200px; caret-color: transparent }</style>";
        let markup = format!(
            "{head}{markup}<script>t.focus(); 'value' in t ? t.setSelectionRange(1, 1) : getSelection().collapse(t.firstChild, 1)</script>"
        );
        let store = renderer_page::asked_store();
        let mut opened = Opened::new(&store, &markup);
        opened.run(&store);
        let what = Changed::Composes(Composes::Text("\u{c9}\u{c9}\u{c9}", [3, 3], now));
        opened.pages.changed(&mut opened.world, &what);
        opened.run(&store);
        let (list, writes) = opened.shown(1 << 20);
        let area = Area {
            left: 0,
            top: 0,
            right: 60,
            bottom: SIZE[1],
        };
        let mut tile = Tile::new(area);
        tile.pixels.fill([255; 4]);
        Picture::new(&list, area).draw(&mut tile);
        let of_row = |y: i32| {
            let row = &tile.pixels[(y * 60) as usize..][..60];
            let ink = row
                .iter()
                .map(|pixel| if pixel[0] < 128 { '#' } else { '.' });
            ink.collect::<String>().trim_end_matches('.').to_owned()
        };
        let (at, _) = writes.expect("a text goes there");
        (
            rows.map(of_row).collect::<Vec<_>>(),
            [at.left, at.top, at.bottom],
        )
    };
    const NONE: [u32; 2] = [0; 2];
    let last = "........................................##########";
    let thin = "...........############################.##########";
    let div = "<div id=t contenteditable style='outline: none'>\u{c9}x</div>";
    let found = of(div, NONE, 10..14);
    let whole = "#".repeat(50);
    assert_eq!(found.0, [&whole, last, thin, ""]);
    assert_eq!(found.1, [40.0, 3.0, 13.0]);
    let field = "<input id=t value='\u{c9}x' style='font: inherit; color: inherit; border: 0; padding: 0; outline: none'>";
    assert_eq!(of(field, NONE, 11..13).0, [last, thin]);
    // The part that the input method is at has a line of two pixels, and each part ends before the next.
    let now = "...........########..########..########.##########";
    let above = ".....................########...........##########";
    assert_eq!(of(div, [1, 2], 11..13).0, [above, now]);
    let wraps = "<div id=t contenteditable style='outline: none; width: 30px; word-break: break-all'>\u{c9}x</div>";
    let found = of(wraps, NONE, 12..29).0;
    assert_eq!(
        [&found[0][..], &found[16]],
        ["...........##################", ".########.##########"]
    );
}

#[test]
fn a_field_with_suggestions_has_its_arrow() {
    let markup = include_str!("pictures/listed.html");
    check(markup, include_str!("pictures/listed.txt"), 14);
    let markup = include_str!("pictures/suggested.html");
    check(markup, include_str!("pictures/suggested.txt"), 14);
}

/// The lines of a tile's pixels that show something else than those of another, by their edges, and the first colour.
fn differs(ours: &[[u8; 4]], without: &[[u8; 4]]) -> String {
    let width = SIZE[0] as usize;
    let all = (0..ours.len()).filter(|at| ours[*at] != without[*at]);
    let all: Vec<[usize; 2]> = all.map(|at| [at % width, at / width]).collect();
    let Some(first) = all.first() else {
        return "none".to_owned();
    };
    let ends = |axis: usize| {
        let of = all.iter().map(|at| at[axis]);
        (of.clone().min().expect("some"), of.max().expect("some"))
    };
    let ((left, right), (top, bottom)) = (ends(0), ends(1));
    let [r, g, b, _] = ours[first[1] * width + first[0]];
    let size = [right - left + 1, bottom - top + 1];
    let parts = if size[0] * size[1] == all.len() {
        ""
    } else {
        " in parts"
    };
    format!(
        "{left} {top} {} {} {r:02x}{g:02x}{b:02x}{parts}",
        size[0], size[1]
    )
}

/// What a caret changes of each case of `carets.html`: pictures.mjs asked Chrome with --carets.
#[test]
fn carets_stand_where_they_do_in_chrome() {
    let markup = include_str!("pictures/carets.html");
    let area = Area {
        left: 0,
        top: 0,
        right: SIZE[0],
        bottom: SIZE[1],
    };
    let store = renderer_page::asked_store();
    let mut wrong = Vec::new();
    for (which, theirs) in include_str!("pictures/carets.txt")
        .lines()
        .skip(1)
        .enumerate()
    {
        let [ours, without] = [false, true].map(|hides| {
            let own = format!("which = {which}, hides = {hides}");
            let markup = markup.replace("which = 0, hides = false", &own);
            let mut opened = Opened::new(&store, &markup);
            opened.run(&store);
            let mut tile = Tile::new(area);
            tile.pixels.fill([255; 4]);
            Picture::new(&opened.painted(1 << 20), area).draw(&mut tile);
            tile.pixels.clone()
        });
        let ours = differs(&ours, &without);
        // What is seen through twice is off by the least that there is.
        let is_near = |ours: &str, theirs: &str| {
            let of = |text: &str| u32::from_str_radix(text, 16).ok().map(u32::to_be_bytes);
            let all = of(ours).zip(of(theirs));
            all.is_some_and(|(ours, theirs)| (0..4).all(|i| ours[i].abs_diff(theirs[i]) <= 2))
        };
        let (own, their) = (ours.split(' '), theirs.split(' '));
        let is_alike = ours.split(' ').count() == theirs.split(' ').count()
            && own
                .zip(their)
                .enumerate()
                .all(|(i, (a, b))| a == b || i == 4 && is_near(a, b));
        if !is_alike {
            wrong.push(format!("{which}: ours {ours}, not {theirs}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What is moved by an animation may stand where it stood in the last frame, though a task came since: the picture is of the page as its
/// boxes leave it, which are of now, and the next one follows from it.
#[test]
fn an_animation_goes_on_with_the_picture() {
    let markup = "<!doctype html><style>div{animation:a 9s}@keyframes a{to{opacity:0}}</style><div>x</div>\
         <script>setTimeout(()=>new Image().src='https://a.test/i',25)</script>";
    let store = renderer_page::asked_store();
    let mut opened = Opened::new(&store, markup);
    opened.run(&store);
    opened.pages.pass(&mut opened.world, 20.0);
    opened.run(&store);
    opened.painted(1 << 20);
    opened.pages.pass(&mut opened.world, 20.0);
    let mut painting = Painting::default();
    let Opened {
        pages,
        world,
        faces,
        ..
    } = &mut opened;
    // The task, and no frame after it.
    loop {
        match pages.run(world, &mut Work::new(1 << 20)) {
            Rest::Ask(_) => break,
            Rest::Script(interpret::Rest::Missing(code)) => {
                renderer_js::make(&store, code, u32::MAX).expect("built")
            }
            rest => panic!("{rest:?}"),
        }
    }
    let mut goes_on = || pages.paint(world, 0, &mut painting, faces, &mut Work::new(64));
    let shown = loop {
        if let Poll::Ready(shown) = goes_on() {
            break shown;
        }
    };
    assert!(shown.is_some(), "the faces are there");
    let (next, motion) = painting.moves();
    assert_eq!(next, Some(0.0), "it is on its way");
    let mut motion = motion.expect("it is whole");
    let follows = pages.follows(world, 0, &mut motion, faces);
    let (further, _) = follows.expect("nothing changed since");
    assert!(further.is_none());
}

/// A caret is seen and is not by turns of 500 ms from when it came, with no painting between. `caret-animation: manual` has it stay.
#[test]
fn a_caret_blinks_by_the_picture_of_its_first_moment() {
    for (style, turns) in [("auto", true), ("manual", false)] {
        let markup = format!(
            "<!doctype html><div id=h contenteditable style='caret-animation: {style}'>x</div><script>h.focus()</script>"
        );
        let store = renderer_page::asked_store();
        let mut opened = Opened::new(&store, &markup);
        opened.run(&store);
        opened.painted(1 << 20);
        let mut painting = Painting::default();
        let Opened {
            pages,
            world,
            faces,
            ..
        } = &mut opened;
        let shown = pages.paint(world, 0, &mut painting, faces, &mut Work::new(1 << 20));
        let Poll::Ready(Some(shown)) = shown else {
            panic!("the faces are there");
        };
        let group = shown.painted.caret.expect("it has the focus") as usize;
        let list = &shown.painted.list;
        assert_eq!(list.groups[group].opacity, 1.0);
        let mut runs = list.runs.iter();
        assert!(
            runs.any(|run| run.place.group == Some(group as u32)),
            "what is drawn of it fades with its group"
        );
        let (next, motion) = painting.moves();
        assert_eq!(
            next.is_some_and(|next| (next - 500.0).abs() < 0.01),
            turns,
            "{next:?}"
        );
        let mut motion = motion.expect("it is whole");
        for is_lit in [0.0, 1.0] {
            pages.pass(world, 500.0);
            let (further, next) = pages
                .follows(world, 0, &mut motion, faces)
                .expect("nothing changed");
            let opacities = further.map(|further| further.moves.opacities);
            assert_eq!(opacities, turns.then(|| vec![(group as u32, is_lit)]));
            assert_eq!(next.is_some(), turns);
        }
    }
}

/// Every one of them has a box, and what Chrome draws in it and we do not is said by the element that it belongs to; an image that names
/// no file or is on its way is as empty in Chrome.
#[test]
fn what_an_element_does_not_show_is_named() {
    let left_out = |markup: &str| -> Vec<&'static str> {
        let store = renderer_page::asked_store();
        let markup = format!("<!doctype html><body style='width: 300px; height: 300px'>{markup}");
        let mut opened = Opened::new(&store, &markup);
        opened.run(&store);
        opened.with_gaps(1 << 20).gaps.into_iter().collect()
    };
    let none: [&str; 0] = [];
    assert_eq!(left_out("<img width=9 height=9>"), none);
    assert_eq!(
        left_out("<img src=https://a.test/comes.png width=9 height=9>"),
        none
    );
    assert_eq!(left_out("<canvas width=9 height=9></canvas>"), none);
    assert_eq!(left_out("<video width=9 height=9></video>"), none);
    assert_eq!(
        left_out("<input type=image src=https://a.test/comes.png>"),
        none
    );
    assert_eq!(left_out("<input type=checkbox><input type=range>"), none);
    let controls = left_out("<video controls width=9 height=9></video>");
    assert_eq!(controls, ["the controls of a `video`"]);
    let object = left_out("<object style='width: 9px; height: 9px'></object>");
    assert_eq!(object, ["what an `object` shows"]);
    let refused = left_out("<input type=image src=/no.png>");
    let said = "the text of an `<input type=image>` whose image was refused or is broken";
    assert_eq!(refused, [said]);
    let unnamed = left_out("<input type=image width=9 height=9>");
    let said = "the text of an `<input type=image>` that names no image";
    assert_eq!(unnamed, [said]);
}
