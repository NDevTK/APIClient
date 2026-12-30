//! What the solver says of a request that some path made: the API's side of an analysis. Nothing here says what a request is worth
//! or whose it is: who reads a record finds that from what it states.

use renderer_base::{Text, json};
use renderer_page::Offers;
use renderer_page::source::Class;
use std::collections::BTreeSet;
use url::form;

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
pub struct Run<T = String> {
    /// `None` where the path has none, or one that only the solver built, for the page's own reads: a request with such a run is
    /// never sent, and nobody is shown a value that neither the visit nor the page gave.
    pub text: Option<T>,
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
    /// The two texts, the visit's first. `None` for a reply that was made up where the record names only values in it: the rest is nobody's.
    pub texts: Option<(Text, Text)>,
    pub bound: Bound,
    /// Of a reply, the record of the request that it is to, if that was said.
    pub reply_to: Option<u32>,
    /// Of what a person gives a control, what that offers.
    pub offers: Option<Offers>,
}

/// What the path was asked of a source.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Bound {
    Nothing,
    Something,
    /// Whether it is one text, which it is.
    Exact,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Body {
    /// What has no structure that is read.
    Text {
        kind: String,
        runs: Runs,
    },
    Json {
        kind: String,
        nodes: Vec<Node>,
    },
    /// URL §5 application/x-www-form-urlencoded, or HTML §4.10.22.7 Multipart form data, as the kind says.
    Form {
        kind: String,
        entries: Vec<Entry>,
    },
    /// So many bytes that are no text.
    Bytes {
        length: u64,
    },
    Wire {
        kind: String,
        form: Form,
        fields: Vec<Field>,
    },
}

/// How the bytes of a body hold messages of Protocol Buffers.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Form {
    /// They are one.
    Protobuf,
    /// Each has its length before it, as gRPC sends them.
    Grpc,
    /// The same in base64.
    GrpcText,
}

/// A field of a message, or what stands around one. The first is the whole, and each container is followed by what it holds.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Field {
    /// How many containers hold it.
    pub depth: u32,
    pub tag: Tag,
    /// The member that the page read its value from, which the bytes do not say.
    pub name: Option<String>,
    pub value: Wired,
}

impl Field {
    pub fn new(depth: u32, tag: Tag, value: Wired) -> Field {
        Field {
            depth,
            tag,
            name: None,
            value,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tag {
    Whole,
    /// Of a message with its length before it.
    Frame {
        flags: u8,
    },
    Field {
        number: u32,
        wire: Wire,
    },
}

/// "Message Structure": the wire types.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Wire {
    Varint,
    I64,
    Len,
    Group,
    I32,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Wired {
    /// With so many fields.
    Message(u32),
    /// So many messages with their lengths.
    Frames(u32),
    /// A number or a text.
    Leaf { kind: Kind, runs: Runs },
    /// Each unit of the runs is a byte.
    Bytes(Runs),
}

/// A value of JSON. The first is the whole, and each container is followed by what it holds.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Node {
    /// How many containers hold it.
    pub depth: u32,
    /// The name that it has in an object.
    pub name: Option<Runs>,
    pub value: Value,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Value {
    Object {
        /// How many nodes are right in it.
        count: u32,
        /// Whether it has members of which not even the names are known: whoever calls the function makes it.
        is_open: bool,
    },
    /// With so many nodes.
    List(u32),
    /// The units of a text without its quotes and escapes, or what spells another value.
    Leaf {
        /// `None` for one that no path had.
        kind: Option<Kind>,
        runs: Runs,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Text,
    Number,
    Truth,
    Null,
    /// A list or an object, of which the text is JSON.
    Json,
}

/// An entry of a form, without the escapes of its text.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Entry {
    pub name: Runs,
    pub value: Runs,
    /// The name of a file.
    pub file: Option<Runs>,
    /// Its own type, where it says one.
    pub kind: Option<String>,
}

/// Why a text stands for a value that no path had, the best first.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Why {
    /// The same key had it in another request of the same thing, or in a reply about that: which.
    Elsewhere(String),
    /// The page compares the value with it, or takes it for one.
    Asked,
    /// The page's code has it there by default: the function whose parameter that is.
    Page(String),
    /// It stands for an identifier that the server gives, which nobody has who asked it for none: it is named by its thing. The request that lists
    /// those, where the run knows one.
    Server(Option<String>),
    /// Nobody's: a filler, by what the page does with the value, or by its key.
    Made,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Stands {
    pub text: String,
    pub why: Why,
}

/// What may stand in the place of a run without a text, for who wants to send the request. It is no part of what the path did.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Hole {
    /// The number of the run in [`Record::runs`].
    pub run: u32,
    /// What the text is there: of one inside of a text `Text`.
    pub kind: Kind,
    /// The name that the page's code has for it.
    pub called: Option<String>,
    /// The page asked whether there is one, and leaves the parameter of the query out where there is none: so may who sends it.
    pub is_optional: bool,
    pub stands: Stands,
}

/// Where in the page's code something stands.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct CodePlace {
    /// The script's address, or the document's for one that stands in it.
    pub script: String,
    /// The unit of its text.
    pub offset: u32,
}

/// What paths were asked of sources, and answered. It is said once for all paths that came to it behind the same ones, which are many: a record
/// names its last, and what a record costs does not go by how long its path is.
#[derive(Clone, PartialEq, Debug)]
pub struct Question {
    /// Its number in the document.
    pub number: u32,
    /// The one before it on these paths, which was said before it.
    pub before: Option<u32>,
    /// Those that `of` names, each with what it holds unless that is nobody's.
    pub sources: Vec<(String, Option<Text>)>,
    /// The text that it is about. Units in it that were made of a source's, as a number is, look like the page's own.
    pub of: Vec<Run<Text>>,
    pub what: What,
    pub yes: bool,
    /// The path was told the answer, which the text it held does not have.
    pub given: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub enum What {
    Equals(Text),
    Has {
        text: Text,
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
        pattern: Text,
        flags: String,
    },
    Json,
    /// A question in words.
    Other(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum At {
    Somewhere,
    Start,
    End,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Record {
    /// Its number in the document.
    pub number: u32,
    /// The digest of what tells its request apart, the same in every run of the page: see `alike.rs`.
    pub alike: u64,
    /// The record that this is another example of: the same request where a comparison of the page asked for another text of a source.
    pub example_of: Option<u32>,
    /// The request that was asked for, where the solver asked for one.
    pub asked: Option<u32>,
    /// The page went there, as by a link, and no form of it did. Or it asks for what one of its links leads to in a form that is no data, as a framework
    /// does that shows its next page itself.
    pub is_page: bool,
    pub sources: Vec<Source>,
    pub method: Runs,
    pub address: Runs,
    pub headers: Vec<(String, Runs)>,
    pub body: Option<Body>,
    /// Those of its texts from no source that the page's code names: each stands as a constant in a function that was called. What is put together
    /// on the path, as a time or a signature, is none.
    pub written: Vec<String>,
    /// One for each run without a text.
    pub holes: Vec<Hole>,
    pub at: Option<CodePlace>,
    /// The last question that led the path here.
    pub needs: Option<u32>,
    /// How many answers the path was given that its texts do not have.
    pub given: u32,
    /// Those of them to what is no question here: about no source, or in a way that nothing here says. What it
    /// went on with that nobody has or does counts as one each.
    pub unexplained: u32,
    /// What the path did with an unknown as if it were the text at hand, unasked: other texts may never come here.
    pub assumed: Vec<&'static str>,
    /// The requests, by method and address, that the path was given a reply to which no server sent, the last first and so many at the most
    /// as `recorder::MADE_SAID`.
    pub made_up: Vec<String>,
    /// The origins of the documents whose solvers' paths said something that the path heard: each has to be there for it, and to be where it said that.
    pub heard_of: Vec<String>,
    /// The function of the page whose call the path began with, where nothing in the page was seen to call it: its name and its place.
    pub uncalled: Option<String>,
}

impl Record {
    /// The values in it that no source has a part in, those of its query as they are read there, and that the page's code has as a constant, or that
    /// stand in one.
    pub(crate) fn written_values(
        &self,
        is_written: impl Fn(&str) -> bool,
        is_pair: impl Fn(&str) -> bool,
    ) -> BTreeSet<String> {
        let own = |run: &Run| run.text.clone().filter(|_| run.from.is_empty());
        let query = self.address.iter().filter_map(own).flat_map(|text| {
            // A part without a `?` may stand in the query all the same: its pieces are texts of the page's too.
            let text = text.rsplit('?').next().unwrap_or_default();
            let text = text.split('#').next().unwrap_or_default();
            let of = |pair: &str| {
                let (_, value) = form::parsed(pair).next()?;
                (is_pair(pair) || is_written(&value)).then_some(value)
            };
            text.split('&').filter_map(of).collect::<Vec<_>>()
        });
        let skipped = self.method.len() + self.address.len();
        let others = self.each().skip(skipped).filter_map(|(run, _)| own(run));
        query
            .chain(others.filter(|text| is_written(text)))
            .collect()
    }

    /// Its runs by their numbers: the method's, the address's, those of the headers, and of the body, a name's before its value's and that before
    /// a file's name.
    pub fn runs(&self) -> Vec<&Run> {
        self.each().map(|(run, _)| run).collect()
    }

    /// Of each run whether it is a whole value of JSON that no path had, so that it may be of any kind.
    pub(crate) fn are_bare(&self) -> Vec<bool> {
        self.each().map(|(_, is_bare)| is_bare).collect()
    }

    fn each(&self) -> impl Iterator<Item = (&Run, bool)> {
        let headers = self.headers.iter().flat_map(|(_, runs)| runs);
        let texts = self.method.iter().chain(&self.address).chain(headers);
        let body: Vec<(&Run, bool)> = match &self.body {
            Some(Body::Text { runs, .. }) => runs.iter().map(|run| (run, false)).collect(),
            Some(Body::Json { nodes, .. }) => {
                let of = nodes.iter().flat_map(|node| {
                    let (value, is_bare) = match &node.value {
                        Value::Leaf { kind, runs } => (&runs[..], kind.is_none()),
                        Value::Object { .. } | Value::List(_) => (&[][..], false),
                    };
                    let name = node.name.iter().flatten().map(|run| (run, false));
                    name.chain(value.iter().map(move |run| (run, is_bare)))
                });
                of.collect()
            }
            Some(Body::Form { entries, .. }) => {
                let of = entries.iter().flat_map(|of| {
                    let file = of.file.iter().flatten();
                    of.name.iter().chain(&of.value).chain(file)
                });
                of.map(|run| (run, false)).collect()
            }
            Some(Body::Wire { fields, .. }) => {
                let of = fields.iter().flat_map(|field| match &field.value {
                    Wired::Leaf { runs, .. } | Wired::Bytes(runs) => &runs[..],
                    Wired::Message(_) | Wired::Frames(_) => &[],
                });
                of.map(|run| (run, false)).collect()
            }
            Some(Body::Bytes { .. }) | None => Vec::new(),
        };
        texts.map(|run| (run, false)).chain(body)
    }
}

/// A better text for one of its holes, which came after the record.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Better {
    pub record: u32,
    pub hole: Hole,
}

fn quoted(text: &str) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    String::from_utf16_lossy(&json::quoted(&units))
}

/// The text of a value of JSON and what it holds, each run as `spelled` has it: `None` where that has none.
pub fn json(nodes: &[Node], spelled: &mut impl FnMut(&Run) -> Option<String>) -> Option<String> {
    let mut out = String::new();
    // Of each container that is open, what ends it, how many nodes are left, and whether one was written.
    let mut open: Vec<(char, u32, bool)> = Vec::new();
    let mut whole = |runs: &Runs| runs.iter().map(&mut *spelled).collect::<Option<String>>();
    for node in nodes {
        if let Some((_, left, is_behind)) = open.last_mut() {
            if std::mem::replace(is_behind, true) {
                out.push(',');
            }
            *left -= 1;
        }
        if let Some(name) = node.name.as_ref().filter(|_| !open.is_empty()) {
            out += &quoted(&whole(name)?);
            out.push(':');
        }
        match &node.value {
            Value::Object { count, .. } => {
                out.push('{');
                open.push(('}', *count, false));
            }
            Value::List(count) => {
                out.push('[');
                open.push((']', *count, false));
            }
            Value::Leaf { kind, runs } => {
                let text = whole(runs)?;
                out += &match kind {
                    Some(Kind::Text) => quoted(&text),
                    _ => text,
                };
            }
        }
        while let Some((end, 0, _)) = open.last() {
            out.push(*end);
            open.pop();
        }
    }
    Some(out)
}
