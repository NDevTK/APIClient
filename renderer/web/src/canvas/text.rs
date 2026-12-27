//! HTML §4.12.5.1.4 Text styles and §4.12.5.1.12 Drawing text to the bitmap: a text prepared in the font of a state, and its measures.
//!
//! Residual. Not covered: `lang`, which a text is not shaped by, and a text that goes both ways. The next diffs build: the language of a
//! `TextStyle`, which layout wants as well; and UAX #9. Absence shows as: Arabic with an English word in it whose halves have changed
//! places.

use super::state::{self, cell};
use super::{Context, element, known, style};

use crate::given::Given;
use crate::member::{Faces, does, thread};
use crate::platform;
use crate::{sheets, window};
use raster::matrix::Matrix;
use raster::path::Rect;
use renderer_canvas::text::Set as Drawn;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Next, Step};
use renderer_js::object::{ObjectValue, Row};
use renderer_js::store::Store;
use renderer_js::text;
use renderer_layout::lines::There;
use renderer_layout::style::{PageFaces, TextStyle};
use renderer_layout::unit::LayoutUnit;
use std::sync::Arc;

const NO_FONT: &str = "a font, without which nothing has a size";

/// A text as it is drawn.
pub struct Set {
    pub units: Vec<u16>,
    pub style: Arc<TextStyle>,
    /// What the style was made of.
    pub written: String,
    /// How far below the place that is given the alphabetic baseline is.
    pub baseline: f32,
    /// Which part of its width is before that place.
    share: f32,
    /// How wide each unit is.
    advances: Vec<f32>,
    measures: Measures,
}

/// What a font has above and below its alphabetic baseline.
#[derive(Clone, Copy)]
struct Measures {
    ascent: f32,
    descent: f32,
    /// SimpleFontData's NormalizedTypoAscentAndDescent: those of the em box, together as high as the font's size.
    em: [f32; 2],
}

/// The declarations that a state's font comes to.
fn declarations(store: &Store, mem: &Mem, state: Ref<Row>) -> String {
    let mut all = format!("font:{}", state::text_of(store, mem, state, cell::FONT));
    for (at, name, plain) in [
        (cell::LETTER, "letter-spacing", "0px"),
        (cell::WORD, "word-spacing", "0px"),
        (cell::STRETCH, "font-stretch", "normal"),
        (cell::KERNING, "font-kerning", "auto"),
        (cell::CAPS, "font-variant-caps", "normal"),
        (cell::RENDERING, "text-rendering", "auto"),
    ] {
        let word = state::text_of(store, mem, state, at);
        if word != plain {
            all.push_str(&format!(";{name}:{word}"));
        }
    }
    all
}

/// The style that such declarations are, which goes by the faces of the page and nothing else.
pub fn style(interpreter: &mut Interpreter<'_>, mem: &mut Mem, written: &str) -> Arc<TextStyle> {
    let window = window::window(interpreter, mem);
    let faces = match mem.get(window).fonts.some() {
        Some(_) => sheets::styled(interpreter, mem).faces().clone(),
        None => Arc::default(),
    };
    let canvases = &mut thread(interpreter).canvases;
    if canvases.faces != faces {
        canvases.styles.clear();
        canvases.faces = faces.clone();
    }
    if let Some(known) = thread(interpreter).canvases.styles.get(written) {
        return known.clone();
    }
    let made = style::alone(interpreter, mem, None, written);
    let made = Arc::new(TextStyle::of(interpreter.store, &made, &faces));
    let styles = &mut thread(interpreter).canvases.styles;
    if styles.len() >= 256 {
        styles.clear();
    }
    styles.insert(written.to_owned(), made.clone());
    made
}

fn faces<'a>(s: &'a mut Step<'_, '_>) -> Result<&'a mut (dyn Faces + Send + 'static), Next> {
    let faces = thread(s.interpreter).faces.as_deref_mut();
    faces.ok_or(Next::Gap(NO_FONT))
}

impl Measures {
    fn of(faces: &mut (dyn Faces + Send), style: &TextStyle) -> Measures {
        let whole = faces.metrics(style);
        let size = style.font.size.get();
        let Some(face) = faces.first(style) else {
            return Measures {
                ascent: 0.0,
                descent: 0.0,
                em: [0.0; 2],
            };
        };
        let own = face.metrics();
        let by = size / own.units_per_em;
        let exact = [own.ascent * by, -own.descent * by];
        let (mut ascent, mut descent) = (whole.ascent.float(), whole.descent.float());
        // Those of a tiny font would be the same for all baselines.
        if ascent < 3.0 || ascent + descent < 2.0 {
            [ascent, descent] = exact;
        }
        let [above, below] = own.typographic;
        let share = |above: f32, below: f32| {
            let height = above + below;
            (height > 0.0 && above >= 0.0 && above <= height).then_some(above / height)
        };
        let share = share(above, -below).or_else(|| share(exact[0], exact[1]));
        let above = LayoutUnit::of(share.unwrap_or(1.0) * size).float();
        Measures {
            ascent,
            descent,
            em: [above, size - above],
        }
    }

    /// BaseRenderingContext2D's GetFontBaseline.
    fn baseline(&self, word: &str) -> f32 {
        match word {
            "top" => self.em[0],
            "hanging" => self.hanging(),
            "middle" => (self.em[0] - self.em[1]) / 2.0,
            "ideographic" => -self.descent,
            "bottom" => -self.em[1],
            _ => 0.0,
        }
    }

    fn hanging(&self) -> f32 {
        self.ascent * 8.0 / 10.0
    }
}

impl Set {
    /// The text that the first argument is, in the font of the context.
    pub fn given(s: &mut Step<'_, '_>, r: Ref<Context>) -> Result<Set, Next> {
        let v = s.given(0);
        let v = known(s, v)?;
        let store = s.interpreter.store;
        let mut units = text::units(store, s.mem, v);
        for unit in &mut units {
            // "Replace all ASCII whitespace in text with U+0020 SPACE characters."
            if matches!(*unit, 0x09 | 0x0A | 0x0C | 0x0D) {
                *unit = 0x20;
            }
        }
        let state = s.mem.get(r).state;
        let is_rtl = match state::text_of(store, s.mem, state, cell::DIRECTION).as_str() {
            "ltr" => false,
            "rtl" => true,
            _ => {
                let element = element(s).expect("a text is drawn by a context");
                let style = style::style_of(s, element, "")?;
                TextStyle::of(store, &style, &PageFaces::default()).is_rtl
            }
        };
        let written = declarations(store, s.mem, state);
        let style = style(s.interpreter, s.mem, &written);
        match faces(s)?.there(&style, &units) {
            There::Yes => {}
            There::Comes => return Err(Next::Outside),
            There::Never => return Err(Next::Gap(NO_FONT)),
        }
        let mut advances = Vec::with_capacity(units.len());
        let faces = faces(s)?;
        faces.advances(&style, &units, &mut advances);
        let measures = Measures::of(faces, &style);
        let word = |at: u32| state::text_of(store, s.mem, state, at);
        let share = match (word(cell::ALIGN).as_str(), is_rtl) {
            ("center", _) => 0.5,
            ("right", _) | ("end", false) | ("start", true) => 1.0,
            _ => 0.0,
        };
        Ok(Set {
            baseline: measures.baseline(&word(cell::BASELINE)),
            units,
            style,
            written,
            share,
            advances,
            measures,
        })
    }

    pub fn width(&self) -> f32 {
        self.advances.iter().sum()
    }

    /// How much of the width is left of the place that is given.
    pub fn before(&self, width: f32) -> f32 {
        width * self.share
    }

    /// The least rectangle of whole pixels around each glyph, all together, from the left end of the alphabetic baseline.
    fn sides(&self, faces: &mut (dyn Faces + Send)) -> Rect {
        let mut all: Option<Rect> = None;
        let set = Drawn::new(self.style.font.size.get(), &Matrix::IDENTITY);
        for glyph in faces.glyphs(&self.style, &self.units, 0..self.units.len()) {
            let own = set.outline(&glyph.face, glyph.glyph, [0.0; 2]);
            let Some(own) = own.and_then(|path| path.bounds()) else {
                continue;
            };
            let [x, y] = glyph.at;
            let own = Rect::new(
                x + own.left.floor(),
                y + own.top.floor(),
                x + own.right.ceil(),
                y + own.bottom.ceil(),
            );
            all = Some(all.map_or(own, |all| {
                Rect::new(
                    all.left.min(own.left),
                    all.top.min(own.top),
                    all.right.max(own.right),
                    all.bottom.max(own.bottom),
                )
            }));
        }
        all.unwrap_or_default()
    }
}

/// `measureText()`, whose answers lie in the order of `NAMES`.
fn measure(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let r = super::this(s);
    let set = Set::given(s, r)?;
    let sides = set.sides(faces(s)?);
    s.work.charge(8 + 4 * set.units.len() as u64);
    let width = set.width();
    let before = set.before(width);
    let Measures {
        ascent, descent, ..
    } = set.measures;
    let all = [
        width,
        before - sides.left,
        sides.right - before,
        ascent - set.baseline,
        descent + set.baseline,
        -sides.top - set.baseline,
        sides.bottom + set.baseline,
        set.measures.hanging() - set.baseline,
        -set.baseline,
        -descent - set.baseline,
    ];
    // None of them is a negative zero.
    let cells = all.map(|v| Value::number(f64::from(v) + 0.0));
    let cells = List::default().extend(s.mem, cells);
    let state = Row::value(Row::of(s.mem, cells));
    let r = platform::make(s.interpreter, s.mem, Home::TextMetrics, state);
    Ok(Value::object(r))
}

pub const MEMBERS: &[crate::member::Built] =
    &[super::steps("measureText", |s| super::early(measure(s)))];

macro_rules! metrics {
    ($($name:literal $at:literal,)*) => {
        pub const METRICS: &[crate::member::Built] = &[$(does($name, |call| {
            let of = platform::state(call.mem, call.this_node());
            let v = call.mem.get(Row::at(of)).cells.get(call.mem, $at);
            Ok(v.expect("each has a number"))
        }),)*];
    };
}
metrics! {
    "width" 0, "actualBoundingBoxLeft" 1, "actualBoundingBoxRight" 2, "fontBoundingBoxAscent" 3, "fontBoundingBoxDescent" 4,
    "actualBoundingBoxAscent" 5, "actualBoundingBoxDescent" 6, "hangingBaseline" 7, "alphabeticBaseline" 8, "ideographicBaseline" 9,
}

/// What a text of an act waits for, where its faces went with the process that measured it.
pub fn is_there(interpreter: &mut Interpreter<'_>, style: &TextStyle, units: &[u16]) -> There {
    match thread(interpreter).faces.as_deref_mut() {
        Some(faces) => faces.there(style, units),
        None => There::Never,
    }
}
