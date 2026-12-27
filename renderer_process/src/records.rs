//! The solver's records in the zone's terms.
//!
//! Residual: a record of which a list or a text is longer than a message's type lets it be is said as a gap, and not cut: the zone
//! reads a record as whole. It shows as a gap of that name where a page sends a body of more than two megabytes.

use crate::document::gap;
use crate::requests::credentials_mode;
use apiclient_messages::records::{
    At, Class, CodePlace, Content, Finding, HeaderOf, Held, Kept, Key, Left, Long, Need, PartOf,
    Place, Record, Run, Runs, Sighting, SourceOf, Step, Text, TextsOf, What,
};
use apiclient_messages::{
    Bytes, Document as Number, Field, List, Request, Str, ToHost, ToRenderer,
};
use renderer_page::source::Class as SourceClass;
use renderer_solver::record as solver;

/// How many of the questions a path was asked go with a record: the last.
const NEEDS: usize = 1024;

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

fn body(of: &solver::Body) -> Option<Content> {
    Some(match of {
        solver::Body::Text { kind, runs: of } => Content::Text {
            kind: text(kind)?,
            runs: runs(of)?,
        },
        solver::Body::Parts(parts) => Content::Parts {
            parts: list(parts.iter().map(|part| {
                Some(PartOf {
                    name: runs(&part.name)?,
                    file: maybe(part.file.as_ref(), |of| runs(of))?,
                    value: runs(&part.value)?,
                })
            }))?,
        },
        solver::Body::Bytes { length } => Content::Bytes {
            length: u32::try_from(*length).ok()?,
        },
    })
}

fn need(of: &solver::Need) -> Option<Need> {
    Some(Need {
        of: runs(&of.of)?,
        what: match &of.what {
            solver::What::Equals(of) => What::Equals { text: text(of)? },
            solver::What::Has { text: of, at } => What::Has {
                text: text(of)?,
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
                pattern: text(pattern)?,
                flags: Str::new(flags)?,
            },
            solver::What::Json => What::Json,
            solver::What::Other(of) => What::Other { text: text(of)? },
        },
        yes: of.yes,
        given: of.given,
    })
}

/// The messages that say something in parts, and a gap where it is longer than it may be.
pub fn said(document: Number, long: Option<Long>) -> Vec<ToHost> {
    let parts = long.and_then(|long| parts(document, &long));
    parts.unwrap_or_else(|| {
        vec![gap("a record, or an act of the page, that no message holds").of(document)]
    })
}

/// `asked`: the number that the zone has for the record's `Ask`.
pub fn record(of: &solver::Record, asked: Option<Request>) -> Option<Long> {
    let cut = of.needs.len().saturating_sub(NEEDS);
    let record = Record {
        number: of.number,
        asked: asked.map(|request| request.0),
        sources: list(of.sources.iter().map(|of| {
            Some(SourceOf {
                name: text(&of.name)?,
                class: match of.class {
                    SourceClass::Attacker => Class::Attacker,
                    SourceClass::Address => Class::Address,
                    SourceClass::Other => Class::Other,
                },
                is_visits: of.is_visits,
                texts: match &of.texts {
                    None => None,
                    Some((visit, held)) => Some(TextsOf {
                        visit: text(visit)?,
                        held: text(held)?,
                    }),
                },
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
        at: maybe(of.at.as_ref(), |at| {
            Some(CodePlace {
                script: text(&at.script)?,
                offset: at.offset,
            })
        })?,
        needs: list(of.needs[cut..].iter().map(need))?,
        cut: u32::try_from(cut).ok()?,
        unexplained: of.unexplained,
        assumed: list(of.assumed.iter().map(|of| Str::new(*of)))?,
        made_up: list(of.made_up.iter().map(|of| text(of)))?,
        uncalled: maybe(of.uncalled.as_ref(), |of| text(of))?,
    };
    Some(Long::Record { record })
}

pub fn sighting(of: &solver::Sighting) -> Option<Long> {
    let sighting = Sighting {
        record: of.record,
        held: list(of.held.iter().map(|(source, of)| {
            Some(Held {
                source: *source,
                text: text(of)?,
            })
        }))?,
    };
    Some(Long::Sighting { sighting })
}

pub fn finding(of: &renderer_solver::Finding) -> Option<Long> {
    let step = |of: &renderer_solver::Step| {
        Some(match of {
            renderer_solver::Step::Open {
                address,
                name,
                referrer,
            } => Step::Open {
                address: text(address)?,
                name: maybe(name.as_ref(), |of| text(of))?,
                referrer: maybe(referrer.as_ref(), |of| text(of))?,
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
            renderer_solver::Step::Press { on, key } => Step::Press {
                on: text(on)?,
                key: match key {
                    renderer_solver::Key::Enter => Key::Enter,
                    renderer_solver::Key::Space => Key::Space,
                },
            },
        })
    };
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
        policies: list(of.policies.iter().map(|of| text(of)))?,
    };
    Some(Long::Finding { finding })
}
