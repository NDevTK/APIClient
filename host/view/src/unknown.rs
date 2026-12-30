//! What a record's value was read from where the page's code did not write it: facts, which whoever shows them puts in words.

use std::collections::HashSet;

/// What the renderer's name of a source has before it: the status of a reply, of which that is the name; a parameter of the page's query, where
/// the source is told by that; and a field, of what a person writes there or chooses.
pub const STATUS: &str = "status of ";
pub const PARAMETER: &str = "location.search?";
pub const TYPED: &str = "typed in ";
pub const CHOSEN: &str = "chosen in ";

/// Of a source that is a header of a reply, the name of that header and the source that the text of the reply is.
pub fn header(name: &str) -> Option<(&str, &str)> {
    name.strip_prefix("header ")?.split_once(" of ")
}

/// What a value has of the units that it was made of.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum How {
    /// These units themselves.
    Same,
    /// The text that they spell with escapes.
    Decoded,
    /// Something made of them that is none of them.
    Made,
}

/// A stretch of what a source held.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Read {
    /// The renderer's name of the source.
    pub source: String,
    /// Whether another origin's page sets it.
    pub is_attackers: bool,
    /// Where the source is JSON, the names on the way to the value in it.
    pub path: Vec<String>,
    pub how: How,
}

/// What a value was read from, each once. Empty where nothing says it.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct Unknown {
    pub reads: Vec<Read>,
}

impl Unknown {
    /// What all of these were read from.
    pub fn of<'u>(all: impl IntoIterator<Item = &'u Unknown>) -> Unknown {
        let mut had = HashSet::new();
        let reads = all.into_iter().flat_map(|one| &one.reads);
        Unknown {
            reads: reads.filter(|of| had.insert(*of)).cloned().collect(),
        }
    }

    pub fn add(&mut self, read: Read) {
        if !self.reads.contains(&read) {
            self.reads.push(read);
        }
    }

    pub fn is_attackers(&self) -> bool {
        self.reads.iter().any(|read| read.is_attackers)
    }

    /// The member that it was read from last, where it is one of a reply or a message, and the same in each.
    pub fn member(&self) -> Option<&str> {
        let mut names = self.reads.iter().map(|read| read.path.last());
        let first = names.next()??;
        names
            .all(|name| name == Some(first))
            .then_some(first.as_str())
    }

    /// What the first of its sources is, in one word, if there is one for it.
    pub fn word(&self) -> Option<&str> {
        let name = &self.reads.first()?.source[..];
        let is_plain = |name: &&str| !name.is_empty() && !name.contains(char::is_whitespace);
        let held = ["localStorage.", "sessionStorage.", PARAMETER, TYPED, CHOSEN];
        let mut held = held.iter().filter_map(|of| name.strip_prefix(of));
        held.find(is_plain).or(match name {
            "location.hash" => Some("hash"),
            "location.search" => Some("query"),
            "location.pathname" => Some("path"),
            name if name.starts_with("location.") => Some("address"),
            "document.referrer" => Some("referrer"),
            "document.cookie" => Some("cookie"),
            "window.name" => Some("name"),
            "window.opener" => Some("opener"),
            name if name.starts_with("message ") || name.starts_with("posted ") => Some("message"),
            name if name.starts_with("request ") => match name.ends_with(" query") {
                true => Some("query"),
                false => Some("path"),
            },
            name if name.starts_with(STATUS) => Some("status"),
            name => header(name).map(|(name, _)| name),
        })
    }

    /// The names of its sources, in braces: what stands for it in an address that is shown whole, and in the identity of its record.
    pub fn spelled(&self) -> String {
        let of = |read: &Read| {
            let path = read.path.iter().flat_map(|name| [".", name]);
            std::iter::once(&read.source[..])
                .chain(path)
                .collect::<String>()
        };
        let names: Vec<String> = self.reads.iter().map(of).collect();
        format!("{{{}}}", names.join(" and "))
    }
}

/// Why a text stands for a value that no path had, the best first.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Why {
    /// The same key had it in another request of the same thing, or in a reply about that: which.
    Elsewhere(String),
    /// The page compares the value with it, or takes it for one.
    Asked,
    /// The page's code has it there by default: the function whose parameter that is.
    Page(String),
    /// It stands for an identifier that the server gives, which nobody has who asked it for none: it is named by its thing. The request that lists
    /// those, where the run knows one: a person sends that first and takes one from the reply.
    Server(Option<String>),
    /// Nobody's: a filler by what the page does with the value, by its key or by its type, which is to be shown as made up.
    Made,
}

/// What a person may put where a value is not known.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Stands {
    pub text: String,
    pub why: Why,
}

/// Part of a text: the page's own, or an unknown's, whose text is its example and None where it has none.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Span {
    pub text: Option<String>,
    pub unknown: Option<Unknown>,
    /// The name that the page's code has for the unknown.
    pub called: Option<String>,
    /// Only where there is no text.
    pub stands: Option<Stands>,
    /// The page leaves the parameter of the query that it stands in out where there is none: so may the person.
    pub is_optional: bool,
}

impl Span {
    pub fn own(text: impl Into<String>) -> Span {
        Span {
            text: Some(text.into()),
            ..Span::default()
        }
    }

    /// What a reader calls it: the name that the page's code has for it, or the member that it was read from. The place of an argument is no name.
    pub fn name(&self) -> Option<&str> {
        let member = || self.unknown.as_ref()?.member();
        let is_name = |member: &&str| !member.starts_with("argument ");
        self.called.as_deref().or_else(|| member().filter(is_name))
    }

    /// What can be sent there: its text, or what stands for one that is not known.
    pub fn value(&self) -> Option<&str> {
        let stands = self.stands.as_ref().map(|of| &of.text);
        self.text.as_ref().or(stands).map(String::as_str)
    }

    /// The page's own bytes, or the unknown's spelling.
    pub fn spelled(&self) -> String {
        match (&self.unknown, &self.text) {
            (Some(unknown), _) => unknown.spelled(),
            (None, text) => text.clone().expect("the page's own part has a text"),
        }
    }
}

/// A text whose unknowns are spelled.
pub fn spelled(spans: &[Span]) -> String {
    spans.iter().map(Span::spelled).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_is_called_by_what_it_was_read_from() {
        let read = |source: &str, path: &[&str]| Read {
            source: source.to_owned(),
            is_attackers: false,
            path: path.iter().map(|name| (*name).to_owned()).collect(),
            how: How::Same,
        };
        let one = |read| Unknown { reads: vec![read] };
        let (id, hash) = (
            one(read("reply 1", &["user", "id"])),
            one(read("hash", &[])),
        );
        assert_eq!((id.member(), hash.member()), (Some("id"), None));
        let both = Unknown::of([&id, &hash, &id]);
        assert_eq!((both.reads.len(), both.member()), (2, None));
        assert_eq!(both.spelled(), "{reply 1.user.id and hash}");
        let spans = [
            Span::own("/u/"),
            Span {
                text: None,
                unknown: Some(id),
                ..Span::default()
            },
        ];
        assert_eq!(spelled(&spans), "/u/{reply 1.user.id}");
    }
}
