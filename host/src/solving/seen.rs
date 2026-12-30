//! What the solver of a page is told of what the page's visit asked for and kept, so that it knows what the page has under a name before its own path comes there:
//! renderer/solver/src/visited.rs. The two renderers are of one origin, and the reply is what a script of the page can read, so neither learns what it may
//! not know; the zone's own headers, as `Cookie`, are none of the page's and not told.

use apiclient_messages::visit::Did;
use apiclient_messages::visited::{Header, Seen, Visited};
use apiclient_messages::{Filter, List, Mode, Str};
use apiclient_renderer::{Answer, Asked};

/// The longest text of a body or of a reply that is told.
///
/// A placeholder.
const LONGEST: usize = 256 * 1024;

fn text(bytes: &[u8]) -> Option<Str<{ apiclient_messages::visit::LONGEST }>> {
    let text = str::from_utf8(bytes).ok()?;
    (text.len() <= LONGEST).then(|| Str::new(text)).flatten()
}

/// Whether it begins as JSON does that has members.
fn is_json(bytes: &[u8]) -> bool {
    matches!(bytes.trim_ascii_start().first(), Some(b'{' | b'['))
}

/// `None` of one that has no name and no value of its own, as most files.
pub(super) fn asked(asked: &Asked, answer: Option<&Answer>) -> Option<Seen> {
    if asked.own.is_some() || asked.mode == Mode::Navigate {
        return None;
    }
    let reply = match answer {
        Some(Answer::Reply(reply)) if matches!(reply.filter, Filter::Basic | Filter::Cors) => {
            Some(&reply.body[..])
        }
        _ => None,
    };
    let reply = reply.filter(|body| is_json(body)).and_then(text);
    let has_values =
        asked.address.contains('?') || asked.body.is_some() || !asked.headers.is_empty();
    if !has_values && reply.is_none() {
        return None;
    }
    let headers = asked.headers.iter().filter_map(|(name, value)| {
        let name = Str::new(name)?;
        Some(Header {
            name,
            value: text(value)?,
        })
    });
    let visited = Visited {
        method: Str::new(&asked.method)?,
        address: Str::new(&asked.address)?,
        headers: List::new(headers.collect())?,
        body: asked.body.as_deref().and_then(text),
        reply,
    };
    Some(Seen::Asked { visited })
}

/// What a document of the visit keeps by this, if it keeps something: no other cookie than one that a script of it set.
pub(super) fn kept(did: &Did) -> Option<Seen> {
    match did {
        Did::Cookie { cookie } => Some(Seen::Cookie {
            cookie: cookie.clone(),
        }),
        Did::Stored {
            area,
            key: Some(key),
            value: Some(value),
        } if value.len() <= LONGEST => Some(Seen::Stored {
            area: area.clone(),
            key: key.clone(),
            value: value.clone(),
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::requests::tests::asked as request;
    use super::*;
    use apiclient_renderer::Reply;

    /// The solver hears what a script of the page could read, and no more.
    #[test]
    fn a_reply_that_the_page_cannot_read_is_not_told() {
        let reply_of = |filter| {
            let Answer::Reply(kept) = Answer::of_kept(br#" {"token":"t1"}"#.to_vec()) else {
                unreachable!("it is a reply")
            };
            let reply = Reply { filter, ..kept };
            match asked(&request(), Some(&Answer::Reply(reply))) {
                Some(Seen::Asked { visited }) => visited.reply,
                seen => panic!("{seen:?}"),
            }
        };
        assert!(reply_of(Filter::Cors).is_some());
        assert_eq!(reply_of(Filter::Opaque), None);
        let page = Asked {
            mode: Mode::Navigate,
            ..request()
        };
        assert_eq!(asked(&page, None), None);
        let file = Asked {
            address: "https://a.test/s.js".to_owned(),
            headers: Vec::new(),
            body: None,
            ..request()
        };
        assert_eq!(asked(&file, None), None);
    }
}
