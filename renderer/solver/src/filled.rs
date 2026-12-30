//! What is asked of a server where a path has no value for a part of the address, or of a header, of its request. That stands for an empty text there, so
//! the request as it is would ask for something else than the page's. It is held back, and goes with what may stand there instead once each such
//! part has a value that the run knows of, as one that the page compares it with or that a reply had. The path goes on with what the server
//! says to that, and with a reply that is made up where a part has none: docs/spec/tool-output.md.

use crate::explorer::{Explorer, Here};
use crate::network::Marks;
use crate::record::{Better, Hole, Record, Runs, Why};
use renderer_page::{Asked, Sent};
use std::collections::HashMap;

/// The address and the headers of a request of which a part has no value.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Lacking {
    pub address: Runs,
    pub headers: Vec<(String, Runs)>,
}

/// The same with what is known of these parts by now.
struct Waits {
    /// As the path asks for it, and as the record says it, which may have more parts without a value.
    asked: Lacking,
    of: Lacking,
    /// By the number of the run among those of the address and then of the headers: none that no value is known of.
    values: HashMap<usize, String>,
    /// How many runs stand before these in the record.
    before: usize,
    /// Its entry, as it was held back.
    held: u32,
    /// Those of the requests that went, one for each way that a path takes the reply: a script that stands still for it wants it whole, and it comes in
    /// pieces to another.
    went: Vec<u32>,
}

/// By the number of the record.
#[derive(Default)]
pub(crate) struct Filled(HashMap<u32, Waits>);

/// The value, where it is one that the run knows of and no filler. An empty text is what the path itself has there.
fn value_of(hole: &Hole) -> Option<&str> {
    let is_known = matches!(
        hole.stands.why,
        Why::Elsewhere(_) | Why::Asked | Why::Page(_)
    );
    Some(&hole.stands.text[..]).filter(|text| is_known != text.is_empty())
}

/// The value as it stands in an address: ECMAScript §19.2.6.4 encodeURIComponent ( uriComponent ), but for what is spelled so already.
fn spelled(value: &str) -> String {
    let bytes = value.as_bytes();
    let is_spelled = |at: usize| {
        let hex = bytes.get(at + 1..at + 3);
        bytes[at] == b'%' && hex.is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit))
    };
    let mut out = String::new();
    for (at, byte) in bytes.iter().enumerate() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(byte) || is_spelled(at) {
            out.push(char::from(*byte));
        } else {
            out += &format!("%{byte:02X}");
        }
    }
    out
}

/// What stands before an address without a scheme: URL §4.4 URL parsing takes it from that of the page, up to the path or up to the last segment of it. A
/// part that is not known is taken for one without.
#[derive(Default)]
pub(crate) struct Bases([String; 2]);

impl Bases {
    pub fn of(page: &str) -> Bases {
        let page = page.split(['?', '#']).next().unwrap_or_default();
        let host = page.find("://").map_or(0, |at| at + 3);
        let up_to = |at: Option<usize>| at.map_or("", |at| &page[..=host + at]).to_owned();
        Bases([
            up_to(page[host..].find('/')),
            up_to(page[host..].rfind('/')),
        ])
    }

    /// The text without what the page's address put before it, where that is so.
    pub fn behind<'t>(&self, text: &'t str) -> &'t str {
        let [server, directory] = &self.0;
        let is_there = |base: &&String| !base.is_empty();
        let mut all = [directory, server].into_iter().filter(is_there);
        all.find_map(|base| {
            let bare = base.trim_end_matches('/');
            text.strip_prefix(&base[..])
                .or_else(|| text.strip_prefix(bare).filter(|rest| rest.is_empty()))
        })
        .unwrap_or(text)
    }

    pub fn has(&self, text: &str) -> bool {
        !text.is_empty() && self.0.iter().any(|base| base == text)
    }
}

pub(crate) fn is_address(value: &str) -> bool {
    ["https://", "http://"]
        .iter()
        .any(|scheme| value.starts_with(scheme))
}

impl Waits {
    /// The request with a value for each part that it lacks, if there is one and a script of the page can have made it: each part goes through what the
    /// page's own call has it go through (Fetch §2.2.1 and §2.2.2, URL §4.4), since that was done before its value was known.
    fn whole(&self, sent: &Sent, bases: &Bases) -> Option<Sent> {
        let mut at = 0;
        let mut whole = |runs: &Runs, spells: fn(&str) -> String| {
            let mut text = String::new();
            for run in runs {
                match &run.text {
                    Some(own) => text += own,
                    None => {
                        let value = self.values.get(&at)?;
                        if is_address(value) && (text.is_empty() || bases.has(&text)) {
                            text.clone_from(value);
                        } else {
                            text += &spells(value);
                        }
                    }
                }
                at += 1;
            }
            Some(text)
        };
        let mut sent = sent.clone();
        // What the page parsed had a part that is not known, so this was parsed by nobody.
        sent.address = whole(&self.of.address, spelled)
            .filter(|of| is_address(of) && url::Url::parse(of, None).is_some())?;
        for (name, runs) in &self.of.headers {
            let value = request_headers::as_header(name, &whole(runs, str::to_owned)?)?;
            let mut all = sent.headers.iter_mut();
            if let Some(of) = all.find(|(other, _)| other.eq_ignore_ascii_case(name)) {
                of.1 = value;
            }
        }
        Some(sent)
    }
}

impl Explorer<'_> {
    /// The record says the request that was held back at this entry.
    pub(crate) fn may_fill(&mut self, record: &Record, held: u32, asked: Lacking) {
        let of = Lacking {
            address: record.address.clone(),
            headers: record.headers.clone(),
        };
        let mut waits = Waits {
            asked,
            of,
            values: HashMap::new(),
            before: record.method.len(),
            held,
            went: Vec::new(),
        };
        record.holes.iter().for_each(|hole| waits.learns(hole));
        self.filled.0.insert(record.number, waits);
        self.fills(record.number);
    }

    /// These parts of records have a better value now.
    pub(crate) fn is_better(&mut self, all: Vec<Better>) {
        for of in &all {
            if let Some(waits) = self.filled.0.get_mut(&of.record) {
                waits.learns(&of.hole);
                self.fills(of.record);
            }
        }
        self.better.extend(all);
    }

    /// Asks for what the record says, if each part of it has a value now and it did not go before.
    fn fills(&mut self, record: u32) {
        let did = self.did.len();
        let waits = self.filled.0.get_mut(&record).expect("it waits");
        if waits.went.is_empty()
            && let Some(sent) = waits.whole(self.network.sent(waits.held), &self.examples.bases)
        {
            waits.went = vec![self.network.fills(sent, (waits.held, did), self.gone)];
        }
    }

    /// The entry of what went in the place of this request, which was held back.
    pub(crate) fn went_for(&mut self, held: u32, lacking: &Lacking) -> Option<u32> {
        let (record, did) = (self.recorded(held)?, self.did.len());
        let waits = self.filled.0.get_mut(&record)?;
        if waits.went.is_empty() || waits.asked != *lacking {
            return None;
        }
        let own = self.network.sent(held);
        let mut went = waits.went.iter().copied();
        if let Some(went) = went.find(|went| self.network.sent(*went).wants == own.wants) {
            return Some(went);
        }
        let sent = waits.whole(own, &self.examples.bases)?;
        let went = self.network.fills(sent, (held, did), self.gone);
        waits.went.push(went);
        Some(went)
    }

    /// The parts of what the path asks for, if it has no value for one of them.
    pub(crate) fn lacking(&self, here: &Here, asked: Asked) -> Option<Lacking> {
        let is_forced = here.way.called().is_some() || Marks::of(&here.way).forced;
        is_forced.then(|| self.told_lacking(here, asked)).flatten()
    }
}

impl Waits {
    fn learns(&mut self, hole: &Hole) {
        let at = (hole.run as usize).checked_sub(self.before);
        if let (Some(at), Some(value)) = (at, value_of(hole)) {
            self.values.insert(at, value.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_address_stands_for_the_origin_before_it() {
        assert!(super::is_address("https://b.test/c") && !super::is_address("b.test"));
        let bases = super::Bases::of("https://a.test/b/c?d=/e/");
        let all = ["https://a.test/", "https://a.test/b/"];
        assert!(all.iter().all(|text| bases.has(text)));
        let none = ["https://a.test", "https://a.test/b/c", "", "/"];
        assert!(none.iter().all(|text| !bases.has(text)));
    }

    #[test]
    fn a_value_is_spelled_once() {
        let all = [("a b/c", "a%20b%2Fc"), ("a%20b", "a%20b"), ("5%", "5%25")];
        assert!(all.iter().all(|(of, to)| super::spelled(of) == *to));
    }
}
