//! What a drawing uses of the document beside the elements in it: SVG 2 §16.1 Linking, a gradient, a symbol, a mask. Who keeps what was made
//! of a drawing asks whether all of that is still so.

use renderer_dom::Node;
use renderer_heap::Ref;
use renderer_layout::place::Laid;
use std::cell::RefCell;

/// The elements that were asked for by their ids.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Uses(Vec<Use>);

#[derive(Clone, PartialEq, Debug)]
struct Use {
    /// An element in the drawing or in one of those before this.
    from: Ref<Node>,
    id: String,
    /// What that was, with its stamp.
    found: Option<(Ref<Node>, u64)>,
}

impl Uses {
    /// What `read` finds, noting whatever it asks for.
    pub fn of<T>(&mut self, laid: Laid<'_>, read: impl FnOnce(Laid<'_>) -> T) -> T {
        let all = RefCell::new(&mut self.0);
        let named = |from: Ref<Node>, id: &str| {
            let found = (laid.named)(from, id);
            let new = Use {
                from,
                id: id.to_string(),
                found: found.map(|r| (r, laid.boxes.stamp(r))),
            };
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

    pub fn add(&mut self, more: &Uses) {
        let new = more.0.iter().filter(|new| !self.0.contains(new));
        let new: Vec<Use> = new.cloned().collect();
        self.0.extend(new);
    }

    /// Whether each is the same, and nothing in it changed. The elements in the drawing are.
    pub fn stand(&self, laid: Laid<'_>) -> bool {
        self.0.iter().all(|own| {
            let now = (laid.named)(own.from, &own.id);
            now.map(|r| (r, laid.boxes.stamp(r))) == own.found
        })
    }
}
