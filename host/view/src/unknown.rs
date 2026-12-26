//! What a record's value was read from where the page's code did not write it: facts, which whoever shows them puts in words.

/// What a value has of the units that it was made of.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum How {
    /// These units themselves.
    Same,
    /// The text that they spell with escapes.
    Decoded,
    /// Something made of them that is none of them.
    Made,
}

/// A stretch of what a source held.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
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
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Unknown {
    pub reads: Vec<Read>,
}

impl Unknown {
    /// What all of these were read from.
    pub fn of<'u>(all: impl IntoIterator<Item = &'u Unknown>) -> Unknown {
        let mut of = Unknown::default();
        for read in all.into_iter().flat_map(|one| &one.reads) {
            of.add(read.clone());
        }
        of
    }

    pub fn add(&mut self, read: Read) {
        if !self.reads.contains(&read) {
            self.reads.push(read);
        }
    }

    pub fn is_attackers(&self) -> bool {
        self.reads.iter().any(|read| read.is_attackers)
    }

    /// The member that it was read from last, where it is one of a reply or a message.
    pub fn member(&self) -> Option<&str> {
        let [read] = &self.reads[..] else {
            return None;
        };
        read.path.last().map(String::as_str)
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

/// Part of a text: the page's own, or an unknown's, whose text is its example and None where it has none.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Span {
    pub text: Option<String>,
    pub unknown: Option<Unknown>,
}

impl Span {
    pub fn own(text: impl Into<String>) -> Span {
        Span {
            text: Some(text.into()),
            unknown: None,
        }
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
            },
        ];
        assert_eq!(spelled(&spans), "/u/{reply 1.user.id}");
    }
}
