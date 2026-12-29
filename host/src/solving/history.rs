//! HTML §7.4.6.1 Updating the traversable, as far as renderers do it: what the frames of a tab come to, which `navigation_controller` keeps, and
//! where its documents go for a traversal. A frame that is led back asks for its document as for any other, and the zone gives that request the
//! address, as where a document of another renderer has the frame go there.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;

use apiclient_messages::visit::{Delta, Disposition, Goes, Header, Input, Target};
use apiclient_messages::windows::Navigable;
use apiclient_messages::{Bytes, Cache, Document, List, Request, Str};
use apiclient_net::MAX_URL_CHARS;
use apiclient_renderer::Asked;

use super::frames::Going;
use super::windows::Steps;
use super::{ACTIVE, DOCUMENT, PageId, Root, Solving, Visited, WindowId};
use crate::fetch::{DocumentRecord, Outcome};
use crate::isolation::Way;
use crate::navigation_controller::{Key, Move, Place, Traversal, Within, is_in};
use crate::site::Site;
use crate::visit::Form;

/// A frame of a tab has another document.
pub struct Went {
    pub tab: WindowId,
    pub frame: Key,
    pub to: Shows,
}

pub enum Shows {
    /// One at an entry of its own, or in place of the one that was.
    New { place: Box<Place>, replaces: bool },
    /// That of an entry that it was led back to, which came from this address by this way.
    Back {
        place: Arc<Place>,
        address: String,
        way: Way,
    },
}

/// What is to come of a request for the document of a frame.
pub struct Coming {
    window: Navigable,
    replaces: bool,
    /// That which it was led back to.
    pub back: Option<Arc<Place>>,
    by: DocumentRecord,
    /// See `Place::way`.
    pub way: Way,
    form: Option<Arc<Form>>,
    text: Arc<[u8]>,
}

impl Coming {
    pub fn of(asked: &Asked, by: DocumentRecord, how: (bool, Option<Arc<Place>>)) -> Coming {
        let frame = asked.frame.as_ref().expect("it is for a frame");
        let is_plain = asked.method == "GET" && asked.body.is_none();
        let is_local = asked.address.starts_with("about:");
        let latin1 = |of: &[u8]| of.iter().map(|b| char::from(*b)).collect();
        let headers = asked.headers.iter();
        let form = Form {
            method: asked.method.clone(),
            headers: headers
                .map(|(name, value)| (name.clone(), latin1(value)))
                .collect(),
            body: asked.body.clone(),
            // Mixed content is what keeps one of a frame from going out in the clear.
            is_one: false,
        };
        let text = asked.body.clone().filter(|_| is_local);
        Coming {
            window: frame.window,
            replaces: how.0,
            way: match &how.1 {
                Some(place) => place.came_by(),
                None => [Site::of_origin(by.origin())].into(),
            },
            back: how.1,
            by,
            form: (!is_plain && !is_local).then(|| Arc::new(form)),
            text: text.unwrap_or_default().into(),
        }
    }
}

/// Where a document stands that came of a request, or would.
pub fn address(asked: &Asked, outcome: &Outcome) -> String {
    let Outcome::Response(response) = outcome else {
        return asked.address.clone();
    };
    let last = response.url_list.last().expect("it has one");
    match asked.address.split_once('#') {
        Some((_, fragment)) if !last.contains('#') => format!("{last}#{fragment}"),
        _ => last.clone(),
    }
}

impl Visited {
    /// The frame that asked by this request has the document of this address, or shows that there is none.
    pub(super) fn has_come(&mut self, request: Request, address: String) {
        let Some(of) = self.coming.remove(&request) else {
            return;
        };
        let to = match of.back {
            Some(place) => Shows::Back {
                place,
                address,
                way: of.way,
            },
            None => Shows::New {
                place: Box::new(Place {
                    address,
                    by: Some(of.by),
                    way: of.way,
                    form: of.form,
                    text: of.text,
                    ..Place::default()
                }),
                replaces: of.replaces,
            },
        };
        self.went.push((of.window, to));
    }

    /// The renderer has made an `about:` document for a frame. Why not, where that is no such address.
    pub(super) fn has_made(
        &mut self,
        document: Document,
        (window, address, text): (Navigable, String, Vec<u8>),
        replaces: bool,
    ) -> Result<(), String> {
        let bare = address.split(['?', '#']).next();
        let is_one = matches!(bare, Some("about:blank" | "about:srcdoc"));
        if !is_one || address.len() > MAX_URL_CHARS {
            return Err("a frame at an address that the renderer makes nothing for".to_owned());
        }
        let visit = self.visit.as_ref().expect("it speaks");
        let place = Box::new(Place {
            address,
            by: Some(visit.record(document, &self.document).clone()),
            text: text.into(),
            is_made: true,
            ..Place::default()
        });
        self.went.push((window, Shows::New { place, replaces }));
        self.stands.comes(window, document, None, Instant::now());
        Ok(())
    }
}

/// Where a frame goes that is led back, by this number: as the document that led it there first, or as the one that has it.
fn back(number: u32, place: &Arc<Place>, own: &DocumentRecord) -> Option<Going> {
    let form = place.form.as_deref();
    let headers = form.map_or(&[][..], |of| &of.headers[..]).iter();
    let headers = headers.map(|(name, value)| {
        Some(Header {
            name: Str::new(&name[..])?,
            value: Str::new(&value[..])?,
        })
    });
    let body = match form {
        Some(form) => form.body.clone(),
        None if place.address.starts_with("about:") => Some(place.text.to_vec()),
        None => None,
    };
    let body = match body {
        Some(body) => Some(Bytes::new(body)?),
        None => None,
    };
    let to = Target {
        method: Str::new(form.map_or("GET", |of| &of.method[..]))?,
        address: Str::new(&place.address[..])?,
        headers: List::new(headers.collect::<Option<_>>()?)?,
        body,
        replaces: true,
        window: Str::new("")?,
        stands: Disposition::Front,
        popup: None,
        policy: Str::new("")?,
        download: None,
        other: None,
        is_of_link: false,
        is_of_form: false,
    };
    Some(Going {
        number,
        to,
        by: place.by.clone().unwrap_or_else(|| own.clone()),
        is_reload: false,
        back: Some(place.clone()),
    })
}

impl Going {
    /// How its request goes by the store of replies: §7.4.5 "populating a session history entry" has a document of the past come from there as it
    /// is, and what a form sent is not sent again.
    ///
    /// Residual. Not covered: the reply to a form, which is in no store. The next diff builds: a store that keeps it by the entry, as Chrome's does
    /// by its identifier. Absence shows as: a frame that is empty where the person goes back to what a form of it brought.
    pub(super) fn cache(&self) -> Option<Cache> {
        let of = self.back.as_ref()?;
        let sends = of.form.as_ref().is_some_and(|of| of.body.is_some());
        Some(if sends {
            Cache::OnlyIfCached
        } else {
            Cache::ForceCache
        })
    }
}

impl Solving {
    /// What frames of all tabs came to since this was asked last.
    pub fn went(&mut self) -> Vec<Went> {
        let mut all = Vec::new();
        for (id, page) in &mut self.pages {
            let is_hidden = page.hides.is_some();
            for (window, to) in page.went.drain(..).filter(|_| !is_hidden) {
                let keyed = self.windows.keyed(*id, window);
                // The window of a tab is no frame, whatever a renderer says.
                let keyed = keyed.filter(|(_, frame)| !frame.is_empty());
                all.extend(keyed.map(|(tab, frame)| Went { tab, frame, to }));
            }
        }
        all
    }

    /// The tabs in whose pages the person did something since this was asked last.
    pub fn acted(&mut self) -> BTreeSet<WindowId> {
        std::mem::take(&mut self.touched)
    }

    /// The tab that shows this document of a page, and in which of its frames, or empty for its own.
    pub fn frame_of(&self, (page, document): Root) -> Option<(WindowId, Key)> {
        let of = self.pages.get(&page)?;
        let window = match of.roots.get(&document) {
            Some(root) => root.window,
            None => of.stands.window_of(document)?,
        };
        self.windows.keyed(page, window)
    }

    /// The page of a tab has a new document, in which the frames that the parser makes stand at these places.
    pub fn stays_at(&mut self, tab: WindowId, places: BTreeMap<Key, Arc<Place>>) {
        self.windows.keeps(tab, "", places);
    }

    /// A frame has another document than the one of its entry, and what stood in it is no more.
    pub fn forgets(&mut self, tab: WindowId, frame: &Key) {
        self.windows.keeps(tab, frame, BTreeMap::new());
    }

    /// Whether a document may have its page go there: Chromium's NavigationControllerImpl::GoToOffsetInSandboxedFrame has one in a sandbox that
    /// keeps it from the top move itself and what is in it alone.
    pub fn may_traverse(&self, by: Root, to: &Traversal) -> bool {
        let pressed = self.pages.get(&by.0).and_then(|page| page.pressed);
        let is_active = pressed.is_some_and(|pressed| pressed.elapsed() < ACTIVE);
        let Some(sandbox) = self.flags(by) else {
            return false;
        };
        if sandbox.may_go_top(is_active) {
            return true;
        }
        let Some((_, own)) = self.frame_of(by) else {
            return false;
        };
        own.is_empty()
            || match to {
                Traversal::Loads => false,
                Traversal::Within(moves) => moves.iter().all(|of| is_in(&of.key, &own)),
            }
    }

    /// The documents of a tab go where a traversal has them go, to an entry whose frames have these places. Those that were told.
    pub fn traverses(
        &mut self,
        tab: WindowId,
        moves: &[Move],
        (at, places): &(u32, BTreeMap<Key, Arc<Place>>),
    ) -> BTreeSet<Key> {
        let mut told = BTreeSet::new();
        for of in moves {
            let is_told = match of.by {
                Some(delta) => self.goes_within(tab, of, (delta, *at)),
                None => {
                    let is_inner = |key: &Key| *key != of.key && is_in(key, &of.key);
                    let inner = places.iter().filter(|(key, _)| is_inner(key));
                    let inner = inner.map(|(key, place)| (key.clone(), place.clone()));
                    let inner = inner.collect();
                    self.windows.keeps(tab, &of.key, inner);
                    let holding = self.windows.holding(tab, &of.key);
                    holding
                        .is_some_and(|(page, window)| self.leads_back(page, window, &of.to, false))
                }
            };
            told.extend(is_told.then(|| of.key.clone()));
        }
        told
    }

    /// `at`: which of all entries it is.
    fn goes_within(&mut self, tab: WindowId, of: &Move, (delta, at): (i32, u32)) -> bool {
        let Some((page, window)) = self.windows.showing(tab, &of.key) else {
            return false;
        };
        // One that no message holds leads nowhere.
        let address = Str::new(&of.to.address[..]);
        let state = Bytes::new(&of.to.state[..]);
        let (Some(address), Some(state)) = (address, state) else {
            return false;
        };
        let goes = Goes::Within {
            window,
            delta: Delta(delta),
            address,
            state,
            at,
        };
        self.does_go(page, &goes)
    }

    fn does_go(&mut self, page: PageId, goes: &Goes) -> bool {
        self.does(page, |renderer, at| renderer.goes(DOCUMENT, at, goes))
    }

    /// A frame whose container this page has goes back to where it was. Whether it is there to do so.
    fn leads_back(
        &mut self,
        page: PageId,
        window: Navigable,
        place: &Arc<Place>,
        is_first: bool,
    ) -> bool {
        if place.is_made {
            let address = Str::new(&place.address[..]);
            let text = Bytes::new(&place.text[..]);
            let (Some(address), Some(text)) = (address, text) else {
                return false;
            };
            let goes = Goes::Blank {
                window,
                address,
                text,
                is_first,
            };
            let is_told = self.does_go(page, &goes);
            if let Some(of) = self.pages.get_mut(&page) {
                let to = Shows::Back {
                    place: place.clone(),
                    address: place.address.clone(),
                    way: place.way.clone(),
                };
                of.went.push((window, to));
            }
            return is_told;
        }
        match self.is_to_go_back(page, window, place) {
            Some(number) => {
                let goes = Input::FrameGoes {
                    window,
                    number,
                    is_first,
                };
                self.has(page, goes)
            }
            None => false,
        }
    }

    /// Notes that the next request for the frame by the number that comes of this leads back there, and has the renderer know its state.
    fn is_to_go_back(
        &mut self,
        page: PageId,
        window: Navigable,
        place: &Arc<Place>,
    ) -> Option<u32> {
        let own = self.pages.get(&page)?.document.clone();
        let number = self.goes + 1;
        let going = back(number, place, &own)?;
        self.goes = number;
        if !place.state.is_empty()
            && let Some(state) = Bytes::new(&place.state[..])
        {
            self.does_go(page, &Goes::Frame { window, state });
        }
        let of = self.pages.get_mut(&page).expect("just seen");
        of.goes.insert(window, going);
        Some(number)
    }

    /// The request for the first document of a frame that came again with the document around it is for where it stood. Whether it is one to be
    /// answered: the document of a frame that the renderer makes itself is not.
    pub(super) fn comes_again(&mut self, page: PageId, asked: &mut Asked) -> bool {
        let frame = asked.frame.as_mut().filter(|of| of.goes == 0);
        let Some(frame) = frame else {
            return true;
        };
        let Some(place) = self.windows.takes_place(page, frame.window) else {
            return true;
        };
        if place.is_made {
            self.leads_back(page, frame.window, &place, false);
            return false;
        }
        if let Some(number) = self.is_to_go_back(page, frame.window, &place) {
            frame.goes = number;
        }
        true
    }

    /// A frame came whose parser made it without a request, and that stood elsewhere before.
    pub(super) fn stood(&mut self, page: PageId, window: Navigable, place: &Arc<Place>) {
        self.leads_back(page, window, place, true);
    }

    /// The history of a tab is so from now on. `by`: the page that has the document which did that, and how.
    pub fn tells_steps(&mut self, tab: WindowId, now: Steps, by: Option<(PageId, Within)>) {
        if let Some((page, how)) = by {
            self.windows.counts(page, tab, (how, now));
        }
        for (page, window, heard) in self.windows.steps(tab, now) {
            let told = Input::History {
                window,
                at: now.at,
                count: now.count,
                is_joint: now.is_joint,
                heard,
            };
            self.has(page, told);
        }
    }
}
