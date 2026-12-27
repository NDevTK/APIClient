//! SVG 2 §2.2.6 Secure static mode: an SVG file as an image. It is a document of its own, in which no script runs, which asks for nothing and
//! which nobody can reach. Its picture is a list that whoever draws the page lays in the place of the image.
//!
//! Residual. Not covered: a text in a face that is not there yet, of which nothing is seen until the image is drawn anew; animations, which
//! Chrome 159 plays; images in the file; and a file whose size is said by its own style sheet. The next diffs build: a drawing that waits and
//! goes on as a page does, and its size from the styles of its root. Absence shows as: a logo without its words the first time that it is seen,
//! and a sign of loading that stands still.

use crate::picture::Painting;
use crate::{ImageFile, Pages, Sides};
use raster::list::List;
use renderer_base::{Text, Work};
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, QName, Space, Tree, attributes};
use renderer_faces::Shared;
use renderer_heap::{Heap, Ref, Root, Value, World};
use renderer_js::object::tag;
use renderer_js::store::Store;
use renderer_js::text;
use renderer_paint::svg::measured;
use renderer_web::visit::{Visit, Window};
use renderer_web::{platform, window};
use renderer_xml::{Parser, Rest};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::Poll;

/// How large a heap a file may have made of it.
const CEILING: usize = 1 << 30;

/// css-images-3 §4.3.1 "default sizing algorithm" of what nothing says a size of, for which an object is 300 pixels wide and 150 high.
fn concrete(sides: Sides) -> [f32; 2] {
    match (sides.size, sides.ratio) {
        ([Some(width), Some(height)], _) => [width, height],
        ([Some(width), None], Some(ratio)) => [width, width / ratio],
        ([None, Some(height)], Some(ratio)) => [height * ratio, height],
        ([None, None], Some(ratio)) if ratio > 2.0 => [300.0, 300.0 / ratio],
        ([None, None], Some(ratio)) => [150.0 * ratio, 150.0],
        ([width, height], None) => [width.unwrap_or(300.0), height.unwrap_or(150.0)],
    }
}

/// Reads such files. What it keeps is of no file.
pub struct Drawings {
    store: Store,
    heap: Arc<Heap>,
    faces: Shared,
    /// A window with an empty document, once there was one: each file has a world that is forked from it.
    blank: Mutex<Option<Root>>,
}

/// A file as a document, and its root.
struct Read {
    world: World,
    root: Ref<Node>,
}

impl Drawings {
    pub fn new(faces: Shared) -> Drawings {
        Drawings {
            store: crate::store(),
            heap: crate::heap(CEILING),
            faces,
            blank: Mutex::default(),
        }
    }

    /// The document of a file in a window of a size. None for one that is not well formed or no SVG.
    fn read(&self, pages: &mut Pages<'_>, file: &[u8], size: [u32; 2]) -> Option<Read> {
        let mut world = World::new(&self.heap);
        {
            let mut blank = self.blank.lock().unwrap_or_else(PoisonError::into_inner);
            match blank.take() {
                Some(root) => {
                    world.switch(root);
                }
                None => pages.opens_drawing(&mut world),
            }
            *blank = Some(world.fork());
        }
        let interpreter = &mut pages.interpreter;
        interpreter.stand(&world.mem, Pages::path(&world));
        let sizes = Window {
            view: size,
            ..Window::default()
        };
        window::begin_with(interpreter, &mut world.mem, sizes);
        let document = window::document(interpreter, &world.mem);
        let mem = &mut world.mem;
        let parser = Parser::new(mem, document);
        let units = Text::from(&*String::from_utf8_lossy(file));
        Parser::feed(mem, parser, Value::name(self.store.intern(units).0));
        Parser::close(mem, parser);
        // The document holds it while the world is traced.
        let key = platform::own_name(&self.store, "parser");
        let held = Value::handle::<{ tag::STATE }, _>(parser);
        platform::keep(interpreter, mem, document, key, held);
        loop {
            match Parser::parse(
                &self.store,
                &mut world.mem,
                parser,
                &mut Work::new(u32::MAX),
            ) {
                Rest::Done => break,
                Rest::Full => world.collect(),
                Rest::Quantum => {}
                Rest::Input => unreachable!("the input is closed"),
            }
        }
        let mem = &world.mem;
        let mut children = node::children(mem, document);
        let root = children.find(|r| mem.get(*r).is_a(Kind::Element));
        drop(children);
        let svg = QName::new(Space::Svg, self.store.name("svg"));
        let root = root.filter(|r| mem.get(*r).name() == svg && !Parser::is_wrong(mem, parser))?;
        Some(Read { world, root })
    }

    /// How large the image of a file is, or none for what is no image. It has no name yet.
    pub fn image(&self, file: &[u8]) -> Option<ImageFile> {
        let mut pages = Pages::new(&self.store);
        let Read { world, root } = self.read(&mut pages, file, [300, 150])?;
        let sides = sides(&self.store, &world, root);
        Some(ImageFile {
            size: concrete(sides).map(f64::from),
            name: 0,
            sides: Some(sides),
        })
    }

    /// Its picture in a size, or none for what has none.
    pub fn draw(&self, file: &[u8], size: [f32; 2]) -> Option<List> {
        let mut pages = Pages::new(&self.store);
        pages.measures_with(Box::new(self.faces.clone()));
        let view = size.map(|side| side.ceil().max(1.0) as u32);
        let Read { mut world, root } = self.read(&mut pages, file, view)?;
        self.fit(&mut world, root, size);
        let mut painting = Painting::default();
        loop {
            let work = &mut Work::new(u32::MAX);
            if let Poll::Ready(done) = pages.paint(&mut world, &mut painting, &self.faces, work) {
                return done.map(|picture| picture.painted.list);
            }
        }
    }

    /// The root is as large as the image, whatever it says, and one without a view box that says its size is scaled to that:
    /// SVGSVGElement::ShouldSynthesizeViewBox.
    fn fit(&self, world: &mut World, root: Ref<Node>, size: [f32; 2]) {
        let store = &self.store;
        let mem = &mut world.mem;
        let plain = |name: &str| QName::plain(store.name(name));
        let set = |mem: &mut _, name: &str, value: String| {
            let value = Value::name(store.intern(Text::from(value.as_str())).0);
            attributes::set(store, mem, root, plain(name), value);
        };
        let of = |mem: &_, name: &str| {
            let value = attributes::get(mem, root, plain(name))?;
            Some(text::whole(store, mem, value).to_string())
        };
        let own = own_size(&|name| of(mem, name));
        if of(mem, "viewBox").is_none()
            && let [Some(width), Some(height)] = own
        {
            set(mem, "viewBox", format!("0 0 {width} {height}"));
            set(mem, "preserveAspectRatio", "none".to_owned());
        }
        let style = of(mem, "style").unwrap_or_default();
        let [width, height] = size;
        let sizes = format!("width:{width}px!important;height:{height}px!important");
        set(mem, "style", format!("{style};{sizes}"));
    }
}

/// The sides that the attributes of the root say in lengths.
fn own_size(of: &dyn Fn(&str) -> Option<String>) -> [Option<f32>; 2] {
    ["width", "height"].map(|name| {
        let text = of(name)?;
        let text = text.trim_ascii();
        // Its text has the size that the browser gives it.
        let of_text = text.strip_suffix("rem").or(text.strip_suffix("em"));
        let length = match of_text {
            Some(number) => number.parse::<f32>().ok().map(|number| number * 16.0),
            None if text.ends_with('%') => None,
            None => measured(text, 0.0),
        };
        length.filter(|length| *length >= 0.0)
    })
}

fn sides(store: &Store, world: &World, root: Ref<Node>) -> Sides {
    let mem = &world.mem;
    let of = |name: &str| {
        let value = attributes::get(mem, root, QName::plain(store.name(name)))?;
        Some(text::whole(store, mem, value).to_string())
    };
    let size = own_size(&of);
    let view = renderer_layout::tree::natural(store, mem, root).ratio;
    Sides {
        size,
        ratio: match size {
            [Some(width), Some(height)] if width > 0.0 && height > 0.0 => Some(width / height),
            _ => view.map(|ratio| ratio.get()),
        },
    }
}

impl Pages<'_> {
    /// Opens a page whose document somebody else reads, and in which nothing runs.
    fn opens_drawing(&mut self, world: &mut World) {
        let path = self.interpreter.path(&mut world.mem);
        let visit = Visit {
            is_plain: true,
            ..Visit::of(&[])
        };
        let document = renderer_web::open(&mut self.interpreter, &mut world.mem, &visit);
        self.stands(world, path, document);
    }
}
