//! How a path comes to be, as somebody makes it again in a browser: what the attacker's page and server do, in their order.
//!
//! Residual: a message that the attacker's page sends and an act of the person are no steps yet, since no path has one. They come with the diffs
//! that make them; until then the result says of a page that listens for one that it was not done.

/// Where an attacker's server answers. The name is of those that RFC 6761 §6.2 keeps for tests, so that no request of an attack that
/// left by mistake would reach anybody.
pub const ATTACKER: &str = "attacker.test";

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Step {
    /// The attacker's page opens the address, in a window of this name where that matters.
    Open {
        address: String,
        name: Option<String>,
    },
    /// The attacker's server answers the address with this script.
    Serve { address: String, body: String },
}
