//! What an algorithm reads of its `this` and its converted arguments.

use renderer_base::Text;
use renderer_dom::node::{self, Node};
use renderer_heap::{Ref, Value};
use renderer_js::builtins::Call;
use renderer_js::machine::{B, C, Step};
use renderer_js::object::{ObjectValue, Row};
use renderer_js::store::Name;
use renderer_js::text;

pub trait Given {
    /// The argument `i` as it was converted; a hole for one that was not given and has no default.
    fn given(&self, i: usize) -> Value;
    /// `this` of a member of a node.
    fn this_node(&self) -> Ref<Node>;
    /// The member `field` of the dictionary that the argument `i` is, by `convert::fields`' order.
    fn given_field(&self, i: usize, field: u32) -> Value;

    /// The node an argument is, or none for null.
    fn given_node(&self, i: usize) -> Ref<Node> {
        node::of_value(self.given(i))
    }
}

impl Given for Step<'_, '_> {
    fn given(&self, i: usize) -> Value {
        let given = *self.mem.get(self.row(C)).cells;
        given.get(self.mem, i as u32).unwrap_or(Value::HOLE)
    }

    fn this_node(&self) -> Ref<Node> {
        self.object(B)
    }

    fn given_field(&self, i: usize, field: u32) -> Value {
        let fields = *self.mem.get(Row::at(self.given(i))).cells;
        let value = fields.get(self.mem, field);
        value.expect("a dictionary has each of its members")
    }
}

impl Given for Call<'_, '_> {
    fn given(&self, i: usize) -> Value {
        self.arguments.get(i).copied().unwrap_or(Value::HOLE)
    }

    #[inline]
    fn this_node(&self) -> Ref<Node> {
        let this = self.this.as_object();
        this.expect("`this` is checked before an algorithm runs")
    }

    fn given_field(&self, i: usize, field: u32) -> Value {
        let fields = *self.mem.get(Row::at(self.given(i))).cells;
        let value = fields.get(self.mem, field);
        value.expect("a dictionary has each of its members")
    }
}

/// Texts among the arguments of a function of one step.
pub trait GivenText {
    fn text_of(&self, i: usize) -> Option<Text>;
    fn text_or_empty(&self, i: usize) -> Value;
    /// The text as a name of the store.
    fn name_of(&self, i: usize) -> Name;
}

impl GivenText for Call<'_, '_> {
    /// None for null.
    fn text_of(&self, i: usize) -> Option<Text> {
        let v = self.given(i);
        (v != Value::NULL && v != Value::HOLE).then(|| text::whole(self.store(), self.mem, v))
    }

    fn text_or_empty(&self, i: usize) -> Value {
        match self.given(i) {
            Value::NULL => Value::name(Name::EMPTY.0),
            v => v,
        }
    }

    fn name_of(&self, i: usize) -> Name {
        let v = self.given(i);
        match v.as_name() {
            Some(name) => Name(name),
            None => self.store().intern(text::whole(self.store(), self.mem, v)),
        }
    }
}
