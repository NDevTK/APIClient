//! The solver's records in the zone's terms.
//!
//! Residual: a record of which a list or a text is longer than a message's type lets it be is said as a gap, and not cut: the zone
//! reads a record as whole. It shows as a gap of that name where a page sends a body of more than two megabytes.

use crate::document::gap;
use crate::requests::credentials_mode;
use apiclient_messages::records::{
    About, At, Attacked, Behind, Bound, Class, CodePlace, ComposeInput, Composed, Content, Entry,
    Finding, Form, HeaderOf, Holds, Hole, Kept, Key, Kind, LONGEST, Left, Long, Named, Node, Offer,
    Offers, Place, Question, Record, Renewed, Run, Runs, SourceOf, Step, Tag, Text, TextsOf, Value,
    What, Why, Wire, Wired, Words,
};
use apiclient_messages::{
    Bytes, Document as Number, Field, List, Request, Str, ToHost, ToRenderer,
};
use renderer_base::Text as Units;
use renderer_page::source::Class as SourceClass;
use renderer_solver::record as solver;
use std::collections::HashMap;

/// Of how many units at the most a text is said again in each record, and how many are of a longer one.
const SHORT: usize = 256;
const BEGIN: usize = 64;

/// How many bytes of texts are said of a document. The zone keeps what is said, and ends a renderer that says more than it has room for: what
/// is left of that is for the records.
const TEXTS: usize = 64 << 20;

/// The texts that the records of a document name.
#[derive(Default)]
pub struct Texts {
    numbers: HashMap<Units, u32>,
    size: usize,
    /// Those of which the zone does not know yet.
    new: Vec<Long>,
}

impl Texts {
    /// The number of the text, unless it is too long to be said.
    fn number(&mut self, of: &Units) -> Option<u32> {
        if let Some(known) = self.numbers.get(of) {
            return Some(*known);
        }
        // The number and the length of it, and the kind of the message.
        const HEAD: usize = 9;
        let text = Text::new(of.to_string()).filter(|text| text.len() + HEAD <= LONGEST)?;
        if self.size + text.len() > TEXTS {
            return None;
        }
        self.size += text.len();
        let number = u32::try_from(self.numbers.len()).ok()?;
        self.numbers.insert(of.clone(), number);
        let text = Named { number, text };
        self.new.push(Long::Text { text });
        Some(number)
    }

    fn words(&mut self, of: &Units) -> Words {
        self.stretch(of, None)
    }

    /// `whole`: the text that it is a part of, where one is, and the unit that it begins at there.
    fn stretch(&mut self, of: &Units, whole: Option<(&Units, u32)>) -> Words {
        let is_short = of.len() <= SHORT;
        let begin = of.units().take(if is_short { SHORT } else { BEGIN });
        let begin: Vec<u16> = begin.collect();
        let behind = (!is_short).then(|| {
            let (text, at) = whole.unwrap_or((of, 0));
            let text = self.number(text)?;
            Some(Behind { text, at })
        });
        Words {
            begin: Text::cut(&String::from_utf16_lossy(&begin)),
            length: u32::try_from(of.len()).expect("a text has fewer units"),
            behind: behind.flatten(),
        }
    }

    /// The message that was just made, behind the texts that it names and that were not said yet.
    pub fn before(&mut self, long: Option<Long>) -> impl Iterator<Item = Option<Long>> + use<> {
        let new = std::mem::take(&mut self.new);
        new.into_iter().map(Some).chain([long])
    }
}

/// The messages that say it, or none where it is longer than it may be.
fn parts(document: Number, long: &Long) -> Option<Vec<ToHost>> {
    let bytes = long.bytes()?;
    let count = bytes.len().div_ceil(ToRenderer::BODY);
    let pieces = (1..).zip(bytes.chunks(ToRenderer::BODY));
    let part = |(i, bytes)| ToHost::Part {
        document,
        bytes: Bytes::new(bytes).expect("a chunk is no longer"),
        last: i == count,
    };
    Some(pieces.map(part).collect())
}

fn text(of: &str) -> Option<Text> {
    Str::new(of)
}

fn list<T: Field, const N: usize>(of: impl Iterator<Item = Option<T>>) -> Option<List<T, N>> {
    List::new(of.collect::<Option<Vec<T>>>()?)
}

/// `None` for what is none, and an outer `None` where it is too long.
#[expect(
    clippy::option_option,
    reason = "one says that there is none and one that it is too long"
)]
fn maybe<A, B>(of: Option<&A>, to: impl FnOnce(&A) -> Option<B>) -> Option<Option<B>> {
    match of {
        None => Some(None),
        Some(of) => to(of).map(Some),
    }
}

fn runs(of: &[solver::Run]) -> Option<Runs> {
    list(of.iter().map(|run| {
        Some(Run {
            text: maybe(run.text.as_ref(), |of| text(of))?,
            from: list(run.from.iter().map(place))?,
        })
    }))
}

fn place(of: &solver::Place) -> Option<Place> {
    Some(Place {
        source: of.source,
        from: of.from,
        to: of.to,
        kept: match of.kept {
            solver::Kept::Same => Kept::Same,
            solver::Kept::Decoded => Kept::Decoded,
            solver::Kept::Made => Kept::Made,
        },
        path: maybe(of.path.as_ref(), |of| text(of))?,
    })
}

fn kind_of(of: solver::Kind) -> Kind {
    match of {
        solver::Kind::Text => Kind::Text,
        solver::Kind::Number => Kind::Number,
        solver::Kind::Truth => Kind::Truth,
        solver::Kind::Null => Kind::Null,
        solver::Kind::Json => Kind::Json,
    }
}

fn hole(of: &solver::Hole) -> Option<Hole> {
    Some(Hole {
        run: of.run,
        kind: kind_of(of.kind),
        called: maybe(of.called.as_ref(), |of| text(of))?,
        optional: of.is_optional,
        text: text(&of.stands.text)?,
        why: match &of.stands.why {
            solver::Why::Elsewhere(said) => Why::Elsewhere { said: text(said)? },
            solver::Why::Asked => Why::Asked,
            solver::Why::Page(said) => Why::Page { said: text(said)? },
            solver::Why::Server(list) => Why::Server {
                list: maybe(list.as_ref(), |of| text(of))?,
            },
            solver::Why::Made => Why::Made,
        },
    })
}

pub fn better(of: &solver::Better) -> Option<Long> {
    let (record, hole) = (of.record, hole(&of.hole)?);
    Some(Long::Better { record, hole })
}

fn body(of: &solver::Body) -> Option<Content> {
    Some(match of {
        solver::Body::Text { kind, runs: of } => Content::Text {
            kind: text(kind)?,
            runs: runs(of)?,
        },
        solver::Body::Json { kind, nodes } => Content::Json {
            kind: text(kind)?,
            nodes: list(nodes.iter().map(|node| {
                Some(Node {
                    depth: node.depth,
                    name: maybe(node.name.as_ref(), |of| runs(of))?,
                    value: match &node.value {
                        solver::Value::Object { count, is_open } => Value::Object {
                            count: *count,
                            open: *is_open,
                        },
                        solver::Value::List(count) => Value::List { count: *count },
                        solver::Value::Leaf { kind, runs: of } => Value::Leaf {
                            kind: kind.map(kind_of),
                            runs: runs(of)?,
                        },
                    },
                })
            }))?,
        },
        solver::Body::Form { kind, entries } => Content::Form {
            kind: text(kind)?,
            entries: list(entries.iter().map(|of| {
                Some(Entry {
                    name: runs(&of.name)?,
                    value: runs(&of.value)?,
                    file: maybe(of.file.as_ref(), |of| runs(of))?,
                    kind: maybe(of.kind.as_ref(), |of| text(of))?,
                })
            }))?,
        },
        solver::Body::Bytes { length } => Content::Bytes {
            length: u32::try_from(*length).ok()?,
        },
        solver::Body::Wire { kind, form, fields } => Content::Wire {
            kind: text(kind)?,
            form: match form {
                solver::Form::Protobuf => Form::Protobuf,
                solver::Form::Grpc => Form::Grpc,
                solver::Form::GrpcText => Form::GrpcText,
            },
            fields: list(fields.iter().map(field))?,
        },
    })
}

fn field(of: &solver::Field) -> Option<Wired> {
    Some(Wired {
        depth: of.depth,
        tag: match of.tag {
            solver::Tag::Whole => Tag::Whole,
            solver::Tag::Frame { flags } => Tag::Frame {
                flags: flags.into(),
            },
            solver::Tag::Field { number, wire } => Tag::Field {
                number,
                wire: match wire {
                    solver::Wire::Varint => Wire::Varint,
                    solver::Wire::I64 => Wire::I64,
                    solver::Wire::Len => Wire::Len,
                    solver::Wire::Group => Wire::Group,
                    solver::Wire::I32 => Wire::I32,
                },
            },
        },
        name: maybe(of.name.as_ref(), |of| text(of))?,
        value: match &of.value {
            solver::Wired::Message(count) => Holds::Message { count: *count },
            solver::Wired::Frames(count) => Holds::Frames { count: *count },
            solver::Wired::Leaf { kind, runs: of } => Holds::Leaf {
                kind: kind_of(*kind),
                runs: runs(of)?,
            },
            solver::Wired::Bytes(of) => Holds::Bytes { runs: runs(of)? },
        },
    })
}

pub fn question(of: &solver::Question, texts: &mut Texts) -> Option<Long> {
    let about = of.of.iter().map(|run| {
        // The units of one source as they stand there are a part of its text.
        let whole = match &run.from[..] {
            [one] if one.kept == solver::Kept::Same => {
                let (_, held) = &of.sources[one.source as usize];
                held.as_ref().map(|held| (held, one.from))
            }
            _ => None,
        };
        Some(About {
            text: run.text.as_ref().map(|of| texts.stretch(of, whole)),
            from: list(run.from.iter().map(place))?,
        })
    });
    let question = Question {
        number: of.number,
        before: of.before,
        sources: list(of.sources.iter().map(|(name, _)| text(name)))?,
        of: list(about)?,
        what: match &of.what {
            solver::What::Equals(of) => What::Equals {
                text: texts.words(of),
            },
            solver::What::Has { text: of, at } => What::Has {
                text: texts.words(of),
                at: match at {
                    solver::At::Somewhere => At::Somewhere,
                    solver::At::Start => At::Start,
                    solver::At::End => At::End,
                },
            },
            solver::What::Length { least, most } => What::Length {
                least: *least,
                most: *most,
            },
            solver::What::Number {
                least,
                most,
                with_least,
                with_most,
            } => What::Number {
                least: (*least).into(),
                most: (*most).into(),
                with_least: *with_least,
                with_most: *with_most,
            },
            solver::What::Matches { pattern, flags } => What::Matches {
                pattern: texts.words(pattern),
                flags: Str::new(flags)?,
            },
            solver::What::Json => What::Json,
            solver::What::Other(of) => What::Other { text: text(of)? },
        },
        yes: of.yes,
        given: of.given,
    };
    Some(Long::Question { question })
}

/// The messages that say something in parts, and a gap where it is longer than it may be.
pub fn said(document: Number, long: Option<Long>) -> Vec<ToHost> {
    let parts = long.and_then(|long| parts(document, &long));
    parts.unwrap_or_else(|| {
        vec![gap("a record, or an act of the page, that no message holds").of(document)]
    })
}

/// `asked`: the number that the zone has for the record's `Ask`.
pub fn record(of: &solver::Record, asked: Option<Request>, texts: &mut Texts) -> Option<Long> {
    let record = told(of, asked, texts)?;
    Some(Long::Record { record })
}

/// What came of a request that was made again.
pub fn composed(number: u32, of: &renderer_solver::Composed, texts: &mut Texts) -> Option<Long> {
    use renderer_solver::Composed as Of;
    let end = match of {
        Of::Same { record, changed } => told(record, None, texts).and_then(|record| {
            let changed = List::new(changed.clone())?;
            Some(Composed::Same { record, changed })
        }),
        Of::Other { record } => told(record, None, texts).map(|record| Composed::Other { record }),
        Of::Left { question } => Some(Composed::Left {
            question: *question,
        }),
        Of::Ended { needs } => Some(Composed::Ended { needs: *needs }),
        Of::Gone => Some(Composed::Gone),
    };
    let end = end.unwrap_or(Composed::Gone);
    Some(Long::Composed { number, end })
}

/// What a server answers now, in the solver's terms.
pub fn renewed(of: &Renewed) -> renderer_solver::Renewed {
    let headers = of.headers.iter();
    renderer_solver::Renewed {
        record: of.record,
        reply: renderer_solver::Reply {
            url: of.address.to_string(),
            status: u16::try_from(of.status).expect("the zone has a status of three digits"),
            headers: headers
                .map(|of| (of.name.to_string(), of.value.to_string()))
                .collect(),
            body: of.body[..].into(),
            ..renderer_solver::Reply::default()
        },
    }
}

/// What a person set, in the solver's terms.
pub fn set(of: &ComposeInput) -> renderer_solver::ComposeInput {
    let kind = match of.kind {
        Kind::Text => solver::Kind::Text,
        Kind::Number => solver::Kind::Number,
        Kind::Truth => solver::Kind::Truth,
        Kind::Null => solver::Kind::Null,
        Kind::Json => solver::Kind::Json,
    };
    let path = of.path.as_ref();
    renderer_solver::ComposeInput {
        source: of.source.to_string(),
        path: path.map(|path| (path.to_string(), kind)),
        text: of.text.to_string(),
    }
}

fn told(of: &solver::Record, asked: Option<Request>, texts: &mut Texts) -> Option<Record> {
    let record = Record {
        number: of.number,
        example_of: of.example_of,
        asked: asked.map(|request| request.0),
        sources: list(of.sources.iter().map(|of| {
            Some(SourceOf {
                name: text(&of.name)?,
                class: match of.class {
                    SourceClass::Attacker => Class::Attacker,
                    SourceClass::Address => Class::Address,
                    SourceClass::Other => Class::Other,
                    SourceClass::Person => Class::Person,
                },
                is_visits: of.is_visits,
                texts: of.texts.as_ref().map(|(visit, held)| TextsOf {
                    visit: texts.words(visit),
                    held: texts.words(held),
                }),
                bound: match of.bound {
                    solver::Bound::Nothing => Bound::Nothing,
                    solver::Bound::Something => Bound::Something,
                    solver::Bound::Exact => Bound::Exact,
                },
                reply_to: of.reply_to,
                offers: maybe(of.offers.as_ref(), |of| {
                    let options = of.options.iter().map(|(value, label)| {
                        Some(Offer {
                            value: text(value)?,
                            label: text(label)?,
                        })
                    });
                    Some(Offers {
                        options: list(options)?,
                        is_free: of.is_free,
                    })
                })?,
            })
        }))?,
        method: runs(&of.method)?,
        address: runs(&of.address)?,
        headers: list(of.headers.iter().map(|(name, value)| {
            Some(HeaderOf {
                name: text(name)?,
                value: runs(value)?,
            })
        }))?,
        body: maybe(of.body.as_ref(), body)?,
        alike: of.alike,
        is_page: of.is_page,
        written: list(of.written.iter().map(|of| text(of)))?,
        holes: list(of.holes.iter().map(hole))?,
        at: maybe(of.at.as_ref(), |at| {
            Some(CodePlace {
                script: text(&at.script)?,
                offset: at.offset,
            })
        })?,
        needs: of.needs,
        given: of.given,
        unexplained: of.unexplained,
        assumed: list(of.assumed.iter().map(|of| Str::new(*of)))?,
        made_up: list(of.made_up.iter().map(|of| text(of)))?,
        heard_of: list(of.heard_of.iter().map(|of| Str::new(of.clone())))?,
        uncalled: maybe(of.uncalled.as_ref(), |of| text(of))?,
    };
    debug_assert!(
        {
            let runs = record.runs().into_iter().zip(0..);
            let holes = runs.filter(|(run, _)| run.text.is_none());
            holes
                .map(|(_, i)| i)
                .eq(record.holes.iter().map(|of| of.run))
        },
        "something stands for each run of a record without a text, by the number that both sides count"
    );
    Some(record)
}

fn step(of: &renderer_solver::Step) -> Option<Step> {
    Some(match of {
        renderer_solver::Step::Open {
            address,
            name,
            referrer,
            is_opener,
        } => Step::Open {
            address: text(address)?,
            name: maybe(name.as_ref(), |of| text(of))?,
            referrer: maybe(referrer.as_ref(), |of| text(of))?,
            is_opener: *is_opener,
        },
        renderer_solver::Step::Serve {
            method,
            address,
            body,
        } => Step::Serve {
            method: text(method)?,
            address: text(address)?,
            body: text(body)?,
        },
        renderer_solver::Step::Post { data, from } => Step::Post {
            data: text(data)?,
            from: text(from)?,
        },
        renderer_solver::Step::Click { on } => Step::Click { on: text(on)? },
        renderer_solver::Step::Type { on, text: typed } => Step::Type {
            on: text(on)?,
            text: text(typed)?,
        },
        renderer_solver::Step::Choose { on, text: value } => Step::Choose {
            on: text(on)?,
            text: text(value)?,
        },
        renderer_solver::Step::Press { on, key } => Step::Press {
            on: text(on)?,
            key: match key {
                renderer_solver::Key::Enter => Key::Enter,
                renderer_solver::Key::Space => Key::Space,
            },
        },
    })
}

pub fn finding(of: &renderer_solver::Finding) -> Option<Long> {
    let finding = Finding {
        sink: Str::new(of.sink.name())?,
        sources: list(of.set.iter().map(|(source, _)| text(source)))?,
        steps: list(of.steps.iter().map(step))?,
        request: maybe(of.request.as_ref(), |sent| {
            Some(Left {
                method: text(&sent.method)?,
                address: text(&sent.address)?,
                credentials: credentials_mode(sent.credentials),
            })
        })?,
        not_asked: of.not_asked,
        sandbox: of.sandbox.into(),
    };
    Some(Long::Finding { finding })
}

pub fn attacked(of: &renderer_solver::Attacked) -> Option<Long> {
    let sent = &of.sent;
    let body = sent.body.as_deref().unwrap_or_default();
    let run = Attacked {
        steps: list(of.steps.iter().map(step))?,
        method: text(&sent.method)?,
        address: text(&sent.address)?,
        credentials: credentials_mode(sent.credentials),
        body: std::str::from_utf8(body).ok().and_then(text),
        length: body.len() as u64,
    };
    Some(Long::Attacked {
        record: of.record,
        run,
    })
}
