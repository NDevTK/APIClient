//! css-fonts-4 §5 Font Matching Algorithm, as far as the renderer does it: which faces the characters of a text have. Which fonts the
//! machine has, who runs the renderer knows: it is asked, and gives a font's bytes once. An answer holds for every path of every page
//! here, whenever it is asked again, so it is an input that all worlds share.
//!
//! A text is laid out once [`FaceTable::has`] says that its faces are there, and from then on nothing of it waits.
//!
//! Residual. Not covered: the language of a text, which a style does not have yet, so a character that no family has is asked for
//! without one; and `@font-face`. The next diffs build: the language in `TextStyle`, and the faces of a page before those of the machine.
//! Absence shows as: Chinese glyphs in a Japanese page, and a page's own font in the standard one.
#![forbid(unsafe_code)]

mod cluster;

use fonts::{Face, Placed, Run};
use renderer_base::hash::Seeded;
use renderer_layout::lines::{Faces, Metrics, There};
use renderer_layout::style::{Family, Font as Asked, TextStyle};
use renderer_layout::unit::LayoutUnit;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// How a face looks: a weight from 1 to 1000, a width by the nine steps of `font-stretch` from 1 on, and whether it is slanted.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Look {
    pub weight: u16,
    pub width: u8,
    pub is_italic: bool,
}

/// What is asked of the machine's fonts.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Question {
    Family(String, Look),
    /// css-fonts-4 §2.1.3 `<generic-family>`, by its name. The empty one is what a text has that names no family of the machine's.
    Generic(&'static str, Look),
    /// A font that has a character which no family of the text's has, and whether it is to be an emoji.
    Character(char, bool),
}

/// A font of the machine: a number that stands for its bytes, and which named instance of a variable font it is, from 1 on, or 0.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Font {
    pub file: u32,
    pub instance: u32,
}

/// What is to be said to who runs the renderer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Ask {
    /// With the number that its answer names.
    Question(u32, Question),
    File(u32),
}

enum File {
    /// So many bytes came.
    Comes(Vec<u8>),
    Here(Arc<[u8]>),
}

#[derive(Default)]
pub struct FaceTable {
    questions: Vec<Question>,
    /// None while the answer is out.
    answers: HashMap<Question, Option<Option<Font>>, Seeded>,
    files: HashMap<u32, File, Seeded>,
    /// None for bytes that are no font.
    faces: HashMap<Font, Option<Arc<Face>>, Seeded>,
    asks: Vec<Ask>,
}

/// The table of a process, which each of its pages measures with.
#[derive(Clone, Default)]
pub struct Shared(Arc<Mutex<FaceTable>>);

impl Shared {
    pub fn table(&self) -> MutexGuard<'_, FaceTable> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Faces for Shared {
    fn there(&mut self, style: &TextStyle, units: &[u16]) -> There {
        self.table().there(style, units)
    }

    fn metrics(&mut self, style: &TextStyle) -> Metrics {
        self.table().metrics(style)
    }

    fn advances(&mut self, style: &TextStyle, units: &[u16], to: &mut Vec<f32>) {
        self.table().advances(style, units, to);
    }
}

/// What a text is drawn with: a face, and which units of the text.
struct Part {
    face: Option<Arc<Face>>,
    start: usize,
    end: usize,
}

/// Something was asked that is not there yet.
struct Waits;

impl Look {
    fn of(font: &Asked) -> Look {
        /// css-fonts-4 §2.3: the percentages of the nine keywords.
        const STEPS: [f32; 9] = [50.0, 62.5, 75.0, 87.5, 100.0, 112.5, 125.0, 150.0, 200.0];
        let stretch = font.stretch.get();
        let step = STEPS.iter().position(|step| stretch <= *step);
        Look {
            weight: font.weight.get().clamp(1.0, 1000.0) as u16,
            width: step.map_or(9, |step| step as u8 + 1),
            is_italic: font.is_italic,
        }
    }
}

impl FaceTable {
    /// Whether all faces are there that the text needs. What is not there is asked for, and the text is to come again behind an answer.
    pub fn has(&mut self, style: &TextStyle, units: &[u16]) -> bool {
        self.parts(&style.font, units).is_ok()
    }

    /// What was asked since this was called last.
    pub fn asks(&mut self) -> Vec<Ask> {
        std::mem::take(&mut self.asks)
    }

    /// The machine's answer to the question of this number: none where it has no such font.
    pub fn answered(&mut self, number: u32, font: Option<Font>) {
        let question = &self.questions[number as usize - 1];
        let answer = self.answers.get_mut(question).expect("it was asked");
        assert!(answer.is_none(), "question {number} was answered twice");
        *answer = Some(font);
    }

    /// The next bytes of a file. One that ends without any is there no more.
    pub fn came(&mut self, file: u32, bytes: &[u8], last: bool) {
        let Some(File::Comes(all)) = self.files.get_mut(&file) else {
            panic!("file {file} was not asked for, or has come");
        };
        all.extend_from_slice(bytes);
        if last {
            let all = std::mem::take(all);
            self.files.insert(file, File::Here(all.into()));
        }
    }

    fn ask(&mut self, question: Question) -> Result<Option<Font>, Waits> {
        if let Some(answer) = self.answers.get(&question) {
            return answer.ok_or(Waits);
        }
        self.questions.push(question.clone());
        let number = u32::try_from(self.questions.len()).expect("questions that are in memory");
        self.asks.push(Ask::Question(number, question.clone()));
        self.answers.insert(question, None);
        Err(Waits)
    }

    fn face(&mut self, font: Font) -> Result<Option<Arc<Face>>, Waits> {
        if let Some(face) = self.faces.get(&font) {
            return Ok(face.clone());
        }
        match self.files.get(&font.file) {
            Some(File::Here(bytes)) => {
                let face = Face::read(bytes.clone(), 0);
                let face = face.map(Arc::new);
                self.faces.insert(font, face.clone());
                Ok(face)
            }
            Some(File::Comes(_)) => Err(Waits),
            None => {
                self.asks.push(Ask::File(font.file));
                self.files.insert(font.file, File::Comes(Vec::new()));
                Err(Waits)
            }
        }
    }

    /// The fonts that the families have, the first one first, and the standard one last.
    fn fonts(&mut self, font: &Asked) -> Result<Vec<Font>, Waits> {
        let look = Look::of(font);
        let own = font.families.iter().map(|family| match family {
            Family::Named(name) => Question::Family(name.clone(), look),
            Family::Generic(name) => Question::Generic(name, look),
        });
        let standard = Question::Generic("", look);
        // All at once, so that a list of names takes one round and not one for each.
        let answers: Vec<_> = own
            .chain([standard])
            .map(|question| self.ask(question))
            .collect();
        let mut fonts = Vec::new();
        for answer in answers {
            fonts.extend(answer?.filter(|font| !fonts.contains(font)));
        }
        Ok(fonts)
    }

    /// The first face there is of the families.
    fn first(&mut self, fonts: &[Font]) -> Result<Option<Arc<Face>>, Waits> {
        for font in fonts {
            if let Some(face) = self.face(*font)? {
                return Ok(Some(face));
            }
        }
        Ok(None)
    }

    /// css-fonts-4 §5.3 Cluster Matching: the first face that has a character, and else what the machine has for it.
    fn matching(
        &mut self,
        fonts: &[Font],
        c: char,
        wants: bool,
    ) -> Result<Option<Arc<Face>>, Waits> {
        let has = |face: &Arc<Face>| face.glyph(c).is_some();
        for font in fonts {
            if let Some(face) = self.face(*font)?.filter(has) {
                return Ok(Some(face));
            }
        }
        for is_emoji in [true, false] {
            // Any character that no emoji's font has is asked for as another is.
            if is_emoji && !wants {
                continue;
            }
            let Some(font) = self.ask(Question::Character(c, is_emoji))? else {
                continue;
            };
            if let Some(face) = self.face(font)?.filter(has) {
                return Ok(Some(face));
            }
        }
        Ok(None)
    }

    /// The text cut where another face begins. A character that has a glyph nowhere stands in the first face, whose box it shows.
    fn parts(&mut self, font: &Asked, units: &[u16]) -> Result<Vec<Part>, Waits> {
        let fonts = self.fonts(font)?;
        let first = self.first(&fonts)?;
        let mut parts: Vec<Part> = Vec::new();
        let mut known: HashMap<(char, bool), Option<Arc<Face>>, Seeded> = HashMap::default();
        let mut waits = false;
        let mut at = 0;
        let characters = char::decode_utf16(units.iter().copied());
        let characters = characters.map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER));
        let mut characters = characters.peekable();
        while let Some(c) = characters.next() {
            let is_emoji = cluster::is_emoji(c, characters.peek().copied());
            let end = at + c.len_utf16();
            let last = parts.last_mut();
            // What belongs to the character before it is drawn with that one's face.
            if let Some(last) = last
                && cluster::goes_on(c)
            {
                (last.end, at) = (end, end);
                continue;
            }
            let face = match known.get(&(c, is_emoji)) {
                Some(face) => face.clone(),
                None => {
                    let found = match cluster::is_drawn(c) {
                        true => self.matching(&fonts, c, is_emoji),
                        false => Ok(None),
                    };
                    // The others are asked for as well, so that all come in one round.
                    waits |= found.is_err();
                    let face = found.unwrap_or(None).or(first.clone());
                    known.insert((c, is_emoji), face.clone());
                    face
                }
            };
            let is_same = |last: &&mut Part| match (&last.face, &face) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            };
            match parts.last_mut().filter(is_same) {
                Some(last) => last.end = end,
                None => parts.push(Part {
                    face,
                    start: at,
                    end,
                }),
            }
            at = end;
        }
        match waits {
            true => Err(Waits),
            false => Ok(parts),
        }
    }
}

const THERE: &str = "a text is measured once its faces are there";

/// A glyph of a text, whose origin on the baseline is so many pixels right of the text's beginning and below its baseline.
#[derive(Debug)]
pub struct Drawn {
    pub face: Arc<Face>,
    pub glyph: u16,
    pub at: [f32; 2],
}

impl FaceTable {
    /// The glyphs of a range of a text, each where `advances` has it.
    pub fn glyphs(&mut self, style: &TextStyle, units: &[u16], range: Range<usize>) -> Vec<Drawn> {
        let mut drawn = Vec::new();
        let mut pen = 0.0;
        self.shape(style, units, range, |face, glyph, advance| {
            let at = [pen + glyph.offset[0], glyph.offset[1]];
            drawn.push(Drawn {
                face: face.clone(),
                glyph: glyph.glyph,
                at,
            });
            pen += advance;
        });
        drawn
    }

    /// Each glyph of a range of a text in its order, with how far the next one is from it.
    fn shape(
        &mut self,
        style: &TextStyle,
        units: &[u16],
        range: Range<usize>,
        mut each: impl FnMut(&Arc<Face>, Placed, f32),
    ) {
        // The faces of the range alone: what is around it may be of another style.
        let parts = self.parts(&style.font, &units[range.clone()]);
        for part in parts.unwrap_or_else(|Waits| panic!("{THERE}")) {
            let range = range.start + part.start..range.start + part.end;
            let Some(face) = part.face else {
                continue;
            };
            let shaped = face.shape(&Run {
                text: units,
                range,
                size: style.font.size.get(),
                rounds: false,
                features: &[],
            });
            for glyph in shaped.glyphs {
                let word = match units[glyph.cluster as usize] {
                    0x20 => style.word_spacing.get(),
                    _ => 0.0,
                };
                let advance = glyph.advance[0] + style.letter_spacing.get() + word;
                each(&face, glyph, advance);
            }
        }
    }
}

impl Faces for FaceTable {
    fn there(&mut self, style: &TextStyle, units: &[u16]) -> There {
        if !self.has(style, units) {
            return There::Comes;
        }
        let first = self.fonts(&style.font).and_then(|fonts| self.first(&fonts));
        match first.unwrap_or_else(|Waits| panic!("{THERE}")) {
            Some(_) => There::Yes,
            None => There::Never,
        }
    }

    /// In whole pixels, as Chrome 159 has them.
    fn metrics(&mut self, style: &TextStyle) -> Metrics {
        let first = self.fonts(&style.font).and_then(|fonts| self.first(&fonts));
        let Some(face) = first.unwrap_or_else(|Waits| panic!("{THERE}")) else {
            return Metrics {
                ascent: LayoutUnit::ZERO,
                descent: LayoutUnit::ZERO,
                gap: LayoutUnit::ZERO,
                x_height: 0.0,
                average: 0.0,
                span: 0.0,
            };
        };
        let own = face.metrics();
        let scale = style.font.size.get() / own.units_per_em;
        let whole = |pixels: f32| LayoutUnit::whole((pixels * scale).round() as i32);
        Metrics {
            ascent: whole(own.ascent),
            descent: whole(-own.descent),
            gap: whole(own.line_gap),
            x_height: own.x_height.unwrap_or(own.units_per_em / 2.0) * scale,
            average: (own.average * scale).round(),
            span: (own.span * scale).round(),
        }
    }

    fn advances(&mut self, style: &TextStyle, units: &[u16], to: &mut Vec<f32>) {
        let start = to.len();
        to.resize(start + units.len(), 0.0);
        self.shape(style, units, 0..units.len(), |_, glyph, advance| {
            to[start + glyph.cluster as usize] += advance;
        });
    }
}
