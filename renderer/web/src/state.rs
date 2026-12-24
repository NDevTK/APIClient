//! HTML §4.16.3 Pseudo-classes: what an element is, as selectors ask it.
//!
//! Residual. Not covered: what only a person's act or a script's call can change, since no such member is built: focus, the pointer,
//! checkedness and values apart from their attributes, popovers, dialogs and full screen. The next diffs build: each with its member,
//! which answers here too. Absence shows as: `:checked` that does not follow `checked = true`.

use crate::reflect::lower;
use renderer_base::Text;
use renderer_content::store::Name;
use renderer_css::matching::Elements;
use renderer_css::pseudo::State;
use renderer_dom::interface::is_custom_name;
use renderer_dom::node::{self, Node};
use renderer_dom::{Attributes, Kind, QName, Space, Tree};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::store::Store;
use renderer_js::text;

/// The elements of a world as they are now.
#[derive(Clone, Copy)]
pub struct States<'a> {
    pub store: &'a Store,
    pub mem: &'a Mem,
}

/// The state that this crate cannot answer for yet, by what is to be built.
pub fn unbuilt(state: State) -> Option<&'static str> {
    match state {
        State::Valid | State::Invalid | State::InRange | State::OutOfRange => {
            Some("HTML: constraint validation, for :valid and its like")
        }
        _ => None,
    }
}

/// Whether the element is a form control that is disabled: HTML §4.10.19.5.
pub fn is_disabled_control(store: &Store, mem: &Mem, r: Ref<Node>) -> bool {
    let states = States { store, mem };
    states.is_one(r, &["button", "input", "select", "textarea"]) && states.is_disabled(r)
}

impl States<'_> {
    fn value(self, r: Ref<Node>, name: &str) -> Option<Value> {
        let attributes = node::attributes(self.mem, r);
        Attributes::find(self.mem, attributes, QName::plain(self.store.name(name)))
    }

    fn has(self, r: Ref<Node>, name: &str) -> bool {
        self.value(r, name).is_some()
    }

    /// The attribute's value in lower case.
    fn keyword(self, r: Ref<Node>, name: &str) -> String {
        let units = self
            .value(r, name)
            .map(|v| text::units(self.store, self.mem, v));
        let units: Vec<u16> = units.unwrap_or_default().into_iter().map(lower).collect();
        String::from_utf16_lossy(&units)
    }

    /// Whether it is an element of HTML with one of these names.
    fn is_one(self, r: Ref<Node>, names: &[&str]) -> bool {
        let name = self.mem.get(r).name();
        name.is_html()
            && names
                .iter()
                .any(|of| *self.store.text(name.local()) == Text::from(*of))
    }

    fn parent(self, r: Ref<Node>) -> Option<Ref<Node>> {
        let parent = self.mem.get(r).parent().some();
        parent.filter(|r| self.mem.get(*r).is_a(Kind::Element))
    }

    fn ancestors(self, r: Ref<Node>) -> impl Iterator<Item = Ref<Node>> {
        std::iter::successors(self.parent(r), move |r| self.parent(*r))
    }

    /// The nodes of a tree, the root first.
    fn tree(self, root: Ref<Node>) -> impl Iterator<Item = Ref<Node>> {
        std::iter::successors(Some(root), move |at| {
            node::after(self.mem, root, *at).map(|found| found.0)
        })
    }

    fn root(self, r: Ref<Node>) -> Ref<Node> {
        let mut at = r;
        while let Some(parent) = self.mem.get(at).parent().some() {
            at = parent;
        }
        at
    }

    /// §4.10.5.1 States of the type attribute: whether the input is in one of these.
    fn is_input(self, r: Ref<Node>, types: &[&str]) -> bool {
        self.is_one(r, &["input"]) && types.contains(&self.input_type(r).as_str())
    }

    fn input_type(self, r: Ref<Node>) -> String {
        const TYPES: [&str; 21] = [
            "hidden",
            "search",
            "tel",
            "url",
            "email",
            "password",
            "date",
            "month",
            "week",
            "time",
            "datetime-local",
            "number",
            "range",
            "color",
            "checkbox",
            "radio",
            "file",
            "submit",
            "image",
            "reset",
            "button",
        ];
        let named = self.keyword(r, "type");
        if TYPES.contains(&named.as_str()) {
            named
        } else {
            "text".into()
        }
    }

    /// §4.16.3 "actually disabled".
    fn is_disabled(self, r: Ref<Node>) -> bool {
        if self.is_one(r, &["option"]) {
            let group = self.parent(r).filter(|r| self.is_one(*r, &["optgroup"]));
            return self.has(r, "disabled") || group.is_some_and(|r| self.has(r, "disabled"));
        }
        if self.is_one(r, &["optgroup"]) || self.has(r, "disabled") {
            return self.has(r, "disabled");
        }
        // §4.10.19.5: in a disabled fieldset, but not in its first legend.
        let mut from = r;
        self.ancestors(r).any(|around| {
            let within = std::mem::replace(&mut from, around);
            let legend = |r: &Ref<Node>| self.is_one(*r, &["legend"]);
            self.is_one(around, &["fieldset"])
                && self.has(around, "disabled")
                && node::children(self.mem, around).find(legend) != Some(within)
        })
    }

    /// §4.10.17.3 "form owner", as far as attributes and the tree say it.
    fn form(self, r: Ref<Node>) -> Option<Ref<Node>> {
        let is_form = |r: &Ref<Node>| self.is_one(*r, &["form"]);
        let Some(id) = self.value(r, "form") else {
            return self.ancestors(r).find(is_form);
        };
        let id = text::whole(self.store, self.mem, id);
        let is_it = |r: &Ref<Node>| {
            let own = self
                .mem
                .get(*r)
                .is_a(Kind::Element)
                .then(|| self.value(*r, "id"));
            own.flatten()
                .is_some_and(|own| text::whole(self.store, self.mem, own) == id)
        };
        self.tree(self.root(r)).find(is_it).filter(is_form)
    }

    /// §4.10.10 "selectedness": of the options that say so the last, or in a drop-down box without one the first that is not disabled.
    fn is_selected(self, r: Ref<Node>) -> bool {
        let Some(select) = self.ancestors(r).find(|r| self.is_one(*r, &["select"])) else {
            return self.has(r, "selected");
        };
        if self.has(select, "multiple") {
            return self.has(r, "selected");
        }
        let options = || {
            self.tree(select)
                .filter(|r| self.mem.get(*r).is_a(Kind::Element) && self.is_one(*r, &["option"]))
        };
        if let Some(last) = options().filter(|r| self.has(*r, "selected")).last() {
            return last == r;
        }
        let size = self.keyword(select, "size");
        let drops_down = size.trim().parse::<u32>().unwrap_or(1) <= 1;
        drops_down && options().find(|r| !self.is_disabled(*r)) == Some(r)
    }

    /// §4.10.21 "default button" of its form owner.
    fn is_default_button(self, r: Ref<Node>) -> bool {
        let submits = |r: Ref<Node>| {
            self.is_input(r, &["submit", "image"])
                || self.is_one(r, &["button"])
                    && !matches!(self.keyword(r, "type").as_str(), "button" | "reset")
        };
        let Some(form) = self.form(r).filter(|_| submits(r)) else {
            return false;
        };
        let mut all = self
            .tree(self.root(form))
            .filter(|r| self.mem.get(*r).is_a(Kind::Element));
        all.find(|r| submits(*r) && self.form(*r) == Some(form)) == Some(r)
    }

    /// §4.10.5.1.16 "radio button group": whether one of it is checked.
    fn is_group_checked(self, r: Ref<Node>) -> bool {
        let name = |r: Ref<Node>| {
            self.value(r, "name")
                .map(|v| text::whole(self.store, self.mem, v))
        };
        let own = name(r).filter(|name| !name.is_empty());
        let checked = |r: Ref<Node>| self.has(r, "checked");
        if own.is_none() {
            return checked(r);
        }
        let form = self.form(r);
        let mut all = self
            .tree(self.root(r))
            .filter(|r| self.mem.get(*r).is_a(Kind::Element));
        all.any(|r| {
            self.is_input(r, &["radio"]) && checked(r) && name(r) == own && self.form(r) == form
        })
    }

    /// §4.16.3 `:read-write`: an input whose value a person can change, a textarea, or what is edited.
    fn is_read_write(self, r: Ref<Node>) -> bool {
        const NOT: [&str; 9] = [
            "hidden", "range", "color", "checkbox", "radio", "file", "submit", "image", "reset",
        ];
        let mutable = || !self.has(r, "readonly") && !self.is_disabled(r);
        if self.is_one(r, &["input"]) {
            return !NOT.contains(&self.input_type(r).as_str())
                && !self.is_input(r, &["button"])
                && mutable();
        }
        if self.is_one(r, &["textarea"]) {
            return mutable();
        }
        // §6.8.1: the nearest element that says whether it is edited.
        let says = |r: Ref<Node>| match (
            self.has(r, "contenteditable"),
            self.keyword(r, "contenteditable").as_str(),
        ) {
            (true, "" | "true" | "plaintext-only") => Some(true),
            (true, "false") => Some(false),
            _ => None,
        };
        says(r)
            .or_else(|| self.ancestors(r).find_map(says))
            .unwrap_or(false)
    }

    /// Whether a placeholder is shown: there is one, and the value is empty.
    fn shows_placeholder(self, r: Ref<Node>) -> bool {
        const TYPES: [&str; 7] = [
            "text", "search", "tel", "url", "email", "password", "number",
        ];
        if !self.has(r, "placeholder") {
            return false;
        }
        if self.is_one(r, &["textarea"]) {
            let mut texts = node::children(self.mem, r);
            return !texts.any(|r| {
                self.mem.get(r).is_a(Kind::Text)
                    && text::len(self.store, self.mem, self.mem.get(r).data()) > 0
            });
        }
        self.is_input(r, &TYPES)
            && self
                .value(r, "value")
                .is_none_or(|v| text::len(self.store, self.mem, v) == 0)
    }
}

impl Elements for States<'_> {
    fn is(&self, r: Ref<Node>, state: State) -> bool {
        const CONTROLS: [&str; 7] = [
            "button", "input", "select", "textarea", "optgroup", "option", "fieldset",
        ];
        match state {
            State::Link | State::AnyLink | State::WebkitAnyLink => {
                let name = self.mem.get(r).name();
                let svg =
                    name.space() == Space::Svg && *self.store.text(name.local()) == Text::from("a");
                let href = QName::new(Space::XLink, self.store.name("href"));
                let linked =
                    || Attributes::find(self.mem, node::attributes(self.mem, r), href).is_some();
                self.is_one(r, &["a", "area"]) && self.has(r, "href")
                    || svg && (self.has(r, "href") || linked())
            }
            State::Defined => {
                let name = self.mem.get(r).name();
                !name.is_html() || !is_custom_name(self.store, name.local())
            }
            State::Disabled => self.is_one(r, &CONTROLS) && self.is_disabled(r),
            State::Enabled => self.is_one(r, &CONTROLS) && !self.is_disabled(r),
            State::Checked => {
                self.is_input(r, &["checkbox", "radio"]) && self.has(r, "checked")
                    || self.is_one(r, &["option"]) && self.is_selected(r)
            }
            State::Indeterminate => {
                self.is_one(r, &["progress"]) && !self.has(r, "value")
                    || self.is_input(r, &["radio"]) && !self.is_group_checked(r)
            }
            State::Default => {
                self.is_input(r, &["checkbox", "radio"]) && self.has(r, "checked")
                    || self.is_one(r, &["option"]) && self.has(r, "selected")
                    || self.is_default_button(r)
            }
            State::PlaceholderShown => self.shows_placeholder(r),
            State::Required | State::Optional => {
                let field = self.is_one(r, &["input", "select", "textarea"]);
                let required = field && self.has(r, "required");
                // Chrome 159 counts a button as optional, which §4.16.3 does not.
                let counts = field || self.is_one(r, &["button"]);
                if state == State::Required {
                    required
                } else {
                    counts && !required
                }
            }
            State::ReadWrite => self.mem.get(r).name().is_html() && self.is_read_write(r),
            // Chrome 159 counts elements of HTML alone.
            State::ReadOnly => self.mem.get(r).name().is_html() && !self.is_read_write(r),
            State::Open => self.is_one(r, &["details", "dialog"]) && self.has(r, "open"),
            // §4.8.11.8: a media element is paused until something plays it, which nothing can yet.
            State::Paused => self.is_one(r, &["audio", "video"]),
            _ => false,
        }
    }

    fn language(&self, r: Ref<Node>) -> Text {
        // §3.2.6.2: the nearest element that has one, of the two the one of XML first.
        let xml = QName::new(Space::Xml, self.store.name("lang"));
        let own = |r: Ref<Node>| {
            let by_xml = Attributes::find(self.mem, node::attributes(self.mem, r), xml);
            by_xml.or_else(|| self.value(r, "lang"))
        };
        let found = own(r).or_else(|| self.ancestors(r).find_map(own));
        let units = found.map(|v| text::units(self.store, self.mem, v));
        let units: Vec<u16> = units.unwrap_or_default().into_iter().map(lower).collect();
        Text::from_units(&units)
    }

    fn is_rtl(&self, r: Ref<Node>) -> bool {
        // §3.2.6.4 "directionality".
        let says = |r: Ref<Node>| match self.keyword(r, "dir").as_str() {
            "rtl" => Some(true),
            "ltr" => Some(false),
            "auto" => {
                renderer_base::dfail!(
                    "HTML §3.2.6.4: the directionality of dir=auto, by the text's first strong character"
                );
                Some(false)
            }
            _ => None,
        };
        says(r)
            .or_else(|| self.ancestors(r).find_map(says))
            .unwrap_or(false)
    }

    fn has_state(&self, _: Ref<Node>, _: Name) -> bool {
        // §4.13.7.4: only an ElementInternals gives one, which is not built.
        false
    }
}
