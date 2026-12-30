//! What each message between pages stands behind (`windows::Posted`): its number for who has it, and how many of the messages of that one the
//! sender may be answering. A solver gives the message of the visit to those of its paths that posted as much.

use super::PageId;
use apiclient_messages::Str;
use std::collections::{BTreeMap, VecDeque};

/// So many messages are told apart that a page did not say of yet that they came. It is taken for one that has those before.
const APART: usize = 1024;

/// What is noted of a message as it is posted.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Stamp {
    by: PageId,
    pub origin: Str<1024>,
    pub is_acted: bool,
    /// Which of the messages of that page it is, wherever they go.
    place: u32,
    /// Who was to have it then, and how many messages of that one, wherever they went, the sender had the last of.
    to: Option<PageId>,
    read: u32,
}

#[derive(Default)]
struct Page {
    posted: u32,
    brought: u32,
    /// Of those that it was brought the ones that it did not say of that they came: the number of each, who posted it and which of theirs it is.
    apart: VecDeque<(u32, PageId, u32)>,
    /// The last of each other page's that came.
    came: BTreeMap<PageId, u32>,
}

impl Page {
    fn first_came(&mut self) {
        if let Some((_, by, place)) = self.apart.pop_front() {
            let last = self.came.entry(by).or_default();
            *last = place.max(*last);
        }
    }
}

#[derive(Default)]
pub struct Exchange(BTreeMap<PageId, Page>);

impl Exchange {
    /// `by` posts a message to `to`, once the message of the number `came` had come to it.
    pub fn posts(
        &mut self,
        (by, to): (PageId, Option<PageId>),
        came: u32,
        (origin, is_acted): (Str<1024>, bool),
    ) -> Stamp {
        let page = self.0.entry(by).or_default();
        page.posted += 1;
        while page.apart.front().is_some_and(|of| of.0 <= came) {
            page.first_came();
        }
        let read = to.and_then(|to| page.came.get(&to).copied());
        eprintln!("@TPOST {by:?} {to:?} {origin:?} {came}");
        Stamp {
            by,
            origin,
            is_acted,
            place: page.posted,
            to,
            read: read.unwrap_or(0),
        }
    }

    /// The message is brought to this page. Its number there, and `Posted::read`: all that the page posted where another was to have it at first.
    pub fn brings(&mut self, to: PageId, of: &Stamp) -> (u32, u32) {
        let page = self.0.entry(to).or_default();
        page.brought += 1;
        page.apart.push_back((page.brought, of.by, of.place));
        if page.apart.len() > APART {
            page.first_came();
        }
        let read = if of.to == Some(to) {
            of.read
        } else {
            page.posted
        };
        (page.brought, read)
    }

    pub fn forgets(&mut self, gone: PageId) {
        self.0.remove(&gone);
        for page in self.0.values_mut() {
            page.came.remove(&gone);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_says_what_it_may_answer() {
        let mut all = Exchange::default();
        let [a, b, c] = [1, 2, 3].map(PageId);
        let posts = |all: &mut Exchange, by, to, came| {
            let stamp = all.posts((by, Some(to)), came, (Str::cut("http://a.test"), false));
            all.brings(to, &stamp)
        };
        // Its own number, and that the sender has none of the other's.
        assert_eq!(posts(&mut all, a, b, 0), (1, 0));
        assert_eq!(posts(&mut all, a, c, 0), (1, 0));
        assert_eq!(posts(&mut all, a, b, 0), (2, 0));
        // The first came to it, and the second, which is the third of `a`.
        assert_eq!(posts(&mut all, b, a, 1), (1, 1));
        assert_eq!(posts(&mut all, b, a, 2), (2, 3));
        // The one of another says nothing of these.
        assert_eq!(posts(&mut all, c, a, 0), (3, 0));
        assert_eq!(posts(&mut all, c, a, 1), (4, 2));
        // One that goes to who was not to have it may answer all.
        let stamp = all.posts((b, None), 2, (Str::cut(""), true));
        assert_eq!(all.brings(a, &stamp), (5, 3));
        for _ in 0..APART + 1 {
            posts(&mut all, a, b, 0);
        }
        assert_eq!(all.0[&b].apart.len(), APART);
        all.forgets(b);
        assert!(all.0[&a].came.is_empty() && all.0.len() == 2);
    }
}
