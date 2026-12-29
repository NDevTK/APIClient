//! One request through the stack, the part of Chromium's URLRequestHttpJob (159.0.8154.112) below the network
//! service's URLLoader (net_process/src/url_loader.rs): an HttpNetworkTransaction over the pool's streams, and
//! the response the loader takes back, its body read through SetUpSourceStream's decoders (net/filter). The zone computed every field; the transaction adds only BuildRequestHeaders' framing. The request's
//! priority puts nothing on an HTTP/1.1 wire.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::IoBuffer;
use crate::base::load_timing_info::LoadTimingInfo;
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
use crate::http::http_network_transaction::{ConnectedCallback, HttpNetworkTransaction};
use crate::http::http_request_info::HttpRequestInfo;
use crate::socket::transport_client_socket_pool::{GroupId, Pool, SendStreamFactory};

/// kMaxNestedSourceStreamDepth: more codings than this fail the job (ERR_CONTENT_DECODING_INIT_FAILED).
const K_MAX_NESTED_SOURCE_STREAM_DEPTH: usize = 10;

/// The size of each body read, URLLoader's default data pipe allocation.
const K_READ_SIZE: usize = 64 * 1024;

/// URLRequestJobSourceStream: the body as the transaction reads it, before its decoders.
struct TransactionSourceStream {
    transaction: Rc<HttpNetworkTransaction>,
    /// URLRequestJob's prefilter_bytes_read_: how many bytes of the body were read before its codings.
    count: Rc<Cell<u64>>,
}

impl SourceStream for TransactionSourceStream {
    fn read(
        &self,
        dest_buffer: &IoBuffer,
        buffer_size: usize,
        callback: CompletionOnceCallback,
    ) -> NetError {
        let adds = |count: &Cell<u64>, rv: NetError| {
            count.set(count.get() + u64::try_from(rv).unwrap_or(0));
        };
        let count = self.count.clone();
        let rv = self.transaction.read(
            dest_buffer,
            buffer_size,
            Box::new(move |rv| {
                adds(&count, rv);
                callback(rv);
            }),
        );
        adds(&self.count, rv);
        rv
    }

    fn description(&self) -> String {
        String::new()
    }

    fn may_have_more_bytes(&self) -> bool {
        true
    }

    fn source_type(&self) -> SourceStreamType {
        SourceStreamType::None
    }
}

/// One send's job.
pub struct UrlRequestHttpJob {
    transaction: Rc<HttpNetworkTransaction>,
    body: Rc<Body>,
}

/// The body's reading, which begins once the head is there.
struct Body {
    this: Weak<Body>,
    buf: IoBuffer,
    /// The transaction's body through SetUpSourceStream's decoders, once the head arrived.
    source: RefCell<Option<Rc<dyn SourceStream>>>,
    /// What was read and not taken yet.
    read: RefCell<Vec<u8>>,
    /// How many more bytes may be read before some are taken.
    room: Cell<usize>,
    /// How many bytes of it came, before its codings.
    encoded: Rc<Cell<u64>>,
    /// load_timing_info_, as the head came.
    timing: Cell<LoadTimingInfo>,
    is_reading: Cell<bool>,
    /// The job's end: OK once the body is read to its end, or the error that ended it.
    done: Cell<Option<NetError>>,
}

impl Body {
    /// The head arrived (OK) or the exchange failed: the body's first read follows.
    fn on_started(&self, transaction: &Rc<HttpNetworkTransaction>, rv: NetError) {
        if rv < 0 {
            self.done.set(Some(rv));
            return;
        }
        assert_eq!(rv, OK, "Start answers OK or an error");
        self.timing
            .set(transaction.get_load_timing_info().unwrap_or_default());
        let types = {
            let response = transaction.get_response_info();
            let response = response.borrow();
            let headers = response.headers.as_ref();
            get_content_encoding_types(headers.expect("a transaction that started has its head"))
        };
        if types.len() > K_MAX_NESTED_SOURCE_STREAM_DEPTH {
            self.done.set(Some(ERR_CONTENT_DECODING_INIT_FAILED));
            return;
        }
        let upstream = Rc::new(TransactionSourceStream {
            transaction: transaction.clone(),
            count: self.encoded.clone(),
        });
        self.source
            .replace(Some(create_decoding_source_stream(upstream, &types)));
        self.read_on();
    }

    /// Reads until a read waits, the room is used up or the body ends.
    fn read_on(&self) {
        while self.room.get() > 0 && !self.is_reading.get() && self.done.get().is_none() {
            let source = self.source.borrow().clone();
            let Some(source) = source else {
                return;
            };
            self.is_reading.set(true);
            let this = self.this.clone();
            let rv = source.read(
                &self.buf,
                self.buf.size().min(self.room.get()),
                Box::new(move |rv| {
                    if let Some(this) = this.upgrade() {
                        this.on_read(rv);
                        this.read_on();
                    }
                }),
            );
            if rv != ERR_IO_PENDING {
                self.on_read(rv);
            }
        }
    }

    /// A read answered `rv`: a count, 0 at the body's end, or an error.
    fn on_read(&self, rv: NetError) {
        self.is_reading.set(false);
        if rv <= 0 {
            self.done.set(Some(rv));
            return;
        }
        let count = usize::try_from(rv).expect("a positive count");
        self.room.set(self.room.get() - count);
        self.read
            .borrow_mut()
            .extend_from_slice(&self.buf.span()[..count]);
    }
}

/// The head of a response: the final one's status, the protocol it came over, and its fields as the server sent them in arrival order.
/// Chrome reads no trailer field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Head {
    pub status: u16,
    pub status_text: Vec<u8>,
    pub connection_info: HttpConnectionInfo,
    pub headers: Vec<(Vec<u8>, Vec<u8>)>,
    pub timing: LoadTimingInfo,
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
        connected: Option<ConnectedCallback>,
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
        if let Some(connected) = connected {
            transaction.set_connected_callback(connected);
        }
        let body = Rc::new_cyclic(|this| Body {
            this: this.clone(),
            buf: IoBuffer::new(K_READ_SIZE),
            source: RefCell::default(),
            read: RefCell::default(),
            room: Cell::new(usize::MAX),
            encoded: Rc::default(),
            timing: Cell::default(),
            is_reading: Cell::new(false),
            done: Cell::new((!host_allowed).then_some(ERR_INVALID_URL)),
        });
        let job = UrlRequestHttpJob {
            transaction: transaction.clone(),
            body: body.clone(),
        };
        if !host_allowed {
            return job;
        }
        let (t, b) = (Rc::downgrade(&transaction), Rc::downgrade(&body));
        let callback: CompletionOnceCallback = Box::new(move |rv| {
            if let (Some(t), Some(b)) = (t.upgrade(), b.upgrade()) {
                b.on_started(&t, rv);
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

    /// Once, as it is done or as whoever reads it wants no more (URLRequest::Cancel): no callback of it runs after.
    pub fn end(&self) {
        self.transaction.destroy();
    }

    /// The end of the job, once it has one: OK behind the last byte of the body, or the error that ended it.
    pub fn done(&self) -> Option<NetError> {
        self.body.done.get()
    }

    /// The response's head, once it is there. None for the 407 of a tunnel's proxy that no identity answered, which no stream read and
    /// whose body is an error.
    pub fn head(&self) -> Option<Head> {
        self.body.source.borrow().as_ref()?;
        let response = self.transaction.get_response_info();
        let response = response.borrow();
        let headers = response.headers.as_ref();
        let headers = headers.expect("a body is read behind the final head");
        if response.connection_info == HttpConnectionInfo::Unknown {
            return None;
        }
        let mut fields = Vec::new();
        let mut iter = 0;
        while let Some((name, value)) = headers.enumerate_header_lines(&mut iter) {
            fields.push((name.to_vec(), value.to_vec()));
        }
        Some(Head {
            // A server writes any number, of which a page reads the low 16 bits in Chrome 159.
            status: headers.response_code() as u16,
            status_text: headers.get_status_text().to_vec(),
            connection_info: response.connection_info,
            headers: fields,
            timing: self.body.timing.get(),
        })
    }

    /// What was read of the body since this was asked last, decoded through its content codings. `give_room` has as much more read.
    pub fn take_body(&self) -> Vec<u8> {
        self.body.read.take()
    }

    /// How many bytes of the body came so far, before its codings.
    pub fn encoded_length(&self) -> u64 {
        self.body.encoded.get()
    }

    /// No more than so many bytes of the body are read before some are taken. Asked as it starts.
    pub fn limit_room(&self, bytes: usize) {
        self.body.room.set(bytes);
    }

    /// So many more bytes may be read, of a body whose room has a limit.
    pub fn give_room(&self, bytes: usize) {
        self.body.room.set(self.body.room.get() + bytes);
        self.body.read_on();
    }
}
