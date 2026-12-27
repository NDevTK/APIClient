//! What a renderer says of the requests that a page's paths make, as facts: the texts with the sources of their parts, and what
//! the path was asked. What a record is worth, and whether an attacker has a part in it, the host computes. No text spells an
//! unknown: a part that has none says so.

use crate::field::{choice, record};
use crate::{Credentials, Field, List, Piece, Str, Wrong, visit};

/// The most bytes of a record. One that has more is not said but as a gap.
pub const LONGEST: usize = 2 * 1024 * 1024;

/// A text of a record, whole.
pub type Text = Str<LONGEST>;
/// The parts of a text, in their order.
pub type Runs = List<Run, { LONGEST / 5 }>;

choice! {
    /// What is longer than a message and is said in parts of it.
    // One is alive at a time, so its size is nobody's room.
    #[allow(clippy::large_enum_variant)]
    pub enum Long {
        Record { record: Record, } = 1,
        Sighting { sighting: Sighting, } = 2,
        /// What the page did on the visit, and when, in milliseconds since it began, by its own clock.
        Did { at: u32, did: visit::Did, } = 3,
        Finding { finding: Finding, } = 4,
        Text { text: Named, } = 5,
        Question { question: Question, } = 6,
    }
}

record! {
    /// A text that records name, said once and before the first that does: a page asks many questions of one reply, and a record costs what
    /// its questions are and not what the reply is.
    pub struct Named {
        /// They are counted from 0 in each document.
        pub number: u32,
        pub text: Text,
    }
}

record! {
    /// A text of a record that may be any length.
    pub struct Words {
        /// All of it, where it is short.
        pub begin: Text,
        /// Of how many units it is.
        pub length: u32,
        /// None for a short one, and for one that is too long to be said.
        pub behind: Option<Behind>,
    }
}

record! {
    /// Where a text stands that is a part of a named one.
    pub struct Behind {
        pub text: u32,
        /// The unit that it begins at.
        pub at: u32,
    }
}

record! {
    /// A request that some path made, stated once for all that are the same but for the examples in it.
    pub struct Record {
        pub number: u32,
        /// The number of its `Ask`, for one that was asked for.
        pub asked: Option<u32>,
        pub sources: List<SourceOf, 1024>,
        pub method: Runs,
        pub address: Runs,
        pub headers: List<HeaderOf, 4096>,
        pub body: Option<Content>,
        pub at: Option<CodePlace>,
        /// The last question that led the path here.
        pub needs: Option<u32>,
        /// How many answers the path was given that its texts do not have.
        pub given: u32,
        /// Those of them to what is no question here.
        pub unexplained: u32,
        /// What the path did with an unknown as if it were the text at hand, unasked: other texts may never come here.
        pub assumed: List<Str<256>, 256>,
        /// The requests, by method and address, that the path was given a reply to which no server sent, the last first.
        pub made_up: List<Text, 256>,
        /// The function of the page whose call the path began with, where nothing in the page was seen to call it.
        pub uncalled: Option<Text>,
    }
}

record! {
    /// A record again, with other texts, one of which a comparison of the page asked for.
    pub struct Sighting {
        pub record: u32,
        pub held: List<Held, 1024>,
    }
}

record! {
    /// Which source of the record, and what it held.
    pub struct Held {
        pub source: u32,
        pub text: Words,
    }
}

record! {
    /// What a page read from outside of itself.
    pub struct SourceOf {
        pub name: Text,
        pub class: Class,
        /// Whether it holds on this path what it held on the visit.
        pub is_visits: bool,
        /// None for a reply that was made up where the record names only values in it: the rest is nobody's.
        pub texts: Option<TextsOf>,
        pub bound: Bound,
    }
}

choice! {
    /// What the path was asked of a source.
    pub enum Bound {
        Nothing = 1,
        Something = 2,
        /// Whether it is one text, which it is.
        Exact = 3,
    }
}

record! {
    /// What a source held on the visit, and on this path.
    pub struct TextsOf {
        pub visit: Words,
        pub held: Words,
    }
}

choice! {
    /// Whether another origin's page sets a source.
    pub enum Class {
        /// It holds what that page chose.
        Attacker = 1,
        /// The same, by an address that the server was not asked for.
        Address = 2,
        Other = 3,
    }
}

record! {
    /// A part of a text, with the units that the path had there.
    pub struct Run {
        /// None where nothing known stands for it: a request with such a part is never sent.
        pub text: Option<Text>,
        /// Empty for the page's own units.
        pub from: List<Place, 256>,
    }
}

record! {
    /// A stretch of what a source held.
    pub struct Place {
        /// Which of the record's sources.
        pub source: u32,
        /// In units of what it held.
        pub from: u32,
        pub to: u32,
        pub kept: Kept,
        /// Where the source is JSON, the place of the value in it as a JSON pointer (RFC 6901).
        pub path: Option<Text>,
    }
}

choice! {
    /// What a part has of the units it was made of.
    pub enum Kept {
        /// These units themselves.
        Same = 1,
        /// The text that they spell with escapes.
        Decoded = 2,
        /// Something made of them that is none of them.
        Made = 3,
    }
}

record! {
    pub struct HeaderOf {
        pub name: Text,
        pub value: Runs,
    }
}

choice! {
    pub enum Content {
        Text { kind: Text, runs: Runs, } = 1,
        Parts { parts: List<PartOf, 4096>, } = 2,
        /// So many bytes that are no text.
        Bytes { length: u32, } = 3,
    }
}

record! {
    /// An entry of a FormData.
    pub struct PartOf {
        pub name: Runs,
        pub file: Option<Runs>,
        pub value: Runs,
    }
}

record! {
    /// Where in the page's code something stands: the script's address, or the document's, and the unit of its text.
    pub struct CodePlace {
        pub script: Text,
        pub offset: u32,
    }
}

record! {
    /// What paths were asked of what they read, and answered. It is said once for all that came to it behind the same ones, so that a record
    /// costs no more the longer its path is.
    pub struct Question {
        /// They are counted from 0 in each document.
        pub number: u32,
        /// The one before it on these paths.
        pub before: Option<u32>,
        /// The names of those that `of` names.
        pub sources: List<Text, 1024>,
        /// The text that the question was about.
        pub of: List<About, { LONGEST / 5 }>,
        pub what: What,
        pub yes: bool,
        /// The path was told the answer, which the text it held does not have.
        pub given: bool,
    }
}

record! {
    /// A part of a text that a question was about, as a `Run` is one of a request's.
    pub struct About {
        pub text: Option<Words>,
        pub from: List<Place, 256>,
    }
}

choice! {
    pub enum What {
        Equals { text: Words, } = 1,
        Has { text: Words, at: At, } = 2,
        /// So many units, both ends included.
        Length { least: u32, most: u32, } = 3,
        /// The number it converts to, and whether each end is one of them.
        Number { least: Real, most: Real, with_least: bool, with_most: bool, } = 4,
        Matches { pattern: Words, flags: Str<16>, } = 5,
        Json = 6,
        /// A question in words.
        Other { text: Text, } = 7,
    }
}

choice! {
    pub enum At {
        Somewhere = 1,
        Start = 2,
        End = 3,
    }
}

/// A number, by its bits, so that a message equals itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Real(u64);

impl From<f64> for Real {
    fn from(is: f64) -> Real {
        Real(is.to_bits())
    }
}

impl From<Real> for f64 {
    fn from(is: Real) -> f64 {
        f64::from_bits(is.0)
    }
}

impl Field for Real {
    const MOST: usize = u64::MOST;

    fn write(&self, to: &mut Vec<u8>) {
        self.0.write(to);
    }

    fn read(from: &mut Piece<'_>) -> Result<Real, Wrong> {
        u64::read(from).map(Real)
    }
}

record! {
    /// An attack that ran its program on the document, where every step was the page's own.
    pub struct Finding {
        /// Where a text became a program, in the words of the page.
        pub sink: Str<256>,
        /// The names of the sources that the attacker sets, in the order the page reads them.
        pub sources: List<Text, 1024>,
        /// How that is done: one of them at least opens the page.
        pub steps: List<Step, 1024>,
        /// What the page asks the attacker's server for, where that is all that was found.
        pub request: Option<Left>,
        /// Whether one of them is an address that the server was not asked for, which may answer another document there.
        pub not_asked: bool,
        /// The Content Security Policies that hold where it ran and of which not all was applied, as they were stated.
        pub policies: List<Text, 1024>,
    }
}

record! {
    /// A request of the page that goes to the attacker's server.
    pub struct Left {
        pub method: Text,
        pub address: Text,
        pub credentials: Credentials,
    }
}

choice! {
    /// What the attacker's page and server do, in their order.
    pub enum Step {
        /// The page opens the address, in a window of this name where that matters, and from this address of its own, all of which it has
        /// the browser send.
        Open { address: Text, name: Option<Text>, referrer: Option<Text>, } = 1,
        /// The server answers a request for the address with this.
        Serve { method: Text, address: Text, body: Text, } = 2,
        /// The page posts to the one that it opened, once that stands, the value that this JSON text spells. `from`: the origin that it
        /// has to have.
        Post { data: Text, from: Text, } = 3,
        /// The person clicks the element that this selector names.
        Click { on: Text, } = 4,
        /// No pointer comes to that element: the person goes to it with Tab and presses the key, which clicks it.
        Press { on: Text, key: Key, } = 5,
    }
}

choice! {
    pub enum Key {
        Enter = 1,
        Space = 2,
    }
}

impl What {
    fn words(&self) -> Option<&Words> {
        match self {
            What::Equals { text }
            | What::Has { text, .. }
            | What::Matches { pattern: text, .. } => Some(text),
            What::Length { .. } | What::Number { .. } | What::Json | What::Other { .. } => None,
        }
    }
}

impl Long {
    /// Those of its texts that may be a part of a named one.
    pub fn words(&self) -> Vec<&Words> {
        match self {
            Long::Record { record } => {
                let texts = record.sources.iter().filter_map(|of| of.texts.as_ref());
                let sources = texts.flat_map(|of| [&of.visit, &of.held]);
                sources.collect()
            }
            Long::Question { question } => {
                let of = question.of.iter().filter_map(|part| part.text.as_ref());
                of.chain(question.what.words()).collect()
            }
            Long::Sighting { sighting } => sighting.held.iter().map(|of| &of.text).collect(),
            Long::Did { .. } | Long::Finding { .. } | Long::Text { .. } => Vec::new(),
        }
    }

    /// The bytes that its parts carry, or none where they are more than there may be.
    pub fn bytes(&self) -> Option<Vec<u8>> {
        let mut bytes = Vec::new();
        self.write(&mut bytes);
        (bytes.len() <= Long::most(bytes[0])).then_some(bytes)
    }

    /// The most bytes of one that begins with this byte. A record is made of many small values, which take more room as values than
    /// as bytes, and what a page did of a few texts.
    pub fn most(kind: u8) -> usize {
        match kind {
            3 => visit::LONGEST,
            _ => LONGEST,
        }
    }

    pub fn of(bytes: &[u8]) -> Result<Long, Wrong> {
        Piece::whole(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finding_comes_back() {
        let text = |text: &str| Text::new(text).unwrap();
        let open = Step::Open {
            address: text("http://a.test/"),
            name: Some(text("<b>\u{e9}")),
            referrer: None,
        };
        let serve = Step::Serve {
            method: text("GET"),
            address: text("//b.test/"),
            body: text("alert(1)"),
        };
        let finding = Finding {
            sink: Str::new("script.src").unwrap(),
            sources: List::new(vec![text("window.name")]).unwrap(),
            steps: List::new(vec![open, serve]).unwrap(),
            request: Some(Left {
                method: text("POST"),
                address: text("https://b.test/"),
                credentials: Credentials::Omit,
            }),
            not_asked: true,
            policies: List::new(vec![text("script-src *")]).unwrap(),
        };
        let long = Long::Finding { finding };
        assert_eq!(Long::of(&long.bytes().unwrap()), Ok(long));
    }

    #[test]
    fn a_record_comes_back() {
        let text = |text: &str| Text::new(text).unwrap();
        let place = Place {
            source: 0,
            from: 1,
            to: 3,
            kept: Kept::Decoded,
            path: Some(text("/user/id")),
        };
        let words = |is: &str| Words {
            begin: text(is),
            length: is.len() as u32,
            behind: None,
        };
        let run = |is: Option<&str>, from: Vec<Place>| Run {
            text: is.map(text),
            from: List::new(from).unwrap(),
        };
        let runs = |runs: Vec<Run>| Runs::new(runs).unwrap();
        let record = Record {
            number: 3,
            asked: Some(9),
            sources: List::new(vec![SourceOf {
                name: text("reply GET https://a.test/api/me"),
                class: Class::Other,
                is_visits: false,
                texts: Some(TextsOf {
                    visit: words("{}"),
                    held: Words {
                        begin: text("{\"user\""),
                        length: 500_000,
                        behind: Some(Behind { text: 2, at: 0 }),
                    },
                }),
                bound: Bound::Something,
            }])
            .unwrap(),
            method: runs(vec![run(Some("PUT"), Vec::new())]),
            address: runs(vec![
                run(Some("https://a.test/user/"), Vec::new()),
                run(Some("7"), vec![place.clone()]),
                run(None, vec![place.clone(), place.clone()]),
            ]),
            headers: List::new(vec![HeaderOf {
                name: text("x-a"),
                value: runs(Vec::new()),
            }])
            .unwrap(),
            body: Some(Content::Text {
                kind: text("application/json"),
                runs: runs(vec![run(Some("{}"), Vec::new())]),
            }),
            at: None,
            needs: Some(2),
            given: 2,
            unexplained: 1,
            assumed: List::new(vec![Str::new("a key of a Map").unwrap()]).unwrap(),
            made_up: List::new(vec![text("GET https://a.test/api/me")]).unwrap(),
            uncalled: Some(text("save at 1:20 of script 3")),
        };
        let question = Question {
            number: 1,
            before: Some(0),
            sources: List::new(vec![text("window.name")]).unwrap(),
            of: List::new(vec![About {
                text: Some(words("7")),
                from: List::new(vec![place]).unwrap(),
            }])
            .unwrap(),
            what: What::Number {
                least: (-0.0).into(),
                most: f64::INFINITY.into(),
                with_least: false,
                with_most: true,
            },
            yes: true,
            given: false,
        };
        for long in [Long::Record { record }, Long::Question { question }] {
            let bytes = long.bytes().unwrap();
            assert_eq!(Long::of(&bytes), Ok(long));
            for cut in 0..bytes.len() {
                assert!(Long::of(&bytes[..cut]).is_err(), "{cut}");
            }
        }
    }
}
