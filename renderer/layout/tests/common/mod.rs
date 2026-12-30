//! A document with its styles, and where all its elements are, for the tests and the example.

pub mod bitmap;
#[path = "../../../css/tests/common/page.rs"]
pub mod page;

use page::{Page, Plain};
use renderer_base::Work;
use renderer_css::cascade::Origin;
use renderer_css::compute::Environment;
use renderer_css::counter_style::CounterStyles;
use renderer_css::media::Machine;
use renderer_css::pseudo::Element as Pseudo;
use renderer_css::recalc::Told;
use renderer_css::resolver::{Maker, Resolver};
use renderer_css::rules::{Rules, Used};
use renderer_css::scopes::Scopes;
use renderer_css::selector::Selectors;
use renderer_css::sheet::Reader;
use renderer_css::style::Style;
use renderer_dom::{Node, QName, Tree, attributes};
use renderer_heap::{Mem, Ref};
use renderer_js::store::Store;
use renderer_js::text;
use renderer_layout::fields::{self, Held, Part};
use renderer_layout::flow::{Layouter, Run, Window};
use renderer_layout::lines::Faces;
use renderer_layout::place::Laid;
use renderer_layout::stood::Known;
use renderer_layout::store::Contents;
use renderer_layout::style::PageFaces;
use renderer_layout::tree::{Asking, Boxes, Builder, Natural, Pictured, Source, root};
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
    /// How many boxes and how many fragments were made.
    #[allow(dead_code, reason = "the example prints it")]
    pub counts: [usize; 2],
}

/// The rules of a sheet, behind the browser's own.
pub fn rules(page: &Page, css: &str) -> Scopes {
    let mut reader = Reader::new(false);
    let css: Vec<u16> = css.encode_utf16().collect();
    let Poll::Ready(sheet) = reader.step(&css, &page.store, &mut Work::new(u32::MAX)) else {
        panic!("it rests with work left");
    };
    let used = |origin, sheet| Used::whole(origin, sheet, None);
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
    Scopes::new(Arc::new(Rules::new(&sheets, &machine)))
}

/// Lays out a page with one sheet, resting after `piece` units of work each.
#[allow(dead_code, reason = "painting's tests ask for the page itself")]
pub fn places(html: &str, css: &str, faces: &mut dyn Faces, piece: u32) -> Found {
    laid_out(html, css, faces, piece, |laid, elements, times| {
        let (store, mem) = (laid.store, laid.laid.mem);
        let line = |r: Ref<Node>| {
            let all = laid.laid.rects(r, Default::default());
            let area = |sides: &[f64; 4]| sides.map(|side| side.to_string()).join(",");
            let all: Vec<String> = all.iter().map(area).collect();
            format!(
                "{} {}",
                store.text(mem.get(r).name().local()),
                all.join(" ")
            )
        };
        Found {
            lines: elements.into_iter().map(line).collect(),
            gaps: laid.laid.boxes.gaps.clone(),
            times,
            counts: [laid.laid.contents.len(), laid.laid.layouter.len()],
        }
    })
}

/// A page with its boxes in their places.
pub struct LaidOut<'a> {
    pub laid: Laid<'a>,
    pub store: &'a Store,
    #[allow(dead_code, reason = "painting asks whose background the page's is")]
    pub body: Option<Ref<Node>>,
}

/// Hands on a page that is laid out, with its elements and how long its boxes and their layout took.
pub fn laid_out<R>(
    html: &str,
    css: &str,
    faces: &mut dyn Faces,
    piece: u32,
    then: impl FnOnce(LaidOut<'_>, Vec<Ref<Node>>, [Duration; 2]) -> R,
) -> R {
    let page = Page::parse(html);
    let rules = rules(&page, css);
    let plain = page.plain();
    let mut source = Styled {
        page: &page,
        rules: &rules,
        plain: &plain,
        faces: Arc::default(),
        maker: Maker::new(&page.store, rules.document(), Environment::default()),
        resolver: Resolver::new(&page.heap, &page.store),
    };
    let mem = &page.world.mem;
    let root = root(mem, page.document).expect("a document has a root");
    let (mut contents, mut layouter) = (Contents::default(), Layouter::default());
    let begun = Instant::now();
    let mut builder = Builder::new(mem, root, None);
    while builder
        .step(&mut source, &mut contents, &mut Work::new(piece))
        .is_pending()
    {}
    let mut boxes = builder.finish();
    let built = begun.elapsed();
    let mut asking = Asking::default();
    while asking
        .step(&boxes, (&contents, &layouter), faces, &mut Work::new(piece))
        .is_pending()
    {}
    let run = source.lines(&mut boxes, (&mut contents, &mut layouter), faces, piece);
    let times = [built, begun.elapsed() - built];
    let source = RefCell::new(source);
    let style = |r: Ref<Node>| loop {
        let work = &mut Work::new(u32::MAX);
        if let Poll::Ready(style) = source.borrow_mut().style(r, work) {
            return style;
        }
    };
    let style_in = |r: Ref<Node>, around: &Arc<Style>| {
        style(r);
        source.borrow_mut().style_in(r, around)
    };
    let ids = RefCell::new(renderer_dom::Ids::default());
    let laid = Laid {
        store: &page.store,
        mem,
        contents: &contents,
        boxes: &boxes,
        layouter: &layouter,
        run: &run,
        style: &style,
        style_in: &style_in,
        drawn: |_, _, _| None,
        file: &|_| None,
        named: &|near, id| ids.borrow_mut().find(&page.store, mem, near, id),
        natural: &|r| Some(source.borrow_mut().natural(r)),
        scrolled: &|_| Default::default(),
        base: Default::default(),
        is_resting: false,
        known: &Known::default(),
    };
    let elements = page.elements();
    for r in &elements {
        let alone = Laid {
            known: &Known::default(),
            ..laid
        };
        let corner = Default::default();
        let is_same = laid.rects(*r, corner) == alone.rects(*r, corner);
        assert!(is_same, "a place is the same however it is found");
    }
    let is_body =
        |r: &&Ref<Node>| page.store.text(mem.get(**r).name().local()).to_string() == "body";
    let whole = LaidOut {
        laid,
        store: &page.store,
        body: elements.iter().find(is_body).copied(),
    };
    then(whole, elements, times)
}

/// The document with its styles.
pub struct Styled<'a> {
    pub page: &'a Page,
    pub faces: Arc<PageFaces>,
    pub rules: &'a Scopes,
    pub plain: &'a Plain<'a>,
    pub maker: Maker,
    pub resolver: Resolver,
}

impl Styled<'_> {
    /// Lays out the boxes, with what is in each container for size queries once its size is known. No page here has one that is only
    /// tried in a size, for which its content would be made again.
    pub fn lines(
        &mut self,
        boxes: &mut Boxes,
        (contents, layouter): (&mut Contents, &mut Layouter),
        faces: &mut dyn Faces,
        piece: u32,
    ) -> Run {
        let window = Window {
            size: [LayoutUnit::whole(1280), LayoutUnit::whole(720)],
            overflow: boxes.window,
            is_rtl: boxes.is_rtl,
            ..Window::default()
        };
        let mut run = Run::new(boxes.root.expect("the root has a box"), window);
        let (store, mem) = (&self.page.store, &self.page.world.mem);
        loop {
            let work = &mut Work::new(piece);
            if layouter.step(&mut run, contents, faces, work).is_ready() {
                break;
            }
            let Some(asked) = run.asked() else { continue };
            let size = asked.size.map(|side| side.map(LayoutUnit::pixels));
            self.resolver.resize(asked.of, Some(size));
            let none = Selectors::default();
            let of = self.page.matching(&none, self.plain);
            let work = &mut Work::new(u32::MAX);
            let step = self.resolver.follow(&mut self.maker, self.rules, of, work);
            assert!(step.is_ready(), "it rests with work left");
            let told = self.resolver.take_told();
            boxes.changed_in((store, mem), asked.of, told.map(Told::all).as_deref());
            let mut builder = Builder::inside(mem, boxes.clone(), asked.of, asked.id, asked.size);
            while builder
                .step(self, contents, &mut Work::new(piece))
                .is_pending()
            {}
            let made = builder.made_box();
            *boxes = builder.finish();
            let mut asking = Asking::default();
            while asking
                .step(boxes, (contents, layouter), faces, &mut Work::new(piece))
                .is_pending()
            {}
            layouter.grow(asked, made);
        }
        for r in boxes.containers() {
            let made = boxes.container(r).and_then(|(_, made)| made);
            assert!(made.is_some(), "each is asked for as it has one size");
        }
        run
    }

    fn style_in(&mut self, element: Ref<Node>, around: &Arc<Style>) -> Arc<Style> {
        let none = Selectors::default();
        let of = self.page.matching(&none, self.plain);
        self.resolver
            .copied(&mut self.maker, self.rules, of, element, around)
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
        let is_generated = matches!(pseudo, Pseudo::Before | Pseudo::After);
        if is_generated && !self.resolver.has_content(self.rules, element, pseudo) {
            return None;
        }
        let none = Selectors::default();
        let of = self.page.matching(&none, self.plain);
        let style = self
            .resolver
            .pseudo(&mut self.maker, self.rules, of, element, (pseudo, 0));
        Some(style)
    }

    fn has_bars(&mut self, element: Ref<Node>) -> bool {
        self.resolver.has_pseudo(element, Pseudo::WebkitScrollbar)
    }

    fn bar(&mut self, _: Ref<Node>, _: Pseudo, _: u16) -> Option<Arc<Style>> {
        None
    }

    fn has_letter(&mut self, element: Ref<Node>) -> bool {
        self.resolver.has_pseudo(element, Pseudo::FirstLetter)
    }

    fn letter(&mut self, element: Ref<Node>, around: &Arc<Style>) -> Arc<Style> {
        let none = Selectors::default();
        let of = self.page.matching(&none, self.plain);
        let name = (Pseudo::FirstLetter, 0);
        self.resolver.pseudo_in(
            &mut self.maker,
            self.rules,
            of,
            (element, around),
            (name, 0, None),
        )
    }

    fn part(&mut self, element: Ref<Node>, part: &Part, around: &Arc<Style>) -> Arc<Style> {
        let none = Selectors::default();
        let of = self.page.matching(&none, self.plain);
        let name = part.name.0.with(self.page.store.name(part.name.1).0);
        self.resolver.pseudo_in(
            &mut self.maker,
            self.rules,
            of,
            (element, around),
            (name, 0, None),
        )
    }

    fn holds(&mut self, r: Ref<Node>) -> Vec<Held> {
        let kind = QName::plain(self.page.store.name("type"));
        let kind = renderer_dom::attributes::get(self.mem(), r, kind);
        let kind =
            kind.map(|kind| renderer_js::text::whole(self.store(), self.mem(), kind).to_string());
        match kind.as_deref() {
            Some("color") => fields::swatch("#000000"),
            _ => Vec::new(),
        }
    }

    fn faces(&self) -> &Arc<PageFaces> {
        &self.faces
    }

    fn counters(&self) -> &CounterStyles {
        &self.rules.document().counters
    }

    fn natural(&mut self, element: Ref<Node>) -> Natural {
        let (store, mem) = (&self.page.store, &self.page.world.mem);
        match store
            .text(mem.get(element).name().local())
            .to_string()
            .as_str()
        {
            // Nothing comes over the network, so an image that is not in the page has no size of its own.
            name @ ("img" | "image") => {
                let name = if name == "img" { "src" } else { "href" };
                let src = attributes::get(mem, element, QName::plain(store.name(name)));
                let src = src.map(|src| text::whole(store, mem, src).to_string());
                let bitmap = src.as_deref().and_then(bitmap::read);
                if name == "href" && bitmap.is_none() {
                    return Natural::broken();
                }
                let size = bitmap.as_ref().map_or([0; 2], |bitmap| bitmap.size);
                Natural {
                    shows: bitmap.map_or(Pictured::Nothing, |bitmap| Pictured::Image(bitmap.name)),
                    ..Natural::of(size.map(|side| Some(LayoutUnit::whole(side))))
                }
            }
            _ => renderer_layout::tree::natural(store, mem, element),
        }
    }

    fn value(&mut self, element: Ref<Node>) -> Vec<u16> {
        let (store, mem) = (&self.page.store, &self.page.world.mem);
        let name = store.text(mem.get(element).name().local()).to_string();
        let inside = |r| renderer_layout::fields::label(store, mem, r);
        match &name[..] {
            "textarea" => inside(element),
            "select" => {
                let is_one = |r: &Ref<Node>| mem.get(*r).is_a(renderer_dom::Kind::Element);
                let first = renderer_dom::node::children(mem, element).find(is_one);
                first.map_or(Vec::new(), inside)
            }
            _ => {
                let value = attributes::get(mem, element, QName::plain(store.name("value")));
                value.map_or(Vec::new(), |value| text::units(store, mem, value))
            }
        }
    }
}
