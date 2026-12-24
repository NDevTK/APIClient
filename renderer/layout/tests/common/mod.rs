//! A document with its styles, and where all its elements are, for the tests and the example.

#[path = "../../../css/tests/common/page.rs"]
mod page;

use page::{Page, Plain};
use renderer_base::Work;
use renderer_css::cascade::Origin;
use renderer_css::compute::Environment;
use renderer_css::media::Machine;
use renderer_css::pseudo::Element as Pseudo;
use renderer_css::resolver::{Maker, Resolver};
use renderer_css::rules::{Rules, Used};
use renderer_css::selector::Selectors;
use renderer_css::sheet::Reader;
use renderer_css::style::Style;
use renderer_dom::{Attributes, Node, QName, Tree, node};
use renderer_heap::{Mem, Ref};
use renderer_js::store::Store;
use renderer_js::text;
use renderer_layout::flow::{Layouter, Window};
use renderer_layout::lines::Faces;
use renderer_layout::place::Laid;
use renderer_layout::store::Contents;
use renderer_layout::tree::{Builder, Natural, Source, root};
use renderer_layout::unit::LayoutUnit;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::task::Poll;
use std::time::{Duration, Instant};

/// What came of a page.
pub struct Found {
    /// A line for each element: its name, and for each of its boxes from the left, from above, its width and its height.
    pub lines: Vec<String>,
    pub gaps: BTreeSet<&'static str>,
    /// How long its boxes and their layout took.
    #[allow(dead_code, reason = "the example prints it, and no test may ask it")]
    pub times: [Duration; 2],
}

/// Lays out a page with one sheet, resting after `piece` units of work each.
pub fn places(html: &str, css: &str, faces: &mut dyn Faces, piece: u32) -> Found {
    let page = Page::parse(html);
    let mut reader = Reader::new(false);
    let css: Vec<u16> = css.encode_utf16().collect();
    let Poll::Ready(sheet) = reader.step(&css, &page.store, &mut Work::new(u32::MAX)) else {
        panic!("it rests with work left");
    };
    let used = |origin, sheet| Used {
        origin,
        sheet,
        base: None,
    };
    let browser = renderer_css::browser_sheet::read(&page.store);
    let sheets = vec![
        used(Origin::Browser, browser),
        used(Origin::Author, Arc::new(sheet)),
    ];
    // Chrome without a window has no mouse.
    let words = ["any-hover", "any-pointer", "hover", "pointer"].map(|feature| (feature, "none"));
    let machine = Machine {
        words: words.to_vec(),
        ..Machine::default()
    };
    let rules = Rules::new(sheets, &machine);
    let plain = page.plain();
    let mut source = Styled {
        page: &page,
        rules: &rules,
        plain: &plain,
        maker: Maker::new(&page.store, &rules, Environment::default()),
        resolver: Resolver::new(&page.heap, &page.store, &rules),
    };
    let mem = &page.world.mem;
    let root = root(mem, page.document).expect("a document has a root");
    let begun = Instant::now();
    let mut contents = Contents::default();
    let mut builder = Builder::new(mem, root);
    while builder
        .step(&mut source, &mut contents, &mut Work::new(piece))
        .is_pending()
    {}
    let boxes = builder.finish();
    let built = begun.elapsed();
    let mut layouter = Layouter::default();
    let own = boxes.root.expect("the root has a box");
    let window = Window {
        size: [LayoutUnit::whole(1280), LayoutUnit::whole(720)],
        overflow: boxes.window,
        ..Window::default()
    };
    layouter.begin(own, window);
    let fragment = loop {
        if let Poll::Ready(fragment) = layouter.step(&contents, faces, &mut Work::new(piece)) {
            break fragment;
        }
    };
    let times = [built, begun.elapsed() - built];
    let source = RefCell::new(source);
    let style = |r: Ref<Node>| loop {
        let work = &mut Work::new(u32::MAX);
        if let Poll::Ready(style) = source.borrow_mut().style(r, work) {
            return style;
        }
    };
    let laid = Laid {
        mem,
        contents: &contents,
        boxes: &boxes,
        layouter: &layouter,
        root: fragment,
        style: &style,
    };
    let line = |r: Ref<Node>| {
        let all = laid.areas(r);
        let area = |[at, size]: &[[LayoutUnit; 2]; 2]| {
            let numbers = [at[0], at[1], size[0], size[1]].map(|v| v.pixels().to_string());
            numbers.join(",")
        };
        let all: Vec<String> = all.iter().map(area).collect();
        format!(
            "{} {}",
            page.store.text(mem.get(r).name().local()),
            all.join(" ")
        )
    };
    Found {
        lines: page.elements().into_iter().map(line).collect(),
        gaps: boxes.gaps.clone(),
        times,
    }
}

/// The document with its styles.
struct Styled<'a> {
    page: &'a Page,
    rules: &'a Rules,
    plain: &'a Plain<'a>,
    maker: Maker,
    resolver: Resolver,
}

impl Styled<'_> {
    fn attribute(&self, r: Ref<Node>, name: &str) -> Option<f32> {
        let (store, mem) = (&self.page.store, &self.page.world.mem);
        let name = QName::plain(store.name(name));
        let value = Attributes::find(mem, node::attributes(mem, r), name)?;
        let value = text::whole(store, mem, value).to_string();
        value.trim().trim_end_matches("px").parse().ok()
    }
}

impl Source for Styled<'_> {
    fn store(&self) -> &Store {
        &self.page.store
    }

    fn mem(&self) -> &Mem {
        &self.page.world.mem
    }

    fn style(&mut self, element: Ref<Node>, work: &mut Work) -> Poll<Arc<Style>> {
        let none = Selectors::default();
        let of = self.page.matching(&none, self.plain);
        self.resolver
            .style(&mut self.maker, self.rules, of, element, work)
    }

    fn pseudo(&mut self, element: Ref<Node>, pseudo: Pseudo) -> Option<Arc<Style>> {
        let none = Selectors::default();
        let of = self.page.matching(&none, self.plain);
        let style = self
            .resolver
            .pseudo(&mut self.maker, self.rules, of, element, (pseudo, 0));
        Some(style)
    }

    fn natural(&mut self, element: Ref<Node>) -> Natural {
        let name = self.page.world.mem.get(element).name();
        let tag = self.page.store.text(name.local()).to_string();
        let own = |name: &str| self.attribute(element, name).map(LayoutUnit::of);
        let whole = |width, height| {
            [
                Some(LayoutUnit::whole(width)),
                Some(LayoutUnit::whole(height)),
            ]
        };
        let size = match tag.as_str() {
            // Nothing comes over the network, so an image has no size of its own.
            "img" => whole(0, 0),
            "canvas" => [
                own("width").or(Some(LayoutUnit::whole(300))),
                own("height").or(Some(LayoutUnit::whole(150))),
            ],
            _ => [None, None],
        };
        Natural { size }
    }
}
