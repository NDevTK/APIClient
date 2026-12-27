//! One request through the stack, the part of Chromium's URLRequestHttpJob (159.0.8154.112) below the network
//! service's URLLoader (net_process/src/url_loader.rs): an HttpNetworkTransaction over the pool's streams, its
//! body read to the end through SetUpSourceStream's decoders (net/filter), and the response the loader takes
//! back. The zone computed every field; the transaction adds only BuildRequestHeaders' framing. The request's
//! priority puts nothing on an HTTP/1.1 wire.

use std::cell::RefCell;
use std::rc::Rc;

use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::IoBuffer;
use crate::base::net_errors::*;
use crate::base::proxy_chain::ProxyChain;
use crate::base::request_priority::RequestPriority;
use crate::base::url_util::is_canonicalized_host_compliant;
use crate::filter::filter_source_stream::{
    create_decoding_source_stream, get_content_encoding_types,
};
use crate::filter::source_stream::SourceStream;
use crate::filter::source_stream_type::SourceStreamType;
use crate::http::http_connection_info::HttpConnectionInfo;
use crate::http::http_network_transaction::HttpNetworkTransaction;
use crate::http::http_request_info::HttpRequestInfo;
use crate::socket::transport_client_socket_pool::{GroupId, Pool, SendStreamFactory};

/// kMaxNestedSourceStreamDepth: more codings than this fail the job (ERR_CONTENT_DECODING_INIT_FAILED).
const K_MAX_NESTED_SOURCE_STREAM_DEPTH: usize = 10;

/// The size of each body read, URLLoader's default data pipe allocation.
const K_READ_SIZE: usize = 64 * 1024;

/// URLRequestJob's SourceStream over the body the transaction read, which it answers at once.
struct BodySourceStream {
    body: RefCell<(Vec<u8>, usize)>,
}

impl SourceStream for BodySourceStream {
    fn read(
        &self,
        dest_buffer: &IoBuffer,
        buffer_size: usize,
        _callback: CompletionOnceCallback,
    ) -> NetError {
        let mut body = self.body.borrow_mut();
        let (bytes, at) = &mut *body;
        let n = buffer_size.min(bytes.len() - *at);
        dest_buffer.span_mut()[..n].copy_from_slice(&bytes[*at..*at + n]);
        *at += n;
        NetError::try_from(n).expect("a read's count fits a net result")
    }

    fn description(&self) -> String {
        String::new()
    }

    fn may_have_more_bytes(&self) -> bool {
        let body = self.body.borrow();
        body.1 < body.0.len()
    }

    fn source_type(&self) -> SourceStreamType {
        SourceStreamType::None
    }
}

struct JobState {
    body: Vec<u8>,
    /// The job's end: OK once the body is read to its end, or the error that ended it.
    done: Option<NetError>,
}

/// One send's job.
pub struct UrlRequestHttpJob {
    transaction: Rc<HttpNetworkTransaction>,
    state: Rc<RefCell<JobState>>,
    buf: IoBuffer,
}

/// The response a job that ended OK read: the final head's status, the protocol it came over, its fields as
/// the server sent them in arrival order, and the body decoded through its content codings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub connection_info: HttpConnectionInfo,
    pub headers: Vec<(Vec<u8>, Vec<u8>)>,
    pub body: Vec<u8>,
}

impl UrlRequestHttpJob {
    /// Starts send `id` of `info` at `priority` in `partition`, its connections through `proxy_chain`, on `pool`,
    /// `supports_spdy` being what HttpServerProperties say of its server.
    /// A host that is neither an IP address nor a compliant DNS name (URLRequestHttpJob::Create) ends the job with
    /// ERR_INVALID_URL before anything is asked of the pool: HSTS cannot cover such a host, and a proxy would be
    /// sent it.
    pub fn start(
        pool: &Rc<Pool>,
        id: u64,
        partition: &str,
        info: HttpRequestInfo,
        priority: RequestPriority,
        supports_spdy: bool,
        proxy_chain: ProxyChain,
    ) -> UrlRequestHttpJob {
        let scheme = info.url.scheme();
        assert!(
            scheme == "http" || scheme == "https",
            "the loader sent {} to the HTTP stack",
            info.url
        );
        let host = info.url.host().expect("an http or https URL has a host");
        let is_ip = host.ip().is_some();
        let host = host.to_string();
        let host_allowed = is_ip || is_canonicalized_host_compliant(host.as_bytes());
        let group = GroupId {
            destination: (
                scheme.to_owned(),
                host,
                info.url
                    .port_or_default()
                    .expect("an http or https URL has a port"),
            ),
            privacy_mode: info.privacy_mode,
            partition: partition.to_owned(),
            proxy_chain,
            is_websocket: false,
        };
        let factory = Rc::new(SendStreamFactory {
            pool: pool.clone(),
            send: id,
            group,
            supports_spdy,
        });
        let transaction = HttpNetworkTransaction::new(priority, factory);
        let state = Rc::new(RefCell::new(JobState {
            body: Vec::new(),
            done: (!host_allowed).then_some(ERR_INVALID_URL),
        }));
        let job = UrlRequestHttpJob {
            transaction: transaction.clone(),
            state: state.clone(),
            buf: IoBuffer::new(K_READ_SIZE),
        };
        if !host_allowed {
            return job;
        }
        let (t, st, b) = (
            Rc::downgrade(&transaction),
            Rc::downgrade(&state),
            job.buf.clone(),
        );
        let callback: CompletionOnceCallback = Box::new(move |rv| {
            if let (Some(t), Some(s)) = (t.upgrade(), st.upgrade()) {
                on_started(&t, &s, &b, rv);
            }
        });
        let rv = transaction.start(Rc::new(info), callback);
        assert_eq!(rv, ERR_IO_PENDING, "Start always waits for its stream");
        job
    }

    /// Whether every byte of the request has been handed to the connection.
    pub fn request_sent(&self) -> bool {
        self.transaction.request_sent()
    }

    /// URLRequest::Cancel: the job ends unanswered, and no callback of it runs after.
    pub fn cancel(self) {
        self.transaction.destroy();
    }

    /// The response once the job ended, or the error that ended it; None while it runs.
    ///
    /// Named residual. Not covered: a body that fails after its head, which Chrome's URLLoader delivers as the
    /// head and then the error; here the job answers the error alone. Next diff: the response carries the error
    /// that ended its body, through the zone to the page's body stream. Its absence shows as a no-cors fetch()
    /// rejecting where Chrome's resolves, as through a tunnel whose 407 no identity answered.
    pub fn take_answer(&self) -> Option<Result<Response, NetError>> {
        let done = self.state.borrow().done?;
        let answer = if done == OK {
            self.response()
        } else {
            Err(done)
        };
        self.transaction.destroy();
        Some(answer)
    }

    /// The response: the final head's status, protocol and fields as the server sent them, and the body decoded
    /// through its content codings (SetUpSourceStream). Chrome reads no trailer field.
    fn response(&self) -> Result<Response, NetError> {
        let response = self.transaction.get_response_info();
        let response = response.borrow();
        let headers = response
            .headers
            .as_ref()
            .expect("a job that ended OK read its final head");
        assert!(
            response.connection_info != HttpConnectionInfo::Unknown,
            "a stream that read a final head states its protocol"
        );
        let mut fields = Vec::new();
        let mut iter = 0;
        while let Some((name, value)) = headers.enumerate_header_lines(&mut iter) {
            fields.push((name.to_vec(), value.to_vec()));
        }
        let types = get_content_encoding_types(headers);
        if types.len() > K_MAX_NESTED_SOURCE_STREAM_DEPTH {
            return Err(ERR_CONTENT_DECODING_INIT_FAILED);
        }
        let raw = std::mem::take(&mut self.state.borrow_mut().body);
        let body = decode(raw, &types)?;
        Ok(Response {
            status: u16::try_from(headers.response_code())
                .expect("a parsed status line's code fits three digits"),
            connection_info: response.connection_info,
            headers: fields,
            body,
        })
    }
}

/// Reads the body on from a read that answered `rv` (a count, 0 at the body's end, or an error), until a read
/// waits or the body ends.
fn read_on(
    transaction: &Rc<HttpNetworkTransaction>,
    state: &Rc<RefCell<JobState>>,
    buf: &IoBuffer,
    mut rv: NetError,
) {
    loop {
        if rv <= 0 {
            state.borrow_mut().done = Some(rv);
            return;
        }
        let n = usize::try_from(rv).expect("a positive count");
        state.borrow_mut().body.extend_from_slice(&buf.span()[..n]);
        let (t, s, b) = (
            Rc::downgrade(transaction),
            Rc::downgrade(state),
            buf.clone(),
        );
        rv = transaction.read(
            buf,
            buf.size(),
            Box::new(move |rv| {
                if let (Some(t), Some(s)) = (t.upgrade(), s.upgrade()) {
                    read_on(&t, &s, &b, rv);
                }
            }),
        );
        if rv == ERR_IO_PENDING {
            return;
        }
    }
}

/// The head arrived (OK) or the exchange failed: the body's first read follows.
fn on_started(
    transaction: &Rc<HttpNetworkTransaction>,
    state: &Rc<RefCell<JobState>>,
    buf: &IoBuffer,
    rv: NetError,
) {
    if rv < 0 {
        state.borrow_mut().done = Some(rv);
        return;
    }
    assert_eq!(rv, OK, "Start answers OK or an error");
    let (t, s, b) = (
        Rc::downgrade(transaction),
        Rc::downgrade(state),
        buf.clone(),
    );
    let rv = transaction.read(
        buf,
        buf.size(),
        Box::new(move |rv| {
            if let (Some(t), Some(s)) = (t.upgrade(), s.upgrade()) {
                read_on(&t, &s, &b, rv);
            }
        }),
    );
    if rv != ERR_IO_PENDING {
        read_on(transaction, state, buf, rv);
    }
}

/// `raw` decoded through `types`, Content-Encoding's order, the last applied coding first; the decoder's error.
fn decode(raw: Vec<u8>, types: &[SourceStreamType]) -> Result<Vec<u8>, NetError> {
    if types.is_empty() {
        return Ok(raw);
    }
    let upstream: Rc<dyn SourceStream> = Rc::new(BodySourceStream {
        body: RefCell::new((raw, 0)),
    });
    let stream = create_decoding_source_stream(upstream, types);
    let buf = IoBuffer::new(K_READ_SIZE);
    let mut out = Vec::new();
    loop {
        let rv = stream.read(
            &buf,
            K_READ_SIZE,
            Box::new(|_| unreachable!("an in-memory body decodes without waiting")),
        );
        assert_ne!(
            rv, ERR_IO_PENDING,
            "an in-memory body decodes without waiting"
        );
        if rv < 0 {
            return Err(rv);
        }
        if rv == 0 {
            return Ok(out);
        }
        out.extend_from_slice(&buf.span()[..usize::try_from(rv).expect("a positive count")]);
    }
}
