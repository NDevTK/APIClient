//! The trusted zone's Fetch Metadata request fields and the request origin Fetch serializes into `Origin`.
//!
//! Fetch Metadata Request Headers §2 "Fetch Metadata Headers" (W3C Editor's Draft): Sec-Fetch-Dest, -Mode,
//! -Site and -User, appended for a request whose current URL is potentially trustworthy (§3 "Integration with
//! Fetch and HTML"). Fetch §2.2.5 "Requests": a request's redirect-taint, and serializing a request origin,
//! which answers "null" for a tainted one. Sites are the caller's: `site` answers a host's registrable domain
//! from the zone's Public Suffix List, or None for a host that has none.
//!
//! The wire order of these fields is the caller's, which the followed Chromium varies by request kind.
//!
//! Named residual. Not covered: Sec-Fetch-Storage-Access (Storage Access Headers), which the followed Chromium
//! sends as `active` on a credentialed cross-site request. Next diff: the field from the cookie jar's
//! third-party cookie state. Its absence shows as a cross-site credentialed request carrying no
//! Sec-Fetch-Storage-Access field where the followed Chromium's capture carries one.

/// HTML §7.1.1 "Origins": an opaque origin (identified by the zone's own id for it) or a tuple origin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    Opaque(u64),
    Tuple {
        scheme: String,
        host: String,
        port: Option<u16>,
    },
}

/// Fetch §2.2.5 "Requests": a request's mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    SameOrigin,
    NoCors,
    Cors,
    Navigate,
    Websocket,
}

impl Mode {
    fn token(self) -> &'static str {
        match self {
            Mode::SameOrigin => "same-origin",
            Mode::NoCors => "no-cors",
            Mode::Cors => "cors",
            Mode::Navigate => "navigate",
            Mode::Websocket => "websocket",
        }
    }
}

/// Fetch §2.2.5 "Requests": a request's destination.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Destination {
    /// The empty string: `fetch()`, XMLHttpRequest and the like, whose answer the page's own code reads.
    None,
    Audio,
    AudioWorklet,
    Document,
    Embed,
    Font,
    Frame,
    IFrame,
    Image,
    Json,
    Manifest,
    Object,
    PaintWorklet,
    Report,
    Script,
    ServiceWorker,
    SharedWorker,
    Style,
    Text,
    Track,
    Video,
    Worker,
    Xslt,
}

impl Destination {
    /// As the standard spells it.
    pub fn name(self) -> &'static str {
        match self {
            Destination::None => "",
            Destination::Audio => "audio",
            Destination::AudioWorklet => "audioworklet",
            Destination::Document => "document",
            Destination::Embed => "embed",
            Destination::Font => "font",
            Destination::Frame => "frame",
            Destination::IFrame => "iframe",
            Destination::Image => "image",
            Destination::Json => "json",
            Destination::Manifest => "manifest",
            Destination::Object => "object",
            Destination::PaintWorklet => "paintworklet",
            Destination::Report => "report",
            Destination::Script => "script",
            Destination::ServiceWorker => "serviceworker",
            Destination::SharedWorker => "sharedworker",
            Destination::Style => "style",
            Destination::Text => "text",
            Destination::Track => "track",
            Destination::Video => "video",
            Destination::Worker => "worker",
            Destination::Xslt => "xslt",
        }
    }

    /// The destination of a navigation request.
    pub fn is_navigation(self) -> bool {
        use Destination::*;
        matches!(self, Document | Embed | Frame | IFrame | Object)
    }

    /// "Script-like".
    pub fn is_script_like(self) -> bool {
        use Destination::*;
        matches!(
            self,
            AudioWorklet | PaintWorklet | Script | ServiceWorker | SharedWorker | Worker
        )
    }

    /// The destination of a subresource request but for the empty one, which is a `fetch()`'s too: the sets of the standard do not
    /// part its list.
    pub fn is_subresource(self) -> bool {
        use Destination::*;
        matches!(
            self,
            Audio
                | AudioWorklet
                | Font
                | Image
                | Json
                | Manifest
                | PaintWorklet
                | Script
                | Style
                | Text
                | Track
                | Video
                | Xslt
        )
    }
}

/// The facts of one request these algorithms read. `url_list` is the request's URL list as origins, the
/// current URL last; `origin` is the request's origin, never "client".
pub struct Request<'a> {
    pub url_list: &'a [Origin],
    pub origin: &'a Origin,
    pub mode: Mode,
    pub destination: Destination,
    /// The request's user-activation.
    pub user_activation: bool,
    /// A navigation the person caused through the user agent itself (typing an address, a bookmark):
    /// Fetch Metadata §2.3's "none" case.
    pub user_initiated: bool,
}

/// HTML §7.1.1 "Origins": same origin.
fn same_origin(a: &Origin, b: &Origin) -> bool {
    a == b
}

/// HTML §7.1.1 "Origins": same site. Two opaque origins are same site when they are the same origin; two tuple
/// origins when their schemes are equal and their hosts' sites (registrable domain, else the host) are equal.
fn same_site(a: &Origin, b: &Origin, site: &dyn Fn(&str) -> Option<String>) -> bool {
    match (a, b) {
        (Origin::Opaque(x), Origin::Opaque(y)) => x == y,
        (
            Origin::Tuple {
                scheme: sa,
                host: ha,
                ..
            },
            Origin::Tuple {
                scheme: sb,
                host: hb,
                ..
            },
        ) => {
            let of = |h: &str| site(h).unwrap_or_else(|| h.to_string());
            sa == sb && of(ha) == of(hb)
        }
        _ => false,
    }
}

/// Secure Contexts §3.1 "Is origin potentially trustworthy?".
pub fn potentially_trustworthy(o: &Origin) -> bool {
    match o {
        Origin::Opaque(_) => false,
        Origin::Tuple { scheme, host, .. } => {
            if scheme == "https" || scheme == "wss" || scheme == "file" {
                return true;
            }
            let h = host.trim_start_matches('[').trim_end_matches(']');
            if h == "::1" {
                return true;
            }
            let octets: Vec<&str> = h.split('.').collect();
            if octets.len() == 4
                && octets.iter().all(|p| p.parse::<u8>().is_ok())
                && octets[0] == "127"
            {
                return true;
            }
            h == "localhost" || h.ends_with(".localhost")
        }
    }
}

/// Fetch §2.2.5 "Requests": a request's redirect-taint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RedirectTaint {
    SameOrigin,
    SameSite,
    CrossSite,
}

/// Fetch §2.2.5 "Requests": compute the redirect-taint of a request.
pub fn redirect_taint(r: &Request, site: &dyn Fn(&str) -> Option<String>) -> RedirectTaint {
    let mut last: Option<&Origin> = None;
    let mut taint = RedirectTaint::SameOrigin;
    for url in r.url_list {
        let Some(l) = last else {
            last = Some(url);
            continue;
        };
        if !same_site(url, l, site) && !same_site(r.origin, l, site) {
            return RedirectTaint::CrossSite;
        }
        if !same_origin(url, l) && !same_origin(r.origin, l) {
            taint = RedirectTaint::SameSite;
        }
        last = Some(url);
    }
    taint
}

/// HTML §7.1.1 "Origins": the serialization of an origin.
pub fn serialize_origin(o: &Origin) -> String {
    match o {
        Origin::Opaque(_) => "null".to_string(),
        Origin::Tuple { scheme, host, port } => match port {
            Some(p) => format!("{scheme}://{host}:{p}"),
            None => format!("{scheme}://{host}"),
        },
    }
}

/// Fetch §2.2.5 "Requests": serializing a request origin.
pub fn serialize_request_origin(r: &Request, site: &dyn Fn(&str) -> Option<String>) -> String {
    if redirect_taint(r, site) != RedirectTaint::SameOrigin {
        return "null".to_string();
    }
    serialize_origin(r.origin)
}

/// Fetch Metadata §3 "Integration with Fetch and HTML": the Sec-Fetch-* fields for `r`, in the order the
/// specification sets them (§2.1 Dest, §2.2 Mode, §2.3 Site, §2.4 User), as structured-field serializations.
/// None for a request whose current URL is not potentially trustworthy, which carries none.
pub fn metadata_fields(
    r: &Request,
    site: &dyn Fn(&str) -> Option<String>,
) -> Option<Vec<(&'static str, String)>> {
    let current = r
        .url_list
        .last()
        .expect("a request's URL list is never empty");
    if !potentially_trustworthy(current) {
        return None;
    }
    let navigation = r.destination.is_navigation();
    debug_assert!(
        !r.user_initiated || navigation,
        "only a navigation is caused through the user agent itself"
    );
    let mut fields = Vec::with_capacity(4);
    // §2.1: the destination, with the empty string as "empty".
    let dest = match r.destination {
        Destination::None => "empty",
        destination => destination.name(),
    };
    fields.push(("Sec-Fetch-Dest", dest.to_string()));
    // §2.2: the mode.
    fields.push(("Sec-Fetch-Mode", r.mode.token().to_string()));
    // §2.3: same-origin, none for a user-initiated navigation, else the relation over the URL list.
    let mut value = "same-origin";
    if r.user_initiated {
        value = "none";
    } else {
        for url in r.url_list {
            if same_origin(url, r.origin) {
                continue;
            }
            value = "cross-site";
            if !same_site(r.origin, url, site) {
                break;
            }
            value = "same-site";
        }
    }
    fields.push(("Sec-Fetch-Site", value.to_string()));
    // §2.4: a navigation request with user activation only.
    if navigation && r.user_activation {
        fields.push(("Sec-Fetch-User", "?1".to_string()));
    }
    Some(fields)
}

#[cfg(test)]
mod chrome_rows;
