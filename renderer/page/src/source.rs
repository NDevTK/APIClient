//! What a script reads from outside of its page: who says what it holds, and which texts it can hold.

/// Whether a cross-origin page sets it (docs/spec/attacker-sources.md).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class {
    /// It holds what the attacker's page chose, with nothing but the browser's own spelling between.
    Attacker,
    /// The same, by an address that the server was not asked for: it may answer another document there.
    Address,
    /// Anything else, of which no attack may rest on a text that the visit did not have.
    Other,
}

impl Class {
    pub fn is_attackers(self) -> bool {
        self != Class::Other
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Source {
    pub class: Class,
    /// A pattern that all its texts match and no other text does, or `None` for any text.
    pub texts: Option<&'static str>,
}

/// The source of this name, as `Rest::Source` says it.
pub fn source(name: &str) -> Source {
    let (class, texts) = match name {
        // HTML §7.3.1 a navigable's target name: any text, set by who opens the window.
        "window.name" => (Class::Attacker, None),
        // URL §1.3 "fragment percent-encode set", §4.4 "fragment state": what a person or a link writes there comes back with
        // these units and all beyond ASCII as `%XX`, and an empty fragment is no text at all. Asked of Chrome 159.
        "location.hash" => (Class::Attacker, Some("^(?:#[!#-;=?-_a-~]+)?$")),
        // URL §1.3 "special-query percent-encode set": the same for a query, but for `'` and the backtick.
        "location.search" => (Class::Address, Some("^(?:\\?[!$-&(-;=?-~]+)?$")),
        _ => (Class::Other, None),
    };
    Source { class, texts }
}
