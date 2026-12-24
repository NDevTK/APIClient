//! How a path comes to be, as somebody makes it again in a browser: what the attacker's page and server do, in their order.
//!
//! Residual: the person does nothing but click, by the keys where it has to be. Typing, another key, a drop and a scroll come with the diffs that make them; until then the result
//! says of a page that listens for one that it was not done.

/// Where an attacker's server answers. The name is of those that RFC 6761 §6.2 keeps for tests, so that no request of an attack that
/// left by mistake would reach anybody.
pub const ATTACKER: &str = "attacker.test";

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Step {
    /// The attacker's page opens the address, in a window of this name where that matters, and from this address of its own, all of which it
    /// has the browser send.
    Open {
        address: String,
        name: Option<String>,
        referrer: Option<String>,
    },
    /// The attacker's server answers the address with this script.
    Serve { address: String, body: String },
    /// The attacker's page posts a message to the page that it opened, once that stands: the value that this JSON text spells. `from`: the
    /// origin that it has to have.
    Post { data: String, from: String },
    /// The person clicks the element that this selector names.
    Click { on: String },
    /// No pointer comes to that element: the person goes to it with Tab and presses the key, which clicks it.
    Press { on: String, key: Key },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Enter,
    Space,
}
