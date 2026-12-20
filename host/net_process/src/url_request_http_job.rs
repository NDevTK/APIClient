//! One cleartext send through the process's own stack, the part of Chromium's URLRequestHttpJob (155.0.8059.84)
//! below the zone: an HttpNetworkTransaction over the pool's streams, its body read to the end through
//! SetUpSourceStream's decoders (net/filter), and the reply the zone takes back. The zone computed every field;
//! the transaction adds only BuildRequestHeaders' framing.
//!
//! Named residual. Not covered: the zone composes `priority` for HTTP/2 sends, and an HTTP/1.1 send drops it, as
//! Chrome sends none over HTTP/1.1. Next diff: the TLS switch, where the Send carries the RequestPriority and the
//! process composes `priority` and the weight. Absence shows as nothing on the wire, and as a zone field no
//! HTTP/1.1 send reads.

use std::cell::RefCell;
use std::rc::Rc;

use apiclient_net::{Header, Protocol, Reply, Request, SendError};
use apiclient_net_stack::base::completion_once_callback::CompletionOnceCallback;
use apiclient_net_stack::base::elements_upload_data_stream::ElementsUploadDataStream;
use apiclient_net_stack::base::io_buffer::IoBuffer;
use apiclient_net_stack::base::net_errors::*;
use apiclient_net_stack::base::request_priority::DEFAULT_PRIORITY;
use apiclient_net_stack::base::upload_bytes_element_reader::UploadBytesElementReader;
use apiclient_net_stack::filter::filter_source_stream::{
    create_decoding_source_stream, get_content_encoding_types,
};
use apiclient_net_stack::filter::source_stream::SourceStream;
use apiclient_net_stack::filter::source_stream_type::SourceStreamType;
use apiclient_net_stack::http::http_connection_info::HttpConnectionInfo;
use apiclient_net_stack::http::http_network_transaction::HttpNetworkTransaction;
use apiclient_net_stack::http::http_request_headers::HttpRequestHeaders;
use apiclient_net_stack::http::http_request_info::HttpRequestInfo;
use apiclient_net_stack::url::gurl::Gurl;

use crate::transport_client_socket_pool::{GroupId, Pool, SendStreamFactory, proxy_chain_of};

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

/// The request the transaction sends: the zone's fields less `priority`, and the body as an in-memory element,
/// as the network service reads a body of bytes (url_loader_util.cc's CreateUploadDataStream).
fn request_info(request: &Request) -> HttpRequestInfo {
    let mut extra_headers = HttpRequestHeaders::new();
    for h in request
        .headers
        .iter()
        .filter(|h| !h.name.eq_ignore_ascii_case(b"priority"))
    {
        extra_headers.set_header(&h.name, &h.value);
    }
    let upload_data_stream = request.body.as_ref().map(|body| {
        let stream: Rc<
            RefCell<dyn apiclient_net_stack::base::upload_data_stream::UploadDataStream>,
        > = ElementsUploadDataStream::create_with_reader(Box::new(UploadBytesElementReader::new(
            body.clone(),
        )));
        stream
    });
    HttpRequestInfo {
        url: Gurl::new(&request.url),
        method: request.method.as_bytes().to_vec(),
        extra_headers,
        upload_data_stream,
        ..HttpRequestInfo::default()
    }
}

impl UrlRequestHttpJob {
    /// Starts send `id` of `request` in `partition`, its connections through `proxy`, on `pool`.
    pub fn start(
        pool: &Rc<Pool>,
        id: u64,
        partition: &str,
        request: &Request,
        proxy: Option<&str>,
    ) -> UrlRequestHttpJob {
        let info = request_info(request);
        assert!(
            info.url.is_valid() && info.url.scheme_is("http"),
            "the zone sent {} to the cleartext stack",
            request.url
        );
        let group = GroupId {
            destination: (
                "http".to_owned(),
                info.url.host().to_owned(),
                u16::try_from(info.url.effective_int_port())
                    .expect("a valid http URL's port fits 16 bits"),
            ),
            partition: partition.to_owned(),
            proxy_chain: proxy_chain_of(proxy),
        };
        let factory = Rc::new(SendStreamFactory {
            pool: pool.clone(),
            send: id,
            group,
        });
        let transaction = HttpNetworkTransaction::new(DEFAULT_PRIORITY, factory);
        let state = Rc::new(RefCell::new(JobState {
            body: Vec::new(),
            done: None,
        }));
        let job = UrlRequestHttpJob {
            transaction: transaction.clone(),
            state: state.clone(),
            buf: IoBuffer::new(K_READ_SIZE),
        };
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

    /// The reply once the job ended; None while it runs. `refusal` is the zone's reason for a connection it
    /// did not make, if any.
    pub fn take_answer(
        &self,
        refusal: impl FnOnce() -> Option<String>,
    ) -> Option<Result<Reply, SendError>> {
        let done = self.state.borrow().done?;
        let answer = if done == OK {
            self.reply()
        } else {
            Err(network_error(done, refusal()))
        };
        self.transaction.destroy();
        Some(answer)
    }

    /// The reply: the final head's status, protocol and fields as the server sent them, and the body decoded
    /// through its content codings (SetUpSourceStream). Chrome reads no trailer field.
    fn reply(&self) -> Result<Reply, SendError> {
        let response = self.transaction.get_response_info();
        let response = response.borrow();
        let headers = response
            .headers
            .as_ref()
            .expect("a job that ended OK read its final head");
        let protocol = match response.connection_info {
            HttpConnectionInfo::Http0_9 => Protocol::Http09,
            HttpConnectionInfo::Http1_0 => Protocol::Http10,
            HttpConnectionInfo::Http1_1 => Protocol::Http11,
            c => panic!("an HTTP/1.x stream answered over {c:?}"),
        };
        let mut fields = Vec::new();
        let mut iter = 0;
        while let Some((name, value)) = headers.enumerate_header_lines(&mut iter) {
            fields.push(Header {
                name: name.to_vec(),
                value: value.to_vec(),
            });
        }
        let types = get_content_encoding_types(headers);
        if types.len() > K_MAX_NESTED_SOURCE_STREAM_DEPTH {
            return Err(network_error(ERR_CONTENT_DECODING_INIT_FAILED, None));
        }
        let raw = std::mem::take(&mut self.state.borrow_mut().body);
        let body = decode(raw, &types).map_err(|e| network_error(e, None))?;
        Ok(Reply {
            status: u16::try_from(headers.response_code())
                .expect("a parsed status line's code fits three digits"),
            protocol,
            headers: fields,
            trailers: Vec::new(),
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

/// A network error's answer: ErrorToString, with the zone's reason where it made no connection.
fn network_error(error: NetError, refusal: Option<String>) -> SendError {
    SendError::Network(match refusal {
        Some(why) if error == ERR_CONNECTION_FAILED => {
            format!(
                "{}: the zone made no connection: {why}",
                error_to_string(error)
            )
        }
        _ => error_to_string(error),
    })
}
