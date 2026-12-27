//! What a drawing uses of the document beside the elements in it: SVG 2 §16.1 Linking, a gradient, a symbol, a mask. Who keeps what was made
//! of a drawing asks whether all of that is still so.

use renderer_dom::Node;
use renderer_heap::Ref;
use renderer_layout::place::Laid;
use std::cell::RefCell;

/// The elements that were asked for by their ids, each from an element in the drawing or in one of those before it, with its stamp.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Uses(Vec<(Ref<Node>, String, Option<(Ref<Node>, u64)>)>);

impl Uses {
    /// What `read` finds, noting whatever it asks for.
    pub fn of<T>(&mut self, laid: Laid<'_>, read: impl FnOnce(Laid<'_>) -> T) -> T {
        let all = RefCell::new(&mut self.0);
        let named = |from: Ref<Node>, id: &str| {
            let found = (laid.named)(from, id);
            let with = found.map(|r| (r, laid.boxes.stamp(r)));
            let new = (from, id.to_string(), with);
            let mut all = all.borrow_mut();
            if !all.contains(&new) {
                all.push(new);
            }
            found
        };
        read(Laid {
            named: &named,
            ..laid
        })
    }

    /// Whether each is the same, and nothing in it changed. The elements in the drawing are.
    pub fn stand(&self, laid: Laid<'_>) -> bool {
        self.0.iter().all(|(from, id, was)| {
            let now = (laid.named)(*from, id);
            now.map(|r| (r, laid.boxes.stamp(r))) == *was
        })
    }
}
