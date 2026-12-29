//! A document that no script runs in, as `DOMParser` makes one, and what its elements are.

use renderer_base::{Text, Work};
use renderer_content::store::Name;
use renderer_css::matching::{Elements, Matching};
use renderer_css::pseudo::State;
use renderer_css::selector::Selectors;
use renderer_dom::{Attributes, Kind, Node, QName, Tree, flag, focus, node, pointed};
use renderer_heap::{Heap, Mem, Ref, World};
use renderer_html::{Html, Parser, Rest, Start};
use renderer_js::store::Store;
use renderer_js::text;
use std::sync::Arc;

pub struct Page {
    pub store: Store,
    pub heap: Arc<Heap>,
    pub world: World,
    pub document: Ref<Node>,
}

impl Page {
    pub fn parse(html: &str) -> Page {
        let store = Store::new();
        let heap = renderer_html::heap(1 << 32);
        let mut world = World::new(&heap);
        let mem = &mut world.mem;
        let document = node::document(mem, renderer_dom::Home::HTMLDocument, Ref::NONE);
        let start = Start {
            document,
            scripting: false,
            keeps_mode: false,
            shadow_roots: false,
            is_inert: false,
        };
        let parser = Parser::new(mem, start);
        let input = text::of_str(mem, html);
        Parser::feed(mem, parser, input);
        Parser::close(mem, parser);
        world.set_anchor(parser);
        let mut html = Html::new(&store);
        loop {
            match html.parse(&store, &mut world.mem, parser, &mut Work::new(100_000)) {
                Rest::Done => break,
                Rest::Script(_) => Parser::script_ran(&mut world.mem, parser),
                Rest::Full | Rest::Quantum => {}
                Rest::Input | Rest::Custom => {
                    unreachable!("the input is closed and nothing is defined")
                }
            }
        }
        let document = Parser::root(&world.mem, world.anchor());
        world.set_anchor(document);
        drop(html);
        Page {
            store,
            heap,
            world,
            document,
        }
    }

    pub fn elements(&self) -> Vec<Ref<Node>> {
        let mem = &self.world.mem;
        let walk = |at: &Ref<Node>| node::after(mem, self.document, *at).map(|(at, _)| at);
        let all = std::iter::successors(Some(self.document), walk);
        all.filter(|r| mem.get(*r).is_a(Kind::Element)).collect()
    }

    pub fn quirks(&self) -> bool {
        self.world.mem.get(self.document).has(flag::QUIRKS)
    }

    pub fn matching<'a>(&'a self, selectors: &'a Selectors, plain: &'a Plain<'a>) -> Matching<'a> {
        Matching {
            store: &self.store,
            mem: &self.world.mem,
            selectors,
            sheet: 0,
            elements: plain,
            host: Ref::NONE,
            scope: Ref::NONE,
            html: true,
            quirks: self.quirks(),
        }
    }

    pub fn plain(&self) -> Plain<'_> {
        Plain {
            store: &self.store,
            mem: &self.world.mem,
        }
    }
}

/// HTML §4.16.3 Pseudo-classes, as far as nothing happened to the document yet.
pub struct Plain<'a> {
    store: &'a Store,
    mem: &'a Mem,
}

impl Plain<'_> {
    fn attribute(&self, r: Ref<Node>, name: &str) -> Option<Vec<u16>> {
        let name = QName::plain(self.store.name(name));
        let value = Attributes::find(self.mem, node::attributes(self.mem, r), name)?;
        Some(text::units(self.store, self.mem, value))
    }

    fn is_one_of(&self, r: Ref<Node>, names: &[&str]) -> bool {
        let name = self.mem.get(r).name();
        name.is_html() && names.contains(&self.store.text(name.local()).to_string().as_str())
    }

    fn parent(&self, r: Ref<Node>) -> Option<Ref<Node>> {
        let parent = self.mem.get(r).parent().some();
        parent.filter(|r| self.mem.get(*r).is_a(Kind::Element))
    }

    fn is_disabled(&self, r: Ref<Node>) -> bool {
        let own = self.attribute(r, "disabled").is_some();
        if self.is_one_of(r, &["optgroup"]) {
            return own;
        }
        if self.is_one_of(r, &["option"]) {
            let group = self.parent(r).filter(|r| self.is_one_of(*r, &["optgroup"]));
            return own || group.is_some_and(|r| self.attribute(r, "disabled").is_some());
        }
        let (mut at, mut from) = (self.parent(r), r);
        while let Some(around) = at.filter(|_| !own) {
            if self.is_one_of(around, &["fieldset"]) && self.attribute(around, "disabled").is_some()
            {
                let legend = |r: &Ref<Node>| self.is_one_of(*r, &["legend"]);
                if node::children(self.mem, around).find(legend) != Some(from) {
                    return true;
                }
            }
            (at, from) = (self.parent(around), around);
        }
        own
    }
}

impl Elements for Plain<'_> {
    fn is(&self, r: Ref<Node>, state: State) -> bool {
        let controls = [
            "button", "input", "select", "textarea", "optgroup", "option", "fieldset",
        ];
        match state {
            State::Link | State::AnyLink | State::WebkitAnyLink => {
                self.is_one_of(r, &["a", "area"]) && self.attribute(r, "href").is_some()
            }
            State::Disabled => self.is_one_of(r, &controls) && self.is_disabled(r),
            State::Enabled => self.is_one_of(r, &controls) && !self.is_disabled(r),
            State::Defined => {
                let name = self.mem.get(r).name();
                let dash = self
                    .store
                    .text(name.local())
                    .units()
                    .any(|unit| unit == 0x2D);
                !(name.is_html() && dash)
            }
            State::Checked => {
                let kind = self.attribute(r, "type").unwrap_or_default();
                let kind = String::from_utf16_lossy(&kind).to_ascii_lowercase();
                let input =
                    self.is_one_of(r, &["input"]) && ["checkbox", "radio"].contains(&kind.as_str());
                input && self.attribute(r, "checked").is_some()
            }
            State::Focus => focus::is(self.mem, r),
            State::Hover => {
                let over = pointed::over(self.mem, self.mem.get(r).owner());
                pointed::is_around(self.store, self.mem, r, over)
            }
            State::FocusWithin => focus::is_within(self.store, self.mem, r),
            _ => false,
        }
    }

    fn language(&self, r: Ref<Node>) -> Text {
        let mut at = Some(r);
        while let Some(r) = at {
            if let Some(own) = self.attribute(r, "lang") {
                let own = String::from_utf16_lossy(&own).to_ascii_lowercase();
                return Text::from(own.as_str());
            }
            at = self.parent(r);
        }
        Text::from("")
    }

    fn is_rtl(&self, r: Ref<Node>) -> bool {
        let mut at = Some(r);
        while let Some(r) = at {
            let own = self.attribute(r, "dir").unwrap_or_default();
            match String::from_utf16_lossy(&own).to_ascii_lowercase().as_str() {
                "rtl" => return true,
                "ltr" => return false,
                _ => at = self.parent(r),
            }
        }
        false
    }

    fn has_state(&self, _: Ref<Node>, _: Name) -> bool {
        false
    }
}
