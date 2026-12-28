//! What a parser reads and where it stops: scripts and what they write, texts with an unknown in them, deep markup, and what
//! a parse is charged.

use crate::harness::show;
use renderer_base::{Text, Work};
use renderer_dom::{Attributes, Changes, Kind, Node, QName, Tree as _, node};
use renderer_heap::{Mem, Ref, Value, World};
use renderer_html::{Html, Parser, Rest, Start};
use renderer_js::store::Store;
use renderer_js::{text, unknown};

struct Page<'s> {
    store: &'s Store,
    html: Html,
    world: World,
    charged: u64,
}

impl<'s> Page<'s> {
    fn new(store: &'s Store) -> Page<'s> {
        let mut world = World::new(&renderer_html::heap(1 << 32));
        let document = node::document(&mut world.mem, renderer_dom::Home::HTMLDocument, Ref::NONE);
        let start = Start {
            document,
            scripting: true,
            keeps_mode: true,
            shadow_roots: true,
            is_inert: false,
        };
        let parser = Parser::new(&mut world.mem, start);
        world.set_anchor(parser);
        Page {
            store,
            html: Html::new(store),
            world,
            charged: 0,
        }
    }

    fn feed(&mut self, markup: &str) {
        let text = Value::name(self.store.intern(Text::from(markup)).0);
        let parser = self.world.anchor();
        Parser::feed(&mut self.world.mem, parser, text);
    }

    /// Goes on until the parser rests for something else than its work.
    fn parse(&mut self, quantum: u32) -> Rest {
        loop {
            let mut work = Work::new(quantum);
            let parser = self.world.anchor();
            let rest = self
                .html
                .parse(self.store, &mut self.world.mem, parser, &mut work);
            self.charged += work.charged();
            match rest {
                Rest::Quantum => {}
                Rest::Full => self.world.collect(),
                rest => return rest,
            }
        }
    }

    fn write(&mut self, markup: &str) {
        let units: Vec<u16> = markup.encode_utf16().collect();
        let text = text::of_units(&mut self.world.mem, &units);
        let parser = self.world.anchor();
        Parser::write(&mut self.world.mem, parser, text);
    }

    fn script_ran(&mut self) {
        let parser = self.world.anchor();
        Parser::script_ran(&mut self.world.mem, parser);
    }

    fn close(&mut self) {
        let parser = self.world.anchor();
        Parser::close(&mut self.world.mem, parser);
    }

    fn body(&self) -> Ref<Node> {
        let mem = &self.world.mem;
        let root = Parser::root(mem, self.world.anchor());
        let html = mem.get(root).last();
        mem.get(html).last()
    }

    fn shown(&self) -> String {
        show(self.store, &self.world.mem, self.body())
    }
}

#[test]
fn what_a_script_writes_comes_before_what_stands_behind_it() {
    let store = Store::new();
    let mut page = Page::new(&store);
    page.feed("<body><script>1</script>later");
    let Rest::Script(script) = page.parse(1) else {
        panic!("no stop at the script's end tag");
    };
    assert_eq!(page.world.mem.get(script).kind(), Kind::Element);
    page.write("<i>one");
    assert_eq!(page.parse(1), Rest::Input, "up to the insertion point");
    page.write(" two</i><script>2</script>three ");
    page.write("four ");
    let Rest::Script(inner) = page.parse(1) else {
        panic!("no stop at the written script's end tag");
    };
    assert_ne!(script, inner);
    page.write("inner ");
    page.write("<b>last</b> ");
    assert_eq!(page.parse(1), Rest::Input);
    page.script_ran();
    assert_eq!(page.parse(1), Rest::Input, "what the outer script wrote");
    page.write("five ");
    page.script_ran();
    assert_eq!(page.parse(1), Rest::Input);
    page.close();
    assert_eq!(page.parse(1), Rest::Done);
    let expected = "| <script>\n|   \"1\"\n| <i>\n|   \"one two\"\n| <script>\n|   \"2\"\n| \"inner \"\n| <b>\n|   \"last\"\n\
                    | \" three four five later\"";
    assert_eq!(page.shown(), expected);
}

#[test]
fn an_element_of_an_unknown_text_says_which_units_made_it() {
    let store = Store::new();
    let mut page = Page::new(&store);
    let mem = &mut page.world.mem;
    let source = store.name("location.hash");
    let example = Value::name(store.name("img src=x title=\"a&amp;b\">tail <b").0);
    let unknown = unknown::from_outside(&store, mem, source, example);
    let of = unknown::as_unknown(unknown).expect("an unknown");
    let part = text::part(&store, mem, of, example);
    let before = Value::name(store.name("<body><p id=known>x</p><").0);
    let after = Value::name(store.name(">y</b>").0);
    let markup = text::join(&store, mem, before, part).expect("short texts");
    let markup = text::join(&store, mem, markup, after).expect("short texts");
    let parser = page.world.anchor();
    Parser::feed(&mut page.world.mem, parser, markup);
    assert_eq!(page.parse(1), Rest::Input);
    page.close();
    assert_eq!(page.parse(1), Rest::Done);

    let mem = &page.world.mem;
    let units = |v: Value| -> Vec<(u32, u32)> {
        let length = text::len(&store, mem, v);
        let runs = text::runs(&store, mem, v, 0, length);
        assert!(runs.iter().all(|run| run.of == of));
        runs.iter().map(|run| (run.from, run.len)).collect()
    };
    let known = mem.get(page.body()).first();
    assert_eq!(node::origin(mem, known), Value::HOLE);
    let image = mem.get(known).next();
    let origin = node::origin(mem, image);
    assert_eq!(
        text::whole(&store, mem, origin).to_string(),
        "<img src=x title=\"a&amp;b\">"
    );
    assert_eq!(units(origin), [(0, 26)]);
    let title = QName::plain(store.name("title"));
    let title = Attributes::find(mem, node::attributes(mem, image), title).expect("a title");
    assert_eq!(text::whole(&store, mem, title).to_string(), "a&b");
    assert_eq!(units(title), [(17, 1), (23, 1)]);
    let tail = mem.get(image).next();
    assert_eq!(units(mem.get(tail).data()), [(26, 5)]);
    let bold = mem.get(tail).next();
    assert_eq!(
        text::whole(&store, mem, node::origin(mem, bold)).to_string(),
        "<b>"
    );
    assert_eq!(units(node::origin(mem, bold)), [(31, 2)]);
}

#[test]
fn elements_nest_as_deep_as_chromes() {
    let store = Store::new();
    let mut page = Page::new(&store);
    page.feed(&"<div>".repeat(600));
    page.close();
    assert_eq!(page.parse(1000), Rest::Done);
    let (mem, mut at) = (&page.world.mem, page.body());
    let mut deep = 0;
    while let Some(last) = mem.get(at).last().some() {
        at = last;
        deep += 1;
    }
    assert_eq!(deep, 511);
}

#[test]
fn a_piece_of_a_text_of_script_keeps_no_long_text() {
    let store = Store::new();
    let mut page = Page::new(&store);
    page.feed("<body><script></script>");
    assert!(matches!(page.parse(1000), Rest::Script(_)));
    let long = format!(
        "<p>{}</p><!--{}--><b>",
        "a".repeat(3000),
        "b".repeat(100_000)
    );
    page.write(&long);
    assert_eq!(page.parse(1000), Rest::Input);
    page.script_ran();
    page.close();
    assert_eq!(page.parse(1000), Rest::Done);
    let body = page.body();
    let comment = page
        .world
        .mem
        .get(page.world.mem.get(body).last())
        .previous();
    assert_eq!(page.world.mem.get(comment).kind(), Kind::Comment);
    node::remove(&mut page.world.mem, comment);
    page.world.set_anchor(body);
    page.world.collect_all();
    let held = page.world.held();
    assert!(held < 60_000, "{held} bytes for 3,000 units");
}

#[test]
fn a_document_says_what_changed() {
    let store = Store::new();
    let mut page = Page::new(&store);
    page.feed("<body><p>one</p><p>two</p>");
    assert_eq!(page.parse(1000), Rest::Input);
    let body = page.body();
    let mem = &mut page.world.mem;
    let document = mem.get(body).owner();
    let seen = Changes::count(mem, document);
    assert_eq!(Changes::since(mem, document, seen), []);
    let first = mem.get(body).first();
    node::remove(mem, first);
    let text = body_text(mem, document);
    node::append(mem, first, text);
    let since = Changes::since(mem, document, seen);
    assert_eq!(since, [first, body]);
    for _ in 0..400 {
        let text = body_text(mem, document);
        node::append(mem, body, text);
    }
    assert_eq!(Changes::since(mem, document, seen), [body, first]);
    assert_eq!(page.shown().lines().count(), 402);
}

fn body_text(mem: &mut Mem, document: Ref<Node>) -> Ref<Node> {
    let data = text::short(mem, &[0x78]);
    node::text(mem, document, data)
}

#[test]
fn a_parse_is_charged_the_same_however_often_it_rests() {
    let markup = "<!doctype html><title>t &amp; t</title><p class='a b' id=c>x<b>y<i>z</p>&notin;<table>a<tr><td>1</table>\
                  <script>if (a</*<*/b) '</scr'</script><!-- c -- d --><svg viewbox=1><path/></svg>";
    let charged = |quantum: u32| {
        let store = Store::new();
        let mut page = Page::new(&store);
        page.feed(markup);
        assert!(matches!(page.parse(quantum), Rest::Script(_)));
        page.script_ran();
        page.close();
        assert_eq!(page.parse(quantum), Rest::Done);
        page.charged
    };
    let whole = charged(1 << 20);
    for quantum in [1, 2, 3, 7, 50] {
        assert_eq!(charged(quantum), whole, "{quantum} at a time");
    }
}
