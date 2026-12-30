//! A document of the browser's own: HTML without scripts that this process writes, in a renderer process that has nothing else
//! (docs/spec/host.md). It shows what sites wrote, as text alone, and its process may fetch, send and store nothing. What the person can act on in
//! it is a link to a fragment, whose words are those of who wrote the document. Its process may be anybody's by the words that stand in it, so
//! that nothing it says is an act of the person's unless they did something in it: `did`.

use apiclient_net::address_space::Space;
use std::collections::HashMap;
use std::fmt::Write;
use std::sync::Arc;
use std::time::Instant;

use apiclient_messages::visit::{
    Bounds, Content, Did, Edit, Input, Opens, Owner, Policy, Size, Window, Zoom,
};
use apiclient_messages::{List, Str};
use apiclient_net_stack::json_object;
use apiclient_sandbox::pump::Pump;
use apiclient_view::surface::Reached;
use apiclient_window::Cursor;
use apiclient_zone::request_referrer::ReferrerPolicy;
use csp::sandbox::Flags;
use url::Url;

use crate::document_place::DocumentPlace;
use crate::embedder_policy;
use crate::fetch::{DocumentRecord, origin_of_url};
use crate::page_view;
use crate::site::Site;
use crate::solving::{self, ACTIVE, PageId, Solving};

/// How often its process may end before it is not started again by itself.
const ENDS: u32 = 3;

/// Which document it is.
pub struct Written {
    /// What the log calls it.
    pub name: &'static str,
    /// RFC 6761 §6.4: no resolver has a name under `invalid.`.
    pub address: &'static str,
    /// What is there before anything is shown in it: its style, and an empty body.
    pub document: &'static str,
}

/// How such a page stands in the window: how large its area is in the window's pixels, how many of these one of its own is wide, and whether the
/// system is dark.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Stands {
    pub size: [u32; 2],
    pub scale: f64,
    pub is_dark: bool,
}

pub struct OwnPage {
    of: Written,
    page: Option<PageId>,
    /// As it was told last.
    stands: Option<Stands>,
    /// What the elements of its body hold, as it was told last: see `Part`.
    given: Vec<Part>,
    ends: u32,
    /// When the person last let a button go in it or pressed Enter there, until its page had one thing asked by that.
    acted: Option<Instant>,
}

/// What such a page did that is anything to the browser.
pub enum Own {
    /// The person followed the link with these words.
    Asks(String),
    /// The shape of the pointer over it.
    Points(Cursor),
    /// The words for what is under the pointer, or none. Where a link leads is nothing to the person.
    Says(String),
}

/// An element of the body by its id, or the body itself by an empty one, and the elements in it, each as its markup.
pub type Part = (&'static str, Vec<String>);

impl OwnPage {
    pub fn of(of: Written) -> OwnPage {
        OwnPage {
            of,
            page: None,
            stands: None,
            given: Vec::new(),
            ends: 0,
            acted: None,
        }
    }

    pub fn name(&self) -> &'static str {
        self.of.name
    }

    pub fn page(&self) -> Option<PageId> {
        self.page
    }

    /// Whether its process ended so often that it stays away.
    pub fn is_gone(&self) -> bool {
        self.ends >= ENDS
    }

    /// Its process ended.
    pub fn ended(&mut self) {
        self.ends += 1;
        (self.page, self.given) = (None, Vec::new());
    }

    /// Its process ends, since nothing is to be shown in it. Whether there was one.
    pub fn leaves(&mut self, solving: &mut Solving) -> bool {
        let page = self.page.take();
        self.given.clear();
        page.inspect(|page| solving.leaves_own(*page)).is_some()
    }

    /// The person asked for it anew.
    pub fn is_asked(&mut self) {
        self.ends = 0;
    }

    /// Has it stand so. Whether there is a process that shows it.
    pub fn stands(&mut self, (pump, solving): (&Pump, &mut Solving), stands: Stands) -> bool {
        if stands.size.contains(&0) || self.is_gone() {
            return false;
        }
        let window = window(stands);
        match self.page {
            None => {
                let page =
                    solving.open_own(pump, self.opened(window), page_view::first(stands.size));
                self.page = Some(page.unwrap_or_else(|why| crate::refused(&why)));
            }
            Some(page) if self.stands != Some(stands) => {
                solving.person((page, solving::DOCUMENT), Input::Window { window });
            }
            Some(_) => {}
        }
        self.stands = Some(stands);
        true
    }

    /// Whether it is through with what it was given last.
    pub fn is_ready(&self, solving: &Solving) -> bool {
        self.page.is_some_and(|page| solving.has_taken(page))
    }

    /// Gives it what these elements of its body hold from now on, of which it hears what is another one, and the name of the element that is
    /// to be seen, if one is. An element that is not named holds what it held.
    pub fn fill(&mut self, solving: &mut Solving, parts: Vec<Part>, seen: &str) {
        let page = self.page.expect("it is ready");
        let mut all = Vec::new();
        for (of, new) in parts {
            debug_assert!(
                new.iter().all(|of| is_one(of)),
                "each is one element: {new:?}"
            );
            let given = self.given.iter_mut().find(|(own, _)| *own == of);
            let old = match given {
                Some((_, old)) => std::mem::take(old),
                None => Vec::new(),
            };
            all.extend(edits(of, &old, &new));
            match self.given.iter_mut().find(|(own, _)| *own == of) {
                Some((_, held)) => *held = new,
                None => self.given.push((of, new)),
            }
        }
        let content = Content {
            edits: List::new(all).expect("each element has few"),
            seen: text(seen),
        };
        if !content.edits.is_empty() || !seen.is_empty() {
            solving.fill(page, &content);
        }
    }

    /// Its body holds this and nothing else: elements that go together, as one, since `fill` counts by elements.
    pub fn fill_whole(&mut self, solving: &mut Solving, markup: &str) {
        let whole = format!("<div>{markup}</div>");
        self.fill(solving, vec![("", vec![whole])], "");
    }

    /// The person did what a link is followed by.
    pub fn is_acted(&mut self) {
        self.acted = Some(Instant::now());
    }

    /// What its process says that the page did, where the browser has something to do for that: one thing for each act of the person in it, soon
    /// behind that.
    pub fn did(&mut self, did: Did) -> Option<Own> {
        let address = match did {
            Did::Entry { address, .. } => address,
            Did::Cursor { name } => {
                let cursor = solving::cursor(&name).expect("no other was heard");
                return Some(Own::Points(cursor));
            }
            Did::Under { title, .. } => return Some(Own::Says(title.to_string())),
            _ => return None,
        };
        let is_persons = |at: Instant| at.elapsed() < ACTIVE;
        if !self.acted.take().is_some_and(is_persons) {
            self.refuses(&address, "the person did nothing in it");
            return None;
        }
        let words = address.strip_prefix(self.of.address);
        match words.and_then(|words| words.strip_prefix('#')) {
            Some(words) => Some(Own::Asks(words.to_owned())),
            None => {
                self.refuses(&address, "it is no link of the page");
                None
            }
        }
    }

    /// Says that nothing is done for what it asks.
    pub fn refuses(&self, address: &str, why: &str) {
        eprintln!(
            "[host] @OWNREFUSED {}",
            json_object!("page": self.of.name, "address": address, "why": why)
        );
    }

    /// The page as the renderer finds it.
    fn opened(&self, window: Window) -> solving::Page {
        let url = Url::parse(self.of.address, None).expect("it is an address");
        let origin = origin_of_url(&url);
        let opens = Opens {
            window,
            time: solving::now(),
            charset: Str::new("utf-8").expect("it is short"),
            policies: List::new(vec![Policy {
                is_enforced: true,
                header: text(POLICY),
            }])
            .expect("it is one"),
            ..Opens::at(self.of.address).expect("it is short")
        };
        solving::Page {
            is_solved: false,
            top_level_site: Site::of_origin(&origin),
            document: DocumentRecord {
                name: self.of.name.to_owned(),
                place: DocumentPlace::new(self.of.address.to_owned(), origin),
                referrer_policy: ReferrerPolicy::NoReferrer,
                is_worker: false,
                is_cross_site: false,
                is_without_same_site: false,
                sandbox: Flags::stated(std::iter::once(POLICY)),
                embedder: embedder_policy::Policy::UnsafeNone,
                is_secure: true,
                prohibits_mixed: false,
                permissions: Arc::default(),
                space: Space::Public,
            },
            opens,
            from: None,
            body: self.of.document.as_bytes().to_vec(),
            stream: None,
            length: self.of.document.len() as u64,
            is_anew: false,
            is_for_own_site: false,
            is_unstored: false,
            opener_policy: Default::default(),
            reached: Reached::default(),
        }
    }
}

/// Its policy, as a response states one: no script runs in it, whatever stands there, and it opens and sends nothing. Its links go to fragments
/// of itself.
const POLICY: &str = "sandbox allow-same-origin allow-top-navigation";

/// More edits than this of one element are written as one, of all that is in it.
const EDITS: usize = 1 << 12;
/// So many bytes of markup are in one edit, and what of one element goes beyond that.
const MARKUP: usize = 1 << 20;

/// Whether the zone wrote one element there, and nothing beside it.
fn is_one(markup: &str) -> bool {
    const EMPTY: [&str; 5] = ["br", "hr", "img", "input", "wbr"];
    let (mut depth, mut rest) = (0, markup);
    while let Some(tag) = rest.strip_prefix('<') {
        let mut quote = None;
        let ends = tag.char_indices().find(|(_, of)| {
            match quote {
                None if matches!(of, '"' | '\'') => quote = Some(*of),
                Some(open) if open == *of => quote = None,
                _ => {}
            }
            quote.is_none() && *of == '>'
        });
        let Some((end, _)) = ends else {
            return false;
        };
        let name = tag[..end].split([' ', '/']).next().unwrap_or_default();
        if tag.starts_with('/') {
            depth -= 1;
        } else if !EMPTY.contains(&name) && !tag[..end].ends_with('/') {
            depth += 1;
        }
        rest = &tag[end + 1..];
        if depth == 0 {
            return rest.is_empty();
        }
        rest = &rest[rest.find('<').unwrap_or(rest.len())..];
    }
    false
}

/// By what an element that holds the old ones comes to hold the new ones. What both have in the same order stays, but for some of what stands
/// elsewhere now.
fn edits(of: &str, old: &[String], new: &[String]) -> Vec<Edit> {
    let mut left: HashMap<&str, usize> = HashMap::new();
    for own in old {
        *left.entry(own).or_default() += 1;
    }
    let mut all = Edits::of(of);
    let mut from = 0;
    for one in new {
        if left.get(&one[..]).is_none_or(|count| *count == 0) {
            all.puts(one);
            continue;
        }
        // Those before it are here no more or stand elsewhere.
        let mut goes = || {
            *left.get_mut(&old[from][..]).expect("it was counted") -= 1;
            from += 1;
            old[from - 1] != *one
        };
        while goes() {
            all.drops += 1;
        }
        all.keeps();
    }
    all.drops += (old.len() - from) as u32;
    all.ends();
    if all.all.len() <= EDITS {
        return all.all;
    }
    let mut whole = Edits::of(of);
    whole.drops = old.len() as u32;
    new.iter().for_each(|one| whole.puts(one));
    whole.ends();
    whole.all
}

/// The edits of one element, and the one that is being made.
struct Edits<'a> {
    of: &'a str,
    all: Vec<Edit>,
    at: u32,
    drops: u32,
    markup: String,
    /// How many elements that has.
    came: u32,
}

impl Edits<'_> {
    fn of(of: &str) -> Edits<'_> {
        Edits {
            of,
            all: Vec::new(),
            at: 0,
            drops: 0,
            markup: String::new(),
            came: 0,
        }
    }

    fn puts(&mut self, one: &str) {
        if !self.markup.is_empty() && self.markup.len() + one.len() > MARKUP {
            self.ends();
        }
        self.markup.push_str(match one.len() {
            0..=MARKUP => one,
            _ => "<div>There is more to show than fits.</div>",
        });
        self.came += 1;
    }

    /// The next one of the old ones stays.
    fn keeps(&mut self) {
        self.ends();
        self.at += 1;
    }

    fn ends(&mut self) {
        if self.drops > 0 || self.came > 0 {
            self.all.push(Edit {
                of: Str::new(self.of).expect("a short name"),
                at: self.at,
                drops: std::mem::take(&mut self.drops),
                puts: text(&std::mem::take(&mut self.markup)),
            });
            self.at += std::mem::take(&mut self.came);
        }
    }
}

fn text(of: &str) -> Str<{ apiclient_messages::visit::LONGEST }> {
    Str::new(of).expect("it is shorter than a message may be")
}

fn window(stands: Stands) -> Window {
    let Stands {
        size: [width, height],
        scale,
        is_dark,
    } = stands;
    let size = Size { width, height };
    let whole = [width, height].map(|side| (f64::from(side) / scale).round() as u32);
    let whole = Size {
        width: whole[0],
        height: whole[1],
    };
    Window {
        page: size.clone(),
        zoom: Zoom::near(scale),
        scale: Zoom::near(scale),
        whole: Bounds {
            left: 0,
            top: 0,
            width: whole.width,
            height: whole.height,
        },
        screen: whole,
        owner: Owner {
            asks_dark: is_dark,
            ..Owner::NONE
        },
        is_hidden: false,
        is_popup: false,
        is_full: false,
    }
}

/// A text as markup that is that text and nothing else, in an element or in an attribute's quotes.
pub struct Plain<'a>(pub &'a str);

impl std::fmt::Display for Plain<'_> {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for c in self.0.chars() {
            match c {
                '&' => to.write_str("&amp;")?,
                '<' => to.write_str("&lt;")?,
                '>' => to.write_str("&gt;")?,
                '"' => to.write_str("&quot;")?,
                '\'' => to.write_str("&#39;")?,
                c => to.write_char(c)?,
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_messages::Bytes;
    use apiclient_messages::visit::How;

    #[test]
    fn elements_beside_one_another_are_not_one() {
        for one in [
            "<p>a</p>",
            "<div class='a>b'><br>a<i/><b>c</b></div>",
            "<hr>",
        ] {
            assert!(is_one(one), "{one}");
        }
        for other in [
            "",
            "a",
            "<p>a</p><p>b</p>",
            "<p>a</p>b",
            "<p>a",
            "<h1>a</h1><div></div>",
        ] {
            assert!(!is_one(other), "{other}");
        }
    }

    /// Whatever stood there, the edits lead to what is to stand there, and what is in both in the same order is not written again.
    #[test]
    fn edits_lead_from_the_one_to_the_other() {
        let list = |of: &str| -> Vec<String> { of.split_whitespace().map(str::to_owned).collect() };
        let does = |old: &str, new: &str| {
            let (old, new) = (list(old), list(new));
            let all = edits("list", &old, &new);
            let (mut now, mut put) = (old, 0);
            for of in &all {
                let at = of.at as usize;
                // Each of these is one letter, or a mark and one.
                let puts: Vec<String> = of
                    .puts
                    .split_inclusive(char::is_alphabetic)
                    .map(str::to_owned)
                    .collect();
                put += puts.len();
                now.splice(at..at + of.drops as usize, puts);
            }
            assert_eq!(now, new);
            (all.len(), put)
        };
        assert_eq!(does("", ""), (0, 0));
        assert_eq!(does("", "a b c"), (1, 3));
        assert_eq!(does("a b c", ""), (1, 0));
        assert_eq!(does("a b c d", "a b c d"), (0, 0));
        assert_eq!(does("a b c d", "a x c d y"), (2, 2));
        assert_eq!(does("a b c d", "x a c d"), (2, 1));
        assert_eq!(does("a b c d", "d a b c"), (2, 3));
        assert_eq!(does("a a b a", "a b a a"), (2, 1));
        assert_eq!(does("a *a b", "*a a b").1, 1);
    }

    #[test]
    fn a_page_asks_one_thing_for_each_act() {
        let address = "https://own.invalid/";
        let mut page = OwnPage::of(Written {
            name: "own",
            address,
            document: "",
        });
        let did = |page: &mut OwnPage, address: String| {
            let did = page.did(Did::Entry {
                address: Str::new(address).expect("it is short"),
                state: Bytes::new(Vec::new()).expect("it is short"),
                how: How::Pushed,
            });
            match did? {
                Own::Asks(words) => Some(words),
                Own::Points(_) | Own::Says(_) => unreachable!("it asks"),
            }
        };
        let link = || format!("{address}#1-a");
        assert_eq!(did(&mut page, link()), None);
        page.is_acted();
        assert_eq!(did(&mut page, link()), Some("1-a".to_owned()));
        assert_eq!(did(&mut page, link()), None);
        page.acted = Instant::now().checked_sub(ACTIVE);
        assert_eq!(did(&mut page, link()), None);
        page.is_acted();
        assert_eq!(did(&mut page, "https://a.test/#1-a".to_owned()), None);
    }

    #[test]
    fn a_long_list_goes_in_pieces() {
        let of = |count: usize| -> Vec<String> {
            (0..count)
                .map(|k| format!("<p>{k}{}</p>", "x".repeat(400)))
                .collect()
        };
        let all = edits("list", &[], &of(10_000));
        assert!(all.len() > 3);
        assert_eq!(
            all.iter().map(|of| of.puts.len()).sum::<usize>(),
            of(10_000).concat().len()
        );
        assert!(all.windows(2).all(|two| two[0].at < two[1].at));
    }
}
