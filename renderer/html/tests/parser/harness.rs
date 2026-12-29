//! Cases of html5lib's tree construction files: their form, and the tree of a document as they spell it.

use renderer_base::{Text, Work};
use renderer_content::store::Name;
use renderer_dom::{Attributes, Kind, Node, QName, Space, Tree as _, node};
use renderer_heap::{Heap, Mem, Ref, Root, Value, World};
use renderer_html::{Html, Parser, Rest, Start};
use renderer_js::store::Store;
use renderer_js::text;

pub struct Case {
    pub data: String,
    /// The context element of a fragment, `svg ` or `math ` before its name where it lies in one.
    pub context: Option<String>,
    /// The scripting modes it runs in.
    pub off: bool,
    pub on: bool,
    pub tree: String,
}

/// The text behind `header`, a line of its own, up to the next line that begins with `#` of `headers`.
fn section<'t>(case: &'t str, header: &str) -> Option<&'t str> {
    let at = case.find(&format!("\n{header}\n"))?;
    Some(&case[at + header.len() + 2..])
}

/// The cases of a file.
pub fn cases(file: &str) -> Vec<Case> {
    let file = format!("\n{file}");
    file.split("\n#data\n")
        .skip(1)
        .map(|case| {
            let case = format!("\n{case}");
            let errors = case.find("\n#errors\n").expect("a case has errors");
            let (data, rest) = case.split_at(errors);
            let tree = section(rest, "#document").expect("a case has a tree");
            Case {
                data: data.strip_prefix('\n').unwrap_or(data).to_owned(),
                context: section(rest, "#document-fragment")
                    .and_then(|text| text.lines().next())
                    .map(str::to_owned),
                off: !rest.contains("\n#script-on\n"),
                on: !rest.contains("\n#script-off\n"),
                tree: tree.trim_end_matches('\n').to_owned(),
            }
        })
        .collect()
}

/// How a case is parsed: which way must not matter.
#[derive(Clone, Copy)]
pub struct Way {
    /// Work between two rests.
    pub quantum: u32,
    /// Units of input the parser gets at once.
    pub chunk: usize,
    /// The input is a text of script and not a content of the store.
    pub made: bool,
    /// Rests at which the world is forked: the other side goes on with other input, and the parser must not see it.
    pub forks: bool,
}

pub const WHOLE: Way = Way {
    quantum: 1 << 20,
    chunk: usize::MAX,
    made: false,
    forks: false,
};

pub struct Trees<'s> {
    pub store: &'s Store,
    pub html: Html,
}

impl<'s> Trees<'s> {
    pub fn new(store: &'s Store) -> Trees<'s> {
        Trees {
            store,
            html: Html::new(store),
        }
    }

    /// The tree of `case`, as html5lib spells it.
    pub fn tree(&mut self, case: &Case, scripting: bool, way: Way) -> String {
        let heap: std::sync::Arc<Heap> = renderer_html::heap(1 << 32);
        let mut world = World::new(&heap);
        let document = node::document(&mut world.mem, renderer_dom::Home::HTMLDocument, Ref::NONE);
        // What goes into a template belongs to a document that runs no scripts.
        let scripting = scripting && case.context.as_deref() != Some("template");
        let start = Start {
            document,
            scripting,
            keeps_mode: false,
            shadow_roots: false,
            is_inert: false,
        };
        let parser = match &case.context {
            None => Parser::new(&mut world.mem, start),
            Some(context) => {
                let (space, name) = match context.split_once(' ') {
                    Some(("svg", name)) => (Space::Svg, name),
                    Some(("math", name)) => (Space::MathMl, name),
                    _ => (Space::Html, context.as_str()),
                };
                let name = QName::new(space, self.store.name(name));
                let context =
                    node::element(self.store, &mut world.mem, document, name, Ref::NONE, 0);
                self.html
                    .fragment(self.store, &mut world.mem, context, start)
            }
        };
        world.set_anchor(parser);
        let units: Vec<u16> = case.data.encode_utf16().collect();
        let mut chunks = units.chunks(way.chunk.min(units.len().max(1)));
        let (mut turn, mut closed) = (0, false);
        loop {
            let mut work = Work::new(way.quantum);
            let parser = world.anchor();
            turn += 1;
            match self
                .html
                .parse(self.store, &mut world.mem, parser, &mut work)
            {
                Rest::Quantum => {}
                Rest::Full => world.collect(),
                Rest::Input => match chunks.next() {
                    Some(chunk) => {
                        let text = if way.made {
                            text::of_units(&mut world.mem, chunk)
                        } else {
                            Value::name(self.store.intern(Text::from_units(chunk)).0)
                        };
                        Parser::feed(&mut world.mem, parser, text);
                    }
                    None => {
                        closed = true;
                        Parser::close(&mut world.mem, parser);
                    }
                },
                Rest::Script(_) => Parser::script_ran(&mut world.mem, parser),
                Rest::Done => break,
                Rest::Custom => unreachable!("nothing is defined"),
            }
            if way.forks && !closed && turn % 3 == 0 {
                let other = world.fork();
                self.run_other(&mut world, other);
                world.collect_all();
            }
        }
        let root = Parser::root(&world.mem, world.anchor());
        show(self.store, &world.mem, root)
    }

    /// Lets the other side of a fork read something else to its end.
    fn run_other(&mut self, world: &mut World, other: Root) {
        let ours = world.switch(other);
        let parser = world.anchor();
        let text = Value::name(self.store.name("'\"--></a></b><table><i>x</table>").0);
        Parser::feed(&mut world.mem, parser, text);
        Parser::close(&mut world.mem, parser);
        loop {
            let parser = world.anchor();
            match self
                .html
                .parse(self.store, &mut world.mem, parser, &mut Work::new(1000))
            {
                Rest::Done => break,
                Rest::Custom => unreachable!("nothing is defined"),
                Rest::Script(_) => Parser::script_ran(&mut world.mem, parser),
                Rest::Full => world.collect(),
                Rest::Quantum | Rest::Input => {}
            }
        }
        world.switch(ours);
    }
}

fn string(store: &Store, mem: &Mem, value: Value) -> String {
    let length = text::len(store, mem, value);
    let mut units = Vec::new();
    while (units.len() as u32) < length {
        let at = units.len() as u32;
        let count = (length - at).min(text::PIECE as u32) as usize;
        units.resize(units.len() + count, 0);
        text::read(store, mem, value, at, &mut units[at as usize..]);
    }
    String::from_utf16(&units).expect("a case has no lone surrogate")
}

/// The nodes in `root`, a line for each node and attribute.
pub fn show(store: &Store, mem: &Mem, root: Ref<Node>) -> String {
    let mut lines = Vec::new();
    let mut line =
        |depth: usize, text: String| lines.push(format!("| {}{text}", "  ".repeat(depth)));
    // The nodes still to be written, the next one last; no node stands for the line before a template's contents.
    let mut left: Vec<(Ref<Node>, usize)> = Vec::new();
    let children = |node: Ref<Node>, depth: usize, left: &mut Vec<_>| {
        let mut child = mem.get(node).last();
        while !child.is_none() {
            left.push((child, depth));
            child = mem.get(child).previous();
        }
    };
    children(root, 0, &mut left);
    while let Some((r, depth)) = left.pop() {
        if r.is_none() {
            line(depth, "content".to_owned());
            continue;
        }
        let node = mem.get(r);
        let name = store.text(node.name().local());
        match node.kind() {
            Kind::Element => {
                let space = match node.name().space() {
                    Space::Svg => "svg ",
                    Space::MathMl => "math ",
                    _ => "",
                };
                line(depth, format!("<{space}{name}>"));
                let mut attributes: Vec<(String, String)> =
                    Attributes::all(mem, node::attributes(mem, r))
                        .map(|(name, value)| {
                            let space = match name.space() {
                                Space::XLink => "xlink ",
                                Space::Xml => "xml ",
                                Space::Xmlns => "xmlns ",
                                _ => "",
                            };
                            let name = format!("{space}{}", store.text(name.local()));
                            (name, string(store, mem, value))
                        })
                        .collect();
                attributes.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
                for (name, value) in attributes {
                    line(depth + 1, format!("{name}=\"{value}\""));
                }
                children(r, depth + 1, &mut left);
                if node.name() == QName::html(Name::TEMPLATE) {
                    children(node::contents(mem, r), depth + 2, &mut left);
                    left.push((Ref::NONE, depth + 1));
                }
            }
            Kind::Text => line(depth, format!("\"{}\"", string(store, mem, node.data()))),
            Kind::Comment => line(
                depth,
                format!("<!-- {} -->", string(store, mem, node.data())),
            ),
            Kind::ProcessingInstruction => line(
                depth,
                format!("<?{name} {}?>", string(store, mem, node.data())),
            ),
            Kind::Attribute | Kind::CDataSection => unreachable!("a parser of HTML makes none"),
            Kind::Doctype => {
                let (public, system) = node.identifiers();
                let (public, system) = (string(store, mem, public), string(store, mem, system));
                let ids = if public.is_empty() && system.is_empty() {
                    String::new()
                } else {
                    format!(" \"{public}\" \"{system}\"")
                };
                line(depth, format!("<!DOCTYPE {name}{ids}>"));
            }
            Kind::Document | Kind::Fragment => unreachable!("a child of no type"),
        }
    }
    lines.join("\n")
}
