//! Each breakout is put where it was made for, and the parser that reads the whole has to make its element.

use renderer_base::Work;
use renderer_dom::{Attributes, Kind, Node, Tree as _, node};
use renderer_heap::{Mem, Ref, Value, World};
use renderer_html::{Html, Parser, Place, Rest, Start};
use renderer_js::store::Store;
use renderer_page::Behind;
use renderer_solver::breakouts;
use renderer_xml::Parser as Xml;

/// A document's parser that has read the texts, and its document.
fn read(store: &Store, texts: &[&str], close: bool) -> (World, Ref<Parser>, Ref<Node>) {
    let mut world = World::new(&renderer_html::heap(1 << 32));
    let document = node::document(&mut world.mem, renderer_dom::Home::HTMLDocument, Ref::NONE);
    let start = Start {
        document,
        scripting: true,
        keeps_mode: false,
        shadow_roots: false,
        is_inert: false,
    };
    let parser = Parser::new(&mut world.mem, start);
    for text in texts {
        Parser::feed(&mut world.mem, parser, Value::name(store.name(text).0));
    }
    if close {
        Parser::close(&mut world.mem, parser);
    }
    let mut html = Html::new(store);
    loop {
        match html.parse(store, &mut world.mem, parser, &mut Work::new(1 << 20)) {
            Rest::Input | Rest::Done => return (world, parser, document),
            Rest::Script(_) => Parser::script_ran(&mut world.mem, parser),
            Rest::Quantum => {}
            Rest::Custom => unreachable!("nothing is defined"),
            Rest::Full => panic!("a page of a few letters fills the memory"),
        }
    }
}

/// Whether an element of the tree runs the program.
fn runs(store: &Store, mem: &Mem, root: Ref<Node>, program: &str) -> bool {
    let mut at = root;
    while let Some((next, _)) = node::after(mem, root, at) {
        at = next;
        let node = mem.get(at);
        if !node.is_a(Kind::Element) {
            continue;
        }
        let text = |v| renderer_js::text::whole(store, mem, v).to_string();
        let first = node.first();
        let mut attributes = Attributes::all(mem, node::attributes(mem, at));
        let handler =
            attributes.find(|(name, _)| store.text(name.local()).to_string() == "onerror");
        let run = match &store.text(node.name().local()).to_string()[..] {
            "script" if !first.is_none() => text(mem.get(first).data()) == program,
            "img" => handler.is_some_and(|(_, value)| text(value) == program),
            _ => false,
        };
        if run {
            return true;
        }
    }
    false
}

#[test]
fn every_place_is_left() {
    let store = Store::new();
    let program = "alert(1)";
    for (before, behind) in [
        ("", ""),
        ("<div>", "</div>"),
        ("<p>a &am", "; b"),
        ("<title>", "</title>"),
        ("<textarea>a</text", "</textarea>"),
        ("<style>a{}", "</style>"),
        ("<script>var a = '", "';</script>"),
        ("<script><!-- <script> '", "';</script>"),
        ("<a href=\"", "\">b</a>"),
        ("<a title='x", "'>b</a>"),
        ("<a title=", " id=b>b</a>"),
        ("<a ", ">b</a>"),
        ("<textarea name=\"", "\"></textarea>"),
        ("<style media='", "'></style>"),
        ("<", ">"),
        ("</a ", ">"),
        ("<!-- ", " -->"),
        ("<!--", "-->"),
        ("<!-- a --", " -->"),
        ("<!x ", ">"),
        ("<!DOCTYPE html PUBLIC \"", "\">"),
        ("<svg><![CDATA[", "]]></svg>"),
        ("<table><td>", "</table>"),
    ] {
        let (world, parser, _) = read(&store, &[before], false);
        let place = Parser::place(&world.mem, parser);
        let texts = breakouts(&store, Behind::Html(place), program, true);
        assert_eq!(texts.len(), 2, "{before:?} is {place:?}");
        for text in texts {
            let text = text.to_string();
            let (world, _, document) = read(&store, &[before, &text, behind], true);
            assert!(
                runs(&store, &world.mem, document, program),
                "{before}{text}{behind} runs nothing: {place:?}"
            );
        }
    }
    let (world, parser, _) = read(&store, &["<plaintext>"], false);
    assert_eq!(Parser::place(&world.mem, parser), Place::Plain);
}

/// A document of XML that has read the texts, and its parser.
fn read_xml(store: &Store, texts: &[&str], close: bool) -> (World, Ref<Xml>, Ref<Node>) {
    let mut world = World::new(&renderer_page::heap(1 << 32));
    let document = node::document(&mut world.mem, renderer_dom::Home::XMLDocument, Ref::NONE);
    let parser = Xml::new(&mut world.mem, document, false);
    for text in texts {
        Xml::feed(&mut world.mem, parser, Value::name(store.name(text).0));
    }
    if close {
        Xml::close(&mut world.mem, parser);
    }
    while !matches!(
        Xml::parse(store, &mut world.mem, parser, &mut Work::new(1 << 20)),
        renderer_xml::Rest::Input | renderer_xml::Rest::Done
    ) {}
    (world, parser, document)
}

#[test]
fn every_place_of_xml_is_left() {
    let store = Store::new();
    let program = "alert(1)&&1<2";
    for (before, behind) in [
        ("<r>", "</r>"),
        ("<r><title>", "</title></r>"),
        ("<r><p:a xmlns:p='u' p:title=\"", "\">b</p:a></r>"),
        ("<r><a title='x", "' id='y'/></r>"),
        ("<r><a ", " id='y'>b</a></r>"),
        ("<r><!-- ", " --></r>"),
        ("<r><![CDATA[", "]]></r>"),
        ("<r><?a ", "?></r>"),
    ] {
        let (world, parser, _) = read_xml(&store, &[before], false);
        let place = Xml::place(&store, &world.mem, parser);
        let texts = breakouts(&store, Behind::Xml(place), program, true);
        let runs = texts.iter().filter(|text| {
            let whole = [before, &text.to_string(), behind];
            let (world, parser, document) = read_xml(&store, &whole, true);
            !Xml::is_wrong(&world.mem, parser) && runs(&store, &world.mem, document, program)
        });
        // One for each default namespace at the least.
        assert!(
            runs.count() >= 2,
            "{before}…{behind} is left by none of {texts:?}"
        );
    }
}
