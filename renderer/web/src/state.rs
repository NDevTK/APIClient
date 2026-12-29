//! HTML §4.16.3 Pseudo-classes: what an element is, as selectors ask it.
//!
//! Residual. Not covered: picture-in-picture, whose member is not built. The next diff builds: it, which answers here too. Absence shows as:
//! `:picture-in-picture` that no video matches.

use crate::control;
use crate::reflect::lower;
use crate::validity;
use renderer_base::Text;
use renderer_content::store::Name;
use renderer_css::matching::Elements;
use renderer_css::pseudo::State;
use renderer_dom::control::flag;
use renderer_dom::custom;
use renderer_dom::focus;
use renderer_dom::fragment;
use renderer_dom::interface::is_custom_name;
use renderer_dom::node::{self, Node};
use renderer_dom::pointed;
use renderer_dom::raised;
use renderer_dom::shadow;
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

/// Whether the element is a form control that is disabled: HTML §4.10.19.5.
pub fn is_disabled_control(store: &Store, mem: &Mem, r: Ref<Node>) -> bool {
    let states = States { store, mem };
    states.is_one(r, &["button", "input", "select", "textarea"]) && states.is_disabled(r)
}

impl States<'_> {
    pub fn value(self, r: Ref<Node>, name: &str) -> Option<Value> {
        let attributes = node::attributes(self.mem, r);
        Attributes::find(self.mem, attributes, QName::plain(self.store.name(name)))
    }

    pub fn has(self, r: Ref<Node>, name: &str) -> bool {
        self.value(r, name).is_some()
    }

    /// The attribute's value in lower case.
    pub fn keyword(self, r: Ref<Node>, name: &str) -> String {
        let units = self
            .value(r, name)
            .map(|v| text::units(self.store, self.mem, v));
        let units: Vec<u16> = units.unwrap_or_default().into_iter().map(lower).collect();
        String::from_utf16_lossy(&units)
    }

    /// The name of an element of HTML, and empty for any other.
    pub fn html_name(self, r: Ref<Node>) -> String {
        let name = self.mem.get(r).name();
        let text = name
            .is_html()
            .then(|| self.store.text(name.local()).to_string());
        text.unwrap_or_default()
    }

    /// Whether it is an element of HTML with one of these names.
    pub fn is_one(self, r: Ref<Node>, names: &[&str]) -> bool {
        let name = self.mem.get(r).name();
        name.is_html() && {
            let text = self.store.text(name.local());
            names.iter().any(|of| text.is(of))
        }
    }

    pub fn parent(self, r: Ref<Node>) -> Option<Ref<Node>> {
        let parent = self.mem.get(r).parent().some();
        parent.filter(|r| self.mem.get(*r).is_a(Kind::Element))
    }

    pub fn ancestors(self, r: Ref<Node>) -> impl Iterator<Item = Ref<Node>> {
        std::iter::successors(self.parent(r), move |r| self.parent(*r))
    }

    /// The nodes of a tree, the root first.
    pub fn tree(self, root: Ref<Node>) -> impl Iterator<Item = Ref<Node>> {
        std::iter::successors(Some(root), move |at| {
            node::after(self.mem, root, *at).map(|found| found.0)
        })
    }

    pub fn root(self, r: Ref<Node>) -> Ref<Node> {
        let mut at = r;
        while let Some(parent) = self.mem.get(at).parent().some() {
            at = parent;
        }
        at
    }

    /// §4.10.5.1 States of the type attribute: whether the input is in one of these.
    pub fn is_input(self, r: Ref<Node>, types: &[&str]) -> bool {
        self.is_one(r, &["input"]) && types.contains(&self.input_type(r).as_str())
    }

    pub fn input_type(self, r: Ref<Node>) -> String {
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
    pub fn is_disabled(self, r: Ref<Node>) -> bool {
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

    /// The first element of a tree with the `id`.
    pub fn by_id(self, root: Ref<Node>, id: &Text) -> Option<Ref<Node>> {
        let name = self.store.intern(id.clone());
        if !node::has_name(self.store, self.mem, self.mem.get(root).owner(), name) {
            return None;
        }
        self.tree(root).find(|r| {
            let own = self.mem.get(*r).is_a(Kind::Element);
            let own = own.then(|| self.value(*r, "id")).flatten();
            own.is_some_and(|own| text::whole(self.store, self.mem, own) == *id)
        })
    }

    /// §4.10.17.3 "form owner", as far as attributes and the tree say it.
    pub fn form(self, r: Ref<Node>) -> Option<Ref<Node>> {
        let is_form = |r: &Ref<Node>| self.is_one(*r, &["form"]);
        let Some(id) = self.value(r, "form") else {
            let above = self.ancestors(r).find(is_form);
            let given = node::control(self.mem, r).and_then(|held| held.form.some());
            let given = given.filter(|form| self.root(*form) == self.root(r));
            return above.or(given);
        };
        let id = text::whole(self.store, self.mem, id);
        self.by_id(self.root(r), &id).filter(is_form)
    }

    /// The form owner of an element that has one: of those that §4.10.2 Categories lists, and of an image, which HTML associates with
    /// a form too.
    pub fn form_owner(self, r: Ref<Node>) -> Option<Ref<Node>> {
        let owned = [
            "button", "fieldset", "img", "input", "object", "output", "select", "textarea",
        ];
        self.form(r).filter(|_| self.is_one(r, &owned))
    }

    /// §4.10.21 "default button" of its form owner.
    fn is_default_button(self, r: Ref<Node>) -> bool {
        let Some(form) = self.form(r).filter(|_| self.submits(r)) else {
            return false;
        };
        let mut all = self
            .tree(self.root(form))
            .filter(|r| self.mem.get(*r).is_a(Kind::Element));
        all.find(|r| self.submits(*r) && self.form(*r) == Some(form)) == Some(r)
    }

    pub fn is_indeterminate(self, r: Ref<Node>) -> bool {
        node::control(self.mem, r).is_some_and(|held| held.has(flag::INDETERMINATE))
    }

    pub fn descendant_text(self, r: Ref<Node>) -> String {
        let mut out = String::new();
        for r in self.tree(r) {
            if self.mem.get(r).is_a(Kind::Text) {
                let data = text::whole(self.store, self.mem, self.mem.get(r).data());
                out.push_str(&data.to_string());
            }
        }
        out
    }

    /// Whether one of the button's "radio button group" is checked.
    fn is_group_checked(self, r: Ref<Node>) -> bool {
        self.group(r).into_iter().any(|r| self.is_checked(r))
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
        self.is_edited(r)
    }

    /// §6.8.1 "contenteditable": whether the attribute says that the element is edited, if it says anything.
    pub fn says_edited(self, r: Ref<Node>) -> Option<bool> {
        match self.keyword(r, "contenteditable").as_str() {
            "" => self.has(r, "contenteditable").then_some(true),
            "true" | "plaintext-only" => Some(true),
            "false" => Some(false),
            _ => None,
        }
    }

    /// Whether the nearest element that says so has it edited.
    pub fn is_edited(self, r: Ref<Node>) -> bool {
        let mut path = [r].into_iter().chain(self.ancestors(r));
        let said = path.find_map(|r| self.says_edited(r));
        said.unwrap_or_else(|| node::is_designed(self.mem, self.mem.get(r).owner()))
    }

    /// §6.8.4 "editing host".
    pub fn is_host_of_edits(self, r: Ref<Node>) -> bool {
        self.says_edited(r) == Some(true) && !self.parent(r).is_some_and(|r| self.is_edited(r))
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
            return self.area_value(r).is_empty();
        }
        self.is_input(r, &TYPES) && self.input_value(r).is_empty()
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
                let linked = || renderer_dom::attributes::linked(self.store, self.mem, r).is_some();
                self.is_one(r, &["a", "area"]) && self.has(r, "href")
                    || svg && (self.has(r, "href") || linked())
            }
            State::Defined => {
                let name = self.mem.get(r).name();
                let could_be = is_custom_name(self.store, name.local())
                    || custom::is(self.mem, r) != Value::HOLE;
                !name.is_html() || !could_be || custom::state(self.mem, r) == custom::State::Custom
            }
            State::Disabled => self.is_one(r, &CONTROLS) && self.is_disabled(r),
            State::Enabled => self.is_one(r, &CONTROLS) && !self.is_disabled(r),
            State::Checked => {
                // Chrome 159 does not count a checkbox that is neither.
                self.is_input(r, &["checkbox", "radio"])
                    && self.is_checked(r)
                    && !(self.is_input(r, &["checkbox"]) && self.is_indeterminate(r))
                    || self.is_one(r, &["option"]) && self.is_selected(r)
            }
            State::Indeterminate => {
                self.is_one(r, &["progress"]) && !self.has(r, "value")
                    || self.is_input(r, &["radio"]) && !self.is_group_checked(r)
                    || self.is_input(r, &["checkbox"]) && self.is_indeterminate(r)
            }
            State::Default => {
                self.is_input(r, &["checkbox", "radio"]) && self.has(r, "checked")
                    || self.is_one(r, &["option"]) && self.has(r, "selected")
                    || self.is_default_button(r)
            }
            State::PlaceholderShown => self.shows_placeholder(r),
            State::Valid | State::Invalid => {
                let valid = state == State::Valid;
                if self.is_one(r, &["form"]) {
                    let all = self.controls(r, States::is_submittable);
                    all.into_iter().all(|r| self.is_valid(r)) == valid
                } else if self.is_one(r, &["fieldset"]) {
                    let mut all = self.tree(r).filter(|r| self.is_submittable(*r));
                    all.all(|r| self.is_valid(r)) == valid
                } else {
                    self.is_candidate(r) && (self.problems(r) == 0) == valid
                }
            }
            State::InRange | State::OutOfRange => {
                // Chrome 159 counts a control without a value, and none that a script cannot change.
                let kind = self.input_type(r);
                let bounded = self.is_one(r, &["input"])
                    && control::to_number(&kind, &control::of_number(&kind, 0.0)).is_some()
                    && self.bounds(r).iter().any(Option::is_some)
                    && self.is_candidate(r);
                const OUT: u16 = validity::flag::RANGE_UNDERFLOW | validity::flag::RANGE_OVERFLOW;
                bounded && (self.problems(r) & OUT != 0) == (state == State::OutOfRange)
            }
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
            // §4.16.3: a shadow host has the focus of what is in its shadow tree.
            State::Focus => focus::is(self.mem, r) && !self.has_focus_on_sign(r),
            State::FocusVisible => {
                let is_seen = focus::is_visible(self.mem, self.mem.get(r).owner());
                is_seen && focus::is(self.mem, r) && !self.has_focus_on_sign(r)
            }
            State::FocusWithin => focus::is_within(self.store, self.mem, r),
            // As in Chrome 159 a disabled control is `:hover`, and a label's control is neither with it.
            State::Hover => {
                let over = pointed::over(self.mem, self.mem.get(r).owner());
                pointed::is_around(self.store, self.mem, r, over)
            }
            State::Active => {
                let active = pointed::active(self.mem, self.mem.get(r).owner());
                pointed::is_around(self.store, self.mem, r, active)
            }
            State::Target => fragment::of(self.mem, self.mem.get(r).owner()) == Some(r),
            State::Open if self.is_one(r, &["select", "input"]) => self.has_open_picker(r),
            State::Open => self.is_one(r, &["details", "dialog"]) && self.has(r, "open"),
            State::Fullscreen | State::WebkitFullScreen => {
                raised::has(self.mem, r, raised::flag::FULL)
            }
            State::WebkitFullScreenAncestor => {
                let full = raised::full(self.mem, self.mem.get(r).owner());
                let is_in = |full: &Ref<Node>| *full != r && shadow::includes(self.mem, r, *full);
                raised::has(self.mem, r, raised::flag::AROUND) || full.last().is_some_and(is_in)
            }
            State::Modal => raised::has(self.mem, r, raised::flag::MODAL),
            State::PopoverOpen => raised::has(self.mem, r, raised::flag::SHOWS),
            State::DialogInTopLayer => {
                self.is_one(r, &["dialog"]) && raised::is_on_top(self.mem, r)
            }
            State::ListBox => self.is_one(r, &["select"]) && !self.is_menu(r),
            State::PopoverInTopLayer => {
                raised::has(self.mem, r, raised::flag::SHOWS) && raised::is_on_top(self.mem, r)
            }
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
        self.goes_left(r)
    }

    fn has_state(&self, _: Ref<Node>, _: Name) -> bool {
        // §4.13.7.4: only an ElementInternals gives one, which is not built.
        false
    }
}
