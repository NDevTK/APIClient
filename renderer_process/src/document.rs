//! A document that the zone sent, and what the solver says of it in the zone's terms.

use apiclient_messages::{
    Document as Number, Finding, List, Sink, Source, Step, Str, ToHost, Waits,
};
use renderer_html::Decoder;
use renderer_js::store::Store;
use renderer_solver::Explorer;
use std::collections::HashSet;

enum State<'s> {
    /// Its bytes come, as the text that they are so far.
    Loading {
        decoder: Decoder,
        markup: String,
    },
    Solving(Box<Explorer<'s>>),
}

pub struct Document<'s> {
    /// What the sources of the page hold on the visit, by their names in the renderer (renderer/page/src/source.rs).
    sources: Vec<(&'static str, String)>,
    /// It rests once this is done.
    pub work: u32,
    state: State<'s>,
    /// How many of the solver's findings were said.
    said: usize,
    gaps: HashSet<&'static str>,
    threw: HashSet<Str<256>>,
}

/// What is said of a document, before its number.
pub enum Said {
    Found(Finding),
    Gap(Str<256>),
    Threw(Str<256>),
    Resting(Waits),
}

impl Said {
    pub fn of(self, document: Number) -> ToHost {
        match self {
            Said::Found(finding) => ToHost::Found { document, finding },
            Said::Gap(what) => ToHost::Gap { document, what },
            Said::Threw(what) => ToHost::Threw { document, what },
            Said::Resting(waits) => ToHost::Resting { document, waits },
        }
    }
}

/// HTML §7.2.4: what the getters of a Location answer for this address, which the zone gives as URL §4.5 "URL serializing" writes it:
/// a scheme, `//` and a host where it has one, a path, a query and a fragment.
fn location(address: &str) -> [(&'static str, &str); 9] {
    // One that is there and empty is answered as one that is not.
    let told = |part: &'_ str| part.len() > 1;
    let (rest, hash) = address.split_at(address.find('#').unwrap_or(address.len()));
    let (rest, search) = rest.split_at(rest.find('?').unwrap_or(rest.len()));
    let (protocol, rest) = rest.split_at(rest.find(':').map_or(0, |at| at + 1));
    let (host, path) = match rest.strip_prefix("//") {
        Some(rest) => rest.split_at(rest.find('/').unwrap_or(rest.len())),
        None => ("", rest),
    };
    let host = host.rsplit('@').next().expect("one part at least");
    // The colon of a port stands behind the bracket of an IPv6 address.
    let port = host.rfind(':').filter(|at| host[*at..].find(']').is_none());
    let (hostname, port) = host.split_at(port.unwrap_or(host.len()));
    let is_tuple = matches!(protocol, "http:" | "https:" | "ws:" | "wss:" | "ftp:");
    let origin = &address[..protocol.len() + 2 * usize::from(is_tuple) + host.len()];
    [
        ("location.href", address),
        ("location.protocol", protocol),
        ("location.host", host),
        ("location.hostname", hostname),
        ("location.port", port.strip_prefix(':').unwrap_or(port)),
        ("location.pathname", path),
        ("location.search", if told(search) { search } else { "" }),
        ("location.hash", if told(hash) { hash } else { "" }),
        ("location.origin", if is_tuple { origin } else { "null" }),
    ]
}

impl<'s> Document<'s> {
    pub fn new(address: &str, name: &str, work: u32) -> Document<'s> {
        let sources = location(address).into_iter();
        let sources = sources.chain([("window.name", name)]);
        Document {
            sources: sources
                .map(|(name, text)| (name, text.to_owned()))
                .collect(),
            work,
            state: State::Loading {
                decoder: Decoder::default(),
                markup: String::new(),
            },
            said: 0,
            gaps: HashSet::new(),
            threw: HashSet::new(),
        }
    }

    /// Takes the next bytes, and begins once they are the last.
    ///
    /// Residual: every document is read as UTF-8. HTML §13.2.3.2 "Determining the character encoding" comes with a decoder for
    /// each encoding; until then a page in another shows U+FFFD where its letters are beyond ASCII.
    pub fn body(&mut self, store: &'s Store, bytes: &[u8], last: bool) {
        let State::Loading { decoder, markup } = &mut self.state else {
            panic!("bytes came behind the last of a document");
        };
        for text in decoder.decode(bytes, last) {
            markup.push_str(&text.to_string());
        }
        if last {
            let sources: Vec<_> = self
                .sources
                .iter()
                .map(|(name, text)| (*name, &text[..]))
                .collect();
            let explorer = Explorer::new(store, markup, &sources);
            self.state = State::Solving(Box::new(explorer));
        }
    }

    /// Goes on for as much work and says what came of it. Whether it goes on behind that: where not, that was said last.
    pub fn turn(&mut self, quantum: u32, say: &mut dyn FnMut(Said)) -> bool {
        let State::Solving(explorer) = &mut self.state else {
            panic!("a document runs before all of its bytes came");
        };
        let waits = explorer.turn(quantum);
        for finding in &explorer.findings[self.said..] {
            say(said(finding));
        }
        self.said = explorer.findings.len();
        for end in explorer.ended.drain(..) {
            if let Some(what) = end.gap.filter(|what| self.gaps.insert(what)) {
                say(gap(what));
            }
        }
        for what in explorer.threw() {
            let what = Str::cut(&what);
            if self.threw.insert(what.clone()) {
                say(Said::Threw(what));
            }
        }
        self.work = self.work.saturating_sub(quantum);
        let waits = match waits {
            renderer_solver::Waits::New => Waits::Paths,
            renderer_solver::Waits::Again(tried) => Waits::Searches {
                tried: u32::try_from(tried).expect("texts that were kept in memory"),
            },
            renderer_solver::Waits::Nothing => Waits::Nothing,
        };
        if self.work > 0 && waits != Waits::Nothing {
            return true;
        }
        say(Said::Resting(waits));
        false
    }
}

fn gap(what: &str) -> Said {
    Said::Gap(Str::new(what).expect("a gap is named in a few words"))
}

/// Residual: a finding whose texts are longer than a message lets them be is said as a gap. They travel as shared memory once
/// requests, whose bodies need that too, are built; until then the zone has a gap of that name in the finding's place.
fn said(finding: &renderer_solver::Finding) -> Said {
    let sink = match finding.sink {
        renderer_solver::Sink::DocumentWrite => Sink::DocumentWrite,
        renderer_solver::Sink::InnerHtml => Sink::InnerHtml,
        renderer_solver::Sink::OuterHtml => Sink::OuterHtml,
        renderer_solver::Sink::InsertAdjacentHtml => Sink::InsertAdjacentHtml,
    };
    let step = |(source, text): &(String, String)| {
        let source = match &source[..] {
            "window.name" => Source::Name,
            "location.hash" => Source::Fragment,
            "location.search" => Source::Query,
            source => panic!("an attacker sets no source {source}"),
        };
        let text = Str::new(text)?;
        Some(Step { source, text })
    };
    let steps: Option<Vec<_>> = finding.steps.iter().map(step).collect();
    match steps {
        None => gap("a finding whose texts are longer than a message"),
        Some(steps) => Said::Found(Finding {
            sink,
            steps: List::new(steps).expect("a page has three sources that an attacker sets"),
            not_asked: finding.not_asked,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::location;

    /// As `new URL(address)` and a document at the address have them in Chrome 159.
    #[test]
    fn an_address_has_its_parts() {
        for (address, parts) in [
            (
                "http://a.test:81/p/q?q=1#a?b#c",
                [
                    "http:",
                    "a.test:81",
                    "a.test",
                    "81",
                    "/p/q",
                    "?q=1",
                    "#a?b#c",
                    "http://a.test:81",
                ],
            ),
            (
                "https://[::1]/?#",
                ["https:", "[::1]", "[::1]", "", "/", "", "", "https://[::1]"],
            ),
            (
                "https://[::1]:8/",
                [
                    "https:",
                    "[::1]:8",
                    "[::1]",
                    "8",
                    "/",
                    "",
                    "",
                    "https://[::1]:8",
                ],
            ),
            (
                "about:blank",
                ["about:", "", "", "", "blank", "", "", "null"],
            ),
            (
                "data:text/html,a?b",
                ["data:", "", "", "", "text/html,a", "?b", "", "null"],
            ),
            ("file:///a/b", ["file:", "", "", "", "/a/b", "", "", "null"]),
        ] {
            let found = location(address).map(|part| part.1);
            assert_eq!(found[0], address);
            assert_eq!(found[1..], parts, "{address}");
        }
    }
}
