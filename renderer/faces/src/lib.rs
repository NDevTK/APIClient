//! css-fonts-4 §5 Font Matching Algorithm, as far as the renderer does it: which faces the characters of a text have. Which fonts the
//! machine has, who runs the renderer knows: it is asked, and gives a font's bytes once. An answer holds for every path of every page
//! here, whenever it is asked again, so it is an input that all worlds share.
//!
//! A text is laid out once [`FaceTable::has`] says that its faces are there, and from then on nothing of it waits.
//!
//! Residual. Not covered: the language of a text, which a style does not have yet, so a character that no family has is asked for
//! without one; and of a page's own face the axes of its width and its slant, `size-adjust` and the like. The next diffs build: the
//! language in `TextStyle`; and what its rule says of them. Absence shows as: Chinese glyphs in a Japanese page, and a wide text of a
//! page's own font that is as narrow as the others.
#![forbid(unsafe_code)]

mod emoji;
mod runs;

use fonts::shape::{Feature, Placed, Run};
use fonts::{Data, Face, Made};
use renderer_base::dfail;
use renderer_base::hash::Seeded;
use renderer_layout::lines::{Drawn, Faces, Metrics, Others, There, Units, is_nothing};
use renderer_layout::style::{Family, Float, Font as Asked, PageFace, TextStyle};
use renderer_layout::unit::LayoutUnit;
use runs::Sort;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::ops::Range;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use unicode::character::Script;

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

/// Values of a variable font's axes, of which the last of a tag counts.
type Axes = Vec<([u8; 4], Float)>;

/// What a character is looked for in.
#[derive(Clone, PartialEq, Debug)]
enum Source {
    Machine(Font, Wish),
    /// With the values of its axes, if it is a variable font.
    Page(PageFace, Axes, Made),
}

/// What a text asks of a face, made of it where it has it not: css-fonts-4 §7.3 Synthesized faces.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Wish {
    weight: f32,
    is_italic: bool,
    makes: [bool; 2],
    /// By how much a face may be lighter: FontCache::CreateFontPlatformData, but for one that the machine has for a character.
    less: Option<f32>,
}

/// Where Chrome 159 takes a weight for a bold one.
const BOLD: f32 = 600.0;

impl Wish {
    fn of(font: &Asked, less: Option<f32>) -> Wish {
        Wish {
            weight: font.weight.get(),
            is_italic: font.is_italic,
            makes: font.makes,
            less,
        }
    }

    fn of_face(self, face: &Face) -> Made {
        let look = face.look();
        let is_light = match self.less {
            Some(less) => self.weight > look.weight + less,
            None => self.weight >= BOLD && look.weight < BOLD,
        };
        Made {
            is_bold: is_light && self.makes[0],
            is_slanted: self.is_italic && !look.is_slanted && self.makes[1],
        }
    }

    /// CSSSegmentedFontFace::GetFontData: by what the rule says of the face.
    fn of_rule(self, face: &PageFace) -> Made {
        let is_light = self.weight >= BOLD && face.weight[1].get() < BOLD;
        Made {
            is_bold: is_light && self.makes[0],
            is_slanted: self.is_italic && !face.is_italic && self.makes[1],
        }
    }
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
    Asked,
    Here(Data),
}

/// What a text's style chooses among what is there, which the next text mostly asks for again.
struct Chosen {
    font: Arc<Asked>,
    fonts: Arc<[Source]>,
    /// §5.2 "first available font".
    first: Option<Arc<Face>>,
    /// That is the face of the first of the fonts.
    leads: bool,
    /// Its number in the cache of shapes.
    number: u32,
}

/// How many styles are remembered with what they choose: those of a page's lines go by turns.
const CHOSEN: usize = 16;

/// Which text a shape is of, by the number of its font: what a style says of faces, their size, axes and features.
#[derive(PartialEq, Eq, Hash)]
struct Cut {
    font: u32,
    text: Vec<u16>,
    range: Range<usize>,
    is_rtl: bool,
}

/// The shapes of the texts that were asked for lately: a line is measured once and drawn in each picture of its page. Those alone of which
/// every face was there, so nothing that comes later makes another of them. The first that came goes first.
#[derive(Default)]
struct ShapeCache {
    fonts: HashMap<Arc<Asked>, u32, Seeded>,
    all: HashMap<Arc<Cut>, Arc<Shaped>, Seeded>,
    order: VecDeque<Arc<Cut>>,
    held: usize,
}

/// How many bytes of shapes are kept.
const SHAPES: usize = 8 << 20;

impl ShapeCache {
    fn font(&mut self, font: &Arc<Asked>) -> u32 {
        let next = self.fonts.len() as u32;
        match self.fonts.get(font) {
            Some(number) => *number,
            None => *self.fonts.entry(font.clone()).or_insert(next),
        }
    }

    fn weight(of: &Cut, shaped: &Shaped) -> usize {
        let glyphs: usize = shaped.0.iter().map(|(_, glyphs)| glyphs.len()).sum();
        let own = size_of::<Cut>() + size_of::<Shaped>() + shaped.0.len() * size_of::<Part>();
        own + of.text.len() * 2 + glyphs * size_of::<Placed>()
    }

    fn put(&mut self, of: Cut, shaped: &Arc<Shaped>) {
        self.held += ShapeCache::weight(&of, shaped);
        let of = Arc::new(of);
        let was = self.all.insert(of.clone(), shaped.clone());
        debug_assert!(was.is_none(), "a text is shaped where it is not known");
        self.order.push_back(of);
        while self.held > SHAPES
            && let Some(first) = self.order.pop_front()
        {
            let gone = self.all.remove(&first).expect("each is there once");
            self.held -= ShapeCache::weight(&first, &gone);
        }
    }
}

/// The parts of a range of a text, each with its glyphs from the left on.
#[derive(Default)]
struct Shaped(Vec<(Part, Vec<Placed>)>);

#[derive(Default)]
pub struct FaceTable {
    /// The one asked for last is the first. None of them outlives something new that is there.
    chosen: Vec<Chosen>,
    shapes: ShapeCache,
    /// The characters that a face which is there has, by the number of their font in the cache of shapes.
    has: HashSet<(u32, char), Seeded>,
    questions: Vec<Question>,
    /// None while the answer is out.
    answers: HashMap<Question, Option<Option<Font>>, Seeded>,
    files: HashMap<u32, File, Seeded>,
    /// None for bytes that are no font.
    faces: HashMap<Font, Option<Arc<Face>>, Seeded>,
    /// What was made of them.
    made: HashMap<(Font, Made), Arc<Face>, Seeded>,
    /// Those of pages, by numbers that their bytes have, so that no page has another's.
    own: HashMap<u64, Option<Arc<Face>>, Seeded>,
    /// The same at these values.
    placed: HashMap<(u64, Axes, Made), Arc<Face>, Seeded>,
    asks: Vec<Ask>,
    /// See `lacks`.
    is_late: bool,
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

    fn advances(
        &mut self,
        style: &TextStyle,
        text: &[u16],
        units: Units,
        to: &mut Vec<f32>,
    ) -> Others {
        self.table().advances(style, text, units, to)
    }

    fn glyphs(&mut self, style: &TextStyle, text: &[u16], units: Units) -> Vec<Drawn> {
        self.table().glyphs(style, text, units)
    }

    fn first(&mut self, style: &TextStyle) -> Option<Arc<Face>> {
        self.table().first(style)
    }

    fn own(&mut self, number: u64, bytes: &mut dyn FnMut() -> Vec<u8>) -> bool {
        self.table().own(number, bytes)
    }

    fn wants(&mut self, style: &TextStyle, all: &BTreeSet<char>, to: &mut Vec<u32>) -> bool {
        self.table().wants(style, all, to)
    }
}

/// What a text is drawn with: a face, a script, and which units of the text.
struct Part {
    face: Option<Arc<Face>>,
    script: Script,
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
        let parts = self.parts(&style.font, units, 0..units.len());
        parts.is_ok_and(|(_, is_whole)| is_whole)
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
        self.chosen.clear();
    }

    /// The bytes of a file, or none of one that is there no more.
    pub fn came(&mut self, file: u32, bytes: Option<Data>) {
        let bytes = bytes.unwrap_or(Data::Kept(&[]));
        let was = self.files.insert(file, File::Here(bytes));
        let is_asked = matches!(was, Some(File::Asked));
        assert!(is_asked, "file {file} was not asked for, or has come");
        self.chosen.clear();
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
                let face = face.map(|face| Arc::new(face.named(font.instance)));
                self.faces.insert(font, face.clone());
                Ok(face)
            }
            Some(File::Asked) => Err(Waits),
            None => {
                self.asks.push(Ask::File(font.file));
                self.files.insert(font.file, File::Asked);
                Err(Waits)
            }
        }
    }

    /// The same with what is to be made of it.
    fn face_as(&mut self, font: Font, wish: Wish) -> Result<Option<Arc<Face>>, Waits> {
        let Some(face) = self.face(font)? else {
            return Ok(None);
        };
        let made = wish.of_face(&face);
        if made == Made::default() {
            return Ok(Some(face));
        }
        let own = self.made.entry((font, made));
        Ok(Some(
            own.or_insert_with(|| Arc::new(face.with(made))).clone(),
        ))
    }

    /// The fonts that the families have, the first one first, and the standard one last.
    fn fonts(&mut self, font: &Asked) -> Result<Vec<Source>, Waits> {
        let look = Look::of(font);
        let standard = Family::Generic("");
        let wish = Wish::of(font, Some(200.0));
        let mut fonts: Vec<Source> = Vec::new();
        let mut waits = false;
        for family in font.families.iter().chain([&standard]) {
            let question = match family {
                Family::Named(name) => Question::Family(name.clone(), look),
                Family::Generic(name) => Question::Generic(name, look),
                Family::Page(faces) => {
                    fonts.extend(faces.iter().map(|face| {
                        let [least, most] = face.weight.map(|weight| weight.get() as u16);
                        let weight = look.weight.clamp(least, most.max(least));
                        // css-fonts-4 §7.2 Feature and variation precedence: the style's own settings come last.
                        let mut axes = vec![(*b"wght", Float::of(weight.into()))];
                        axes.extend(font.is_optical.then_some((*b"opsz", font.size)));
                        axes.extend(&font.axes);
                        Source::Page(face.clone(), axes, wish.of_rule(face))
                    }));
                    continue;
                }
            };
            // All at once, so that a list of names takes one round and not one for each.
            match self.ask(question) {
                Err(Waits) => waits = true,
                Ok(answer) => {
                    let font = answer.map(|font| Source::Machine(font, wish));
                    fonts.extend(font.filter(|font| !fonts.contains(font)));
                }
            }
        }
        if waits { Err(Waits) } else { Ok(fonts) }
    }

    /// The fonts of a style, and the first available of them.
    fn chosen(&mut self, font: &Arc<Asked>) -> Result<&Chosen, Waits> {
        match self.chosen.iter().position(|of| of.font == *font) {
            Some(at) => self.chosen[..=at].rotate_right(1),
            None => {
                let fonts = self.fonts(font)?;
                let own = fonts.first().map(|font| self.face_of(font, ' '));
                let number = self.shapes.font(font);
                let new = Chosen {
                    number,
                    leads: own.transpose()?.flatten().is_some(),
                    first: self.first_of(&fonts)?,
                    font: font.clone(),
                    fonts: fonts.into(),
                };
                self.chosen.truncate(CHOSEN - 1);
                self.chosen.insert(0, new);
            }
        }
        Ok(&self.chosen[0])
    }

    /// The face of a font, for the character if it is for only some. None where the font is no font, or is not there yet.
    fn face_of(&mut self, font: &Source, c: char) -> Result<Option<Arc<Face>>, Waits> {
        match font {
            Source::Machine(font, wish) => self.face_as(*font, *wish),
            Source::Page(face, axes, made) => {
                let Some(file) = face.file.filter(|_| face.is_for(c)) else {
                    return Ok(None);
                };
                let own = self.own.get(&file).cloned().flatten();
                Ok(own.map(|own| {
                    // Those that it does not have make no other face of it.
                    let axes = axes.iter().filter(|(tag, _)| own.has_axis(*tag));
                    let axes: Axes = axes.copied().collect();
                    let at = || {
                        let axes: Vec<_> = axes.iter().map(|(tag, v)| (*tag, v.get())).collect();
                        Arc::new(own.instance(&axes).with(*made))
                    };
                    let placed = self.placed.entry((file, axes.clone(), *made));
                    placed.or_insert_with(at).clone()
                }))
            }
        }
    }

    /// The face of the page's own, by its number there, that a character waits for: none where one that is there has it.
    /// `number`: that of the font in the cache of shapes.
    fn waits_for(
        &mut self,
        (number, fonts): (u32, &[Source]),
        c: char,
    ) -> Result<Option<u32>, Waits> {
        if self.has.contains(&(number, c)) {
            return Ok(None);
        }
        for font in fonts {
            if let Source::Page(face, ..) = font
                && face.file.is_none()
            {
                if face.is_for(c) {
                    return Ok(Some(face.number));
                }
                continue;
            }
            if self
                .face_of(font, c)?
                .is_some_and(|face| face.glyph(c).is_some())
            {
                self.has.insert((number, c));
                return Ok(None);
            }
        }
        Ok(None)
    }

    /// §5.2 "first available font": the first face there is of the families that is for a space.
    fn first_of(&mut self, fonts: &[Source]) -> Result<Option<Arc<Face>>, Waits> {
        for font in fonts {
            if let Some(face) = self.face_of(font, ' ')? {
                return Ok(Some(face));
            }
        }
        Ok(None)
    }

    /// css-fonts-4 §5.3 Cluster Matching: the first face that has all of a cluster, or else the first that has its first character, and
    /// else what the machine has for that. Which of them come first the sort says: UTS #51 §4.3 Emoji and Text Presentation Selectors.
    /// `beside`: what the machine had for others in the run, each of which Blink's FontFallbackIterator tries before it asks again.
    ///
    /// Residual. Not covered: those of the run before the units that are asked about, by which a line that begins within a run may be drawn in
    /// another face than it was measured in. The next diff builds: the range of the text's item with its units. Absence shows as: a sign in the
    /// second line of a paragraph in another face than Chrome's.
    fn matching(
        &mut self,
        (fonts, wish): (&[Source], Wish),
        cluster: &[char],
        sort: Sort,
        beside: &mut Vec<Arc<Face>>,
    ) -> Result<Option<Arc<Face>>, Waits> {
        let c = cluster[0];
        let may = |face: &Arc<Face>| sort != Sort::TextSelected || !face.has_pictures();
        let has = |face: &Arc<Face>| face.glyph(c).is_some() && may(face);
        let emoji = match sort {
            Sort::Emoji | Sort::EmojiSelected => self.ask(Question::Character(c, true))?,
            Sort::Text | Sort::TextSelected => None,
        };
        let emoji = emoji.map(|font| Source::Machine(font, wish));
        // An emoji by its own nature is a character of the text's fonts like others, and a selected one is of none that has no colours.
        let (first, last) = match sort {
            Sort::EmojiSelected => (emoji, None),
            _ => (None, emoji),
        };
        let mut nearest = None;
        for font in first.iter().chain(fonts).chain(&last) {
            let Some(face) = self.face_of(font, c)?.filter(has) else {
                continue;
            };
            if runs::has_all(&face, cluster) {
                return Ok(Some(face));
            }
            nearest = nearest.or(Some(face));
        }
        if nearest.is_some() {
            return Ok(nearest);
        }
        // Asked for where one beside it has it too, since a line that begins behind that one is drawn without it.
        let own = match self.ask(Question::Character(c, false))? {
            Some(font) => self.face_as(font, wish)?.filter(has),
            None => None,
        };
        if let Some(face) = beside.iter().find(|face| has(face)) {
            return Ok(Some(face.clone()));
        }
        beside.extend(own.clone());
        Ok(own)
    }

    /// A range of a text cut where another face or another script begins, and whether each face of it is there. A character that has a glyph
    /// nowhere stands in the first face, whose box it shows, and so does one whose face is not there.
    fn parts(
        &mut self,
        font: &Arc<Asked>,
        units: &[u16],
        range: Range<usize>,
    ) -> Result<(Vec<Part>, bool), Waits> {
        let chosen = self.chosen(font)?;
        let (fonts, first) = (chosen.fonts.clone(), chosen.first.clone());
        let leader = first.as_ref().filter(|_| chosen.leads);
        let wish = Wish::of(font, None);
        let mut parts: Vec<Part> = Vec::new();
        let mut known: HashMap<(Vec<char>, Sort), Option<Arc<Face>>, Seeded> = HashMap::default();
        let mut waits = false;
        let mut beside: Vec<Arc<Face>> = Vec::new();
        let mut run = None;
        // What `matching` finds first for a character, where that is the first available font.
        let lead = |c: char| {
            let is_its = match fonts.first()? {
                Source::Machine(..) => true,
                Source::Page(face, ..) => face.is_for(c),
            };
            leader.filter(|face| is_its && face.glyph(c).is_some())
        };
        for cluster in runs::clusters(units, range) {
            let of = (cluster.script, cluster.sort);
            if run.replace(of) != Some(of) && !beside.is_empty() {
                beside.clear();
                known.clear();
            }
            // One letter that the first face of all has is nearly every cluster, and needs no look further.
            let leads = match cluster.text[..] {
                [c] if cluster.sort == Sort::Text && runs::is_drawn(c) => lead(c),
                _ => None,
            };
            let mut key = (Vec::new(), cluster.sort);
            if leads.is_none() {
                key.0
                    .extend(cluster.text.iter().filter(|c| runs::is_drawn(**c)));
            }
            let same = match leads {
                Some(face) => Some(Some(face.clone())),
                None => known.get(&key).cloned(),
            };
            let face = match same {
                Some(face) => face,
                None => {
                    let found = match key.0.is_empty() {
                        false => self.matching((&fonts, wish), &key.0, cluster.sort, &mut beside),
                        true => Ok(None),
                    };
                    // The others are asked for as well, so that all come in one round.
                    waits |= found.is_err();
                    let face = found.unwrap_or(None).or(first.clone());
                    known.insert(key, face.clone());
                    face
                }
            };
            let is_same = |last: &&mut Part| {
                let is_face = match (&last.face, &face) {
                    (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                    (None, None) => true,
                    _ => false,
                };
                is_face && last.script == cluster.script
            };
            match parts.last_mut().filter(is_same) {
                Some(last) => last.end = cluster.end,
                None => parts.push(Part {
                    face,
                    script: cluster.script,
                    start: cluster.start,
                    end: cluster.end,
                }),
            }
        }
        Ok((parts, !waits))
    }

    /// A text is measured or drawn whose faces nobody asked for: they are asked for now, and it has the first face that is there until then.
    fn lacks(&mut self) {
        dfail!("a text is measured once its faces are there: ask for those of all of it before");
        self.is_late = true;
    }

    /// Whether something was drawn since this was asked last with a face that is on its way: it is to be drawn again once that came.
    pub fn takes_late(&mut self) -> bool {
        let is_open = |file: &File| matches!(file, File::Asked);
        std::mem::take(&mut self.is_late)
            && (self.answers.values().any(Option::is_none) || self.files.values().any(is_open))
    }

    /// Each glyph of units of a text from the left on, with how far the next one is from it. What comes back has the parts that they are of,
    /// in the order of the text, whose places are from the unit on that is beside it.
    fn shape(
        &mut self,
        style: &TextStyle,
        text: &[u16],
        units: Units,
        mut each: impl FnMut(&Arc<Face>, Placed, f32),
    ) -> (Arc<Shaped>, usize) {
        let Units { range, is_rtl } = units;
        // What is further away says nothing about them.
        let from = range.start.saturating_sub(runs::NEAR);
        let text = &text[from..text.len().min(range.end + runs::NEAR)];
        let range = range.start - from..range.end - from;
        let shaped = self.shaped(&style.font, text, range, is_rtl);
        let count = shaped.0.len();
        for at in 0..count {
            let (part, glyphs) = &shaped.0[if is_rtl { count - 1 - at } else { at }];
            let Some(face) = &part.face else {
                continue;
            };
            for (i, glyph) in glyphs.iter().enumerate() {
                // Letters are spaced behind each cluster, in the direction of the text.
                let space = match text[glyph.cluster as usize] {
                    0x20 => style.letter_spacing.get() + style.word_spacing.get(),
                    unit if is_nothing(unit) => 0.0,
                    _ => style.letter_spacing.get(),
                };
                let next = glyphs.get(i + 1).map(|next| next.cluster);
                let mut glyph = *glyph;
                if is_rtl {
                    glyph.offset[0] += space;
                }
                let is_last = next != Some(glyph.cluster);
                let advance = glyph.advance[0] + if is_last { space } else { 0.0 };
                glyph.cluster += from as u32;
                each(face, glyph, advance);
            }
        }
        (shaped, from)
    }

    /// What `shape` has without the spaces that the style puts between letters.
    fn shaped(
        &mut self,
        font: &Arc<Asked>,
        text: &[u16],
        range: Range<usize>,
        is_rtl: bool,
    ) -> Arc<Shaped> {
        let number = self.chosen(font).map(|chosen| chosen.number).ok();
        let of = number.map(|font| Cut {
            font,
            text: text.to_vec(),
            range: range.clone(),
            is_rtl,
        });
        if let Some(known) = of.as_ref().and_then(|of| self.shapes.all.get(of)) {
            return known.clone();
        }
        let parts = self.parts(font, text, range);
        let (parts, is_whole) = parts.unwrap_or_default();
        if !is_whole {
            self.lacks();
        }
        let features = font.features.iter().map(|(tag, value)| Feature {
            tag: *tag,
            value: *value,
            range: 0..usize::MAX,
        });
        let features: Vec<Feature> = features.collect();
        let shown = runs::shown(text);
        let glyphs = |part: &Part| match &part.face {
            None => Vec::new(),
            Some(face) => {
                let run = Run {
                    text: &shown,
                    range: part.start..part.end,
                    size: font.size.get(),
                    rounds: false,
                    script: part.script,
                    is_rtl,
                    features: &features,
                };
                face.shape(&run).glyphs
            }
        };
        let with_glyphs = |part: Part| {
            let glyphs = glyphs(&part);
            (part, glyphs)
        };
        let shaped = Arc::new(Shaped(parts.into_iter().map(with_glyphs).collect()));
        if let Some(of) = of.filter(|_| is_whole) {
            self.shapes.put(of, &shaped);
        }
        shaped
    }
}

fn metrics(face: &Face, style: &TextStyle) -> Metrics {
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

impl Faces for FaceTable {
    fn there(&mut self, style: &TextStyle, units: &[u16]) -> There {
        if !self.has(style, units) {
            return There::Comes;
        }
        match Faces::first(self, style) {
            Some(_) => There::Yes,
            None => There::Never,
        }
    }

    /// In whole pixels, as Chrome 159 has them.
    fn metrics(&mut self, style: &TextStyle) -> Metrics {
        let Some(face) = Faces::first(self, style) else {
            return Metrics {
                ascent: LayoutUnit::ZERO,
                descent: LayoutUnit::ZERO,
                gap: LayoutUnit::ZERO,
                x_height: 0.0,
                average: 0.0,
                span: 0.0,
            };
        };
        metrics(&face, style)
    }

    fn first(&mut self, style: &TextStyle) -> Option<Arc<Face>> {
        let chosen = self.chosen(&style.font);
        let first = chosen.map(|chosen| chosen.first.clone());
        first.unwrap_or_else(|Waits| {
            self.lacks();
            None
        })
    }

    fn glyphs(&mut self, style: &TextStyle, text: &[u16], units: Units) -> Vec<Drawn> {
        let mut drawn = Vec::new();
        let mut pen = 0.0;
        self.shape(style, text, units, |face, glyph, advance| {
            let at = [pen + glyph.offset[0], glyph.offset[1]];
            drawn.push(Drawn {
                face: face.clone(),
                glyph: glyph.glyph,
                unit: glyph.cluster,
                at,
            });
            pen += advance;
        });
        drawn
    }

    fn advances(
        &mut self,
        style: &TextStyle,
        text: &[u16],
        units: Units,
        to: &mut Vec<f32>,
    ) -> Others {
        let (start, own) = (to.len(), units.range.clone());
        to.resize(start + own.len(), 0.0);
        let mut is_first = vec![false; own.len()];
        let (shaped, from) = self.shape(style, text, units, |_, glyph, advance| {
            let at = glyph.cluster as usize - own.start;
            to[start + at] += advance;
            is_first[at] = true;
        });
        runs::share(&text[own], &is_first, &mut to[start..]);
        let first = Faces::first(self, style);
        let others = shaped.0.iter().filter_map(|(part, _)| {
            let face = part.face.as_ref()?;
            let is_first = first.as_ref().is_some_and(|first| Arc::ptr_eq(first, face));
            (!is_first).then(|| (part.start + from..part.end + from, metrics(face, style)))
        });
        others.collect()
    }

    fn own(&mut self, number: u64, bytes: &mut dyn FnMut() -> Vec<u8>) -> bool {
        let read = || {
            self.chosen.clear();
            Face::read(bytes().into(), 0).map(Arc::new)
        };
        self.own.entry(number).or_insert_with(read).is_some()
    }

    fn wants(&mut self, style: &TextStyle, all: &BTreeSet<char>, to: &mut Vec<u32>) -> bool {
        let Ok(chosen) = self.chosen(&style.font) else {
            return false;
        };
        let (number, fonts) = (chosen.number, chosen.fonts.clone());
        let mut is_known = true;
        for c in all {
            match self.waits_for((number, &fonts), *c) {
                Err(Waits) => is_known = false,
                Ok(Some(face)) if !to.contains(&face) => to.push(face),
                Ok(_) => {}
            }
        }
        is_known
    }
}
