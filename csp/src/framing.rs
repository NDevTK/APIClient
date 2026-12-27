//! Whether a document may be shown in a frame: §6.4.2.1 "frame-ancestors Navigation Response Check" and HTML §7.7 The `X-Frame-Options`
//! header. The zone asks for a document that has a renderer of its own, before anything of it is given to that one, and a renderer for a
//! document of its own origin.

use crate::{Policy, split};
use url::Url;

/// What the response of a document states, each header with its values in one.
pub struct Stated<'a> {
    /// `Content-Security-Policy` and `Content-Security-Policy-Report-Only`.
    pub enforced: &'a str,
    pub reported: &'a str,
    /// `X-Frame-Options`.
    pub options: &'a str,
}

/// A policy that the documents around it violate: whether it is enforced, its text, and what it says.
pub type Violated = (bool, String, Policy);

pub struct Framing {
    pub refuses: bool,
    pub violated: Vec<Violated>,
}

impl Stated<'_> {
    /// Of a document at `own`, if that is an address, in documents of these origins. One that is opaque is none.
    pub fn framed(&self, own: Option<&Url>, around: &[Option<Url>]) -> Framing {
        let mut all = Vec::new();
        for (header, is_enforced) in [(self.enforced, true), (self.reported, false)] {
            let of = split(header).map(|text| (is_enforced, text.to_owned(), Policy::parse(text)));
            let of =
                of.filter_map(|(is_enforced, text, policy)| Some((is_enforced, text, policy?)));
            all.extend(of.filter(|(_, _, policy)| policy.directive("frame-ancestors").is_some()));
        }
        let is_governed = all.iter().any(|(is_enforced, ..)| *is_enforced);
        all.retain(|(_, _, policy)| policy.blocks_ancestors(around, own));
        let is_blocked = all.iter().any(|(is_enforced, ..)| *is_enforced);
        Framing {
            refuses: is_blocked || !is_governed && self.options_refuse(own, around),
            violated: all,
        }
    }

    fn options_refuse(&self, own: Option<&Url>, around: &[Option<Url>]) -> bool {
        let stated = self.options.to_ascii_lowercase();
        let mut words: Vec<&str> = stated.split(',').map(str::trim).collect();
        words.sort_unstable();
        words.dedup();
        let is_known = |word: &&str| ["deny", "allowall", "sameorigin"].contains(word);
        let own = own.map(|own| own.origin().to_string());
        let is_own = |of: &Option<Url>| {
            of.as_ref()
                .is_some_and(|of| Some(of.origin().to_string()) == own)
        };
        match &words[..] {
            ["deny"] => true,
            ["sameorigin"] => !around.iter().all(is_own),
            [_] => false,
            words => words.iter().any(is_known),
        }
    }
}
