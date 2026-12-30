//! How a path comes to be, as somebody makes it again in a browser: what the attacker's page and server do, in their order.
//!
//! Residual: the person clicks, fills fields that are empty and presses Enter. Another key, a drop and a scroll come with the diffs that make
//! them; until then the result says of a page that listens for one that it was not done.

pub use renderer_page::source::ATTACKER;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Step {
    /// The attacker's page opens the address, in a window of this name where that matters, and from this address of its own, all of which it
    /// has the browser send.
    Open {
        address: String,
        name: Option<String>,
        referrer: Option<String>,
        /// The page asks whether it has an opener, which only one has that the attacker's page opens.
        is_opener: bool,
    },
    /// The attacker's server answers a request for the address with this.
    Serve {
        method: String,
        address: String,
        body: String,
    },
    /// The attacker's page posts a message to the page that it opened, once that stands: the value that this JSON text spells. `from`: the
    /// origin that it has to have.
    Post { data: String, from: String },
    /// The person clicks the element that this selector names.
    Click { on: String },
    /// The person types this into the field that the selector names.
    Type { on: String, text: String },
    /// They choose the option of this value in that select.
    Choose { on: String, text: String },
    /// No pointer comes to that element, or they have typed in it: the person goes to it with Tab and presses the key, which clicks it.
    Press { on: String, key: Key },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Enter,
    Space,
}
