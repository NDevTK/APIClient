//! The network process's TLS sends through libcurl-impersonate (curl over BoringSSL and nghttp2, configured to
//! the followed Chrome's wire by `chrome_wire`), every one in flight at once on one curl multi handle, each
//! answered as its transfer ends; cleartext sends run on the process's own stack (url_request_http_job.rs). The
//! zone computes every header for the one request, Origin, Referer and Cookie included, but the `priority` an
//! HTTP/2 stream derives from the request's priority; this keeps no cookies.
//! The body returns with its content codings decoded, as the followed Chromium's network service decodes them
//! (Fetch §4.7 HTTP-network fetch: a response's body is its bytes after "handle content codings"), its header
//! list as the server sent it. A TLS send is HTTP/2, its `Cookie` one field per cookie-pair.
//!
//! Named residual. Not covered: a TLS send ALPN takes to HTTP/1.1, whose head lacks the leading `Host` and
//! `Connection`, keeps `priority` and splits `Cookie`. Next diff: the head chosen once the protocol is known.
//! Its absence shows as an HTTP/1.1-only TLS server receiving `priority`, and `Host` after Chrome's fields.

use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_int, c_long, c_short, c_void};
use std::ptr::{self, NonNull};

use apiclient_net::{Header, PrivacyMode, Protocol, Reply, Request, SendError};
use apiclient_net_stack::quic::quic_http_utils::convert_request_priority_to_quic_priority;
use apiclient_net_stack::quiche::http2::core::spdy_protocol::spdy3_priority_to_http2_weight;
use apiclient_net_stack::quiche::quic::core::quic_stream_priority::{
    HttpStreamPriority, serialize_priority_field_value,
};
use apiclient_net_stack::spdy::spdy_http_utils::{
    HTTP2_PRIORITY_HEADER, convert_request_priority_to_spdy_priority,
};

use crate::broker::Broker;
use crate::request_check::refusal;
use crate::{chrome_wire, curl};

/// One send as the zone handed it: the request, its partition and privacy mode, its proxy (None for direct) and
/// the `host:port`
/// its new connections reach.
pub struct Send {
    pub partition: String,
    pub privacy_mode: PrivacyMode,
    pub request: Request,
    pub proxy: Option<String>,
    pub peer: String,
}

/// One network partition (Fetch §2.7 Network partition keys: here the top-level site) at one privacy mode: a
/// curl share handle holding its connection pool, TLS session cache and DNS cache, which every send of the
/// partition at that mode uses and no other's does, as Chrome keys a socket group and a TLS session by both.
pub struct Partition {
    share: NonNull<curl::Share>,
}

impl Partition {
    fn new() -> Partition {
        // SAFETY: curl_share_init has no preconditions once global init has run; null is handled below.
        let share = NonNull::new(unsafe { curl::curl_share_init() })
            .expect("out of memory creating a network partition");
        for data in [
            curl::CURL_LOCK_DATA_CONNECT,
            curl::CURL_LOCK_DATA_SSL_SESSION,
            curl::CURL_LOCK_DATA_DNS,
        ] {
            // SAFETY: `share` is live and CURLSHOPT_SHARE takes a curl_lock_data, passed as an int.
            let rc = unsafe {
                curl::curl_share_setopt(
                    share.as_ptr(),
                    curl::code(curl::CURLSHOPT_SHARE),
                    curl::code(data),
                )
            };
            assert!(
                rc == curl::code(curl::CURLSHE_OK),
                "libcurl-impersonate refused to share {data}: {rc}"
            );
        }
        Partition { share }
    }
}

impl Drop for Partition {
    fn drop(&mut self) {
        // SAFETY: the share is this partition's own; the stack removed every handle that used it before dropping
        // it.
        unsafe { curl::curl_share_cleanup(self.share.as_ptr()) };
    }
}

/// Proof that libcurl's global initialization ran, once, in this process: what `Stack::new` takes.
pub struct Curl {
    _private: (),
}

/// libcurl's global initialization (curl_global_init), which sets up process-wide state from system libraries
/// (on Windows, Winsock's WSAStartup and SSPI among them). It runs before the network role's lockdown, under the
/// initial token, as Chromium's sandboxed targets load such libraries before their token is lowered. Called
/// once.
pub fn global_init() -> Curl {
    static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    assert!(
        !DONE.swap(true, std::sync::atomic::Ordering::SeqCst),
        "libcurl's global initialization runs once per process"
    );
    // SAFETY: curl_global_init runs once, before any other curl call, as curl requires.
    let rc = unsafe { curl::curl_global_init(curl::CURL_GLOBAL_DEFAULT as c_long) };
    assert!(
        rc == curl::code(curl::CURLE_OK),
        "libcurl's global initialization failed: {rc}"
    );
    Curl { _private: () }
}

/// A `Cookie` value's cookie-pairs, each a field of its own over HTTP/2: split at `;` and trimmed of spaces, as
/// Chromium's HPACK encoder (quiche's CookieToCrumbs) splits it, empty pairs dropped.
fn cookie_crumbs(v: &[u8]) -> impl Iterator<Item = &[u8]> {
    v.split(|&b| b == b';')
        .map(|c| c.trim_ascii())
        .filter(|c| !c.is_empty())
}

/// What an HTTP/2 stream derives from `r`'s priority: the RFC 9218 `priority` field spdy_http_utils'
/// CreateSpdyHeadersFromHttpRequest appends after the request's own fields, unless the request set one or the
/// priority states only RFC 9218's defaults, and the HEADERS weight SpdySession::CreateHeaders sends
/// (Spdy3PriorityToHttp2Weight of ConvertRequestPriorityToSpdyPriority).
fn http2_priority(r: &Request) -> (Option<Header>, u16) {
    let value = serialize_priority_field_value(HttpStreamPriority {
        urgency: i32::from(convert_request_priority_to_quic_priority(r.priority)),
        incremental: r.priority_incremental,
    });
    let set = r
        .headers
        .iter()
        .any(|h| h.name.eq_ignore_ascii_case(HTTP2_PRIORITY_HEADER));
    let field = (!set && !value.is_empty()).then(|| Header {
        name: HTTP2_PRIORITY_HEADER.to_vec(),
        value: value.into_bytes(),
    });
    let weight =
        spdy3_priority_to_http2_weight(convert_request_priority_to_spdy_priority(r.priority));
    let weight = u16::try_from(weight).expect("an HTTP/2 weight is 1 to 256");
    (field, weight)
}

/// HTTP whitespace (Fetch §2.2 HTTP), tab or space, trimmed from around a field line value (RFC 9112 §5.1
/// Field Line Parsing).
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
    // SAFETY: `ctx` is the CURLOPT_WRITEDATA a Transfer set to its own boxed `Collect`, which lives until the
    // transfer is dropped after its handle left the multi handle; `data` holds `len` bytes for the call.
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
    // SAFETY: as in `on_body`, `ctx` is the transfer's live `Collect` (CURLOPT_HEADERDATA); `data` holds `len`.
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

/// How much of one send's request curl has handed to its connection, as CURLOPT_DEBUGFUNCTION reports it: the
/// request head as curl formats it (an HTTP/1.1 head, which its HTTP/2 filter turns into a HEADERS frame), then
/// the body. A proxy's CONNECT head precedes it on a tunnel and is no part of it.
struct Sent {
    /// The head written so far, until its blank line ends it.
    head: Vec<u8>,
    head_done: bool,
    /// Body bytes written, of `body_len`.
    body: usize,
    body_len: usize,
    /// Whether the process has stated the send written (FromProcess::Written).
    stated: bool,
}

impl Sent {
    fn written(&self) -> bool {
        self.head_done && self.body == self.body_len
    }
}

/// CURLOPT_DEBUGFUNCTION: the request bytes curl handed the connection (request.c's xfer_send reports a write
/// the connection's filters accepted: over HTTP/1.1 the socket or its TLS layer, over HTTP/2 the connection's
/// HTTP/2 session, which frames them as flow control allows). Every other kind of report is ignored.
extern "C" fn on_debug(
    _h: *mut curl::Curl,
    kind: c_int,
    data: *const c_char,
    size: usize,
    ctx: *mut c_void,
) -> c_int {
    let kind = i64::from(kind);
    if kind != curl::CURLINFO_HEADER_OUT && kind != curl::CURLINFO_DATA_OUT {
        return 0;
    }
    // SAFETY: `ctx` is the CURLOPT_DEBUGDATA a Transfer set to its own boxed `Sent`, live while its handle is on
    // the multi handle; `data` holds `size` bytes for the call.
    let (s, bytes) = unsafe {
        (
            &mut *ctx.cast::<Sent>(),
            std::slice::from_raw_parts(data.cast::<u8>(), size),
        )
    };
    if kind == curl::CURLINFO_HEADER_OUT {
        assert!(
            !s.head_done,
            "libcurl wrote request head bytes after the head's blank line"
        );
        s.head.extend_from_slice(bytes);
        if s.head.ends_with(b"\r\n\r\n") {
            if s.head.starts_with(b"CONNECT ") {
                s.head.clear();
            } else {
                s.head_done = true;
            }
        }
    } else {
        assert!(
            s.head_done && s.body + size <= s.body_len,
            "libcurl wrote {size} body bytes after {} of {}, its head {}",
            s.body,
            s.body_len,
            if s.head_done {
                "written"
            } else {
                "not yet written"
            }
        );
        s.body += size;
    }
    0
}

/// What a send's new connection asks the zone through: the send's id, the broker, and the zone's reason when it
/// made no connection.
struct Open {
    send: u64,
    broker: *const Broker,
    refused: Option<String>,
}

/// CURLOPT_OPENSOCKETFUNCTION: in place of socket(2) and connect(2), the zone's socket for the send, connected
/// to the peer the zone decided for it. The address curl resolved is the stand-in `Transfer::new` gives it and
/// is neither read nor connected to; curl's record of the peer keeps it.
extern "C" fn open_socket(ctx: *mut c_void, purpose: c_int, _address: *mut c_void) -> curl::Socket {
    assert!(
        i64::from(purpose) == curl::CURLSOCKTYPE_IPCXN,
        "libcurl asked a socket for purpose {purpose}, where it opens only IP connections"
    );
    // SAFETY: `ctx` is the CURLOPT_OPENSOCKETDATA a Transfer set to its own boxed `Open`, live while its handle is
    // on the multi handle, and its broker is the stack's, which outlives every transfer.
    let o = unsafe { &mut *ctx.cast::<Open>() };
    // SAFETY: as above.
    match unsafe { &*o.broker }.connect(o.send) {
        Ok(s) => into_curl_socket(s),
        Err(why) => {
            o.refused = Some(why);
            curl::SOCKET_BAD
        }
    }
}

/// The socket as curl's `curl_socket_t`, which curl then owns and closes.
#[cfg(unix)]
fn into_curl_socket(s: std::net::TcpStream) -> curl::Socket {
    std::os::fd::IntoRawFd::into_raw_fd(s)
}

#[cfg(windows)]
fn into_curl_socket(s: std::net::TcpStream) -> curl::Socket {
    std::os::windows::io::IntoRawSocket::into_raw_socket(s) as curl::Socket
}

/// CURLOPT_SOCKOPTFUNCTION: every socket `open_socket` answers is already connected.
extern "C" fn already_connected(_ctx: *mut c_void, _s: curl::Socket, _purpose: c_int) -> c_int {
    curl::code(curl::CURL_SOCKOPT_ALREADY_CONNECTED)
}

/// One send's curl easy handle, with the error buffer curl writes its detail into.
pub(crate) struct Easy {
    h: NonNull<curl::Curl>,
    error: Box<[c_char; curl::CURL_ERROR_SIZE as usize]>,
}

impl Easy {
    /// A handle for one send in `partition` whose connections verify servers against the CA bundle `ca_bundle`.
    fn new(ca_bundle: &CStr, partition: &Partition) -> Easy {
        // SAFETY: curl_easy_init has no preconditions once global init has run; null is handled below.
        let h =
            NonNull::new(unsafe { curl::curl_easy_init() }).expect("out of memory creating a send");
        let e = Easy {
            h,
            error: Box::new([0; curl::CURL_ERROR_SIZE as usize]),
        };
        chrome_wire::apply(&e);
        // curl's own cookie engine stays off (no CURLOPT_COOKIEFILE): the zone's jar for this partition writes
        // the Cookie header and reads Set-Cookie from the reply. Redirects are not followed, so a 3xx is a reply
        // and the zone judges the next hop. curl decodes a coding only once CURLOPT_ACCEPT_ENCODING names the
        // ones it may; the field itself is the zone's, so curl's own is removed where the zone composed none.
        e.set_static_str(curl::CURLOPT_ACCEPT_ENCODING, c"gzip, deflate, br, zstd");
        e.set_long(curl::CURLOPT_HTTP_CONTENT_DECODING, 1);
        e.set_long(curl::CURLOPT_HTTP_TRANSFER_DECODING, 1);
        e.set_long(curl::CURLOPT_FOLLOWLOCATION, 0);
        e.set_ptr(curl::CURLOPT_ERRORBUFFER, e.error.as_ptr().cast());
        // Named residual. Not covered: the Chrome Root Store's per-anchor ConstraintSets (SCT-not-after, version
        // bounds, permitted DNS names), its expiry and X.509 constraint enforcement flags and its MTC anchors,
        // since the bundle (engine/chrome_root_store.mjs) is a set of anchors only; the next diff verifies the
        // chain against root_store.textproto's entry for its anchor. Its absence shows as a chain Chrome refuses
        // under its anchor's constraints being accepted here.
        e.set_ptr(curl::CURLOPT_CAINFO, ca_bundle.as_ptr().cast());
        e.set_ptr(curl::CURLOPT_SHARE, partition.share.as_ptr().cast());
        // A send to an origin whose connection is still being made waits to learn whether it multiplexes
        // (HTTP/2) rather than opening a second one, as Chromium's SpdySessionPool holds a request for a
        // session that is being established.
        e.set_long(curl::CURLOPT_PIPEWAIT, 1);
        e
    }

    /// Sets a `long` option; the option's number must say it takes one.
    pub(crate) fn set_long(&self, opt: i64, v: c_long) {
        assert!(
            (0..10000).contains(&opt),
            "curl option {opt} does not take a long"
        );
        // SAFETY: `h` is this send's live handle and `opt` takes a long, which is what is passed.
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

    /// CURLOPT_DEBUGFUNCTION `f` with CURLOPT_DEBUGDATA `data`, which the caller keeps alive while the handle is on
    /// a multi handle, and CURLOPT_VERBOSE, without which curl calls no debug function.
    fn set_debug_callback(&self, f: curl::DebugCallback, data: *mut c_void) {
        // SAFETY: `h` is live and CURLOPT_DEBUGFUNCTION takes a function of curl_debug_callback's shape.
        let rc = unsafe {
            curl::curl_easy_setopt(self.h.as_ptr(), curl::code(curl::CURLOPT_DEBUGFUNCTION), f)
        };
        assert!(
            rc == curl::code(curl::CURLE_OK),
            "libcurl refused CURLOPT_DEBUGFUNCTION: {rc}"
        );
        self.set_ptr(curl::CURLOPT_DEBUGDATA, data);
        self.set_long(curl::CURLOPT_VERBOSE, 1);
    }

    fn set_socket_callbacks(&self, open: *mut Open) {
        // SAFETY: `h` is live, each option takes a function of the shape passed, and `open` lives as long as the
        // handle is on the multi handle (Transfer owns both).
        let rc = unsafe {
            [
                curl::curl_easy_setopt(
                    self.h.as_ptr(),
                    curl::code(curl::CURLOPT_OPENSOCKETFUNCTION),
                    open_socket as curl::OpenSocketCallback,
                ),
                curl::curl_easy_setopt(
                    self.h.as_ptr(),
                    curl::code(curl::CURLOPT_OPENSOCKETDATA),
                    open.cast::<c_void>(),
                ),
                curl::curl_easy_setopt(
                    self.h.as_ptr(),
                    curl::code(curl::CURLOPT_SOCKOPTFUNCTION),
                    already_connected as curl::SockoptCallback,
                ),
            ]
        };
        assert!(
            rc.iter().all(|&r| r == curl::code(curl::CURLE_OK)),
            "libcurl refused the socket callbacks: {rc:?}"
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

    /// curl's message for `rc`, with the detail its error buffer holds for this transfer.
    fn error_text(&self, rc: i32) -> String {
        // SAFETY: curl_easy_strerror answers a static NUL-terminated string for any code.
        let what = unsafe { CStr::from_ptr(curl::curl_easy_strerror(rc)) }.to_string_lossy();
        // SAFETY: the error buffer is CURL_ERROR_SIZE bytes, zeroed when the handle was made, curl writes NUL-terminated.
        let detail = unsafe { CStr::from_ptr(self.error.as_ptr()) }.to_string_lossy();
        if detail.is_empty() {
            what.into_owned()
        } else {
            format!("{what}: {detail}")
        }
    }
}

impl Drop for Easy {
    fn drop(&mut self) {
        // SAFETY: the handle is this send's own, removed from the multi handle before it is dropped.
        unsafe { curl::curl_easy_cleanup(self.h.as_ptr()) };
    }
}

/// One send in flight: its handle and everything curl reads from it until the transfer ends.
struct Transfer {
    id: u64,
    easy: Easy,
    _url: CString,
    _proxy: CString,
    open: Box<Open>,
    /// The stand-in resolution of the send's peer (CURLOPT_RESOLVE).
    resolve: *mut curl::Slist,
    _method: CString,
    _lines: Vec<CString>,
    _order: CString,
    list: *mut curl::Slist,
    _body: Vec<u8>,
    collect: Box<Collect>,
    sent: Box<Sent>,
}

impl Drop for Transfer {
    fn drop(&mut self) {
        // SAFETY: the lists were built for this transfer and are freed once, after the handle that read them is
        // removed from the multi handle; the handle itself is cleaned up after them by Easy's Drop.
        unsafe {
            curl::curl_slist_free_all(self.list);
            curl::curl_slist_free_all(self.resolve);
        }
    }
}

impl Transfer {
    /// The send `id` of `r` in `partition` through the zone's `proxy`, its handle configured and not yet added
    /// to a multi handle, or the refusal of a request HTTP cannot carry.
    fn new(
        ca: &CStr,
        partition: &Partition,
        broker: &Broker,
        id: u64,
        send: &Send,
    ) -> Result<Transfer, SendError> {
        let r = &send.request;
        if let Some(why) = refusal(r) {
            return Err(SendError::Refused(why));
        }
        assert!(
            r.url.starts_with("https:"),
            "the zone sent {} to curl, which carries TLS sends only",
            r.url
        );
        let get = r.method == "GET";
        let head = r.method == "HEAD";
        // A bodyless request other than a POST or PUT carries no Content-Length (Fetch §4.6
        // HTTP-network-or-cache fetch).
        let bodyless = r.body.is_none() && r.method != "POST" && r.method != "PUT";
        let url = CString::new(r.url.as_str()).expect("refusal checked the URL holds no NUL");
        let method = CString::new(r.method.as_str()).expect("a token holds no NUL");
        let mut lines = Vec::with_capacity(r.headers.len() + 4);
        let mut order = Vec::new();
        // Over HTTP/2 the `Cookie` field goes as one field per cookie-pair, which RFC 9113 §8.2.3 Compressing the
        // Cookie Header Field allows and Chrome for Testing 155.0.8059.84 does (lane host8's capture, 2026-11-29).
        let mut fields: Vec<Header> = Vec::new();
        for h in &r.headers {
            if h.name.eq_ignore_ascii_case(b"cookie") {
                fields.extend(cookie_crumbs(&h.value).map(|v| Header {
                    name: h.name.clone(),
                    value: v.to_vec(),
                }));
            } else {
                fields.push(h.clone());
            }
        }
        let (priority, weight) = http2_priority(r);
        fields.extend(priority);
        for h in &fields {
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

        let easy = Easy::new(ca, partition);
        let mut c = Box::<Collect>::default();
        let collect: *mut Collect = &mut *c;
        easy.set_ptr(curl::CURLOPT_URL, url.as_ptr().cast());
        // The zone decided the route; an empty proxy and an empty bypass list stop curl consulting an
        // environment of its own for either.
        let proxy = CString::new(send.proxy.as_deref().unwrap_or_default())
            .expect("the zone's proxy holds no NUL");
        easy.set_ptr(curl::CURLOPT_PROXY, proxy.as_ptr().cast());
        easy.set_static_str(curl::CURLOPT_NOPROXY, c"");
        // curl resolves the peer before it opens a connection; the zone resolves and connects it, so curl is
        // given the unspecified address as a stand-in and makes no lookup of its own.
        let stand_in = CString::new(format!("{}:0.0.0.0", send.peer)).expect("a peer holds no NUL");
        // SAFETY: curl_slist_append copies `stand_in`; the list is this transfer's until Drop.
        let resolve = unsafe { curl::curl_slist_append(ptr::null_mut(), stand_in.as_ptr()) };
        assert!(!resolve.is_null(), "out of memory composing a request");
        easy.set_ptr(curl::CURLOPT_RESOLVE, resolve.cast());
        let mut open = Box::new(Open {
            send: id,
            broker,
            refused: None,
        });
        easy.set_socket_callbacks(&mut *open);
        easy.set_long(
            curl::CURLOPT_HTTP_VERSION,
            curl::CURL_HTTP_VERSION_2_0 as c_long,
        );
        easy.set_ptr(curl::CURLOPT_HTTPHEADER, list.cast());
        // curl-impersonate refuses an empty order; a request with no header field has no order to state.
        let order_ptr = if order.as_bytes().is_empty() {
            ptr::null()
        } else {
            order.as_ptr()
        };
        easy.set_ptr(curl::CURLOPT_HTTPHEADER_ORDER, order_ptr.cast());
        easy.set_long(curl::CURLOPT_STREAM_WEIGHT, c_long::from(weight));
        easy.set_callback(curl::CURLOPT_WRITEFUNCTION, on_body);
        easy.set_ptr(curl::CURLOPT_WRITEDATA, collect.cast());
        easy.set_callback(curl::CURLOPT_HEADERFUNCTION, on_header);
        easy.set_ptr(curl::CURLOPT_HEADERDATA, collect.cast());
        // The transfer's own copy of the body, which curl reads (CURLOPT_POSTFIELDS copies nothing) until it ends.
        let body = r.body.clone().unwrap_or_default();
        // curl calls a debug function only while verbose, and with one set writes nothing of its own to stderr.
        let mut sent = Box::new(Sent {
            head: Vec::new(),
            head_done: false,
            body: 0,
            body_len: if head { 0 } else { body.len() },
            stated: false,
        });
        easy.set_debug_callback(on_debug, (&mut *sent as *mut Sent).cast());
        // CURLOPT_HTTPGET also clears CURLOPT_NOBODY, so HEAD's NOBODY is set after it.
        if get || head {
            easy.set_long(curl::CURLOPT_HTTPGET, 1);
            easy.set_long(curl::CURLOPT_NOBODY, c_long::from(head));
            easy.set_ptr(curl::CURLOPT_CUSTOMREQUEST, ptr::null());
        } else if bodyless {
            easy.set_long(curl::CURLOPT_HTTPGET, 1);
            easy.set_long(curl::CURLOPT_NOBODY, 0);
            easy.set_ptr(curl::CURLOPT_CUSTOMREQUEST, method.as_ptr().cast());
        } else {
            easy.set_long(curl::CURLOPT_NOBODY, 0);
            easy.set_off(
                curl::CURLOPT_POSTFIELDSIZE_LARGE,
                i64::try_from(body.len()).expect("a body fits curl_off_t"),
            );
            easy.set_ptr(curl::CURLOPT_POSTFIELDS, body.as_ptr().cast());
            easy.set_ptr(curl::CURLOPT_CUSTOMREQUEST, method.as_ptr().cast());
        }
        Ok(Transfer {
            id,
            easy,
            _url: url,
            _proxy: proxy,
            open,
            resolve,
            _method: method,
            _lines: lines,
            _order: order,
            list,
            _body: body,
            collect: c,
            sent,
        })
    }

    /// The reply of a transfer curl ended with `rc`.
    fn reply(self, rc: c_int) -> Result<Reply, SendError> {
        let Transfer {
            easy,
            collect,
            open,
            ..
        } = &self;
        if let Some(why) = &collect.malformed {
            return Err(SendError::Network(why.clone()));
        }
        if rc != curl::code(curl::CURLE_OK) {
            return Err(SendError::Network(match &open.refused {
                Some(why) => format!(
                    "{}: the zone made no connection: {why}",
                    easy.error_text(rc)
                ),
                None => easy.error_text(rc),
            }));
        }
        let status = u16::try_from(easy.info_long(curl::CURLINFO_RESPONSE_CODE))
            .expect("libcurl answers a three-digit status for a completed transfer");
        let protocol = match easy.info_long(curl::CURLINFO_HTTP_VERSION) {
            v if v == curl::CURL_HTTP_VERSION_2_0 => Protocol::H2,
            v if v == curl::CURL_HTTP_VERSION_1_1 => Protocol::Http11,
            v if v == curl::CURL_HTTP_VERSION_1_0 => Protocol::Http10,
            v => panic!("libcurl answered HTTP version {v}, which this stack never offers"),
        };
        let mut this = self;
        let c = std::mem::take(&mut *this.collect);
        Ok(Reply {
            status,
            protocol,
            headers: c.headers,
            trailers: c.trailers,
            body: c.body,
        })
    }
}

/// What one run of the stack reports of a send.
pub enum Event {
    /// Every byte of the send's request has been handed to its connection.
    Written(u64),
    /// The send's transfer ended.
    Answered(u64, Result<Reply, SendError>),
}

/// Every send the zone has out, on one curl multi handle, which runs their transfers together: an HTTP/2
/// connection multiplexes the sends of its partition, and no transfer waits on another's server.
pub struct Stack {
    multi: NonNull<curl::Multi>,
    ca: CString,
    /// What each transfer's new connections ask the zone through; boxed so its address outlives every transfer.
    broker: Box<Broker>,
    partitions: HashMap<(String, PrivacyMode), Partition>,
    /// The transfers on the multi handle, by their easy handle's address.
    transfers: HashMap<usize, Transfer>,
}

/// Wakes the stack's wait from another thread (curl_multi_wakeup, which libcurl makes safe to call so).
pub struct Waker(NonNull<curl::Multi>);

// SAFETY: the waker only calls curl_multi_wakeup, which libcurl documents as callable from any thread, on a
// multi handle that outlives it (main.rs ends the reader thread that holds it before the stack is dropped).
unsafe impl std::marker::Send for Waker {}
// SAFETY: as for Send; curl_multi_wakeup takes the handle by pointer and writes only its wakeup descriptor.
unsafe impl Sync for Waker {}

impl Waker {
    pub fn wake(&self) {
        // SAFETY: the multi handle is live for the waker's life (see the Send impl).
        let rc = unsafe { curl::curl_multi_wakeup(self.0.as_ptr()) };
        assert!(
            rc == curl::code(curl::CURLM_OK),
            "libcurl could not wake its wait: {rc}"
        );
    }
}

impl Stack {
    /// A stack whose connections verify servers against the CA bundle `ca_bundle`, each one asked of the zone
    /// through `broker`.
    pub fn new(_curl: &Curl, ca_bundle: CString, broker: Broker) -> Stack {
        // SAFETY: curl_multi_init has no preconditions once global init has run; null is handled below.
        let multi = NonNull::new(unsafe { curl::curl_multi_init() })
            .expect("out of memory creating the stack");
        // Chromium's limit of six connections per group (net/socket/client_socket_pool_manager.cc's
        // g_max_sockets_per_group for the normal socket pool), over which a send waits for a free one.
        // SAFETY: `multi` is live and CURLMOPT_MAX_HOST_CONNECTIONS takes a long.
        let rc = unsafe {
            curl::curl_multi_setopt(
                multi.as_ptr(),
                curl::code(curl::CURLMOPT_MAX_HOST_CONNECTIONS),
                6 as c_long,
            )
        };
        assert!(
            rc == curl::code(curl::CURLM_OK),
            "libcurl-impersonate refused the per-host connection limit: {rc}"
        );
        Stack {
            multi,
            ca: ca_bundle,
            broker: Box::new(broker),
            partitions: HashMap::new(),
            transfers: HashMap::new(),
        }
    }

    pub fn waker(&self) -> Waker {
        Waker(self.multi)
    }

    /// The broker every connection is asked through, curl's and the process's own pool's.
    pub fn broker(&self) -> &Broker {
        &self.broker
    }

    /// Starts the send `id` of `send`; Err answers a request HTTP cannot carry, which never leaves.
    pub fn start(&mut self, id: u64, send: &Send) -> Result<(), SendError> {
        let partition = self
            .partitions
            .entry((send.partition.clone(), send.privacy_mode))
            .or_insert_with(Partition::new);
        let t = Transfer::new(&self.ca, partition, &self.broker, id, send)?;
        // SAFETY: both handles are live; the easy handle is in no multi handle yet.
        let rc = unsafe { curl::curl_multi_add_handle(self.multi.as_ptr(), t.easy.h.as_ptr()) };
        assert!(
            rc == curl::code(curl::CURLM_OK),
            "libcurl-impersonate refused a send's handle: {rc}"
        );
        self.transfers.insert(t.easy.h.as_ptr() as usize, t);
        Ok(())
    }

    /// Runs every transfer as far as its sockets allow: each send whose request is now all written, then the sends
    /// whose transfers ended, answered.
    pub fn perform(&mut self) -> Vec<Event> {
        let mut running: c_int = 0;
        // SAFETY: the multi handle is live and `running` is writable.
        let rc = unsafe { curl::curl_multi_perform(self.multi.as_ptr(), &mut running) };
        assert!(
            rc == curl::code(curl::CURLM_OK),
            "libcurl-impersonate's multi handle failed: {rc}"
        );
        let mut done = Vec::new();
        // Every transfer that ended is still on the multi handle here, so its Written precedes its answer.
        for t in self.transfers.values_mut() {
            if t.sent.written() && !t.sent.stated {
                t.sent.stated = true;
                done.push(Event::Written(t.id));
            }
        }
        loop {
            let mut left: c_int = 0;
            // SAFETY: the multi handle is live; the message it answers stays valid until the next call into it.
            let m = unsafe { curl::curl_multi_info_read(self.multi.as_ptr(), &mut left) };
            if m.is_null() {
                break;
            }
            // SAFETY: a non-null answer points at a message curl owns, read before the next call into curl.
            let (msg, easy, result) = unsafe { ((*m).msg, (*m).easy_handle, (*m).data.result) };
            if i64::from(msg) != curl::CURLMSG_DONE {
                continue;
            }
            let t = self
                .transfers
                .remove(&(easy as usize))
                .expect("a transfer that ended is one this stack started");
            // SAFETY: the handle is on this multi handle; removing it is what ends its use there.
            let rc = unsafe { curl::curl_multi_remove_handle(self.multi.as_ptr(), easy) };
            assert!(
                rc == curl::code(curl::CURLM_OK),
                "libcurl-impersonate refused to remove an ended send: {rc}"
            );
            let id = t.id;
            done.push(Event::Answered(id, t.reply(result)));
        }
        done
    }

    /// Waits until a transfer's socket is ready, one of curl's timers is due, one of `extra` (a descriptor, and
    /// whether to wait for it readable and writable) is ready, or a `Waker` wakes it. Answers each of `extra`
    /// as (readable, writable).
    pub fn wait(&self, extra: &[(curl::Socket, bool, bool)]) -> Vec<(bool, bool)> {
        let mut fds: Vec<curl::WaitFd> = extra
            .iter()
            .map(|&(fd, r, w)| {
                let mut events = 0;
                if r {
                    events |= curl::CURL_WAIT_POLLIN;
                }
                if w {
                    events |= curl::CURL_WAIT_POLLOUT;
                }
                curl::WaitFd {
                    fd,
                    events: c_short::try_from(events).expect("curl's wait flags fit a short"),
                    revents: 0,
                }
            })
            .collect();
        let count =
            std::ffi::c_uint::try_from(fds.len()).expect("the descriptors fit an unsigned int");
        let mut n: c_int = 0;
        // SAFETY: the multi handle is live, `fds` holds `count` initialized entries curl writes revents into
        // during the call, and `n` is writable.
        let rc = unsafe {
            curl::curl_multi_poll(
                self.multi.as_ptr(),
                fds.as_mut_ptr(),
                count,
                c_int::MAX,
                &mut n,
            )
        };
        assert!(
            rc == curl::code(curl::CURLM_OK),
            "libcurl-impersonate's wait failed: {rc}"
        );
        fds.iter()
            .map(|f| {
                let revents = i64::from(f.revents);
                (
                    revents & curl::CURL_WAIT_POLLIN != 0,
                    revents & curl::CURL_WAIT_POLLOUT != 0,
                )
            })
            .collect()
    }
}

impl Drop for Stack {
    fn drop(&mut self) {
        for (easy, t) in self.transfers.drain() {
            // SAFETY: each handle is on this multi handle and is removed before its transfer is dropped.
            unsafe { curl::curl_multi_remove_handle(self.multi.as_ptr(), easy as *mut curl::Curl) };
            drop(t);
        }
        // Each partition's share is released once no handle uses it, then the multi handle.
        self.partitions.clear();
        // SAFETY: the multi handle is this stack's own and holds no handle now.
        unsafe { curl::curl_multi_cleanup(self.multi.as_ptr()) };
    }
}

#[cfg(test)]
mod tests {
    use apiclient_net::{Header, Request, RequestPriority};

    fn request(priority: RequestPriority, incremental: bool, headers: &[(&str, &str)]) -> Request {
        Request {
            method: "GET".to_owned(),
            url: "https://a.test/".to_owned(),
            headers: headers
                .iter()
                .map(|(n, v)| Header {
                    name: n.as_bytes().to_vec(),
                    value: v.as_bytes().to_vec(),
                })
                .collect(),
            body: None,
            priority,
            priority_incremental: incremental,
        }
    }

    /// The field and weight of each priority, as spdy_http_utils_unittest's and spdy_protocol_test's values
    /// give them; LOWEST without incremental states only defaults, so no field goes, and a request's own
    /// `priority` stands in place of the derived one.
    #[test]
    fn http2_priority_field_and_weight() {
        use RequestPriority::*;
        let field = |p, i| {
            let (f, w) = super::http2_priority(&request(p, i, &[]));
            (f.map(|h| String::from_utf8(h.value).expect("ASCII")), w)
        };
        assert_eq!(field(Highest, true), (Some("u=0, i".to_owned()), 256));
        assert_eq!(field(Highest, false), (Some("u=0".to_owned()), 256));
        assert_eq!(field(Medium, false), (Some("u=1".to_owned()), 220));
        assert_eq!(field(Low, true), (Some("u=2, i".to_owned()), 183));
        assert_eq!(field(Lowest, false), (None, 147));
        assert_eq!(field(Lowest, true), (Some("i".to_owned()), 147));
        assert_eq!(field(Idle, true), (Some("u=4, i".to_owned()), 110));
        assert_eq!(field(Throttled, false), (Some("u=5".to_owned()), 74));
        let own = super::http2_priority(&request(Highest, true, &[("Priority", "u=7")]));
        assert_eq!(own, (None, 256));
    }

    #[test]
    fn cookie_crumbs_split_at_semicolons() {
        let c: Vec<&[u8]> = super::cookie_crumbs(b"a=1; b=2;c=3; ").collect();
        assert_eq!(c, [b"a=1".as_slice(), b"b=2", b"c=3"]);
    }
}
