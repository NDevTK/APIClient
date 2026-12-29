//! The table of faces for a test: each question is answered at once, by the one font that is given or by `fc-match`.

use fonts::Face;
use renderer_faces::{Ask, FaceTable, Font, Question};
use renderer_layout::lines::{Drawn, Faces, Metrics, Others, There, Units};
use renderer_layout::style::TextStyle;
use std::cell::RefCell;
use std::process::Command;
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone)]
pub struct Machine(Rc<RefCell<Answered>>);

struct Answered {
    faces: FaceTable,
    /// The one font there is.
    one: Option<Vec<u8>>,
    files: Vec<String>,
}

impl Machine {
    pub fn new(one: Option<Vec<u8>>) -> Machine {
        let faces = FaceTable::default();
        let files = Vec::new();
        Machine(Rc::new(RefCell::new(Answered { faces, one, files })))
    }

    pub fn with<R>(&self, of: impl FnOnce(&mut FaceTable) -> R) -> R {
        of(&mut self.0.borrow_mut().faces)
    }

    fn ready(&self, style: &TextStyle, units: &[u16]) {
        let mut own = self.0.borrow_mut();
        while !own.faces.has(style, units) {
            own.answer();
        }
    }
}

impl Answered {
    fn answer(&mut self) {
        for ask in self.faces.asks() {
            match ask {
                Ask::Question(number, question) => {
                    let font = self.font(&question);
                    self.faces.answered(number, font);
                }
                Ask::File(file) => {
                    let bytes = match &self.one {
                        Some(one) => one.clone(),
                        None => std::fs::read(&self.files[file as usize]).expect("a font"),
                    };
                    self.faces.came(file, Some(bytes.into()));
                }
            }
        }
    }

    fn font(&mut self, question: &Question) -> Option<Font> {
        if self.one.is_some() {
            let is_other = matches!(question, Question::Character(..));
            return (!is_other).then_some(Font {
                file: 0,
                instance: 0,
            });
        }
        let styled = |name: &str, look: &renderer_faces::Look| {
            let weight = if look.weight >= 600 {
                "bold"
            } else {
                "regular"
            };
            let slant = if look.is_italic { "italic" } else { "roman" };
            // A family's name ends at one of these.
            let ends = |c: &char| "\\-:,".contains(*c);
            let name = name
                .chars()
                .flat_map(|c| ends(&c).then_some('\\').into_iter().chain([c]));
            let name: String = name.collect();
            format!("{name}:{weight}:{slant}")
        };
        let (pattern, name) = match question {
            Question::Family(name, look) => (styled(name, look), Some(name.as_str())),
            Question::Generic(name, look) => {
                let name = match *name {
                    "sans-serif" => "Arial",
                    "monospace" => "Monospace",
                    _ => "Times New Roman",
                };
                (styled(name, look), None)
            }
            Question::Character(c, _) => (format!(":charset={:x}", *c as u32), None),
        };
        let said = Command::new("fc-match")
            .args(["-f", "%{family[0]}\n%{file}", &pattern])
            .output();
        let said = String::from_utf8(said.expect("fc-match runs").stdout).expect("text");
        let (family, file) = said.split_once('\n').expect("two lines");
        // Chrome's kFontEquivMap, as far as the machine's fonts have it.
        let is_alike = |name: &str| match name.to_ascii_lowercase().as_str() {
            "arial" | "helvetica" => family == "Liberation Sans",
            "times new roman" | "times" => family == "Liberation Serif",
            "courier new" | "courier" => family == "Liberation Mono",
            name => name == family.to_ascii_lowercase(),
        };
        if name.is_some_and(|name| !is_alike(name)) {
            return None;
        }
        let at = self.files.iter().position(|known| known == file);
        let at = at.unwrap_or_else(|| {
            self.files.push(file.to_owned());
            self.files.len() - 1
        });
        Some(Font {
            file: at as u32,
            instance: 0,
        })
    }
}

impl Faces for Machine {
    fn there(&mut self, style: &TextStyle, units: &[u16]) -> There {
        self.ready(style, units);
        self.with(|faces| faces.there(style, units))
    }

    fn metrics(&mut self, style: &TextStyle) -> Metrics {
        self.with(|faces| faces.metrics(style))
    }

    fn advances(
        &mut self,
        style: &TextStyle,
        text: &[u16],
        units: Units,
        to: &mut Vec<f32>,
    ) -> Others {
        self.with(|faces| faces.advances(style, text, units, to))
    }

    fn glyphs(&mut self, style: &TextStyle, text: &[u16], units: Units) -> Vec<Drawn> {
        self.with(|faces| faces.glyphs(style, text, units))
    }

    fn first(&mut self, style: &TextStyle) -> Option<Arc<Face>> {
        self.with(|faces| faces.first(style))
    }
}
