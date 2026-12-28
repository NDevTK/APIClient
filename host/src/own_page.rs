//! A document of the browser's own: HTML without scripts that this process writes, in a renderer process that has nothing else
//! (docs/spec/host.md). It shows what sites wrote, as text alone, and its process may fetch, send and store nothing.

use std::fmt::Write;

use apiclient_messages::Str;
use apiclient_messages::visit::{Content, Input, Opens, Owner, Size, Window, Zoom};
use apiclient_sandbox::pump::Pump;
use apiclient_zone::egress_policy::{DocRecord, Reach};
use apiclient_zone::request_referrer::ReferrerPolicy;
use csp::sandbox::Flags;
use url::Url;

use crate::embedder_policy;
use crate::fetch::{DocumentRecord, origin_of_url, site_of_origin};
use crate::page_view;
use crate::solving::{self, PageId, Solving};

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

pub struct OwnPage {
    of: Written,
    page: Option<PageId>,
    /// The size of its area that it was told of, in the window's pixels, and how many of these one of its own is wide.
    size: ([u32; 2], f64),
    ends: u32,
}

impl OwnPage {
    pub fn of(of: Written) -> OwnPage {
        OwnPage {
            of,
            page: None,
            size: ([0; 2], 1.0),
            ends: 0,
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
        self.page = None;
    }

    /// Its process ends, since nothing is to be shown in it. Whether there was one.
    pub fn leaves(&mut self, solving: &mut Solving) -> bool {
        let page = self.page.take();
        page.inspect(|page| solving.leaves_own(*page)).is_some()
    }

    /// The person asked for it anew.
    pub fn is_asked(&mut self) {
        self.ends = 0;
    }

    /// Has it stand in an area of this size. Whether there is a process that shows it.
    pub fn stands(
        &mut self,
        (pump, solving): (&Pump, &mut Solving),
        size: ([u32; 2], f64),
    ) -> bool {
        if size.0.contains(&0) || self.is_gone() {
            return false;
        }
        let window = window(size);
        match self.page {
            None => {
                let page = solving.open_own(pump, self.opened(window), page_view::first(size.0));
                self.page = Some(page.unwrap_or_else(|why| crate::refused(&why)));
            }
            Some(page) if self.size != size => {
                solving.person((page, solving::DOCUMENT), Input::Window { window });
            }
            Some(_) => {}
        }
        self.size = size;
        true
    }

    /// Whether it is through with what it was given last.
    pub fn is_ready(&self, solving: &Solving) -> bool {
        self.page.is_some_and(|page| solving.has_taken(page))
    }

    /// Gives it what its body is from now on, and the name of the element that is to be seen, if one is.
    pub fn fill(&self, solving: &mut Solving, markup: &str, seen: &str) {
        let page = self.page.expect("it is ready");
        let content = Content {
            markup: text(markup),
            seen: text(seen),
        };
        solving.fill(page, &content);
    }

    /// The page as the renderer finds it.
    fn opened(&self, window: Window) -> solving::Page {
        let url = Url::parse(self.of.address, None).expect("it is an address");
        let origin = origin_of_url(&url);
        let opens = Opens {
            window,
            time: solving::now(),
            charset: Str::new("utf-8").expect("it is short"),
            ..Opens::at(self.of.address).expect("it is short")
        };
        solving::Page {
            top_level_site: site_of_origin(&origin),
            document: DocumentRecord {
                name: self.of.name.to_owned(),
                url: self.of.address.to_owned(),
                origin,
                referrer_policy: ReferrerPolicy::NoReferrer,
                record: DocRecord {
                    reach: Reach::Observed,
                    driven: false,
                    pinned: false,
                },
                is_worker: false,
                is_cross_site: false,
                sandbox: Flags::NONE,
                embedder: embedder_policy::Policy::UnsafeNone,
                is_secure: true,
            },
            opens,
            from: None,
            body: self.of.document.as_bytes().to_vec(),
            stream: None,
            length: self.of.document.len() as u64,
            is_anew: false,
        }
    }
}

/// None is as long as a message may be: what does not fit is cut, and says so.
fn text(of: &str) -> Str<{ apiclient_messages::visit::LONGEST }> {
    Str::new(of).unwrap_or_else(|| Str::new("There is more to show than fits.").expect("short"))
}

fn window(([width, height], scale): ([u32; 2], f64)) -> Window {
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
        whole: whole.clone(),
        screen: whole,
        owner: Owner::NONE,
        is_hidden: false,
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
