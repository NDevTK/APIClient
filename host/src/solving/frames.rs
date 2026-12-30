//! HTML §7.3.1 Navigables: the documents that the frames of a page show and that are of another origin than the document around them. Those of
//! one origin in a tab are one page here, with a visit in a renderer of its own, and the zone's record of each is made from the response and from
//! the records of the documents around it: nothing that its renderer or that of its container says of it counts.

use std::sync::Arc;
use std::time::Instant;

use apiclient_messages::timing::Load;
use apiclient_messages::visit::{NavigationType, Owner, Size, Target, Window, Within, Zoom};
use apiclient_messages::windows::Navigable;
use apiclient_messages::{Cache, FrameOf, List, Policy, Request, Str};
use apiclient_net::Header;
use apiclient_renderer::Asked;
use apiclient_zone::request_referrer::{ReferrerPolicy, request_referrer};
use csp::permissions::{Attributes, Inherited, Policy as Permissions, To};
use csp::sandbox::Flags;
use fetch_metadata::{Origin, potentially_trustworthy};
use mime_sniff::Comes;
use url::Url;

use super::WindowId;
use super::{PageId, Root};
use crate::document_place::DocumentPlace;
use crate::fetch::{DocumentRecord, Outcome, Response, computed_type, get, isomorphic};
use crate::fetch::{address_of, origin_of_url, serialized_origin, stated_policy};
use crate::navigation_controller::Place;
use crate::site::Site;
use crate::{data_url, embedder_policy, visit};

/// What stands around a document that a frame shows. Its clones are one.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Around {
    /// The page whose renderer has the container, and the request there that led to the document.
    pub page: PageId,
    pub request: Request,
    /// The number of its window there, and that window as it was judged.
    pub window: Navigable,
    pub place: WindowId,
    /// The origins of the documents around it, the innermost first.
    pub origins: Arc<[Origin]>,
    /// What all sandboxes around it forbid.
    pub sandbox: Flags,
    /// §7.3.1 "target name".
    pub name: String,
    /// The origin that 'self' is in the policies that the document has from the one around it, or empty where it has its own.
    pub own: String,
}

/// A document that a frame is to show.
pub struct Framed {
    pub around: Around,
    pub document: visit::Document,
    /// "Fallback base URL" of one whose address is none that others are resolved by, or empty.
    pub base: String,
    pub top_level_site: Site,
    /// `visit::Opens::state` of the entry that the frame was led back to, or empty.
    pub state: Arc<[u8]>,
    /// The content box of its container, and what the document has of that.
    pub sized: (Size, Zoom, Owner),
}

/// What a request for the document of a frame led to in no renderer of its container.
pub enum Far {
    /// It is there, and its container did not say yet how large it is.
    Comes(Box<Framed>),
    /// This page has it, and when its container was told that it is elsewhere, until that one was told that it is loaded as well.
    Is(Root, Option<Instant>),
    /// The same after it went to a fragment of itself, for which its container says `load` once it said how large it is: as Chrome 159
    /// (testing/wire_frame_goes_native.mjs).
    Moves(Root),
    /// No renderer has it.
    Nothing,
}

/// What came of such a request.
pub enum Came {
    /// The renderer of the container has the document.
    Near(Outcome),
    Far(Box<Framed>),
    /// It is for no renderer of its container, and nobody loads it: the frame is of a path that is none of the visit's.
    Elsewhere,
    /// Nothing is shown: a frame that is refused, or that no server answered, is loaded, and in no other way to be told from one of another
    /// origin (measured, Chrome 159).
    Nothing,
    /// The frame keeps the document that it has: HTML §7.4.2.2 has a 204 or a 205 go nowhere, of which alone the page is told how it came.
    Stays(Option<Box<Load>>),
    /// So it does here, and this is a file for the person.
    ///
    /// Residual. Not covered: a file that is written as it comes, for the body of a frame's document is had whole. The next diff builds: such a
    /// body as a stream. Absence shows as: a large file by a hidden frame that is seen only once all of it came.
    File(Response),
}

/// HTML §7.1.1 "serialization of an origin", as a page sees it.
pub fn shown(origin: &Origin) -> String {
    match origin {
        Origin::Opaque(_) => "null".to_owned(),
        origin => serialized_origin(origin),
    }
}

/// Whether the response of a document at this address refuses frames in documents of these origins. One that the renderer of its container
/// has is judged there, by the same rule.
///
/// Residual. Not covered: the report of a violated `frame-ancestors`. The next diff builds: the zone sends what a policy's `report-uri` asks
/// for. Absence shows as: no request to that address where Chrome sends one.
fn refuses(headers: &[Header], url: &Url, around: &[Origin]) -> bool {
    let of = |name| isomorphic(&get(headers, name).unwrap_or_default());
    let stated = csp::Stated {
        enforced: &of("Content-Security-Policy"),
        reported: "",
        options: &of("X-Frame-Options"),
    };
    let around: Vec<Option<Url>> = around.iter().map(address_of).collect();
    stated.framed(Some(url), &around).refuses
}

/// What a response states: its policies, its header `Permissions-Policy`, and what its document may use by that.
type Stated = (Vec<(bool, String)>, String, Permissions);

/// What a document with this policy withholds from one of the origin `to` that a frame of it is to show.
pub fn hands_down(of: &Permissions, frame: &FrameOf, to: To<'_>) -> Inherited {
    let declared = Url::parse(&frame.declared, None);
    let attributes = Attributes {
        allow: &frame.allow,
        allows_full_screen: frame.allows_full_screen,
        declared: declared.as_ref(),
    };
    of.hands_down(&attributes, to)
}

/// Who asks for the document of a frame, by the zone's records.
pub struct Container<'a> {
    pub page: PageId,
    /// The window of the frame, where the visit has it.
    pub place: Option<WindowId>,
    /// The document that asks, which is of the origin of the one that has the container.
    pub record: &'a DocumentRecord,
    /// What a sandbox forbids the outermost document that this one is in. What is between that and the frame is in what the renderer says.
    pub sandbox: Flags,
    /// What is around the outermost document of the page that this one is in, where a frame shows that.
    pub around: Option<&'a Around>,
    /// The origins of that document and of those around it, the innermost first.
    pub origins: Arc<[Origin]>,
    /// Whether one of these is of another site than the outermost.
    pub is_cross_site: bool,
    pub top_level_site: &'a Site,
    /// The document of another renderer that has the frame go there, where one has.
    pub by: Option<&'a DocumentRecord>,
}

/// Where a document of another renderer has a window go, until the renderer that has the container asks for it.
pub struct Going {
    /// The number by which that one was told of it.
    pub number: u32,
    pub to: Target,
    pub by: DocumentRecord,
    pub is_reload: bool,
    /// Where the frame stood before, which it is led back to.
    pub back: Option<Arc<Place>>,
}

impl Going {
    /// The request of the container's renderer, as it is.
    pub fn asks(self, asked: &mut Asked) -> DocumentRecord {
        let cache = self.cache();
        let Target {
            method,
            address,
            headers,
            body,
            policy,
            ..
        } = self.to;
        asked.method = method.to_string();
        asked.address = address.to_string();
        let headers = headers.iter();
        let headers = headers.map(|of| (of.name.to_string(), of.value.as_bytes().to_vec()));
        asked.headers = headers.collect();
        asked.body = body.map(|body| body.to_vec());
        // What that one states for its own requests is not for this.
        asked.policy = Policy::Unstated;
        if self.is_reload {
            asked.cache = Cache::NoCache;
        }
        if let Some(cache) = cache {
            asked.cache = cache;
        }
        let stated = ReferrerPolicy::named(&policy);
        DocumentRecord {
            referrer_policy: stated.unwrap_or(self.by.referrer_policy),
            ..self.by
        }
    }
}

impl Container<'_> {
    /// What stands around the document that this request led to.
    fn holds(&self, place: WindowId, request: Request, frame: &FrameOf) -> Around {
        Around {
            page: self.page,
            request,
            window: frame.window,
            place,
            origins: self.origins.clone(),
            sandbox: self.sandbox_of(frame),
            name: frame.name.to_string(),
            own: String::new(),
        }
    }

    /// The same of the document of a window that a script opened on a path, which nothing is around.
    pub fn opened(&self, asked: &Asked, outcome: Outcome) -> Came {
        let response = match outcome {
            Outcome::Response(response) => response,
            Outcome::Declined(_) => return Came::Near(outcome),
            Outcome::Mixed => return Came::Stays(None),
            _ => return Came::Nothing,
        };
        if visit::is_file(&response) {
            return Came::File(response);
        }
        if matches!(response.status, 204 | 205) {
            return Came::Stays(Some(Box::new(super::requests::load(&response, true))));
        }
        let url = response.url_list.last().expect("it has one");
        let url = Url::parse(url, None).expect("the zone asked for it");
        let frame = asked.frame.as_ref().expect("it is for a window");
        let sandbox = visit::sandbox(&visit::policies(&response.headers));
        let sandbox = Flags::held(frame.sandbox).with(sandbox);
        if sandbox.is_alone() || origin_of_url(&url) != *self.record.origin() {
            return Came::Elsewhere;
        }
        Came::Near(Outcome::Response(response))
    }

    fn sandbox_of(&self, frame: &FrameOf) -> Flags {
        Flags::held(frame.sandbox).with(self.sandbox)
    }

    /// What came of a request that a server answered. `opaque`: the number of an origin that is no one else's, if this is to have one.
    pub fn answered(&self, asked: &Asked, outcome: Outcome, opaque: u64) -> Came {
        let response = match outcome {
            Outcome::Response(response) => response,
            Outcome::Declined(_) => return Came::Near(outcome),
            Outcome::Mixed => return Came::Stays(None),
            _ => return Came::Nothing,
        };
        let frame = asked.frame.as_ref().expect("it is for a frame");
        let sandbox = self.sandbox_of(frame);
        if visit::is_file(&response) {
            let may = sandbox.may_download() && (200..300).contains(&response.status);
            return if may {
                Came::File(response)
            } else {
                Came::Stays(None)
            };
        }
        if matches!(response.status, 204 | 205) {
            return Came::Stays(Some(Box::new(super::requests::load(&response, true))));
        }
        let url = response.url_list.last().expect("it has one").clone();
        let url = Url::parse(&url, None).expect("the zone asked for it");
        let policies = visit::policies(&response.headers);
        let permissions = visit::permissions(&response.headers);
        let sandbox = sandbox.with(visit::sandbox(&policies));
        let is_alone = sandbox.is_alone();
        let own = origin_of_url(&url);
        if !self.may_embed(&response, &own) {
            return Came::Nothing;
        }
        if !is_alone && own == *self.record.origin() {
            return Came::Near(Outcome::Response(response));
        }
        let origin = if is_alone {
            Origin::Opaque(opaque)
        } else {
            own
        };
        if refuses(&response.headers, &url, &self.origins) {
            return Came::Nothing;
        }
        let Some(place) = self.place else {
            return Came::Elsewhere;
        };
        let around = Around {
            sandbox,
            ..self.holds(place, asked.request, frame)
        };
        let permits = self.permits(frame, &origin, &permissions);
        let of = (policies, permissions, permits);
        self.framed(asked, (around, of), origin, response, String::new())
    }

    /// Whether a document of this origin in the container is a secure context.
    fn is_secure(&self, origin: &Origin) -> bool {
        self.record.is_secure && potentially_trustworthy(origin)
    }

    /// HTML §7.1.4.2 "check a navigation response's adherence to its embedder policy", and what who serves the document says of such pages.
    fn may_embed(&self, response: &Response, origin: &Origin) -> bool {
        let policy = self.record.embedder;
        let own = embedder_policy::Response {
            headers: &response.headers,
            origin,
            is_credentialed: true,
        };
        !policy.isolates()
            || embedder_policy::stated(&response.headers, self.is_secure(origin)).isolates()
                && embedder_policy::may_have((self.record.origin(), policy), &own, true)
    }

    /// What comes of an address that no server is asked for: a `data:` one, or `about:srcdoc` or one of a `blob:`, whose bytes the container's
    /// renderer gives.
    pub fn has_itself(&self, asked: &Asked, opaque: u64) -> Came {
        let frame = asked.frame.as_ref().expect("it is for a frame");
        let place = self.place.expect("the visit's alone is asked for here");
        let mut around = self.holds(place, asked.request, frame);
        around.own = self.own();
        let is_srcdoc = asked.address == "about:srcdoc";
        let by = self.by.unwrap_or(self.record);
        let is_blank = asked.address.split(['?', '#']).next() == Some("about:blank");
        let found = match is_srcdoc {
            true => {
                let body = asked.body.clone().unwrap_or_default();
                Some(("text/html;charset=utf-8".to_owned(), body))
            }
            false if is_blank => Some(("text/html;charset=utf-8".to_owned(), Vec::new())),
            false if asked.address.starts_with("blob:") => blob_of(asked, by.origin()),
            false => data_url::read(&asked.address),
        };
        let Some((kind, body)) = found else {
            return Came::Nothing;
        };
        let kind = Header {
            name: b"Content-Type".to_vec(),
            value: kind.into_bytes(),
        };
        let headers = vec![kind];
        let policy = super::requests::stated(asked).unwrap_or(self.record.referrer_policy);
        let length = body.len() as u64;
        let response = Response {
            status: 200,
            status_text: b"OK".to_vec(),
            computed_type: computed_type(&headers, &body),
            headers,
            url_list: [asked.address.clone()].into(),
            body,
            stream: None,
            tainting: "basic",
            referrer: request_referrer(by.url(), policy, &asked.address)
                .filter(|_| !matches!(by.origin(), Origin::Opaque(_))),
            violates: Box::default(),
            sent_on: Box::default(),
            came_back: None,
            is_posted: false,
            is_for_own_site: false,
            timing: crate::fetch_timing::FetchTiming::now(),
            length,
            served: None,
            fetch: None,
            is_by_worker: false,
            is_credentialed: false,
            space: by.space,
        };
        let base = if is_srcdoc || is_blank {
            by.url().to_owned()
        } else {
            String::new()
        };
        // §7.3.2.1 "determine the origin": that of who sent the frame there.
        let origin = match is_blank && !around.sandbox.is_alone() {
            true => by.origin().clone(),
            false => Origin::Opaque(opaque),
        };
        let policies = asked.guards.iter();
        let policies = policies.map(|(is_enforced, _, policy)| (*is_enforced, policy.clone()));
        let permits = self.permits(frame, &origin, "");
        let of = (policies.collect(), String::new(), permits);
        self.framed(asked, (around, of), origin, response, base)
    }

    /// Permissions Policy §9.6, of a document of this origin with this header.
    fn permits(&self, frame: &FrameOf, origin: &Origin, header: &str) -> Permissions {
        let own = address_of(origin);
        let to = match &own {
            _ if *origin == *self.record.origin() => To::Own,
            Some(own) => To::Of(own),
            None => To::Opaque,
        };
        let withheld = hands_down(&self.record.permissions, frame, to);
        Permissions::new(withheld, own, header)
    }

    /// What 'self' is in the policies of the document with the container.
    fn own(&self) -> String {
        let url = Url::parse(self.record.url(), None);
        let url = url.filter(|url| matches!(url.scheme(), "http" | "https"));
        match (url, self.around) {
            (Some(url), _) => serialized_origin(&origin_of_url(&url)),
            (None, around) => around.map_or(String::new(), |of| of.own.clone()),
        }
    }

    fn framed(
        &self,
        asked: &Asked,
        (around, (policies, permissions, permits)): (Around, Stated),
        origin: Origin,
        response: Response,
        base: String,
    ) -> Came {
        let essence = response.computed_type.split(';').next().unwrap_or_default();
        if Comes::of(essence).is_none() {
            return Came::Nothing;
        }
        let top = self.top_level_site.clone();
        // HTML §7.1.7 "policy container": a `srcdoc` document has its container's.
        let policy = match base.is_empty() {
            true => stated_policy(&response.headers).unwrap_or_default(),
            false => self.record.referrer_policy,
        };
        // Nor has one that no response brought another than who sent the frame there.
        let is_brought = super::requests::is_served(&response.url_list[0]);
        let is_secure = self.is_secure(&origin);
        let embedder = match is_brought {
            true => embedder_policy::stated(&response.headers, is_secure),
            false => self.by.unwrap_or(self.record).embedder,
        };
        let sandbox = around.sandbox;
        let is_alone = matches!(origin, Origin::Opaque(_));
        let is_cross_site = self.is_cross_site || is_alone || Site::of_origin(&origin) != top;
        let url = response.url_list.last().expect("it has one").clone();
        let opener_policy = crate::opener_policy::Policy::UnsafeNone;
        let address = Url::parse(&url, None).expect("the zone asked for it");
        let document = visit::Document {
            reached: visit::reached(&response.headers, &address, opener_policy),
            timing: response
                .timing
                .told(&response.url_list, &response.headers, true),
            began: response.timing.began(),
            how: match asked.cache {
                Cache::NoCache => NavigationType::Reloads,
                Cache::ForceCache | Cache::OnlyIfCached => NavigationType::Traverses,
                _ => NavigationType::Navigates,
            },
            length: response.length,
            is_for_own_site: response.is_for_own_site,
            is_unstored: visit::is_unstored(&response.headers),
            status: if is_brought { response.status } else { 0 },
            referrer: response.referrer.unwrap_or_default(),
            refresh: isomorphic(&get(&response.headers, "Refresh").unwrap_or_default()),
            policies,
            permissions,
            endpoints: visit::endpoints(&response.headers),
            opener_policy,
            sent_on: Box::default(),
            // None in another renderer is, without a word of the page's for it.
            is_isolated: false,
            record: DocumentRecord {
                name: self.record.name.clone(),
                place: DocumentPlace::new(url, origin),
                referrer_policy: policy,
                is_worker: false,
                is_cross_site,
                is_without_same_site: false,
                sandbox,
                embedder,
                is_secure,
                prohibits_mixed: self.record.prohibits_mixed || address.scheme() == "https",
                permissions: Arc::new(permits),
                space: response.space,
            },
            computed_type: response.computed_type,
            body: response.body,
            stream: response.stream,
            served: response.served.filter(|_| !is_alone),
            fetch: response.fetch,
        };
        Came::Far(Box::new(Framed {
            around,
            document,
            base,
            top_level_site: top,
            state: Arc::default(),
            sized: (Window::COMMON.page, Zoom::ONE, Owner::NONE),
        }))
    }
}

impl TryFrom<&Framed> for Within {
    type Error = ();

    /// None for what no message holds.
    fn try_from(of: &Framed) -> Result<Within, ()> {
        let origins = of.around.origins.iter();
        let origins = origins.map(|origin| Str::new(shown(origin)));
        let around: Option<Vec<_>> = origins.collect();
        Ok(Within {
            around: List::new(around.ok_or(())?).ok_or(())?,
            // Whoever begins the document has them.
            windows: List::new(Vec::new()).ok_or(())?,
            sandbox: of.around.sandbox.into(),
            withheld: of.document.record.permissions.withheld().parts(),
            is_cross_site: of.document.record.is_cross_site,
            // Whoever has the page's tab says it.
            opens_alone: true,
            site: Str::new(of.top_level_site.key()).ok_or(())?,
            base: Str::new(&of.base[..]).ok_or(())?,
            own: Str::new(&of.around.own[..]).ok_or(())?,
        })
    }
}

/// The type and the bytes of a `blob:` address, which only documents of the origin within it have.
fn blob_of(asked: &Asked, origin: &Origin) -> Option<(String, Vec<u8>)> {
    let (own, _) = asked.address.strip_prefix("blob:")?.rsplit_once('/')?;
    let is_its = match origin {
        Origin::Opaque(_) => own == "null",
        _ => own == serialized_origin(origin),
    };
    let body = asked
        .body
        .as_ref()
        .filter(|_| is_its && asked.method == "GET")?;
    let mut kinds = asked.headers.iter();
    let kind = kinds.find(|of| of.0.eq_ignore_ascii_case("content-type"));
    let kind = kind.map(|of| String::from_utf8_lossy(&of.1).into_owned());
    Some((kind.unwrap_or_default(), body.clone()))
}
