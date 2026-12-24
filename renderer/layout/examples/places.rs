//! Where every element of a page is: `places <page.html> <sheet.css>`, a line for each in the form that `tests/places.mjs` compares with
//! Chrome's. Fonts are the machine's, which `fc-match` chooses.

#[path = "../tests/common/mod.rs"]
mod common;

use fonts::{Face, Run};
use renderer_layout::lines::{Faces, Metrics, There};
use renderer_layout::style::{Family, Font, TextStyle};
use renderer_layout::unit::LayoutUnit;
use std::collections::HashMap;
use std::process::Command;
use std::sync::Arc;

struct Machines {
    chosen: HashMap<Font, Arc<Face>>,
    files: HashMap<(String, u16), Arc<Face>>,
}

impl Machines {
    fn face(&mut self, font: &Font) -> Arc<Face> {
        if let Some(face) = self.chosen.get(font) {
            return face.clone();
        }
        let style = format!(
            ":weight={}:slant={}",
            [0, 40, 50, 80, 100, 180, 200, 205, 210]
                [(font.weight.get() / 100.0).clamp(1.0, 8.0) as usize],
            if font.is_italic { 100 } else { 0 }
        );
        let mut face = None;
        for family in &font.families {
            let name = match family {
                Family::Named(name) => name.as_str(),
                Family::Generic("serif") => "Times New Roman",
                Family::Generic("sans-serif") => "Arial",
                Family::Generic("monospace") => "Monospace",
                Family::Generic(_) => continue,
            };
            face = self.named(name, &style, matches!(family, Family::Generic(_)));
            if face.is_some() {
                break;
            }
        }
        let face = face.or_else(|| self.named("Times New Roman", &style, true));
        let face = face.expect("the machine has a font");
        self.chosen.insert(font.clone(), face.clone());
        face
    }

    /// The face of a family, or none where another family would take its place.
    fn named(&mut self, name: &str, style: &str, any: bool) -> Option<Arc<Face>> {
        const ALIKE: [(&str, &str); 7] = [
            ("arial", "Liberation Sans"),
            ("helvetica", "Liberation Sans"),
            ("times new roman", "Liberation Serif"),
            ("times", "Liberation Serif"),
            ("courier new", "Liberation Mono"),
            ("courier", "Liberation Mono"),
            ("monospace", ""),
        ];
        let pattern = format!("{}{style}", name.replace(['-', ':', ','], "\\$0"));
        let asked = Command::new("fc-match")
            .args(["-f", "%{family}|%{file}|%{index}", &pattern])
            .output()
            .expect("fc-match runs");
        let answer = String::from_utf8_lossy(&asked.stdout).into_owned();
        let mut parts = answer.split('|');
        let (families, file) = (parts.next()?, parts.next()?);
        let index: u32 = parts.next()?.parse().ok()?;
        let low = name.to_ascii_lowercase();
        let alike = ALIKE
            .iter()
            .find(|alike| alike.0 == low)
            .map(|alike| alike.1);
        let is = families.split(',').any(|family| {
            family.eq_ignore_ascii_case(name) || alike.is_some_and(|alike| family == alike)
        });
        if !is && !any {
            return None;
        }
        let place = (index & 0xFFFF) as u16;
        let key = (file.to_owned(), place);
        if !self.files.contains_key(&key) {
            let bytes = std::fs::read(file).ok()?;
            let face = Face::read(bytes.into(), place)?;
            self.files.insert(key.clone(), Arc::new(face));
        }
        self.files.get(&key).cloned()
    }
}

impl Faces for Machines {
    fn there(&mut self, _: &TextStyle, _: &[u16]) -> There {
        There::Yes
    }

    /// In whole pixels, as Chrome 159 has them.
    fn metrics(&mut self, style: &TextStyle) -> Metrics {
        let face = self.face(&style.font);
        let own = face.metrics();
        let scale = style.font.size.get() / own.units_per_em;
        let whole = |pixels: f32| LayoutUnit::whole(pixels as i32);
        Metrics {
            ascent: whole((own.ascent * scale).round()),
            descent: whole((-own.descent * scale).round()),
            gap: whole((own.line_gap * scale).round()),
            x_height: own.x_height.unwrap_or(own.units_per_em / 2.0) * scale,
        }
    }

    fn advances(&mut self, style: &TextStyle, units: &[u16], to: &mut Vec<f32>) {
        let face = self.face(&style.font);
        let start = to.len();
        to.resize(start + units.len(), 0.0);
        let shaped = face.shape(&Run {
            text: units,
            range: 0..units.len(),
            size: style.font.size.get(),
            rounds: false,
            features: &[],
        });
        for glyph in shaped.glyphs {
            let at = glyph.cluster as usize;
            let spacing = style.letter_spacing.get();
            let word = if units[at] == 0x20 {
                style.word_spacing.get()
            } else {
                0.0
            };
            to[start + at] += glyph.advance[0] + spacing + word;
        }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let html = std::fs::read(args.next().expect("a page")).expect("a page to read");
    let css = std::fs::read_to_string(args.next().expect("a sheet")).unwrap_or_default();
    let mut faces = Machines {
        chosen: HashMap::new(),
        files: HashMap::new(),
    };
    let found = common::places(&String::from_utf8_lossy(&html), &css, &mut faces, 1000);
    let [boxes, layout] = found.times.map(|time| time.as_secs_f64() * 1e3);
    let [nodes, fragments] = found.counts;
    eprintln!("{nodes} boxes in {boxes:.2} ms, {fragments} fragments in {layout:.2} ms");
    for gap in &found.gaps {
        eprintln!("not built: {gap}");
    }
    println!("{}", found.lines.join("\n"));
}
