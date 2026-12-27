//! HTML §7.3.1 Navigables: the documents that the frames of a page show and that are of another origin than the document around them. Each
//! is a page of its own here, with a visit in a renderer of its own, and the zone's record of it is made from the response and from the
//! records of the documents around it: nothing that its renderer or that of its container says of it counts.
//!
//! Residual. Not covered: a renderer for all documents of one origin in a page, so two frames of one origin are apart as if they were of two.
//! The next diff builds: the clusters of docs/renderer-design.md section 12, "Frames of other origins". Absence shows as:
//! `parent.frames[1].document` that throws where Chrome has it.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

use apiclient_messages::visit::{Size, Target, Within};
use apiclient_messages::windows::Navigable;
use apiclient_messages::{Cache, FrameOf, List, Policy, Request, Str};
use apiclient_net::Header;
use apiclient_renderer::Asked;
use apiclient_zone::egress_policy::DocRecord;
use apiclient_zone::request_referrer::{ReferrerPolicy, request_referrer};
use csp::sandbox::Flags;
use fetch_metadata::Origin;
use mime_sniff::Comes;
use url::Url;

use super::PageId;
use crate::fetch::{
    DocumentRecord, Outcome, Response, computed_type, get, is_attachment, isomorphic,
};
use crate::fetch::{origin_of_url, serialized_origin, site_of_origin, stated_policy};
use crate::{data_url, visit};

/// What stands around a document that a frame shows. Its clones are one.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Around {
    /// The page whose renderer has the container, and the request there that led to the document.
    pub page: PageId,
    pub request: Request,
    /// The number of its window there.
    pub window: Navigable,
    /// The origins of the documents around it, the innermost first.
    pub origins: Arc<[Origin]>,
    /// The words that all sandboxes around it allow, or none where it is in none.
    pub sandbox: Option<String>,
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
    pub top_level_site: String,
    /// The content box of its container.
    pub size: Size,
}

/// What a request for the document of a frame led to in no renderer of its container.
pub enum Far {
    /// It is there, and its container did not say yet how large it is.
    Comes(Box<Framed>),
    /// This page shows it, and when its container was told that it is elsewhere, until that one was told that it is loaded as well.
    Is(PageId, Option<Instant>),
    /// The same after it went to a fragment of itself, for which its container says `load` once it said how large it is: as Chrome 159
    /// (testing/wire_frame_goes_native.mjs).
    Moves(PageId),
    /// No renderer has it.
    Nothing,
}

/// What came of such a request.
pub enum Came {
    /// The renderer of the container has the document.
    Near(Outcome),
    Far(Box<Framed>),
    /// Nothing is shown: a frame that is refused, or that no server answered, is loaded, and in no other way to be told from one of another
    /// origin (measured, Chrome 159).
    Nothing,
    /// The frame keeps the document that it has: HTML §7.4.2.2 has a 204 or a 205 go nowhere, and an attachment is kept as a file.
    Stays,
}

fn words(of: &str) -> BTreeSet<String> {
    let all = of.split_ascii_whitespace();
    all.map(str::to_ascii_lowercase).collect()
}

/// HTML §7.1.1 "serialization of an origin", as a page sees it.
pub fn shown(origin: &Origin) -> String {
    match origin {
        Origin::Opaque(_) => "null".to_owned(),
        origin => serialized_origin(origin),
    }
}

/// The words that both sandboxes allow.
fn both(around: Option<&str>, own: Option<&str>) -> Option<String> {
    let allowed = match (around, own) {
        (None, None) => return None,
        (Some(one), None) | (None, Some(one)) => words(one),
        (Some(a), Some(b)) => words(a).intersection(&words(b)).cloned().collect(),
    };
    Some(Vec::from_iter(allowed).join(" "))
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
    let address = |origin: &Origin| match origin {
        Origin::Opaque(_) => None,
        origin => Url::parse(&serialized_origin(origin), None),
    };
    let around: Vec<Option<Url>> = around.iter().map(address).collect();
    stated.framed(Some(url), &around).refuses
}

/// Who asks for the document of a frame, by the zone's records.
pub struct Container<'a> {
    pub page: PageId,
    /// The document that has the container.
    pub record: &'a DocumentRecord,
    /// What is around that document, where a frame shows it too.
    pub around: Option<&'a Around>,
    pub top_level_site: &'a str,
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
}

impl Going {
    /// The request of the container's renderer, as it is.
    pub fn asks(self, asked: &mut Asked) -> DocumentRecord {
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
        let stated = ReferrerPolicy::named(&policy);
        DocumentRecord {
            referrer_policy: stated.unwrap_or(self.by.referrer_policy),
            ..self.by
        }
    }
}

impl Container<'_> {
    /// What stands around the document that this request led to.
    fn holds(&self, request: Request, frame: &FrameOf) -> Around {
        let above = self.around.into_iter().flat_map(|of| of.origins.iter());
        let origins = std::iter::once(&self.record.origin).chain(above);
        let sandbox = self.around.and_then(|of| of.sandbox.as_deref());
        Around {
            page: self.page,
            request,
            window: frame.window,
            origins: origins.cloned().collect(),
            sandbox: both(sandbox, frame.sandbox.as_deref()),
            name: frame.name.to_string(),
            own: String::new(),
        }
    }

    /// What came of a request that a server answered. `opaque`: the number of an origin that is no one else's, if this is to have one.
    pub fn answered(&self, asked: &Asked, outcome: Outcome, opaque: u64) -> Came {
        let response = match outcome {
            Outcome::Response(response) => response,
            Outcome::Declined(_) => return Came::Near(outcome),
            _ => return Came::Nothing,
        };
        if matches!(response.status, 204 | 205) || is_attachment(&response.headers) {
            return Came::Stays;
        }
        let frame = asked.frame.as_ref().expect("it is for a frame");
        let mut around = self.holds(asked.request, frame);
        let url = response.url_list.last().expect("it has one").clone();
        let url = Url::parse(&url, None).expect("the zone asked for it");
        let policies = visit::policies(&response.headers);
        let is_enforced = |of: &&(bool, String)| of.0;
        let enforced = policies.iter().filter(is_enforced);
        let enforced = enforced.flat_map(|(_, header)| csp::split(header));
        for own in enforced
            .filter_map(csp::Policy::parse)
            .filter_map(|of| of.sandbox())
        {
            around.sandbox = both(around.sandbox.as_deref(), Some(&own));
        }
        let is_alone = Flags::of(around.sandbox.as_deref()).is_alone();
        let own = origin_of_url(&url);
        if !is_alone && own == self.record.origin {
            return Came::Near(Outcome::Response(response));
        }
        let origin = if is_alone {
            Origin::Opaque(opaque)
        } else {
            own
        };
        if refuses(&response.headers, &url, &around.origins) {
            return Came::Nothing;
        }
        self.framed((around, policies), origin, response, String::new())
    }

    /// What comes of an address that no server is asked for: a `data:` one, or `about:srcdoc`, whose text the container's renderer gives.
    pub fn has_itself(&self, asked: &Asked, opaque: u64) -> Came {
        let frame = asked.frame.as_ref().expect("it is for a frame");
        let mut around = self.holds(asked.request, frame);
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
        let response = Response {
            status: 200,
            status_text: b"OK".to_vec(),
            computed_type: computed_type(&headers, &body),
            headers,
            url_list: vec![asked.address.clone()],
            body,
            stream: None,
            tainting: "basic",
            referrer: request_referrer(&by.url, policy, &asked.address)
                .filter(|_| !matches!(by.origin, Origin::Opaque(_))),
            violates: Box::default(),
        };
        let base = if is_srcdoc || is_blank {
            by.url.clone()
        } else {
            String::new()
        };
        // §7.3.2.1 "determine the origin": that of who sent the frame there.
        let origin = match is_blank && !Flags::of(around.sandbox.as_deref()).is_alone() {
            true => by.origin.clone(),
            false => Origin::Opaque(opaque),
        };
        let policies = asked.guards.iter();
        let policies = policies.map(|(is_enforced, _, policy)| (*is_enforced, policy.clone()));
        let around = (around, policies.collect());
        self.framed(around, origin, response, base)
    }

    /// What 'self' is in the policies of the document with the container.
    fn own(&self) -> String {
        let url = Url::parse(&self.record.url, None);
        let url = url.filter(|url| matches!(url.scheme(), "http" | "https"));
        match (url, self.around) {
            (Some(url), _) => serialized_origin(&origin_of_url(&url)),
            (None, around) => around.map_or(String::new(), |of| of.own.clone()),
        }
    }

    fn framed(
        &self,
        (around, policies): (Around, Vec<(bool, String)>),
        origin: Origin,
        response: Response,
        base: String,
    ) -> Came {
        let essence = response.computed_type.split(';').next().unwrap_or_default();
        if Comes::of(essence).is_none() {
            return Came::Nothing;
        }
        let top = self.top_level_site.to_owned();
        // HTML §7.1.7 "policy container": a `srcdoc` document has its container's.
        let policy = match base.is_empty() {
            true => stated_policy(&response.headers).unwrap_or_default(),
            false => self.record.referrer_policy,
        };
        let is_alone = matches!(origin, Origin::Opaque(_));
        let is_cross_site = self.record.is_cross_site || is_alone || site_of_origin(&origin) != top;
        // No response brought what the address itself has.
        let is_brought = super::requests::is_served(&response.url_list[0]);
        let document = visit::Document {
            status: if is_brought { response.status } else { 0 },
            referrer: response.referrer.unwrap_or_default(),
            refresh: isomorphic(&get(&response.headers, "Refresh").unwrap_or_default()),
            policies,
            is_apart: false,
            record: DocumentRecord {
                name: self.record.name.clone(),
                url: response.url_list.last().expect("it has one").clone(),
                origin,
                referrer_policy: policy,
                record: DocRecord {
                    driven: false,
                    ..self.record.record
                },
                is_worker: false,
                is_cross_site,
            },
            computed_type: response.computed_type,
            body: response.body,
            stream: response.stream,
        };
        Came::Far(Box::new(Framed {
            around,
            document,
            base,
            top_level_site: top,
            size: Size {
                width: 0,
                height: 0,
            },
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
        let sandbox = of.around.sandbox.as_deref().map(Str::new);
        Ok(Within {
            around: List::new(around.ok_or(())?).ok_or(())?,
            // Whoever begins the document has them.
            windows: List::new(Vec::new()).ok_or(())?,
            others: List::new(Vec::new()).ok_or(())?,
            sandbox: match sandbox {
                Some(words) => Some(words.ok_or(())?),
                None => None,
            },
            is_cross_site: of.document.record.is_cross_site,
            site: Str::new(&of.top_level_site[..]).ok_or(())?,
            base: Str::new(&of.base[..]).ok_or(())?,
            own: Str::new(&of.around.own[..]).ok_or(())?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_may_do_what_every_sandbox_around_it_allows() {
        let of = |around: Option<&str>, own: Option<&str>| both(around, own);
        assert_eq!(of(None, None), None);
        assert_eq!(of(None, Some("")).as_deref(), Some(""));
        let words = "allow-scripts ALLOW-SAME-ORIGIN";
        let both = of(Some(words), None).expect("it is in one");
        assert_eq!(both, "allow-same-origin allow-scripts");
        assert_eq!(
            of(Some(words), Some("allow-scripts allow-forms")).as_deref(),
            Some("allow-scripts")
        );
    }
}
