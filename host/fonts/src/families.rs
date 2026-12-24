//! Which font of Windows or macOS a question is about: the faces of a family by css-fonts-4 §5.2 Matching font styles, and the families
//! that Chrome 159.0.8154.112 names for a generic one and for a character that no family of the text's has (windows.rs, macos.rs).
//!
//! Residual. Not covered: what DirectWrite and Core Text choose by themselves, a family's name that the system has another font for, a
//! variable font's own range of weights, of which its named instances alone are here, and fonts outside of the system's directories. The
//! next diff builds: these choices, measured in Chrome on each system. Absence shows as: another font than Chrome's for a rare script,
//! or a weight that is near and not the one asked for.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use apiclient_messages::fonts::{Generic, Question};

use crate::coverage::Coverage;
use crate::face::FontFace;
use crate::folding::fold;
use crate::style::Style;

/// Whether the machine has a family.
pub type IsThere<'a> = &'a dyn Fn(&str) -> bool;

/// What the browser names on a system.
pub struct System {
    pub generic: fn(Generic) -> &'static [&'static str],
    /// The families of emoji.
    pub emoji: &'static [&'static str],
    /// The families to look for a character in, for a text in this language, the first before those behind it.
    pub character: fn(u32, &str, IsThere<'_>) -> Vec<&'static str>,
}

struct Font {
    file: PathBuf,
    place: u16,
    instance: u32,
    style: Style,
    /// Which of `coverages` it has.
    characters: usize,
}

pub struct Machine {
    system: &'static System,
    fonts: Vec<Font>,
    coverages: Vec<Coverage>,
    /// The fonts of each family by its folded name, in the order of their files.
    families: HashMap<String, Vec<usize>>,
    /// The first font of each full name and PostScript name, which are matched as they are written but for the case.
    names: HashMap<String, usize>,
}

/// The families that stand for no font: macOS's boxes for what no other font has.
const LAST_RESORTS: [&str; 2] = ["LastResort", ".LastResort"];

/// The script of `unicode`'s that has this character.
pub fn is_of(script: &str, character: u32) -> bool {
    let Some(unicode::Property::Set(set)) = unicode::property(Some("Script"), script) else {
        panic!("Unicode has no script {script}");
    };
    set.ranges()
        .any(|(first, last)| (first..=last).contains(&character))
}

/// The scripts that Han characters are written in for this language (LayoutLocale::GetScriptForHan), Simplified Chinese where it does
/// not say one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Han {
    Simplified,
    Traditional,
    Japanese,
    Korean,
}

impl Han {
    pub fn of(language: &str) -> Han {
        let mut parts = language.split(['-', '_']);
        let first = parts.next().unwrap_or_default();
        let has = |of: &[&str]| {
            let mut parts = parts.clone();
            parts.any(|part| of.iter().any(|one| part.eq_ignore_ascii_case(one)))
        };
        match first.to_ascii_lowercase().as_str() {
            "ja" => Han::Japanese,
            "ko" => Han::Korean,
            "zh" if has(&["Hans"]) => Han::Simplified,
            "zh" if has(&["Hant", "TW", "HK", "MO"]) => Han::Traditional,
            _ => Han::Simplified,
        }
    }
}

/// css-fonts-4 §5.2 step 4: how far a face is from the style asked for, by its width, then its slant, then its weight. Of two faces the
/// nearer one has the smaller of these.
fn distance(asked: Style, face: Style) -> [i32; 3] {
    // The nearest on the side that is looked at first, and past all of these the nearest on the other.
    const OTHER_SIDE: i32 = 10_000;
    let sided = |by: i32, first_is_below: bool| match by {
        0 => 0,
        by if (by < 0) == first_is_below => by.abs(),
        by => OTHER_SIDE + by.abs(),
    };
    let width = sided(face.width - asked.width, asked.width <= 5);
    // The slants of a style in the order that they are looked at: italic, oblique and upright are 1, 2 and 0.
    let order: [i32; 3] = match asked.slant {
        0 => [0, 2, 1],
        1 => [1, 2, 0],
        _ => [2, 1, 0],
    };
    let slant = order.iter().position(|slant| *slant == face.slant);
    let slant = slant.expect("a style has one of three slants") as i32;
    let by = face.weight - asked.weight;
    let weight = match asked.weight {
        // Up to 500 first, then below, then above 500.
        400..=500 if by >= 0 && face.weight <= 500 => by,
        400..=500 if by < 0 => OTHER_SIDE - by,
        400..=500 => 2 * OTHER_SIDE + by,
        asked => sided(by, asked < 400),
    };
    [width, slant, weight]
}

impl Machine {
    /// The machine of the fonts in these files.
    #[cfg(not(target_os = "linux"))]
    pub fn new<'a>(
        _: crate::settings::Settings,
        faces: impl Iterator<Item = (&'a Path, &'a FontFace)>,
    ) -> Machine {
        Machine::of(&crate::SYSTEM, faces)
    }

    fn of<'a>(
        system: &'static System,
        faces: impl Iterator<Item = (&'a Path, &'a FontFace)>,
    ) -> Machine {
        let mut machine = Machine {
            system,
            fonts: Vec::new(),
            coverages: Vec::new(),
            families: HashMap::new(),
            names: HashMap::new(),
        };
        for (path, face) in faces.filter(|(_, face)| face.outline || face.color) {
            let characters = machine.coverages.len();
            machine.coverages.push(face.coverage.clone());
            for of in &face.instances {
                if of
                    .families
                    .iter()
                    .any(|name| LAST_RESORTS.contains(&name.as_str()))
                {
                    continue;
                }
                let font = machine.fonts.len();
                machine.fonts.push(Font {
                    file: path.to_owned(),
                    place: face.place,
                    instance: of.number.into(),
                    style: Style::of_fontconfig(Some(of.weight), Some(of.width), of.slant),
                    characters,
                });
                for name in &of.families {
                    machine.families.entry(fold(name)).or_default().push(font);
                }
                for name in of.full_names.iter().chain([&of.postscript]) {
                    machine.names.entry(fold(name)).or_insert(font);
                }
            }
        }
        machine
    }

    pub fn count(&self) -> usize {
        self.fonts.len()
    }

    /// The file a font is in, its place there, and its named instance or 0.
    pub fn at(&self, font: usize) -> (&Path, u16, u32) {
        let of = &self.fonts[font];
        (&of.file, of.place, of.instance)
    }

    pub fn style(&self, font: usize) -> Style {
        self.fonts[font].style
    }

    pub fn family(&self, name: &str, style: Style) -> Option<usize> {
        let faces = self.families.get(&fold(name))?.iter().copied();
        faces.min_by_key(|font| distance(style, self.fonts[*font].style))
    }

    pub fn generic(&self, kind: Generic, style: Style) -> Option<usize> {
        let names = (self.system.generic)(kind);
        names.iter().find_map(|name| self.family(name, style))
    }

    pub fn character(&mut self, c: u32, language: &str) -> Option<usize> {
        const REGULAR: Style = Style {
            weight: 400,
            width: 5,
            slant: 0,
        };
        let has = |font: &usize| self.coverages[self.fonts[*font].characters].has(c);
        let is_there = |name: &str| self.families.contains_key(&fold(name));
        let named = match language {
            Question::EMOJI => self.system.emoji.to_vec(),
            _ => (self.system.character)(c, language, &is_there),
        };
        let named = named.iter().filter_map(|name| self.family(name, REGULAR));
        named.chain(0..self.fonts.len()).find(has)
    }

    pub fn unique(&self, name: &str) -> Option<usize> {
        self.names.get(&fold(name)).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::face::tests::face;

    fn style(weight: i32, width: i32, slant: i32) -> Style {
        Style {
            weight,
            width,
            slant,
        }
    }

    /// Of these weights, the one taken for each that is asked for, by the examples of css-fonts-4 §5.2.
    #[test]
    fn the_nearest_weight() {
        let of = |asked: i32, there: &[i32]| {
            let there = there.iter().copied();
            there.min_by_key(|w| distance(style(asked, 5, 0), style(*w, 5, 0)))
        };
        assert_eq!(of(400, &[300, 500, 700]), Some(500));
        assert_eq!(of(450, &[400, 600]), Some(400));
        assert_eq!(of(500, &[600, 300]), Some(300));
        assert_eq!(of(300, &[400, 200, 100]), Some(200));
        assert_eq!(of(100, &[400, 700]), Some(400));
        assert_eq!(of(600, &[500, 900, 700]), Some(700));
        assert_eq!(of(900, &[400, 700]), Some(700));
    }

    #[test]
    fn a_width_goes_before_a_slant_and_that_before_a_weight() {
        let asked = style(700, 3, 1);
        let there = [
            style(700, 5, 1),
            style(700, 3, 0),
            style(400, 3, 2),
            style(700, 2, 1),
        ];
        let nearest = there.iter().min_by_key(|face| distance(asked, **face));
        assert_eq!(nearest, Some(&there[2]));
        let narrower = there[..1].iter().chain(&there[3..]);
        let nearest = narrower.min_by_key(|face| distance(asked, **face));
        assert_eq!(nearest, Some(&there[3]));
    }

    /// A character is looked for in the families that the browser names, and then in any.
    #[test]
    fn a_machine_answers() {
        let faces = [
            face(&["Boxes", "LastResort"], "Regular", (0, 0x10_FFFF)),
            face(&["Rare"], "Regular", (0x41, 0x3FF)),
            face(&["Times New Roman", "Время"], "Regular", (0x20, 0x52F)),
        ];
        let paths = ["/a", "/b", "/c"].map(Path::new);
        let faces = paths.into_iter().zip(&faces);
        let mut machine = Machine::of(&crate::windows::SYSTEM, faces);
        assert_eq!(machine.count(), 2);
        assert_eq!(machine.at(1), (Path::new("/c"), 0, 0));
        assert_eq!(machine.style(1), style(400, 5, 0));
        let regular = style(400, 5, 0);
        assert_eq!(machine.family("times NEW roman", regular), Some(1));
        assert_eq!(machine.family("время", regular), Some(1));
        assert_eq!(machine.family("Boxes", regular), None);
        assert_eq!(machine.generic(Generic::Serif, regular), Some(1));
        assert_eq!(machine.unique("Rare Regular"), Some(0));
        assert_eq!(machine.character(0x416, ""), Some(1), "Cyrillic");
        assert_eq!(machine.character(0x391, "el"), Some(1), "Greek");
        assert_eq!(machine.character(0x4E00, "ja"), None);
    }

    #[test]
    fn han_is_written_by_the_language() {
        let of = [
            ("ja", Han::Japanese),
            ("ko-KR", Han::Korean),
            ("zh-TW", Han::Traditional),
            ("zh-Hant-HK", Han::Traditional),
            ("zh-Hans-HK", Han::Simplified),
            ("en", Han::Simplified),
            ("", Han::Simplified),
        ];
        for (language, han) in of {
            assert_eq!(Han::of(language), han, "{language}");
        }
    }

    /// Each script that a table names is one of Unicode's, and any character has families to be looked for in.
    #[test]
    fn the_tables_name_scripts() {
        for (script, families) in crate::windows::SCRIPTS.iter().chain(crate::macos::SCRIPTS) {
            assert!(
                !is_of(script, 0x10_FFFF) && !families.is_empty(),
                "{script}"
            );
        }
        for system in [&crate::windows::SYSTEM, &crate::macos::SYSTEM] {
            for character in [0x41, 0x4E00, 0x20BB7, 0x1F600, 0x10_FFFD] {
                let named = (system.character)(character, "zh-TW", &|_| true);
                assert!(!named.is_empty(), "{character:x}");
            }
        }
    }
}
