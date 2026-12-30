//! What the person's visit asked and heard, and what it keeps: docs/spec/tool-output.md. The visit runs in a process of its own and is through the page's
//! start long before the solver's path of it, so its requests and the replies to these have the page's own values from the beginning on. One that it has
//! under a name everywhere stands for what nobody gave under that name.

use crate::explorer::Explorer;
use crate::record::{Better, Body, Kind, Record, Run, Runs, Value};
use crate::stands::{Examples, whole};
use crate::structure;
use renderer_page::Visit;
use std::collections::HashMap;

/// A request of the visit's, and what a script of the page can read of the reply.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Visited {
    pub method: String,
    pub address: String,
    pub headers: Vec<(String, String)>,
    /// A text.
    pub body: Option<String>,
    /// JSON.
    pub reply: Option<String>,
}

/// What the visit did that says what the page has under a name.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Seen {
    Asked(Visited),
    /// A script gave `document.cookie` this set-cookie-string.
    Cookie(String),
    /// A script wrote this item.
    Stored {
        is_local: bool,
        key: String,
        value: String,
    },
}

/// What the visit has under a name.
enum Has {
    One {
        value: (Kind, String),
        /// Where it was first.
        by: String,
        is_told: bool,
    },
    Several,
}

/// What a sighting of a name changes.
#[derive(PartialEq, Eq, Debug)]
pub(crate) enum Change {
    /// The value stands for the name from now on.
    Learns,
    /// It stood for the name, which has another one too.
    Forgets,
    Nothing,
}

/// By the key of the name in `Examples::known`.
#[derive(Default)]
pub(crate) struct Names(HashMap<String, Has>);

/// Whether the value says more than one of a few words or numbers does: an address, or a text of some length with a digit. A word that stands under a name
/// in one request may be another in the next.
pub(crate) fn is_particular(value: &(Kind, String)) -> bool {
    let (kind, text) = value;
    let is_text = *kind == Kind::Text && text.len() <= 200;
    let has_digit = || text.len() > 2 && text.contains(|c: char| c.is_ascii_digit());
    is_text && (text.contains("://") || has_digit())
}

impl Names {
    /// The visit has this value under the name, at `by`: a path of a server, or a place of the visit's own. `is_vague`: it is one of the name's value only where a
    /// second place has the same.
    pub fn sees(
        &mut self,
        key: String,
        is_vague: bool,
        value: &(Kind, String),
        by: &str,
    ) -> Change {
        let new = Has::One {
            value: value.clone(),
            by: by.to_owned(),
            is_told: false,
        };
        match self.0.entry(key).or_insert(new) {
            Has::One {
                value: was,
                by: first,
                is_told,
            } if was.1 == value.1 => {
                let is_enough = !is_vague || first != by;
                match is_enough && !std::mem::replace(is_told, *is_told || is_enough) {
                    true => Change::Learns,
                    false => Change::Nothing,
                }
            }
            Has::Several => Change::Nothing,
            has => match std::mem::replace(has, Has::Several) {
                Has::One { is_told: true, .. } => Change::Forgets,
                _ => Change::Nothing,
            },
        }
    }
}

fn own(text: &str) -> Runs {
    vec![Run {
        text: Some(text.to_owned()),
        from: Vec::new(),
    }]
}

/// The members of JSON that have a value, by their names.
fn members(nodes: &[crate::record::Node]) -> impl Iterator<Item = (String, (Kind, String))> {
    nodes.iter().filter_map(|node| {
        let Value::Leaf { kind, runs } = &node.value else {
            return None;
        };
        Some((
            node.name.as_ref().and_then(whole)?,
            ((*kind)?, whole(runs)?),
        ))
    })
}

fn read(text: &str) -> Vec<crate::record::Node> {
    match structure::read("application/json".to_owned(), own(text), None) {
        Body::Json { nodes, .. } => nodes,
        _ => Vec::new(),
    }
}

impl Visited {
    pub(crate) fn record(&self) -> Record {
        let kind = self.headers.iter();
        let kind = { kind }.find(|(name, _)| name.eq_ignore_ascii_case("content-type"));
        let kind = kind.map(|(_, kind)| kind.clone()).unwrap_or_default();
        let body = self.body.as_ref();
        let headers = self.headers.iter();
        let headers = headers.filter(|(name, _)| !name.eq_ignore_ascii_case("content-type"));
        Record {
            number: 0,
            alike: 0,
            example_of: None,
            asked: None,
            is_page: false,
            sources: Vec::new(),
            method: own(&self.method),
            address: own(&self.address),
            headers: headers
                .map(|(name, value)| (name.clone(), own(value)))
                .collect(),
            body: body.map(|text| structure::read(kind, own(text), None)),
            written: Vec::new(),
            holes: Vec::new(),
            at: None,
            needs: None,
            given: 0,
            unexplained: 0,
            assumed: Vec::new(),
            made_up: Vec::new(),
            heard_of: Vec::new(),
            uncalled: None,
        }
    }

    /// What it has under each name, in the request and in the reply.
    pub(crate) fn fields(&self, record: &Record) -> [Vec<(String, (Kind, String))>; 2] {
        let mut asked = Vec::new();
        let query = self.address.split_once('?').map_or("", |(_, query)| query);
        let query = query.split('#').next().unwrap_or_default();
        let mut entries = structure::fields_of(&own(query));
        match &record.body {
            Some(Body::Form { entries: all, .. }) => {
                entries.extend(all.iter().filter(|of| of.file.is_none()).cloned());
            }
            Some(Body::Json { nodes, .. }) => asked.extend(members(nodes)),
            _ => {}
        }
        for entry in entries {
            if let Some((name, text)) = whole(&entry.name).zip(whole(&entry.value)) {
                asked.push((name, (Kind::Text, text)));
            }
        }
        let headers = record.headers.iter();
        asked.extend(
            headers.filter_map(|(name, value)| Some((name.clone(), (Kind::Text, whole(value)?)))),
        );
        let heard = self.reply.as_deref().map(read).unwrap_or_default();
        [asked, members(&heard).collect()]
    }
}

/// What a cookie or an item says, whose value may be JSON.
fn kept(name: &str, value: &str) -> Vec<(String, (Kind, String))> {
    match value.starts_with(['{', '[']) {
        true => members(&read(value)).collect(),
        false => vec![(name.to_owned(), (Kind::Text, value.to_owned()))],
    }
}

/// RFC 6265 §5.2 The Set-Cookie Header: the name and the value of a set-cookie-string that has both.
fn cookie(text: &str) -> Option<(&str, &str)> {
    let (name, value) = text.split(';').next()?.split_once('=')?;
    Some((name.trim(), value.trim()))
}

impl Examples {
    pub fn finds(&mut self, seen: &Seen) -> Vec<Better> {
        let cookies = "the visit's cookies";
        match seen {
            Seen::Asked(visited) => self.visits(visited),
            Seen::Cookie(text) => cookie(text)
                .map(|(name, value)| self.keeps(cookies, kept(name, value)))
                .unwrap_or_default(),
            Seen::Stored {
                is_local,
                key,
                value,
            } => {
                let place = match is_local {
                    true => "the visit's localStorage",
                    false => "the visit's sessionStorage",
                };
                self.keeps(place, kept(key, value))
            }
        }
    }

    /// The page begins with these.
    pub fn begins(&mut self, visit: &Visit<'_>) {
        let cookies = visit
            .cookies
            .iter()
            .map(|of| Seen::Cookie((*of).to_owned()));
        let stored = |is_local| {
            move |&(key, value): &(&str, &str)| Seen::Stored {
                is_local,
                key: key.to_owned(),
                value: value.to_owned(),
            }
        };
        let local = visit.local.iter().map(stored(true));
        let session = visit.session.iter().map(stored(false));
        for seen in cookies.chain(local).chain(session) {
            self.finds(&seen);
        }
    }
}

impl Explorer<'_> {
    /// The visit did this, which the solver's own path of it comes to later, if at all.
    pub fn sees(&mut self, seen: &Seen) {
        let better = self.examples.finds(seen);
        self.is_better(better);
    }
}

#[cfg(test)]
mod tests {
    use super::{Change, Names};
    use crate::record::Kind;

    #[test]
    fn a_name_has_the_value_that_it_has_everywhere() {
        let mut names = Names::default();
        let mut sees = |name: &str, is_vague, text: &str, by| {
            names.sees(
                name.to_owned(),
                is_vague,
                &(Kind::Text, text.to_owned()),
                by,
            )
        };
        assert_eq!(sees("visitorid", false, "17-ab", "a"), Change::Learns);
        assert_eq!(sees("visitorid", false, "17-ab", "b"), Change::Nothing);
        assert_eq!(sees("visitorid", false, "18", "b"), Change::Forgets);
        assert_eq!(sees("visitorid", false, "17-ab", "a"), Change::Nothing);
        assert_eq!(sees("aid", true, "7Ih", "a"), Change::Nothing);
        assert_eq!(sees("aid", true, "7Ih", "a"), Change::Nothing);
        assert_eq!(sees("aid", true, "7Ih", "b"), Change::Learns);
    }
}
