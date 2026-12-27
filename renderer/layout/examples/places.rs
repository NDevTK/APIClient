//! Where every element of a page is: `places <page.html> <sheet.css>`, a line for each in the form that `tests/places.mjs` compares with
//! Chrome's. Fonts are the machine's, which `fc-match` chooses. `--changes` in the place of the lines gives how long small changes take.

#[path = "../tests/common/mod.rs"]
mod common;

use common::Styled;
use common::page::Page;
use fonts::Face;
use renderer_base::Work;
use renderer_css::compute::Environment;
use renderer_css::resolver::{Maker, Resolver};
use renderer_css::selector::Selectors;
use renderer_dom::{Node, QName, Tree, attributes};
use renderer_heap::Ref;
use renderer_js::text;
use renderer_layout::flow::{Layouter, Run, Window};
use renderer_layout::lines::{Drawn, Faces, Metrics, There};
use renderer_layout::store::Contents;
use renderer_layout::style::{Family, Font, TextStyle};
use renderer_layout::tree::{Boxes, Builder, root};
use renderer_layout::unit::LayoutUnit;
use std::collections::HashMap;
use std::ops::Range;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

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
                Family::Generic(_) | Family::Page(_) => continue,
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
            average: (own.average * scale).round(),
            span: (own.span * scale).round(),
        }
    }

    fn advances(&mut self, style: &TextStyle, units: &[u16], to: &mut Vec<f32>) {
        let face = self.face(&style.font);
        let start = to.len();
        to.resize(start + units.len(), 0.0);
        let shaped = face.shape(&fonts::Run {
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

    fn glyphs(&mut self, _: &TextStyle, _: &[u16], _: Range<usize>) -> Vec<Drawn> {
        unreachable!("places are of boxes, and no glyph is drawn")
    }

    fn first(&mut self, style: &TextStyle) -> Option<Arc<Face>> {
        Some(self.face(&style.font))
    }
}

const TURNS: u32 = 20;

/// How long it takes until all elements have their places behind a change, in milliseconds for each: whom it reaches, their boxes, and
/// layout.
fn changes(html: &str, css: &str, faces: &mut dyn Faces) {
    let mut page = Page::parse(html);
    let rules = common::rules(&page, css);
    let mut maker = Maker::new(&page.store, rules.document(), Environment::default());
    let mut resolver = Resolver::new(&page.heap, &page.store);
    let (mut contents, mut layouter) = (Contents::default(), Layouter::default());
    let mut boxes: Option<Boxes> = None;
    let elements = page.elements();
    let name = |page: &Page, r: &Ref<Node>| {
        let name = page.world.mem.get(*r).name();
        page.store.text(name.local()).to_string()
    };
    let is_text = |r: &&Ref<Node>| ["p", "a", "span", "li"].contains(&&*name(&page, r));
    let last = elements.iter().rev().find(is_text).expect("a text");
    let body = elements.iter().find(|r| name(&page, r) == "body");
    let (last, body) = (*last, *body.expect("a body"));
    let all = [
        ("all of the page", None),
        ("nothing", None),
        (
            "a title of a deep element",
            Some((last, "title", ["a", "b"])),
        ),
        (
            "a colour of it",
            Some((last, "style", ["color: red", "color: blue"])),
        ),
        (
            "a width of it",
            Some((last, "style", ["padding: 1px", "padding: 2px"])),
        ),
        ("a class of the body", Some((body, "class", ["a", "b"]))),
    ];
    for (what, change) in all {
        let turns = if change.is_some() { TURNS } else { 1 };
        let mut times = [Duration::ZERO; 3];
        for turn in 0..turns {
            if let Some((r, name, values)) = change {
                let mem = &mut page.world.mem;
                let name = QName::plain(page.store.name(name));
                let value = text::of_str(mem, values[turn as usize % 2]);
                attributes::set(&page.store, mem, r, name, value);
                resolver.changed([r]);
            }
            let plain = page.plain();
            let mut source = Styled {
                faces: Default::default(),
                page: &page,
                rules: &rules,
                plain: &plain,
                maker,
                resolver,
            };
            let begun = Instant::now();
            let none = Selectors::default();
            let of = page.matching(&none, &plain);
            let work = &mut Work::new(u32::MAX);
            let step = source.resolver.follow(&mut source.maker, &rules, of, work);
            assert!(step.is_ready(), "it rests with work left");
            let told = source.resolver.take_told();
            times[0] += begun.elapsed();
            let begun = Instant::now();
            let mem = &page.world.mem;
            let old = boxes.take().zip(told).map(|(mut boxes, told)| {
                boxes.changed(&page.store, mem, &told);
                boxes
            });
            let root = root(mem, page.document).expect("a document has a root");
            let mut builder = Builder::new(mem, root, old);
            while builder
                .step(&mut source, &mut contents, &mut Work::new(u32::MAX))
                .is_pending()
            {}
            let made = builder.finish();
            times[1] += begun.elapsed();
            let begun = Instant::now();
            let window = Window {
                size: [LayoutUnit::whole(1280), LayoutUnit::whole(720)],
                overflow: made.window,
                ..Window::default()
            };
            let mut run = Run::new(made.root.expect("the root has a box"), window);
            while layouter
                .step(&mut run, &contents, faces, &mut Work::new(u32::MAX))
                .is_pending()
            {}
            times[2] += begun.elapsed();
            boxes = Some(made);
            (maker, resolver) = (source.maker, source.resolver);
        }
        let [styles, boxes, layout] = times.map(|time| time.as_secs_f64() * 1e3 / f64::from(turns));
        println!("{what}: styles {styles:.3}, boxes {boxes:.3}, layout {layout:.3}");
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let html = std::fs::read(args.next().expect("a page")).expect("a page to read");
    let css = std::fs::read_to_string(args.next().expect("a sheet")).unwrap_or_default();
    let shows_changes = args.next().is_some_and(|arg| arg == "--changes");
    let mut faces = Machines {
        chosen: HashMap::new(),
        files: HashMap::new(),
    };
    if shows_changes {
        return changes(&String::from_utf8_lossy(&html), &css, &mut faces);
    }
    let found = common::places(&String::from_utf8_lossy(&html), &css, &mut faces, 1000);
    let [boxes, layout] = found.times.map(|time| time.as_secs_f64() * 1e3);
    let [nodes, fragments] = found.counts;
    eprintln!("{nodes} boxes in {boxes:.2} ms, {fragments} fragments in {layout:.2} ms");
    for gap in &found.gaps {
        eprintln!("not built: {gap}");
    }
    println!("{}", found.lines.join("\n"));
}
