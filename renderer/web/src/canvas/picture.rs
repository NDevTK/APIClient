//! The pixels that acts come to, made when somebody asks for them and kept by the print of the acts, which is no part of a world: whoever
//! has the same acts finds them, and where they are gone they are made again.
//!
//! Residual. Not covered: an image of vectors, whose file is not read for its pixels, and what a film shows on a path of the solver, in whose renderer
//! none is decoded. The next diffs build: the drawing of an SVG at the size it is asked in, and the visit's film process for the solver's asks. Absence
//! shows as: `an image that a canvas has no pixels of` among what a page missed, and an icon that is not on its canvas.
//!
//! Residual. Not covered: that an address of the page's own origin leads to another one, whose image a page may not read back. The next
//! diff builds: the answer of an image with where it came from. Absence shows as: a canvas that is read where Chrome throws.

use super::acts::{self, Act, Kind, clip};
use super::print::{Print, print_of};
use super::state::{self, cell};
use super::style::{gradient, pattern, print_at, printed};
use super::{Context, bitmap, matrix_of, number_of, offscreen, track};
use crate::member::{FilmPicture, thread};
use crate::state::States;
use crate::{boxes, exception, image, platform, player, request};
use raster::gradient::{Gradient, Line as Along, Spread};
use raster::image::Pixels;
use raster::list::{List as Items, Node as Place, Picture as Raster, Shape};
use raster::matrix::Matrix;
use raster::mode::Mode;
use raster::path::{Path, Point, Rect, Rule};
use raster::tiled::Tiled;
use renderer_base::Work;
use renderer_canvas::text::{Glyph, Set as Drawn};
use renderer_canvas::{Cast, Drawing, Ink, Look};
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::bytes::Bytes;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Next, Step};
use renderer_js::object::{Object, Row, tag};
use renderer_js::text;
use renderer_layout::lines::There;
use renderer_layout::style::{PageFaces, TextStyle};
use std::collections::HashMap;
use std::sync::Arc;
use std::task::Poll;

/// The cells of a picture's `Row`: its print, its size, what it is of, and the number of a file, `Bytes`, the last act of a canvas, or
/// another picture.
const WIDTH: u32 = 1;
const HEIGHT: u32 = 2;
const SORT: u32 = 3;
const SOURCE: u32 = 4;

/// What a picture is of.
const BLANK: i32 = 0;
const FILE: i32 = 1;
const BYTES: i32 = 2;
const ACTS: i32 = 3;
/// Another picture over black, for a canvas without alpha.
const OPAQUE: i32 = 4;
/// What a film shows, by a `Row` of the film's number and the time in microseconds.
const FILM: i32 = 5;

type Key = (u64, [i32; 2]);

/// What the thread keeps of canvases.
#[derive(Default)]
pub struct Canvases {
    /// The style of a text by its declarations.
    pub styles: HashMap<String, Arc<TextStyle>>,
    /// The page's own faces that those are of.
    pub faces: Arc<PageFaces>,
    kept: HashMap<Key, Kept>,
    /// How many pixels those are.
    size: usize,
    turn: u64,
    making: Option<Making>,
}

struct Kept {
    pixels: Arc<Pixels>,
    turn: u64,
}

struct Making {
    key: Key,
    picture: Raster<Box<Items>>,
    rows: Vec<raster::Pixel>,
}

/// The pixels that are kept at most, but for those that are needed at once.
const MOST: usize = 1 << 26;
/// So many are drawn at a time.
const BAND: i32 = 1 << 17;

impl Canvases {
    fn get(&mut self, key: Key) -> Option<Arc<Pixels>> {
        self.turn += 1;
        let kept = self.kept.get_mut(&key)?;
        kept.turn = self.turn;
        Some(kept.pixels.clone())
    }

    fn keep(&mut self, key: Key, pixels: Pixels) {
        self.turn += 1;
        let turn = self.turn;
        self.size += pixels.pixels.len();
        let pixels = Arc::new(pixels);
        self.kept.insert(key, Kept { pixels, turn });
    }

    /// Lets go of those that were not asked for the longest time.
    fn trim(&mut self) {
        while self.size > MOST {
            let oldest = self.kept.iter().min_by_key(|(_, kept)| kept.turn);
            let Some(oldest) = oldest.map(|(key, _)| *key) else {
                return;
            };
            let kept = self.kept.remove(&oldest).expect("just found");
            self.size -= kept.pixels.pixels.len();
        }
    }
}

fn cell_of(mem: &Mem, of: Value, at: u32) -> Value {
    let v = mem.get(Row::at(of)).cells.get(mem, at);
    v.expect("a picture has each of its cells")
}

/// How many pixels it has.
pub fn size(mem: &Mem, of: Value) -> [i32; 2] {
    [WIDTH, HEIGHT].map(|at| number_of(cell_of(mem, of, at)) as i32)
}

fn key(mem: &Mem, of: Value) -> Key {
    (print_at(mem, of), size(mem, of))
}

fn make(
    mem: &mut Mem,
    print: Print,
    [width, height]: [i32; 2],
    (sort, source): (i32, Value),
) -> Value {
    let cells = vec![
        Value::int(width),
        Value::int(height),
        Value::int(sort),
        source,
    ];
    printed(mem, print, cells)
}

/// What a canvas shows now.
pub fn of_context(mem: &mut Mem, r: Ref<Context>) -> Value {
    let (size, last) = (super::size(mem, r), mem.get(r).last);
    let of = of_acts(mem, size, last);
    match super::is_opaque(mem, r) {
        true => opaque(mem, of),
        false => of,
    }
}

/// Another picture over black.
pub fn opaque(mem: &mut Mem, of: Value) -> Value {
    let mut print = Print::default();
    print.word(print_at(mem, of));
    let size = size(mem, of);
    make(mem, print, size, (OPAQUE, of))
}

fn of_acts(mem: &mut Mem, size: [i32; 2], last: Ref<Act>) -> Value {
    let print = last.some().map(|last| mem.get(last).print);
    let source = last
        .some()
        .map_or((BLANK, Value::HOLE), |last| (ACTS, acts::value(last)));
    let print = print.map_or(Print::default(), Print::from);
    make(mem, print, size, source)
}

/// A canvas on which nothing was drawn.
pub fn blank(mem: &mut Mem, size: [i32; 2]) -> Value {
    of_acts(mem, size, Ref::NONE)
}

/// Pixels as the world's own, which no act leads back from.
pub fn of_pixels(s: &mut Step<'_, '_>, pixels: &Pixels) -> Value {
    let mut print = Print::default();
    let words = pixels.pixels.chunks(2).map(|pair| {
        let low = u32::from_le_bytes(pair[0]);
        let high = pair.get(1).map_or(0, |pixel| u32::from_le_bytes(*pixel));
        u64::from(high) << 32 | u64::from(low)
    });
    let words: Vec<u64> = words.inspect(|word| print.word(*word)).collect();
    s.work.charge(words.len() as u64);
    let length = pixels.pixels.len() as u32 * 4;
    let bytes = Bytes::of_words(s.mem, length, words);
    let bytes = Value::handle::<{ tag::STATE }, _>(bytes);
    make(s.mem, print, pixels.size, (BYTES, bytes))
}

/// What a CanvasImageSource shows.
pub enum Given {
    Picture(Value),
    /// "Bad": nothing is drawn.
    Nothing,
}

/// What the image of an argument is.
pub enum Source {
    /// Its pixels, and whether a page may not read them.
    Picture(Value, bool),
    /// A canvas of no pixels, by what it is, and its size.
    Empty(&'static str, [i32; 2]),
    /// An image that comes, or that has no pixels.
    Comes,
    /// What a film shows, for which the path waits: it asks once more then.
    Waits,
    Broken,
    /// It went to somewhere else, or was closed.
    Detached,
    Unbuilt,
}

pub fn source(s: &mut Step<'_, '_>, of: Ref<Object>) -> Source {
    let store = s.interpreter.store;
    if platform::is_made_as(s.mem, of, Home::ImageBitmap) {
        return match bitmap::shows(s.mem, of) {
            Some((of, is_tainted)) => Source::Picture(of, is_tainted),
            None => Source::Detached,
        };
    }
    let is_offscreen = super::is_offscreen(s.mem, of);
    if is_offscreen && offscreen::is_detached(s.mem, of) {
        return Source::Detached;
    }
    let is_one = |s: &Step<'_, '_>, name: &str| States { store, mem: s.mem }.is_one(of, &[name]);
    if is_offscreen || is_one(s, "canvas") {
        let context = super::kept(s.interpreter, s.mem, of);
        let size = match context {
            Some(context) => super::size(s.mem, context),
            None => super::sides_of(store, s.mem, of),
        };
        if size.contains(&0) {
            let what = if is_offscreen {
                "an OffscreenCanvas"
            } else {
                "a canvas"
            };
            return Source::Empty(what, size);
        }
        let is_tainted = context.is_some_and(|of| s.mem.get(of).is_tainted != 0);
        let of = match context {
            Some(context) => of_context(s.mem, context),
            None => blank(s.mem, size),
        };
        return Source::Picture(of, is_tainted);
    }
    if is_one(s, "video") {
        return of_video(s, of);
    }
    if !is_one(s, "img") {
        return Source::Unbuilt;
    }
    match image::content(s.interpreter, s.mem, of) {
        image::Content::Comes => Source::Comes,
        image::Content::Broken => Source::Broken,
        image::Content::Shows(_, 0) => Source::Unbuilt,
        image::Content::Shows(size, _) if size.contains(&0) => Source::Comes,
        image::Content::Shows(size, file) => {
            Source::Picture(of_file(s.mem, size, file), is_foreign(s, of))
        }
    }
}

/// What a video shows now. The path waits until that is there, as an element may have another film before somebody looks at the canvas, and as a page that draws
/// each picture would be ahead of them for ever.
fn of_video(s: &mut Step<'_, '_>, element: Ref<Object>) -> Source {
    let shows = player::shows(s.interpreter, s.mem, element);
    let player::Shows::Film {
        film,
        at,
        size,
        goes_on,
    } = shows
    else {
        return Source::Comes;
    };
    let shown = FilmPicture { film, at, size };
    let images = thread(s.interpreter).images.as_ref();
    let begins = images.and_then(|images| images.film(shown, goes_on));
    // A picture has one key, however often it is drawn while it is shown. Whoever wants the pixels of one that nobody makes says so.
    let begins = begins.map(|of| of.map(|of| of.unwrap_or(at)));
    let (begins, is_made) = match begins {
        Some(Poll::Ready(begins)) => (begins, true),
        Some(Poll::Pending) => {
            player::waits(s.interpreter, s.mem, element, Some(at));
            return Source::Waits;
        }
        None => (at, false),
    };
    let of = of_film(s.mem, film, begins, size);
    let key = key(s.mem, of);
    let thread = thread(s.interpreter);
    if is_made && thread.canvases.get(key).is_none() {
        let images = thread.images.as_ref().expect("they were just asked");
        let shown = FilmPicture {
            at: begins,
            ..shown
        };
        let Poll::Ready(pixels) = images.film_pixels(shown) else {
            player::waits(s.interpreter, s.mem, element, Some(at));
            return Source::Waits;
        };
        let blank = || whole(size, vec![[0; 4]; size[0] as usize * size[1] as usize]);
        thread.canvases.keep(key, pixels.unwrap_or_else(blank));
        thread.canvases.trim();
    }
    player::waits(s.interpreter, s.mem, element, None);
    Source::Picture(of, player::is_foreign(s.interpreter, s.mem, element))
}

/// What a film shows at this time, in microseconds.
fn of_film(mem: &mut Mem, film: u32, at: u64, size: [i32; 2]) -> Value {
    let mut print = Print::default();
    print.word(FILM as u64);
    print.word(film.into());
    print.word(at);
    let cells = [f64::from(film), at as f64].map(Value::number);
    let cells = renderer_heap::List::default().extend(mem, cells);
    let source = Row::value(Row::of(mem, cells));
    make(mem, print, size, (FILM, source))
}

/// Whether all pixels of a picture let nothing through.
pub fn is_solid(mem: &Mem, of: Value) -> bool {
    matches!(cell_of(mem, of, SORT).as_int(), Some(FILM | OPAQUE))
}

/// The image of this number, which has so many pixels.
pub fn of_file(mem: &mut Mem, size: [i32; 2], file: u32) -> Value {
    let mut print = Print::default();
    print.word(file.into());
    let source = (FILE, Value::number(file.into()));
    make(mem, print, size, source)
}

/// HTML §4.12.5.1.13 "check the usability of the image argument".
pub fn given(s: &mut Step<'_, '_>, at: usize) -> Result<Given, Next> {
    use crate::given::Given as _;
    let of = s.given_node(at);
    let why = match source(s, of) {
        Source::Picture(of, is_tainted) => {
            if is_tainted {
                super::taint(s);
            }
            return Ok(Given::Picture(of));
        }
        Source::Comes => return Ok(Given::Nothing),
        Source::Waits => return Err(Next::Outside),
        Source::Unbuilt => {
            boxes::missed(s.interpreter, UNBUILT);
            return Ok(Given::Nothing);
        }
        Source::Empty(what, _) => {
            format!("The image argument is {what} element with a width or height of 0.")
        }
        Source::Broken => "The HTMLImageElement provided is in the 'broken' state.".to_owned(),
        Source::Detached => "The image source is detached".to_owned(),
    };
    Err(exception::next(s, "InvalidStateError", &why))
}

pub const UNBUILT: &str = "an image that a canvas has no pixels of";

/// Whether the image may not be read back.
fn is_foreign(s: &mut Step<'_, '_>, element: Ref<renderer_dom::Node>) -> bool {
    let request = image::request_of(s.interpreter, s.mem, element);
    request.is_some_and(|of| request::is_foreign(s.interpreter, s.mem, of))
}

/// The size that `drawImage()` takes the picture to have: an image's by the pixels of CSS.
pub fn shown_size(s: &mut Step<'_, '_>, at: usize, of: Value) -> [f64; 2] {
    use crate::given::Given as _;
    let element = s.given_node(at);
    let is_bitmap = platform::is_made_as(s.mem, element, Home::ImageBitmap);
    let is_node = !is_bitmap && !super::is_offscreen(s.mem, element);
    let own = is_node
        .then(|| image::natural_size(s.interpreter, s.mem, element))
        .flatten();
    own.unwrap_or_else(|| size(s.mem, of).map(f64::from))
}

/// What is needed before a picture can be made.
enum Lacks {
    Picture(Value),
    /// A face of a text.
    Comes,
    /// It can never be: the picture is left as it is without.
    Nothing,
}

/// How far a picture is.
pub enum Goes {
    Ready(Arc<Pixels>),
    More,
    /// A face comes first.
    Comes,
}

/// Goes on with the pixels of a picture and of all that is drawn in it, each after what it is made of.
pub fn go_on(interpreter: &mut Interpreter<'_>, mem: &mut Mem, of: Value, work: &mut Work) -> Goes {
    let mut open = vec![of];
    while let Some(of) = open.last().copied() {
        let key = key(mem, of);
        let canvases = &mut thread(interpreter).canvases;
        if let Some(pixels) = canvases.get(key) {
            open.pop();
            if open.is_empty() {
                canvases.trim();
                return Goes::Ready(pixels);
            }
            continue;
        }
        if let Some(mut making) = canvases.making.take_if(|making| making.key == key) {
            let [width, height] = key.1;
            let done = making.rows.len() as i32 / width;
            let to = (done + (BAND / width).max(1)).min(height);
            let rows = renderer_canvas::rows(&making.picture, width, [done, to]);
            making.rows.extend(rows);
            work.charge(((to - done) * width / 16) as u64);
            match to == height {
                true => canvases.keep(key, Pixels::multiplied(key.1, making.rows)),
                false => canvases.making = Some(making),
            }
        } else {
            match begin(interpreter, mem, of, key, work) {
                Ok(()) => {}
                Err(Lacks::Picture(of)) => open.push(of),
                Err(Lacks::Comes) => return Goes::Comes,
                Err(Lacks::Nothing) => unreachable!("whoever draws goes on without it"),
            }
        }
        if work.is_done() {
            return Goes::More;
        }
    }
    unreachable!("the last one was given back")
}

/// Whether all pixels of one that is of so many are kept at once.
fn whole([width, height]: [i32; 2], pixels: Vec<raster::Pixel>) -> Pixels {
    debug_assert_eq!(pixels.len(), width as usize * height as usize);
    Pixels::multiplied([width, height], pixels)
}

fn begin(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    of: Value,
    key: Key,
    work: &mut Work,
) -> Result<(), Lacks> {
    let size = key.1;
    let count = size[0] as usize * size[1] as usize;
    debug_assert!(count > 0, "what has no pixels is not asked for");
    let source = cell_of(mem, of, SOURCE);
    let sort = cell_of(mem, of, SORT).as_int().expect("what it is of");
    if sort == FILE {
        let file = number_of(source);
        let pixels = thread(interpreter).images.as_ref();
        let pixels = pixels.and_then(|images| images.pixels(file as u32));
        let blank = || whole(size, vec![[0; 4]; count]);
        let pixels = pixels.filter(|pixels| pixels.size == size);
        work.charge(count as u64 / 4);
        let canvases = &mut thread(interpreter).canvases;
        canvases.keep(key, pixels.unwrap_or_else(blank));
        return Ok(());
    }
    if sort == FILM {
        let cells = *mem.get(Row::at(source)).cells;
        let [film, at] = [0, 1].map(|i| number_of(cells.get(mem, i).expect("both")));
        let of = FilmPicture {
            film: film as u32,
            at: at as u64,
            size,
        };
        let images = thread(interpreter).images.as_ref();
        let shown = images.and_then(|images| {
            Some(match images.film(of, false)? {
                Poll::Ready(_) => images.film_pixels(of),
                Poll::Pending => Poll::Pending,
            })
        });
        let pixels = match shown {
            Some(Poll::Pending) => return Err(Lacks::Comes),
            Some(Poll::Ready(pixels)) => pixels,
            None => {
                boxes::missed(interpreter, UNBUILT);
                None
            }
        };
        let blank = || whole(size, vec![[0; 4]; count]);
        work.charge(count as u64 / 4);
        let canvases = &mut thread(interpreter).canvases;
        canvases.keep(key, pixels.unwrap_or_else(blank));
        return Ok(());
    }
    if sort == BYTES {
        let bytes: Ref<Bytes> = source.as_handle::<{ tag::STATE }, _>().expect("bytes");
        let words = mem.get(bytes).words().iter(mem);
        let mut pixels = Vec::with_capacity(count + 1);
        for word in words {
            let [a, b, c, d, e, f, g, h] = word.to_le_bytes();
            pixels.extend([[a, b, c, d], [e, f, g, h]]);
        }
        pixels.truncate(count);
        work.charge(count as u64 / 8);
        let canvases = &mut thread(interpreter).canvases;
        canvases.keep(key, whole(size, pixels));
        return Ok(());
    }
    if sort == OPAQUE {
        let of = thread(interpreter).canvases.get(self::key(mem, source));
        let of = of.ok_or(Lacks::Picture(source))?;
        let mut pixels = of.pixels.clone();
        for [.., alpha] in &mut pixels {
            *alpha = 255;
        }
        work.charge(count as u64 / 8);
        let canvases = &mut thread(interpreter).canvases;
        canvases.keep(key, whole(size, pixels));
        return Ok(());
    }
    if sort == BLANK {
        let canvases = &mut thread(interpreter).canvases;
        canvases.keep(key, whole(size, vec![[0; 4]; count]));
        return Ok(());
    }
    // Back to where the pixels are known.
    let (mut chain, mut at) = (Vec::new(), acts::at(source).some());
    let mut known = None;
    while let Some(act) = at {
        let print = print_of(mem.get(act).print);
        // A picture has the print that its last act has, made into one of a `Row`.
        known = thread(interpreter)
            .canvases
            .get((picture_print(print, size), size));
        if known.is_some() {
            break;
        }
        chain.push(act);
        let of = mem.get(act);
        at = of.before.some().filter(|_| of.kind() != Kind::Begins);
    }
    work.charge(chain.len() as u64);
    let mut making = Maker {
        drawing: Drawing::default(),
        size,
        clips: HashMap::new(),
    };
    if let Some(known) = known {
        making.put(known);
    }
    for act in chain.into_iter().rev() {
        match making.draw(interpreter, mem, act) {
            Ok(()) | Err(Lacks::Nothing) => {}
            Err(lacks) => return Err(lacks),
        }
    }
    thread(interpreter).canvases.making = Some(Making {
        key,
        picture: making.drawing.picture(size),
        rows: Vec::with_capacity(count),
    });
    Ok(())
}

/// The print of the picture whose last act has this one: see `of_acts`.
fn picture_print(act: u64, [width, height]: [i32; 2]) -> u64 {
    let mut print = Print::from(Value::number(act as f64));
    // As `printed` has it of the four cells.
    for v in [width, height, ACTS] {
        print.word(f64::from(v).to_bits());
    }
    print.word(0);
    print_of(print.value())
}

/// Puts acts into a list for the raster.
struct Maker {
    drawing: Drawing,
    size: [i32; 2],
    /// The places of the clips that were put there.
    clips: HashMap<Value, Place>,
}

fn color_of(v: Value) -> [f32; 4] {
    let color = number_of(v) as u32;
    color.to_be_bytes().map(|v| f32::from(v) / 255.0)
}

impl Maker {
    fn put(&mut self, pixels: Arc<Pixels>) {
        let [width, height] = pixels.size.map(|side| side as f32);
        let all = Rect::new(0.0, 0.0, width, height);
        self.drawing.put(pixels, all, [0.0; 2]);
    }

    fn clip(&mut self, mem: &Mem, of: Value) -> Place {
        let mut chain = Vec::new();
        let mut at = of;
        let mut place = loop {
            if at == Value::HOLE {
                break None;
            }
            if let Some(known) = self.clips.get(&at) {
                break *known;
            }
            chain.push(at);
            at = cell_of(mem, at, clip::OUTER);
        };
        for of in chain.into_iter().rev() {
            let get = |at: u32| cell_of(mem, of, at);
            let length = number_of(get(clip::LENGTH)) as u32;
            let path = track::path(mem, Row::at(get(clip::STEPS)), length);
            let rule = match get(clip::IS_EVEN) == Value::TRUE {
                true => Rule::EvenOdd,
                false => Rule::NonZero,
            };
            let matrix = [0, 1, 2, 3, 4, 5].map(|at| number_of(get(clip::MATRIX + at)));
            place = self.drawing.clip(place, path, rule, &super::single(matrix));
            self.clips.insert(of, place);
        }
        place
    }

    fn look(&mut self, interpreter: &Interpreter<'_>, mem: &Mem, state: Ref<Row>) -> Look {
        let number = |at: u32| state::number(mem, state, at) as f32;
        let mode = state::text_of(interpreter.store, mem, state, cell::MODE);
        let [r, g, b, a] = color_of(state::get(mem, state, cell::SHADOW_COLOR));
        let offset = [number(cell::SHADOW_X), number(cell::SHADOW_Y)];
        let blur = number(cell::BLUR);
        let is_cast = a > 0.0 && (blur > 0.0 || offset != [0.0; 2]);
        Look {
            matrix: matrix_of(mem, state),
            clip: self.clip(mem, state::get(mem, state, cell::CLIP)),
            alpha: number(cell::ALPHA),
            mode: Mode::named(&mode).unwrap_or(Mode::Src),
            shadow: is_cast.then_some(Cast {
                color: [r, g, b, a],
                blur,
                offset,
            }),
        }
    }

    fn draw(
        &mut self,
        interpreter: &mut Interpreter<'_>,
        mem: &mut Mem,
        act: Ref<Act>,
    ) -> Result<(), Lacks> {
        let (kind, state) = (mem.get(act).kind(), mem.get(act).state);
        let first = mem.get(act).given.first().copied().unwrap_or(Value::HOLE);
        if matches!(kind, Kind::Begins | Kind::Put) {
            let pixels = pixels_of(interpreter, mem, first)?;
            if kind == Kind::Begins {
                self.put(pixels);
                return Ok(());
            }
            let [left, top, right, bottom, x, y] = acts::given(mem, act, 1);
            let from = Rect::new(left, top, right, bottom);
            self.drawing.put(pixels, from, [x, y]);
            return Ok(());
        }
        let look = self.look(interpreter, mem, state);
        let store = interpreter.store;
        match kind {
            Kind::Clear => {
                let [x, y, width, height] = acts::given(mem, act, 0);
                self.drawing
                    .clear(&look, Rect::new(x, y, x + width, y + height));
            }
            Kind::Image => {
                let pixels = pixels_of(interpreter, mem, first)?;
                let [left, top, right, bottom] = acts::given(mem, act, 1);
                let from = Rect::new(left, top, right, bottom);
                let [left, top, right, bottom] = acts::given(mem, act, 5);
                let to = Rect::new(left, top, right, bottom);
                let is_smooth = state::get(mem, state, cell::IS_SMOOTH) == Value::TRUE;
                self.drawing
                    .image(self.size, &look, pixels, [from, to], is_smooth);
            }
            Kind::FillText | Kind::StrokeText => {
                let ink = self.ink(interpreter, mem, state, first)?;
                self.text(interpreter, mem, act, look, &ink)?;
            }
            Kind::Fill | Kind::Stroke => {
                let ink = self.ink(interpreter, mem, state, first)?;
                let given = &mem.get(act).given;
                let (steps, is_even) = (Row::at(given[1]), given[3] == Value::TRUE);
                let path = track::path(mem, steps, number_of(given[2]) as u32);
                let shape = match kind {
                    Kind::Stroke => acts::line(store, mem, state).along(path, &look.matrix),
                    _ if is_even => Shape::Path(path, Rule::EvenOdd),
                    _ => Shape::Path(path, Rule::NonZero),
                };
                self.drawing
                    .shapes(self.size, &look, vec![shape], &ink, false);
            }
            Kind::FillRect | Kind::StrokeRect => {
                let ink = self.ink(interpreter, mem, state, first)?;
                let [x, y, width, height] = acts::given(mem, act, 1);
                let of = Rect::new(x, y, x + width, y + height);
                let shape = match kind {
                    Kind::FillRect => Shape::Rect(of),
                    _ => {
                        let line = acts::line(store, mem, state);
                        match line.dashes.is_empty() {
                            true => Shape::Frame(of, line.pen),
                            false => line.along(Path::rect(of), &look.matrix),
                        }
                    }
                };
                self.drawing
                    .shapes(self.size, &look, vec![shape], &ink, false);
            }
            Kind::Begins | Kind::Put => unreachable!("done above"),
        }
        Ok(())
    }

    fn text(
        &mut self,
        interpreter: &mut Interpreter<'_>,
        mem: &mut Mem,
        act: Ref<Act>,
        mut look: Look,
        ink: &Ink,
    ) -> Result<(), Lacks> {
        let [x, y, by] = acts::given(mem, act, 2);
        let store = interpreter.store;
        let of = mem.get(act);
        let (kind, state) = (of.kind(), of.state);
        let units = text::units(store, mem, of.given[1]);
        let written = text::whole(store, mem, of.given[5]).to_string();
        let style = super::text::style(interpreter, mem, &written);
        match super::text::is_there(interpreter, &style, &units) {
            There::Yes => {}
            There::Comes => return Err(Lacks::Comes),
            There::Never => return Err(Lacks::Nothing),
        }
        let faces = thread(interpreter).faces.as_deref_mut();
        let faces = faces.expect("it has the faces of the text");
        let (glyphs, _) = faces.line(&style, &units);
        let own = Matrix {
            a: by,
            ..Matrix::shift(x, y)
        };
        let whole = look.matrix.after(&own);
        let set = Drawn::new(style.font.size.get(), &whole);
        look.matrix = Matrix::IDENTITY;
        let line = (kind == Kind::StrokeText).then(|| acts::line(store, mem, state));
        let outlines = glyphs.iter().filter_map(|glyph| match &line {
            None => set.outline(&glyph.face, glyph.glyph, glyph.at),
            Some(line) => set.lined(&glyph.face, glyph.glyph, glyph.at, |path| {
                let more = set.more(&glyph.face);
                line.wider(more).outline(path, &whole)
            }),
        });
        let shapes = outlines.map(|path| Shape::Path(path, Rule::NonZero));
        let shapes: Vec<Shape> = shapes.collect();
        let is_mask = set.is_masked;
        self.drawing.shapes(self.size, &look, shapes, ink, is_mask);
        let Some(images) = image::reads(interpreter) else {
            return Ok(());
        };
        for glyph in &glyphs {
            let drawn = set.glyph(&glyph.face, glyph.glyph, glyph.at);
            let Some(Glyph::Picture(picture, onto)) = drawn else {
                continue;
            };
            let named = images.glyph(&picture);
            let pixels = named.and_then(|(name, size)| Some((images.pixels(name)?, size)));
            let Some((pixels, size)) = pixels else {
                continue;
            };
            let [left, top, right, bottom] = picture.sides(size);
            let to = Rect::new(left, top, right, bottom);
            let from = Rect::new(0.0, 0.0, size[0] as f32, size[1] as f32);
            look.matrix = onto;
            self.drawing
                .image(self.size, &look, Arc::new(pixels), [from, to], true);
        }
        Ok(())
    }

    fn ink(
        &mut self,
        interpreter: &mut Interpreter<'_>,
        mem: &mut Mem,
        state: Ref<Row>,
        of: Value,
    ) -> Result<Ink, Lacks> {
        if of.as_number().is_some() {
            return Ok(Ink::Color(color_of(of)));
        }
        let kind = cell_of(mem, of, gradient::KIND).as_int();
        let kind = kind.expect("it says what it is");
        if kind == gradient::PATTERN {
            let image = pixels_of(interpreter, mem, cell_of(mem, of, pattern::PICTURE))?;
            let get = |at: u32| cell_of(mem, of, at);
            let matrix = [0, 1, 2, 3, 4, 5].map(|at| number_of(get(pattern::MATRIX + at)));
            return Ok(Ink::Pattern(Box::new(Tiled {
                image,
                repeats: [0, 1].map(|axis| get(pattern::REPEATS + axis) == Value::TRUE),
                matrix: super::single(matrix),
                is_smooth: state::get(mem, state, cell::IS_SMOOTH) == Value::TRUE,
                alpha: 255,
            })));
        }
        let cells = *mem.get(Row::at(of)).cells;
        let cells: Vec<Value> = cells.iter(mem).collect();
        let (numbers, stops) = cells[gradient::NUMBERS as usize..]
            .split_at((gradient::STOPS - gradient::NUMBERS) as usize);
        let numbers: Vec<f32> = numbers.iter().map(|v| number_of(*v) as f32).collect();
        let point = |at: usize| Point::new(numbers[at], numbers[at + 1]);
        let mut matrix = Matrix::IDENTITY;
        let line = match kind {
            gradient::LINEAR => Along::Linear(point(0), point(2)),
            gradient::RADIAL => Along::Circles([point(0), point(3)], [numbers[2], numbers[5]]),
            _ => {
                // It is turned about its middle, and its stops are where they were.
                let angle = f64::from(numbers[0]);
                let (sine, cosine) = (math::sin(angle) as f32, math::cos(angle) as f32);
                let middle = point(1);
                let turn = Matrix {
                    a: cosine,
                    b: sine,
                    c: -sine,
                    d: cosine,
                    e: 0.0,
                    f: 0.0,
                };
                let back = Matrix::shift(-middle.x, -middle.y);
                matrix = Matrix::shift(middle.x, middle.y).after(&turn).after(&back);
                Along::Conic(middle, [0.0, 1.0])
            }
        };
        let is_nothing = match line {
            Along::Linear(from, to) => from == to,
            Along::Circles([from, to], [first, last]) => from == to && first == last,
            _ => false,
        };
        if stops.is_empty() || is_nothing {
            return Ok(Ink::Nothing);
        }
        let stops = stops.chunks(2);
        let mut stops: Vec<_> = stops
            .map(|stop| (number_of(stop[0]) as f32, color_of(stop[1])))
            .collect();
        if stops.len() == 1 {
            stops.push((1.0, stops[0].1));
        }
        Ok(Ink::Gradient(Box::new(Gradient {
            line,
            stops,
            spread: Spread::Clamp,
            premultiplied: false,
            matrix,
        })))
    }
}

fn pixels_of(
    interpreter: &mut Interpreter<'_>,
    mem: &Mem,
    of: Value,
) -> Result<Arc<Pixels>, Lacks> {
    let kept = thread(interpreter).canvases.get(key(mem, of));
    kept.ok_or(Lacks::Picture(of))
}

/// The work of one step, which whoever asks paid for: see `Work::rest`.
const PIECE: u32 = 1 << 15;

/// The pixels of a picture for a machine, or what it does before it asks again.
pub fn ready(s: &mut Step<'_, '_>, of: Value) -> Result<Arc<Pixels>, Next> {
    match go_on(s.interpreter, s.mem, of, &mut Work::new(PIECE)) {
        Goes::Ready(pixels) => Ok(pixels),
        Goes::Comes => Err(Next::Outside),
        Goes::More => {
            s.work.rest();
            Err(Next::More)
        }
    }
}
