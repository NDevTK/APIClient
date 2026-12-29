//! SVG 2 §2.2.6 Secure static mode: an SVG file as an image. It is a document of its own, in which no script runs, which asks for nothing and
//! which nobody can reach. Its picture is a list that whoever draws the page lays in the place of the image.
//!
//! Residual. Not covered: a text in a face that is not there yet, of which nothing is seen until the image is drawn anew; animations, which
//! Chrome 159 plays; images in the file; a file whose size is said by its own style sheet; and `svgView(transform(…))`. The next diffs
//! build: a drawing that waits and goes on as a page does, its size from the styles of its root, and the transform with the one that the view
//! box makes. Absence shows as: a logo without its words the first time that it is seen, and a sign of loading that stands still.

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
use renderer_svg::length::measured;
use renderer_web::state::States;
use renderer_web::visit::{Visit, Window};
use renderer_web::{boxes, frames, platform, window};
use renderer_xml::{Parser, Rest};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::Poll;
use url::percent;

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
    /// The files that were read last, the newest first: one of many icons is drawn once for each.
    read: Mutex<Vec<Kept>>,
}

/// How many files are kept as documents.
const KEPT: usize = 4;

/// A file as a document that no fragment and no size came to, and its root.
struct Kept {
    file: Arc<[u8]>,
    world: Root,
    root: Ref<Node>,
    /// The size that it was drawn in last. In that size it was painted in the other world, if it was drawn so twice: its elements have
    /// their styles there, of which another target changes few.
    size: [f32; 2],
    painted: Option<Root>,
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
            read: Mutex::default(),
        }
    }

    /// The document of a file in a window of a size. None for one that is not well formed or no SVG.
    fn read(&self, pages: &mut Pages<'_>, file: &Arc<[u8]>, size: [u32; 2]) -> Option<Read> {
        let known = self.known(file);
        let read = match known {
            Some(read) => {
                let path = Pages::path(&read.world);
                pages.interpreter.stand(&read.world.mem, path);
                read
            }
            None => self.parsed(pages, file)?,
        };
        let Read { mut world, root } = read;
        let sizes = Window {
            view: size,
            ..Window::default()
        };
        window::begin_with(&pages.interpreter, &mut world.mem, sizes);
        Some(Read { world, root })
    }

    /// A world with the document of a file that was read before.
    fn known(&self, file: &Arc<[u8]>) -> Option<Read> {
        let mut all = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        let at = all.iter().position(|kept| kept.file == *file)?;
        let mut kept = all.remove(at);
        let mut world = World::new(&self.heap);
        world.switch(kept.world);
        kept.world = world.fork();
        let root = kept.root;
        all.insert(0, kept);
        Some(Read { world, root })
    }

    fn parsed(&self, pages: &mut Pages<'_>, file: &Arc<[u8]>) -> Option<Read> {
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
        let document = window::document(interpreter, &world.mem);
        let mem = &mut world.mem;
        let parser = Parser::new(mem, document, false);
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
                Rest::Script(_) | Rest::Custom => unreachable!("no script runs in an image"),
            }
        }
        let mem = &world.mem;
        let mut children = node::children(mem, document);
        let root = children.find(|r| mem.get(*r).is_a(Kind::Element));
        drop(children);
        let svg = QName::new(Space::Svg, self.store.name("svg"));
        let root = root.filter(|r| mem.get(*r).name() == svg && !Parser::is_wrong(mem, parser))?;
        let mut all = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = Kept {
            file: file.clone(),
            world: world.fork(),
            root,
            size: [0.0; 2],
            painted: None,
        };
        all.insert(0, kept);
        all.truncate(KEPT);
        drop(all);
        Some(Read { world, root })
    }

    /// How large the image of a file is, or none for what is no image. It has no name yet. `fragment`: that of its address.
    pub fn image(&self, file: &Arc<[u8]>, fragment: &str) -> Option<ImageFile> {
        let mut pages = Pages::new(&self.store);
        let Read { mut world, root } = self.read(&mut pages, file, [300, 150])?;
        // Chrome 159 has `naturalWidth` say that of the whole file, and lays out the image as the view says.
        let size = concrete(sides(&self.store, &world, root)).map(f64::from);
        let said = self.says(&world, root, fragment);
        self.say(&mut world, root, said);
        Some(ImageFile {
            size,
            name: 0,
            bytes: file.len() as u64,
            is_alone: false,
            sides: Some(sides(&self.store, &world, root)),
        })
    }

    /// Its picture in a size, or none for what has none.
    pub fn draw(&self, file: &Arc<[u8]>, fragment: &str, size: [f32; 2]) -> Option<List> {
        let mut pages = Pages::new(&self.store);
        pages.measures_with(Box::new(self.faces.clone()));
        let view = size.map(|side| side.ceil().max(1.0) as u32);
        let Read { mut world, root } = self.read(&mut pages, file, view)?;
        let said = self.says(&world, root, fragment);
        if said.is_empty()
            && let Some(again) = self.again(&mut pages, &mut world, root, (file, size))
        {
            world.switch(again);
        } else {
            self.say(&mut world, root, said);
            self.fit(&mut world, root, size);
        }
        self.aims(&pages, &mut world, fragment);
        self.painted(&mut pages, &mut world)
    }

    /// The world in which a file was painted in this size, made of this one of it the second time that it is asked for.
    fn again(
        &self,
        pages: &mut Pages<'_>,
        world: &mut World,
        root: Ref<Node>,
        (file, size): (&Arc<[u8]>, [f32; 2]),
    ) -> Option<Root> {
        let mut all = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = all.iter_mut().find(|kept| kept.file == *file)?;
        if kept.size != size {
            (kept.size, kept.painted) = (size, None);
            return None;
        }
        let mut own = World::new(&self.heap);
        match kept.painted.take() {
            Some(painted) => {
                own.switch(painted);
            }
            None => {
                own.switch(world.fork());
                self.fit(&mut own, root, size);
                self.painted(pages, &mut own);
            }
        }
        kept.painted = Some(own.fork());
        Some(own.fork())
    }

    fn painted(&self, pages: &mut Pages<'_>, world: &mut World) -> Option<List> {
        // Its boxes follow the changes of this world: a picture would make those of a page that goes on anew.
        let work = &mut Work::new(u32::MAX);
        while boxes::for_picture(&mut pages.interpreter, &mut world.mem, work).is_pending() {
            *work = Work::new(u32::MAX);
        }
        let mut painting = Painting::default();
        loop {
            let work = &mut Work::new(u32::MAX);
            if let Poll::Ready(done) = pages.paint(world, 0, &mut painting, &self.faces, work) {
                return done.map(|picture| picture.painted.list);
            }
        }
    }

    /// SVG 2 §16.3 "Linking into SVG content": what a view says that the fragment names, each as if the root said it.
    /// SVGImage::CreateViewInfo.
    fn says(&self, world: &World, root: Ref<Node>, fragment: &str) -> Vec<(&'static str, String)> {
        let name = named(fragment);
        if let Some(said) = view_of(&name) {
            return said;
        }
        let (store, mem) = (&self.store, &world.mem);
        let states = States { store, mem };
        let view = QName::new(Space::Svg, store.name("view"));
        let target = self.named(states, mem.get(root).owner(), &name);
        let Some(r) = target.filter(|r| mem.get(*r).name() == view) else {
            return Vec::new();
        };
        let of = |name| {
            let value = text::whole(store, mem, states.value(r, name)?);
            Some((name, value.to_string()))
        };
        let view = of("viewBox").filter(|(_, said)| is_box(said));
        view.into_iter().chain(of("preserveAspectRatio")).collect()
    }

    fn named(&self, states: States<'_>, document: Ref<Node>, name: &str) -> Option<Ref<Node>> {
        let is_one = !name.is_empty();
        is_one.then(|| states.by_id(document, &Text::from(name)))?
    }

    fn say(&self, world: &mut World, root: Ref<Node>, said: Vec<(&'static str, String)>) {
        for (name, value) in said {
            let value = Value::name(self.store.intern(Text::from(value.as_str())).0);
            let name = QName::plain(self.store.name(name));
            attributes::set(&self.store, &mut world.mem, root, name, value);
        }
    }

    /// What the fragment names is the target. SVGImage::ApplyViewInfo.
    fn aims(&self, pages: &Pages<'_>, world: &mut World, fragment: &str) {
        let (store, mem) = (&self.store, &mut world.mem);
        let document = window::document(&pages.interpreter, mem);
        let target = self.named(States { store, mem }, document, &named(fragment));
        renderer_dom::fragment::set(mem, document, target);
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

/// The name that a fragment says: DecodeUrlEscapeSequences.
fn named(fragment: &str) -> String {
    percent::text_of(percent::decode(fragment.as_bytes(), false))
}

/// Whether an attribute `viewBox` has a value that counts.
fn is_box(value: &str) -> bool {
    let parts = value.split([',', ' ', '\t', '\r', '\n']);
    let parts = parts.filter(|part| !part.is_empty());
    let parts: Option<Vec<f32>> = parts.map(|part| part.parse().ok()).collect();
    parts.is_some_and(
        |all| matches!(all[..], [_, _, width, height] if width >= 0.0 && height >= 0.0),
    )
}

/// SVG 2 §16.3.2 "SVG fragment identifiers": what `svgView(…)` has the root say, or none for another fragment and a wrong one.
fn view_of(fragment: &str) -> Option<Vec<(&'static str, String)>> {
    let mut rest = fragment.strip_prefix("svgView(")?.trim_ascii_start();
    let mut said = Vec::new();
    while !rest.starts_with(')') {
        let (word, behind) = rest.split_once('(')?;
        let (value, behind) = behind.split_once(')')?;
        match word {
            "viewBox" if is_box(value) => said.push(("viewBox", value.to_owned())),
            "preserveAspectRatio" => said.push(("preserveAspectRatio", value.to_owned())),
            "transform" | "viewTarget" | "zoomAndPan" => {}
            _ => return None,
        }
        rest = behind.trim_start_matches([' ', '\t', '\r', '\n', ';']);
    }
    Some(said)
}

impl Pages<'_> {
    /// Opens a page whose document somebody else reads, and in which nothing runs.
    fn opens_drawing(&mut self, world: &mut World) {
        let path = self.interpreter.path(&mut world.mem);
        let visit = Visit {
            is_plain: true,
            ..Visit::of(&[])
        };
        renderer_web::open(&mut self.interpreter, &mut world.mem, &visit);
        let top = frames::top(&self.interpreter, &world.mem);
        self.stands(world, path, top);
    }
}
