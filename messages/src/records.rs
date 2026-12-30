//! What a renderer says of the requests that a page's paths make, as facts: the texts with the sources of their parts, and what
//! the path was asked. What a record is worth, and whether an attacker has a part in it, the host computes. No text spells an
//! unknown: a part that has none says so.

use crate::field::{choice, record};
use crate::{Bytes, Credentials, Field, List, Piece, Str, Wrong, visit, windows};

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
        /// What the page did on the visit, and when, in milliseconds since it began, by its own clock.
        Did { at: u32, did: visit::Did, } = 3,
        Finding { finding: Finding, } = 4,
        Text { text: Named, } = 5,
        Question { question: Question, } = 6,
        /// What may stand better in a hole of a record that was said before.
        Better { record: u32, hole: Hole, } = 7,
        /// What came of the `Compose` of this number.
        Composed { number: u32, end: Composed, } = 8,
        /// The request of a record that was said before, with a value in each part of it that an attacker chooses.
        Attacked { record: u32, run: Attacked, } = 9,
        /// The page asks for that of a record that was said before with nothing of an attacker's: by itself as it is opened, or as the person does
        /// something there.
        Unled { record: u32, by_person: bool, } = 10,
        /// A path posted a message to the document of another renderer.
        Proposes { of: windows::Proposed, } = 11,
    }
}

record! {
    /// A request of a record is to be made again by the page's own code.
    pub struct Compose {
        pub number: u32,
        pub record: u32,
        pub inputs: List<ComposeInput, 4096>,
        pub replies: List<Renewed, 256>,
        /// The time now, in milliseconds since 1970, and what the page draws its random numbers of.
        pub time: u64,
        pub seed: u64,
        /// The cookies that a script of the document may see now.
        pub cookies: List<Text, 4096>,
    }
}

record! {
    /// What a person sets for it.
    pub struct ComposeInput {
        /// The name of a source of the record.
        pub source: Text,
        /// The place in it, as `Place::path` has it. Without one the text is all that the source holds.
        pub path: Option<Text>,
        pub kind: Kind,
        pub text: Text,
    }
}

record! {
    /// What a server answers now to the request of another record, as far as a script of the document may read it.
    pub struct Renewed {
        pub record: u32,
        pub address: Text,
        pub status: u32,
        pub headers: List<visit::Header, 1024>,
        pub body: Bytes<LONGEST>,
    }
}

choice! {
    pub enum Composed {
        /// The request, and which of its runs are others than those of the record, by their numbers.
        Same { record: Record, changed: List<u32, { LONGEST / 5 }>, } = 1,
        /// The page asked for something else there.
        Other { record: Record, } = 2,
        /// The path ended, or was stopped, before it came there, and this is the question that it answered otherwise than that of the record did.
        Left { question: Option<u32>, } = 3,
        /// The same, though it answered alike. The record whose reply it waited for, if it did.
        Ended { needs: Option<u32>, } = 4,
        /// What the record was made of is not here, or the request is longer than a message lets it be.
        Gone = 5,
    }
}

impl Compose {
    /// The bytes that its parts carry.
    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.write(&mut bytes);
        bytes
    }

    pub fn of(bytes: &[u8]) -> Result<Compose, Wrong> {
        Piece::whole(bytes)
    }
}

impl Composed {
    fn record(&self) -> Option<&Record> {
        match self {
            Composed::Same { record, .. } | Composed::Other { record } => Some(record),
            _ => None,
        }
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
        /// The digest of what tells its request apart: two records of one page's origin that have the same are one.
        pub alike: u64,
        /// The record that this is another example of: the same request where a comparison of the page asked for another text of a source.
        pub example_of: Option<u32>,
        /// The number of its `Ask`, for one that was asked for.
        pub asked: Option<u32>,
        /// The page went there, as by a link, and no form of it did.
        pub is_page: bool,
        pub sources: List<SourceOf, 1024>,
        pub method: Runs,
        pub address: Runs,
        pub headers: List<HeaderOf, 4096>,
        pub body: Option<Content>,
        /// Those of its texts from no source that the page's code names: each stands as a constant in a function that was called.
        pub written: List<Text, 4096>,
        /// One for each run without a text.
        pub holes: List<Hole, { LONGEST / 5 }>,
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
        /// The origins of the documents whose solvers' paths said something that the path heard.
        pub heard_of: List<Str<1024>, 64>,
        /// The function of the page whose call the path began with, where nothing in the page was seen to call it.
        pub uncalled: Option<Text>,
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
        /// Of a reply, the record of the request that it is to, if that was said.
        pub reply_to: Option<u32>,
        pub offers: Option<Offers>,
    }
}

record! {
    /// What the control offers a person that they give the source in: the options of a select, or of the `datalist` of a field.
    pub struct Offers {
        pub options: List<Offer, 256>,
        /// Whether they can give it another value too, or there are more.
        pub is_free: bool,
    }
}

record! {
    pub struct Offer {
        pub value: Text,
        pub label: Text,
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
        /// The person gives it to the page, by typing or choosing.
        Person = 4,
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
        /// What has no structure that is read.
        Text { kind: Text, runs: Runs, } = 1,
        Json { kind: Text, nodes: List<Node, { LONGEST / 5 }>, } = 2,
        /// So many bytes that are no text.
        Bytes { length: u32, } = 3,
        /// Urlencoded or multipart, as the kind says.
        Form { kind: Text, entries: List<Entry, 4096>, } = 4,
        /// Messages of Protocol Buffers.
        Wire { kind: Text, form: Form, fields: List<Wired, { LONGEST / 5 }>, } = 5,
    }
}

choice! {
    /// How the bytes of a body hold messages of Protocol Buffers: they are one, or each has its length before it, or that in base64.
    #[derive(Copy)]
    pub enum Form {
        Protobuf = 1,
        Grpc = 2,
        GrpcText = 3,
    }
}

record! {
    /// A field of a message, or what stands around one. The first is the whole, and each container is followed by what it holds.
    pub struct Wired {
        /// How many containers hold it.
        pub depth: u32,
        pub tag: Tag,
        /// The member that the page read its value from, which the bytes do not say.
        pub name: Option<Text>,
        pub value: Holds,
    }
}

choice! {
    #[derive(Copy)]
    pub enum Tag {
        Whole = 1,
        /// Of a message with its length before it. The flags are a byte.
        Frame { flags: u32, } = 2,
        Field { number: u32, wire: Wire, } = 3,
    }
}

choice! {
    /// The wire types of Protocol Buffers.
    #[derive(Copy)]
    pub enum Wire {
        Varint = 1,
        I64 = 2,
        Len = 3,
        Group = 4,
        I32 = 5,
    }
}

choice! {
    pub enum Holds {
        /// With so many fields.
        Message { count: u32, } = 1,
        /// So many messages with their lengths.
        Frames { count: u32, } = 2,
        /// A number or a text.
        Leaf { kind: Kind, runs: Runs, } = 3,
        /// Each unit of the runs is a byte.
        Bytes { runs: Runs, } = 4,
    }
}

record! {
    /// A value of JSON. The first is the whole, and each container is followed by what it holds.
    pub struct Node {
        /// How many containers hold it.
        pub depth: u32,
        /// The name that it has in an object.
        pub name: Option<Runs>,
        pub value: Value,
    }
}

choice! {
    pub enum Value {
        /// With so many nodes right in it. Open: it has members of which not even the names are known, since whoever calls the function makes it.
        Object { count: u32, open: bool, } = 1,
        List { count: u32, } = 2,
        /// The units of a text without its quotes and escapes, or what spells another value. The kind is none for one that no path had.
        Leaf { kind: Option<Kind>, runs: Runs, } = 3,
    }
}

choice! {
    pub enum Kind {
        Text = 1,
        Number = 2,
        Truth = 3,
        Null = 4,
        /// A list or an object, of which the text is JSON.
        Json = 5,
    }
}

record! {
    /// An entry of a form, without the escapes of its text.
    pub struct Entry {
        pub name: Runs,
        pub value: Runs,
        /// The name of a file.
        pub file: Option<Runs>,
        /// Its own type, where it says one.
        pub kind: Option<Text>,
    }
}

record! {
    /// What may stand in the place of a run without a text, for who wants to send the request. It is no part of what the path did.
    pub struct Hole {
        /// The number of the run: see `Record::runs`.
        pub run: u32,
        /// What the text is there: of one inside of a text `Text`.
        pub kind: Kind,
        /// The name that the page's code has for it.
        pub called: Option<Text>,
        /// The page asked whether there is one, and leaves the parameter of the query out where there is none.
        pub optional: bool,
        pub text: Text,
        pub why: Why,
    }
}

choice! {
    /// Why a text stands for a value that no path had, the best first.
    pub enum Why {
        /// The same key had it in another request of the same thing, or in a reply about that: which.
        Elsewhere { said: Text, } = 1,
        /// The page compares the value with it, or takes it for one.
        Asked = 2,
        /// The page's code has it there by default: the function whose parameter that is.
        Page { said: Text, } = 3,
        /// Nobody's: a filler, by what the page does with the value, or by its key.
        Made = 4,
        /// It stands for an identifier that the server gives, which nobody has who asked it for none: it is named by its thing. The request that
        /// lists those, where the run knows one.
        Server { list: Option<Text>, } = 5,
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
        /// What a sandbox forbids the document that it ran in: the number of `csp::sandbox::Flags`.
        pub sandbox: u32,
    }
}

record! {
    /// What a page asked for where an attacker did this, and every other step was the page's own. Nobody was sent it.
    pub struct Attacked {
        /// One of them at least opens the page.
        pub steps: List<Step, 1024>,
        pub method: Text,
        pub address: Text,
        pub credentials: Credentials,
        /// Its body where that is a text, and how many bytes it has.
        pub body: Option<Text>,
        pub length: u64,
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
        /// the browser send. `is_opener`: the page that is opened asks whether it has an opener, so no link of a person's does.
        Open { address: Text, name: Option<Text>, referrer: Option<Text>, is_opener: bool, } = 1,
        /// The server answers a request for the address with this.
        Serve { method: Text, address: Text, body: Text, } = 2,
        /// The page posts to the one that it opened, once that stands, the value that this JSON text spells. `from`: the origin that it
        /// has to have.
        Post { data: Text, from: Text, } = 3,
        /// The person clicks the element that this selector names.
        Click { on: Text, } = 4,
        /// No pointer comes to that element: the person goes to it with Tab and presses the key, which clicks it.
        Press { on: Text, key: Key, } = 5,
        /// The person types this into the field that the selector names.
        Type { on: Text, text: Text, } = 6,
        /// They choose the option of this value in that select.
        Choose { on: Text, text: Text, } = 7,
    }
}

choice! {
    pub enum Key {
        Enter = 1,
        Space = 2,
    }
}

impl Record {
    /// Its runs by their numbers, those of all its `values`.
    pub fn runs(&self) -> Vec<&Run> {
        self.values().into_iter().flatten().collect()
    }

    /// Its texts, each by its runs: the method, the address, those of the headers, and of the body, a name before its value and that before a file's
    /// name.
    pub fn values(&self) -> Vec<&[Run]> {
        let headers = self.headers.iter().map(|of| &of.value[..]);
        let mut all: Vec<&[Run]> = [&self.method[..], &self.address[..]].into();
        all.extend(headers);
        match &self.body {
            Some(Content::Text { runs, .. }) => all.push(runs),
            Some(Content::Json { nodes, .. }) => {
                for node in nodes.iter() {
                    all.extend(node.name.iter().map(|name| &name[..]));
                    if let Value::Leaf { runs, .. } = &node.value {
                        all.push(runs);
                    }
                }
            }
            Some(Content::Form { entries, .. }) => {
                for of in entries.iter() {
                    all.extend([&of.name[..], &of.value[..]]);
                    all.extend(of.file.iter().map(|name| &name[..]));
                }
            }
            Some(Content::Wire { fields, .. }) => {
                for of in fields.iter() {
                    if let Holds::Leaf { runs, .. } | Holds::Bytes { runs } = &of.value {
                        all.push(runs);
                    }
                }
            }
            Some(Content::Bytes { .. }) | None => {}
        }
        all
    }
}

impl Content {
    /// Whether each container of JSON or of Protocol Buffers is followed by as many nodes as it says, each as deep as it stands: who reads the
    /// nodes goes by that.
    pub fn is_whole(&self) -> bool {
        let nodes = match self {
            Content::Json { nodes, .. } => nodes,
            Content::Wire { fields, .. } => return are_whole(fields),
            _ => return true,
        };
        // How many nodes are left of each container that is open, and whether they have names.
        let mut open: Vec<(u32, bool)> = Vec::new();
        for (i, node) in nodes.iter().enumerate() {
            let depth = open.len();
            let is_named = match open.last_mut() {
                None if i > 0 => return false,
                None => false,
                Some((left, is_object)) => {
                    *left -= 1;
                    *is_object
                }
            };
            if node.depth as usize != depth || node.name.is_some() != is_named {
                return false;
            }
            match node.value {
                Value::Object { count, .. } => open.push((count, true)),
                Value::List { count } => open.push((count, false)),
                Value::Leaf { .. } => {}
            }
            while let Some((0, _)) = open.last() {
                open.pop();
            }
        }
        open.is_empty() && !nodes.is_empty()
    }
}

/// The same of fields, each of which stands in what holds such: the whole around them, a frame in frames, and a field in a message.
fn are_whole(fields: &[Wired]) -> bool {
    // How many fields are left of each container that is open, and whether it has frames.
    let mut open: Vec<(u32, bool)> = Vec::new();
    for (i, of) in fields.iter().enumerate() {
        let depth = open.len();
        let is_right = match (open.last_mut(), of.tag) {
            (None, Tag::Whole) => i == 0,
            (Some((left, true)), Tag::Frame { flags }) => {
                *left -= 1;
                flags < 256
            }
            (Some((left, false)), Tag::Field { number, .. }) => {
                *left -= 1;
                // A tag has 32 bits, of which three are the wire type.
                (1..1 << 29).contains(&number)
            }
            _ => false,
        };
        if of.depth as usize != depth || !is_right {
            return false;
        }
        match of.value {
            Holds::Message { count } => open.push((count, false)),
            Holds::Frames { count } => open.push((count, true)),
            Holds::Leaf { .. } | Holds::Bytes { .. } => {}
        }
        while let Some((0, _)) = open.last() {
            open.pop();
        }
    }
    open.is_empty() && !fields.is_empty()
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
        if let Some(record) = self.record() {
            let texts = record.sources.iter().filter_map(|of| of.texts.as_ref());
            return texts.flat_map(|of| [&of.visit, &of.held]).collect();
        }
        match self {
            Long::Question { question } => {
                let of = question.of.iter().filter_map(|part| part.text.as_ref());
                of.chain(question.what.words()).collect()
            }
            _ => Vec::new(),
        }
    }

    /// The record that it states.
    pub fn record(&self) -> Option<&Record> {
        match self {
            Long::Record { record } => Some(record),
            Long::Composed { end, .. } => end.record(),
            _ => None,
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
            is_opener: true,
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
            sandbox: 9,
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
            example_of: Some(3),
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
                reply_to: Some(1),
                offers: Some(Offers {
                    options: List::new(vec![Offer {
                        value: text("admin"),
                        label: text("Administrator"),
                    }])
                    .unwrap(),
                    is_free: true,
                }),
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
            body: Some(Content::Json {
                kind: text("application/json"),
                nodes: List::new(vec![
                    Node {
                        depth: 0,
                        name: None,
                        value: Value::Object {
                            count: 1,
                            open: true,
                        },
                    },
                    Node {
                        depth: 1,
                        name: Some(runs(vec![run(Some("a"), Vec::new())])),
                        value: Value::Leaf {
                            kind: None,
                            runs: runs(vec![run(None, vec![place.clone()])]),
                        },
                    },
                ])
                .unwrap(),
            }),
            alike: 7,
            is_page: false,
            written: List::new(vec![text("PUT")]).unwrap(),
            holes: List::new(vec![Hole {
                run: 2,
                kind: Kind::Text,
                called: Some(text("id")),
                optional: false,
                text: text("7"),
                why: Why::Elsewhere {
                    said: text("POST /user"),
                },
            }])
            .unwrap(),
            at: None,
            needs: Some(2),
            given: 2,
            unexplained: 1,
            assumed: List::new(vec![Str::new("a key of a Map").unwrap()]).unwrap(),
            made_up: List::new(vec![text("GET https://a.test/api/me")]).unwrap(),
            heard_of: List::new(vec![Str::cut("https://b.test")]).unwrap(),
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
        let is_hole: Vec<bool> = record.runs().iter().map(|run| run.text.is_none()).collect();
        assert_eq!(is_hole, [false, false, false, true, false, true]);
        for long in [Long::Record { record }, Long::Question { question }] {
            let bytes = long.bytes().unwrap();
            assert_eq!(Long::of(&bytes), Ok(long));
            for cut in 0..bytes.len() {
                assert!(Long::of(&bytes[..cut]).is_err(), "{cut}");
            }
        }
    }
}
