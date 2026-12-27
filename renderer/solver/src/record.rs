//! What the solver says of a request that some path made: the API's side of an analysis. Nothing here says what a request is worth
//! or whose it is: who reads a record finds that from what it states.

use renderer_page::source::Class;

/// Where some units of a text come from: a stretch of what a source held.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Place {
    /// Which of the record's sources.
    pub source: u32,
    /// In units of what it held.
    pub from: u32,
    pub to: u32,
    pub kept: Kept,
    /// Where the source is JSON, the place of the value in it as a JSON pointer (RFC 6901).
    pub path: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Kept {
    /// These units themselves.
    Same,
    /// The text that the stretch spells with escapes.
    Decoded,
    /// Something made of them that is none of them.
    Made,
}

/// A part of a text, with the units that the path had there.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Run {
    /// `None` where the path has none, or one that only the solver built, for the page's own reads: a request with such a run is
    /// never sent, and nobody is shown a value that neither the visit nor the page gave.
    pub text: Option<String>,
    /// Empty for the page's own units.
    pub from: Vec<Place>,
}

pub type Runs = Vec<Run>;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Source {
    pub name: String,
    pub class: Class,
    /// Whether it holds on this path what it held on the visit.
    pub is_visits: bool,
    /// The two texts, the visit's first. `None` where the record names only values in it by their places in JSON, which are
    /// what stands there: the text may be a reply of megabytes.
    pub texts: Option<(String, String)>,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Body {
    Text {
        kind: String,
        runs: Runs,
    },
    Parts(Vec<Part>),
    /// So many bytes that are no text.
    Bytes {
        length: u64,
    },
}

/// XMLHttpRequest §4.4 FormData: an entry.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Part {
    pub name: Runs,
    pub file: Option<Runs>,
    pub value: Runs,
}

/// Where in the page's code something stands.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct CodePlace {
    /// The script's address, or the document's for one that stands in it.
    pub script: String,
    /// The unit of its text.
    pub offset: u32,
}

/// What the path was asked of a source, in the order of the questions.
#[derive(Clone, PartialEq, Debug)]
pub struct Need {
    /// The text that the question was about. Units in it that were made of a source's, as a number is, look like the page's own.
    pub of: Runs,
    pub what: What,
    pub yes: bool,
    /// The path was told the answer, which the text it held does not have.
    pub given: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub enum What {
    Equals(String),
    Has {
        text: String,
        at: At,
    },
    /// So many units, both ends included.
    Length {
        least: u32,
        most: u32,
    },
    /// The number it converts to, and whether each end is one of them.
    Number {
        least: f64,
        most: f64,
        with_least: bool,
        with_most: bool,
    },
    Matches {
        pattern: String,
        flags: String,
    },
    Json,
    /// A question in words.
    Other(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum At {
    Somewhere,
    Start,
    End,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Record {
    /// Its number in the document.
    pub number: u32,
    /// The request that was asked for, where the solver asked for one.
    pub asked: Option<u32>,
    pub sources: Vec<Source>,
    pub method: Runs,
    pub address: Runs,
    pub headers: Vec<(String, Runs)>,
    pub body: Option<Body>,
    pub at: Option<CodePlace>,
    pub needs: Vec<Need>,
    /// Answers the path was given to questions that are not among the needs: about no source, or in a way that nothing here says. What it
    /// went on with that nobody has or does counts as one each.
    pub unexplained: u32,
    /// What the path did with an unknown as if it were the text at hand, unasked: other texts may never come here.
    pub assumed: Vec<&'static str>,
    /// The requests, by method and address, that the path was given a reply to which no server sent, the last first and so many at the most
    /// as `recorder::MADE_SAID`.
    pub made_up: Vec<String>,
    /// The function of the page whose call the path began with, where nothing in the page was seen to call it: its name and its place.
    pub uncalled: Option<String>,
}

/// The same record with other texts, one of which a comparison of the page asked for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Sighting {
    pub record: u32,
    /// Which source of the record, and what it held.
    pub held: Vec<(u32, String)>,
}
