//! One network partition's sends through libcurl-impersonate (curl over BoringSSL and nghttp2, configured to the
//! followed Chrome's wire by `chrome_wire`). The zone computes every header for the one request, Origin, Referer
//! and Cookie included; this adds only the framing fields below and keeps no cookies. The body
//! returns with its content codings decoded, as the followed Chromium's network service decodes them (Fetch
//! §4.7 HTTP-network fetch: a response's body is its bytes after "handle content codings"), its header list as
//! the server sent it.
//!
//! A cleartext send is HTTP/1.1, whose head starts with the two fields Chromium's HttpNetworkTransaction puts
//! first (`Host`, then `Connection: keep-alive`), the zone's fields following as it spelled them. A TLS send
//! is HTTP/2, its `Cookie` one field per cookie-pair.
//!
//! Named residual. Not covered: a TLS send ALPN takes to HTTP/1.1, whose head lacks the leading `Host` and
//! `Connection`, keeps `priority` and splits `Cookie`. Next diff: the head chosen once the protocol is known.
//! Its absence shows as an HTTP/1.1-only TLS server receiving `priority`, and `Host` after Chrome's fields.

use std::ffi::{CStr, CString, c_char, c_long, c_void};
use std::ptr::{self, NonNull};
use std::sync::Once;

use apiclient_net::{Header, Protocol, Reply, Request, SendError};

use crate::{chrome_wire, curl};

/// The sends of one network partition (Fetch §2.7 Network partition keys: here the top-level site), which own
/// its connections. curl keeps an easy handle's connection cache and TLS session cache on the handle, so one
/// handle per partition pools connections within it and never across one.
pub struct Partition {
    h: NonNull<curl::Curl>,
    resolve: *mut curl::Slist,
    error: Box<[c_char; curl::CURL_ERROR_SIZE as usize]>,
}

static GLOBAL_INIT: Once = Once::new();

/// RFC 9110 §5.6.2 Tokens: `tchar`.
fn is_tchar(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b)
}

fn is_token(s: &[u8]) -> bool {
    !s.is_empty() && s.iter().all(|&b| is_tchar(b))
}

/// Fetch §2.2.2 Headers: a header value has no leading or trailing HTTP tab or space bytes and contains no NUL
/// or HTTP newline bytes.
fn is_header_value(v: &[u8]) -> bool {
    let ws = |b: &u8| *b == b' ' || *b == b'\t';
    !v.first().is_some_and(ws)
        && !v.last().is_some_and(ws)
        && !v.iter().any(|&b| b == 0 || b == b'\r' || b == b'\n')
}

/// HTTP whitespace (Fetch §2.2 HTTP): tab or space; the optional whitespace around a field line value
/// (RFC 9112 §5.1 Field Line Parsing) is these.
/// The host and port of a URL the zone serialized (URL Standard §4.5 URL serializing omits a default port), its
/// userinfo dropped: a request target's `Host` (RFC 9112 §3.2).
fn authority(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let a = &rest[..end];
    a.rsplit_once('@').map_or(a, |(_, h)| h)
}

/// A `Cookie` value's cookie-pairs, each a field of its own over HTTP/2: split at `;` and trimmed of spaces, as
/// Chromium's HPACK encoder (quiche's CookieToCrumbs) splits it, empty pairs dropped.
fn cookie_crumbs(v: &[u8]) -> impl Iterator<Item = &[u8]> {
    v.split(|&b| b == b';')
        .map(|c| c.trim_ascii())
        .filter(|c| !c.is_empty())
}

fn trim_ows(mut v: &[u8]) -> &[u8] {
    while let [b' ' | b'\t', rest @ ..] = v {
        v = rest;
    }
    while let [rest @ .., b' ' | b'\t'] = v {
        v = rest;
    }
    v
}

/// What the header and body callbacks build during one perform.
#[derive(Default)]
struct Collect {
    headers: Vec<Header>,
    trailers: Vec<Header>,
    body: Vec<u8>,
    /// A reply line that is no field line, which ends the transfer as a network error.
    malformed: Option<String>,
}

extern "C" fn on_body(data: *const c_char, size: usize, n: usize, ctx: *mut c_void) -> usize {
    let len = size
        .checked_mul(n)
        .expect("libcurl hands a chunk whose length fits usize");
    // SAFETY: `ctx` is the CURLOPT_WRITEDATA `send` set to its own live `Collect` for this perform, and curl
    // calls this only within that perform; `data` holds `len` bytes for the call's duration.
    let (c, bytes) = unsafe {
        (
            &mut *ctx.cast::<Collect>(),
            std::slice::from_raw_parts(data.cast::<u8>(), len),
        )
    };
    c.body.extend_from_slice(bytes);
    len
}

/// Each line of the reply's head, and of its trailer section once body bytes arrived. An interim (1xx)
/// response's fields are discarded when the next status line starts.
extern "C" fn on_header(data: *const c_char, size: usize, n: usize, ctx: *mut c_void) -> usize {
    let len = size
        .checked_mul(n)
        .expect("libcurl hands a header line whose length fits usize");
    // SAFETY: as in `on_body`, `ctx` is `send`'s live `Collect` (CURLOPT_HEADERDATA) and `data` holds `len` bytes.
    let (c, line) = unsafe {
        (
            &mut *ctx.cast::<Collect>(),
            std::slice::from_raw_parts(data.cast::<u8>(), len),
        )
    };
    let line = line.strip_suffix(b"\n").unwrap_or(line);
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    if line.starts_with(b"HTTP/") {
        c.headers.clear();
        return len;
    }
    if line.is_empty() {
        return len;
    }
    let fields = if c.body.is_empty() {
        &mut c.headers
    } else {
        &mut c.trailers
    };
    // RFC 9112 §5.2 Obsolete Line Folding: a user agent replaces each obs-fold with one or more SP.
    if let [b' ' | b'\t', ..] = line {
        let Some(last) = fields.last_mut() else {
            c.malformed = Some("a reply's first field line is a continuation line".to_owned());
            return 0;
        };
        last.value.push(b' ');
        last.value.extend_from_slice(trim_ows(line));
        return len;
    }
    let Some(colon) = line.iter().position(|&b| b == b':') else {
        c.malformed = Some(format!(
            "a reply field line with no colon: {:?}",
            String::from_utf8_lossy(line)
        ));
        return 0;
    };
    fields.push(Header {
        name: line[..colon].to_vec(),
        value: trim_ows(&line[colon + 1..]).to_vec(),
    });
    len
}

impl Partition {
    /// A partition whose connections verify servers against the CA bundle `ca_bundle`.
    pub fn new(ca_bundle: &CStr) -> Partition {
        GLOBAL_INIT.call_once(|| {
            // SAFETY: curl_global_init runs once, before any other curl call, as curl requires.
            let rc = unsafe { curl::curl_global_init(curl::CURL_GLOBAL_DEFAULT as c_long) };
            assert!(
                rc == curl::code(curl::CURLE_OK),
                "libcurl's global initialization failed: {rc}"
            );
        });
        // SAFETY: curl_easy_init has no preconditions once global init has run; null is handled below.
        let h = NonNull::new(unsafe { curl::curl_easy_init() })
            .expect("out of memory creating a network partition");
        let p = Partition {
            h,
            resolve: ptr::null_mut(),
            error: Box::new([0; curl::CURL_ERROR_SIZE as usize]),
        };
        chrome_wire::apply(&p);
        // curl's own cookie engine stays off (no CURLOPT_COOKIEFILE): the zone's jar for this partition writes
        // the Cookie header and reads Set-Cookie from the reply. Redirects are not followed, so a 3xx is a reply
        // and the zone judges the next hop. curl decodes a coding only once CURLOPT_ACCEPT_ENCODING names the
        // ones it may; the field itself is the zone's, so curl's own is removed where the zone composed none.
        p.set_static_str(curl::CURLOPT_ACCEPT_ENCODING, c"gzip, deflate, br, zstd");
        p.set_long(curl::CURLOPT_HTTP_CONTENT_DECODING, 1);
        p.set_long(curl::CURLOPT_HTTP_TRANSFER_DECODING, 1);
        p.set_long(curl::CURLOPT_FOLLOWLOCATION, 0);
        p.set_ptr(curl::CURLOPT_ERRORBUFFER, p.error.as_ptr().cast());
        p.set_ptr(curl::CURLOPT_CAINFO, ca_bundle.as_ptr().cast());
        p
    }

    /// Sets a `long` option; the option's number must say it takes one.
    pub(crate) fn set_long(&self, opt: i64, v: c_long) {
        assert!(
            (0..10000).contains(&opt),
            "curl option {opt} does not take a long"
        );
        // SAFETY: `h` is this partition's live handle and `opt` takes a long, which is what is passed.
        let rc = unsafe { curl::curl_easy_setopt(self.h.as_ptr(), curl::code(opt), v) };
        assert!(
            rc == curl::code(curl::CURLE_OK),
            "libcurl-impersonate refused option {opt}={v}: {rc}"
        );
    }

    /// Sets an object-pointer option. The caller keeps what `v` points at alive for as long as curl may read it.
    fn set_ptr(&self, opt: i64, v: *const c_void) {
        assert!(
            (10000..20000).contains(&opt),
            "curl option {opt} does not take an object pointer"
        );
        // SAFETY: `h` is live and `opt` takes an object pointer; the pointee's lifetime is the caller's contract.
        let rc = unsafe { curl::curl_easy_setopt(self.h.as_ptr(), curl::code(opt), v) };
        assert!(
            rc == curl::code(curl::CURLE_OK),
            "libcurl-impersonate refused option {opt}: {rc}"
        );
    }

    /// Sets a string option from a static string, so its lifetime never depends on whether curl copies it.
    pub(crate) fn set_static_str(&self, opt: i64, v: &'static CStr) {
        self.set_ptr(opt, v.as_ptr().cast());
    }

    fn set_callback(&self, opt: i64, f: curl::WriteCallback) {
        assert!(
            (20000..30000).contains(&opt),
            "curl option {opt} does not take a function pointer"
        );
        // SAFETY: `h` is live and `opt` takes a function of curl_write_callback's shape, which `f` is.
        let rc = unsafe { curl::curl_easy_setopt(self.h.as_ptr(), curl::code(opt), f) };
        assert!(
            rc == curl::code(curl::CURLE_OK),
            "libcurl refused callback option {opt}: {rc}"
        );
    }

    pub(crate) fn set_ssl_ctx_callback(&self, f: curl::SslCtxCallback) {
        let opt = curl::CURLOPT_SSL_CTX_FUNCTION;
        assert!(
            (20000..30000).contains(&opt),
            "curl option {opt} does not take a function pointer"
        );
        // SAFETY: `h` is live and CURLOPT_SSL_CTX_FUNCTION takes a function of curl_ssl_ctx_callback's shape.
        let rc = unsafe { curl::curl_easy_setopt(self.h.as_ptr(), curl::code(opt), f) };
        assert!(
            rc == curl::code(curl::CURLE_OK),
            "libcurl refused CURLOPT_SSL_CTX_FUNCTION: {rc}"
        );
    }

    fn set_off(&self, opt: i64, v: i64) {
        assert!(
            (30000..40000).contains(&opt),
            "curl option {opt} does not take a curl_off_t"
        );
        // SAFETY: `h` is live and `opt` takes a curl_off_t, a 64-bit integer on every platform curl.h names.
        let rc = unsafe { curl::curl_easy_setopt(self.h.as_ptr(), curl::code(opt), v) };
        assert!(
            rc == curl::code(curl::CURLE_OK),
            "libcurl refused option {opt}={v}: {rc}"
        );
    }

    fn info_long(&self, info: i64) -> i64 {
        let mut v: c_long = 0;
        // SAFETY: `h` is live and `info` is a CURLINFO_LONG item, answered through a pointer to a long.
        let rc = unsafe {
            curl::curl_easy_getinfo(self.h.as_ptr(), curl::code(info), &mut v as *mut c_long)
        };
        assert!(
            rc == curl::code(curl::CURLE_OK),
            "libcurl answered no info {info}: {rc}"
        );
        #[allow(
            clippy::useless_conversion,
            reason = "a C long is 32 bits on some targets"
        )]
        let v = i64::from(v);
        v
    }

    /// Test endpoints only: resolves `host:port:address` in this partition (CURLOPT_RESOLVE). The product never
    /// asks it.
    pub fn endpoint_for_test(&mut self, host_port_address: &str) {
        let hpa = CString::new(host_port_address).expect("a test endpoint holds no NUL");
        // SAFETY: curl_slist_append copies `hpa` into a list node; the list is this partition's until Drop.
        self.resolve = unsafe { curl::curl_slist_append(self.resolve, hpa.as_ptr()) };
        assert!(
            !self.resolve.is_null(),
            "out of memory adding a test endpoint"
        );
        self.set_ptr(curl::CURLOPT_RESOLVE, self.resolve.cast());
    }

    /// Sends `r` in this partition and answers its reply.
    pub fn send(&mut self, r: &Request) -> Result<Reply, SendError> {
        assert!(
            (1..=256).contains(&r.priority_weight),
            "an HTTP/2 weight is 1 to 256 (RFC 9113 §6.2 HEADERS), and the zone computed {}",
            r.priority_weight
        );
        let refuse = |why: String| Err(SendError::Refused(why));
        if !is_token(r.method.as_bytes()) {
            return refuse(format!(
                "the method {:?} is not a method (Fetch §2.2.1 Methods)",
                r.method
            ));
        }
        let get = r.method == "GET";
        let head = r.method == "HEAD";
        if (get || head) && r.body.is_some() {
            return refuse(format!("a {} request has a body", r.method));
        }
        // Chrome speaks HTTP/1.1 over cleartext and never asks to upgrade it to HTTP/2; HTTP/2 comes from ALPN over
        // TLS. The `priority` field is HTTP/2's (net/spdy/spdy_http_utils.cc appends it there), and a bodyless
        // request other than a POST or PUT carries no Content-Length (Fetch §4.6 HTTP-network-or-cache fetch).
        // Measured against Chrome for Testing 155.0.8059.84 over cleartext HTTP/1.1 (lane host7, 2026-11-28).
        let cleartext = r.url.starts_with("http:");
        let bodyless = r.body.is_none() && r.method != "POST" && r.method != "PUT";
        let Ok(url) = CString::new(r.url.as_str()) else {
            return refuse("the URL holds a NUL byte".to_owned());
        };
        let method = CString::new(r.method.as_str()).expect("a token holds no NUL");
        let mut lines = Vec::with_capacity(r.headers.len() + 6);
        let mut order = Vec::new();
        // RFC 9112 §3.2 Request Target's `Host`, the URL's serialized host and port, and the persistent
        // connection Chromium asks for, ahead of the zone's fields (CfT 155's capture, lane host7).
        let h1_head: Vec<Header> = if cleartext {
            vec![
                Header {
                    name: b"Host".to_vec(),
                    value: authority(&r.url).as_bytes().to_vec(),
                },
                Header {
                    name: b"Connection".to_vec(),
                    value: b"keep-alive".to_vec(),
                },
            ]
        } else {
            Vec::new()
        };
        if r.headers.iter().any(|h| {
            h.name.eq_ignore_ascii_case(b"host") || h.name.eq_ignore_ascii_case(b"connection")
        }) {
            return refuse(
                "the zone composed a field the network layer frames (Host, Connection)".to_owned(),
            );
        }
        // Over HTTP/2 the `Cookie` field goes as one field per cookie-pair, which RFC 9113 §8.2.3 Compressing the
        // Cookie Header Field allows and Chrome for Testing 155.0.8059.84 does (lane host8's capture, 2026-11-29).
        let mut fields: Vec<Header> = h1_head;
        for h in r
            .headers
            .iter()
            .filter(|h| !(cleartext && h.name.eq_ignore_ascii_case(b"priority")))
        {
            if !cleartext && h.name.eq_ignore_ascii_case(b"cookie") {
                fields.extend(cookie_crumbs(&h.value).map(|v| Header {
                    name: h.name.clone(),
                    value: v.to_vec(),
                }));
            } else {
                fields.push(h.clone());
            }
        }
        for h in &fields {
            if !is_token(&h.name) || !is_header_value(&h.value) {
                return refuse(format!(
                    "{:?}: {:?} is not a header (Fetch §2.2.2 Headers)",
                    String::from_utf8_lossy(&h.name),
                    String::from_utf8_lossy(&h.value)
                ));
            }
            // `name;` is curl's spelling of a header with an empty value; `name:` would remove it.
            let mut line = h.name.clone();
            if h.value.is_empty() {
                line.push(b';');
            } else {
                line.extend_from_slice(b": ");
                line.extend_from_slice(&h.value);
            }
            lines.push(CString::new(line).expect("a token and a header value hold no NUL"));
            // curl-impersonate's order names each field once (it refuses a repeated name), and places every
            // field of that name, in list order, at its first position.
            let lower = h.name.to_ascii_lowercase();
            if !order.split(|&b| b == b',').any(|n| n == lower.as_slice()) {
                if !order.is_empty() {
                    order.push(b',');
                }
                order.extend(lower);
            }
        }
        // What curl would add of its own to a request the zone composed without it.
        for default in ["Accept", "Accept-Encoding", "Content-Type", "Expect"] {
            if !r
                .headers
                .iter()
                .any(|h| h.name.eq_ignore_ascii_case(default.as_bytes()))
            {
                lines.push(CString::new(format!("{default}:")).expect("a literal holds no NUL"));
            }
        }
        let order = CString::new(order).expect("tokens hold no NUL");
        let mut list: *mut curl::Slist = ptr::null_mut();
        for l in &lines {
            // SAFETY: curl_slist_append copies `l`; the list is freed below, after the perform that reads it.
            list = unsafe { curl::curl_slist_append(list, l.as_ptr()) };
            assert!(!list.is_null(), "out of memory composing a request");
        }

        let mut c = Collect::default();
        let collect: *mut Collect = &mut c;
        self.set_ptr(curl::CURLOPT_URL, url.as_ptr().cast());
        let version = if cleartext {
            curl::CURL_HTTP_VERSION_1_1
        } else {
            curl::CURL_HTTP_VERSION_2_0
        };
        self.set_long(curl::CURLOPT_HTTP_VERSION, version as c_long);
        self.set_ptr(curl::CURLOPT_HTTPHEADER, list.cast());
        // curl-impersonate refuses an empty order; a request with no header field has no order to state.
        let order_ptr = if order.as_bytes().is_empty() {
            ptr::null()
        } else {
            order.as_ptr()
        };
        self.set_ptr(curl::CURLOPT_HTTPHEADER_ORDER, order_ptr.cast());
        self.set_long(curl::CURLOPT_STREAM_WEIGHT, c_long::from(r.priority_weight));
        self.set_callback(curl::CURLOPT_WRITEFUNCTION, on_body);
        self.set_ptr(curl::CURLOPT_WRITEDATA, collect.cast());
        self.set_callback(curl::CURLOPT_HEADERFUNCTION, on_header);
        self.set_ptr(curl::CURLOPT_HEADERDATA, collect.cast());
        // CURLOPT_HTTPGET also clears CURLOPT_NOBODY, so HEAD's NOBODY is set after it.
        if get || head {
            self.set_long(curl::CURLOPT_HTTPGET, 1);
            self.set_long(curl::CURLOPT_NOBODY, c_long::from(head));
            self.set_ptr(curl::CURLOPT_CUSTOMREQUEST, ptr::null());
        } else if bodyless {
            self.set_long(curl::CURLOPT_HTTPGET, 1);
            self.set_long(curl::CURLOPT_NOBODY, 0);
            self.set_ptr(curl::CURLOPT_CUSTOMREQUEST, method.as_ptr().cast());
        } else {
            let body = r.body.as_deref().unwrap_or_default();
            self.set_long(curl::CURLOPT_NOBODY, 0);
            self.set_off(
                curl::CURLOPT_POSTFIELDSIZE_LARGE,
                i64::try_from(body.len()).expect("a body fits curl_off_t"),
            );
            self.set_ptr(curl::CURLOPT_POSTFIELDS, body.as_ptr().cast());
            self.set_ptr(curl::CURLOPT_CUSTOMREQUEST, method.as_ptr().cast());
        }
        self.error[0] = 0;
        // SAFETY: `h` is live; every pointer set above (the URL, the header list and order, the body, `c`)
        // outlives this call, and the ones curl does not copy are cleared before they are dropped.
        let rc = unsafe { curl::curl_easy_perform(self.h.as_ptr()) };
        self.set_ptr(curl::CURLOPT_HTTPHEADER, ptr::null());
        self.set_ptr(curl::CURLOPT_POSTFIELDS, ptr::null());
        self.set_ptr(curl::CURLOPT_WRITEDATA, ptr::null());
        self.set_ptr(curl::CURLOPT_HEADERDATA, ptr::null());
        // SAFETY: `list` was built above, is no longer set on the handle, and is freed once.
        unsafe { curl::curl_slist_free_all(list) };
        if let Some(why) = c.malformed {
            return Err(SendError::Network(why));
        }
        if rc != curl::code(curl::CURLE_OK) {
            return Err(SendError::Network(self.error_text(rc)));
        }
        let status = u16::try_from(self.info_long(curl::CURLINFO_RESPONSE_CODE))
            .expect("libcurl answers a three-digit status for a completed transfer");
        let protocol = match self.info_long(curl::CURLINFO_HTTP_VERSION) {
            v if v == curl::CURL_HTTP_VERSION_2_0 => Protocol::H2,
            v if v == curl::CURL_HTTP_VERSION_1_1 => Protocol::Http11,
            v if v == curl::CURL_HTTP_VERSION_1_0 => Protocol::Http10,
            v => panic!("libcurl answered HTTP version {v}, which this partition never offers"),
        };
        Ok(Reply {
            status,
            protocol,
            headers: c.headers,
            trailers: c.trailers,
            body: c.body,
        })
    }

    /// curl's message for `rc`, with the detail its error buffer holds for this perform.
    fn error_text(&self, rc: i32) -> String {
        // SAFETY: curl_easy_strerror answers a static NUL-terminated string for any code.
        let what = unsafe { CStr::from_ptr(curl::curl_easy_strerror(rc)) }.to_string_lossy();
        // SAFETY: the error buffer is CURL_ERROR_SIZE bytes curl writes NUL-terminated, cleared before perform.
        let detail = unsafe { CStr::from_ptr(self.error.as_ptr()) }.to_string_lossy();
        if detail.is_empty() {
            what.into_owned()
        } else {
            format!("{what}: {detail}")
        }
    }
}

impl Drop for Partition {
    fn drop(&mut self) {
        // SAFETY: the handle and the resolve list are this partition's own, and nothing uses them after Drop.
        unsafe {
            curl::curl_easy_cleanup(self.h.as_ptr());
            curl::curl_slist_free_all(self.resolve);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::authority;

    #[test]
    fn request_target_host() {
        assert_eq!(authority("http://127.0.0.1:40543/a?b#c"), "127.0.0.1:40543");
        assert_eq!(authority("http://u:p@a.test/"), "a.test");
        assert_eq!(authority("http://[::1]:8080"), "[::1]:8080");
        assert_eq!(authority("http://a.test?q"), "a.test");
    }

    #[test]
    fn cookie_crumbs_split_at_semicolons() {
        let c: Vec<&[u8]> = super::cookie_crumbs(b"a=1; b=2;c=3; ").collect();
        assert_eq!(c, [b"a=1".as_slice(), b"b=2", b"c=3"]);
    }
}
