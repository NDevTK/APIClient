//! The network service's URLLoader for one Send, as services/network/url_loader.cc sits over //net: the zone's
//! request as the HttpRequestInfo net_stack's URLRequestHttpJob runs, and what the job reads as the protocol's Reply, FromStream
//! or SendError.

use std::cell::RefCell;
use std::rc::Rc;

use crate::connected::Reach;
use apiclient_net::address_space::{Space, Spaces};
use apiclient_net::load_timing::{ConnectTiming, LoadTiming};
use apiclient_net::protocol::FromProcess;
use apiclient_net::stream::{CAPACITY, FromStream};
use apiclient_net::{Header, PrivacyMode, Protocol, Reply, Request, SendError};
use apiclient_net_stack::base::elements_upload_data_stream::ElementsUploadDataStream;
use apiclient_net_stack::base::load_timing_info::LoadTimingInfo;
use apiclient_net_stack::base::net_errors::{NetError, OK, error_to_string};
use apiclient_net_stack::base::time::TimeTicks;
use apiclient_net_stack::base::upload_bytes_element_reader::UploadBytesElementReader;
use apiclient_net_stack::base::upload_data_stream::UploadDataStream;
use apiclient_net_stack::http::http_connection_info::HttpConnectionInfo;
use apiclient_net_stack::http::http_request_headers::HttpRequestHeaders;
use apiclient_net_stack::http::http_request_info::HttpRequestInfo;
use apiclient_net_stack::socket::transport_client_socket_pool::Pool;
use apiclient_net_stack::url_request::url_request_http_job::{Head, UrlRequestHttpJob};
use url::Url;

/// The request the transaction sends: the zone's fields, and the body as an in-memory element, as the network
/// service reads a body of bytes (url_loader_util.cc's CreateUploadDataStream).
fn request_info(request: &Request, privacy_mode: PrivacyMode) -> HttpRequestInfo {
    let mut extra_headers = HttpRequestHeaders::new();
    for h in &request.headers {
        extra_headers.set_header(&h.name, &h.value);
    }
    let upload_data_stream = request.body.as_ref().map(|body| {
        let stream: Rc<RefCell<dyn UploadDataStream>> =
            ElementsUploadDataStream::create_with_reader(Box::new(UploadBytesElementReader::new(
                body.clone(),
            )));
        stream
    });
    HttpRequestInfo {
        url: Url::parse(&request.url, None).expect("the zone sends an address that it parsed"),
        method: request.method.as_bytes().to_vec(),
        extra_headers,
        upload_data_stream,
        priority_incremental: request.priority_incremental,
        privacy_mode,
        websocket: None,
    }
}

/// One send as the zone handed it: the request, its partition and privacy mode, its proxy (None for direct), whether its server is known
/// to speak HTTP/2, and whether its body is told as it comes.
pub struct Send {
    pub partition: String,
    pub privacy_mode: PrivacyMode,
    pub request: Request,
    pub proxy: Option<String>,
    pub supports_spdy: bool,
    pub streams: bool,
    /// What it may reach without the zone's word.
    pub spaces: Spaces,
}

/// One Send, from its start to its answer, and to the last byte of a body that streams.
pub struct UrlLoader {
    job: UrlRequestHttpJob,
    reach: Reach,
    began: TimeTicks,
    /// Whether its Written was stated.
    is_written: bool,
    streams: bool,
    /// Whether the head of a reply that streams was told.
    is_answered: bool,
}

impl UrlLoader {
    /// Starts send `id` on `pool`.
    pub fn start(pool: &Rc<Pool>, id: u64, send: &Send) -> UrlLoader {
        let began = pool.now_ticks();
        let reach = Reach::new(send.spaces);
        let job = UrlRequestHttpJob::start(
            pool,
            id,
            &send.partition,
            (
                request_info(&send.request, send.privacy_mode),
                Some(reach.callback()),
            ),
            send.request.priority,
            send.supports_spdy,
            apiclient_net::proxy::proxy_chain(send.proxy.as_deref()),
        );
        if send.streams {
            job.limit_room(CAPACITY);
        }
        UrlLoader {
            job,
            reach,
            began,
            is_written: false,
            streams: send.streams,
            is_answered: false,
        }
    }

    /// Tells the zone what came of it by now. Whether nothing more does.
    ///
    /// Named residual. Not covered: a body that fails after its head and does not stream, which Chrome's URLLoader delivers as the head
    /// and then the error; here the send is answered by the error alone. Next diff: every reply that a page's script reads streams. Its
    /// absence shows as a no-cors fetch() rejecting where Chrome's resolves, as through a tunnel whose 407 no identity answered.
    pub fn tell(&mut self, pool: &Pool, id: u64, tell: &dyn Fn(FromProcess)) -> bool {
        if let Some(space) = self.reach.take_asked() {
            tell(FromProcess::Reaches { id, space });
        }
        if !self.is_written && self.job.request_sent() {
            self.is_written = true;
            tell(FromProcess::Written { id });
        }
        let done = self.job.done();
        if self.streams {
            if !self.is_answered
                && let Some(head) = self.job.head()
            {
                self.is_answered = true;
                let reply = reply((self.began, self.reach.space()), head, (Vec::new(), 0));
                tell(FromProcess::Reply { id, reply });
            }
            let bytes = self.job.take_body();
            if !bytes.is_empty() {
                let message = FromStream::Bytes(bytes);
                tell(FromProcess::Stream { id, message });
            }
        }
        let Some(done) = done else {
            return false;
        };
        let refusal = pool.take_refusal(id);
        let end = match done {
            OK => Ok(self.job.encoded_length()),
            error => Err(network_error(error, refusal)),
        };
        tell(match end {
            end if self.is_answered => {
                let message = FromStream::Ended(end);
                FromProcess::Stream { id, message }
            }
            Ok(length) => {
                let head = self.job.head();
                let head = head.expect("a job that ended OK read its final head");
                let reply = reply(
                    (self.began, self.reach.space()),
                    head,
                    (self.job.take_body(), length),
                );
                FromProcess::Reply { id, reply }
            }
            Err(error) => FromProcess::Error { id, error },
        });
        true
    }

    pub fn goes_on(&self) {
        self.reach.goes_on();
    }

    /// The zone has taken so many bytes of the body.
    pub fn taken(&self, bytes: usize) {
        self.job.give_room(bytes);
    }

    /// The zone was told the last of it, or gave it up. Whether the head of a reply that streams was told, behind which nothing is owed.
    pub fn end(self) -> bool {
        self.job.end();
        self.is_answered
    }
}

/// The protocol's Reply of a response with this head and body.
fn reply(
    (began, space): (TimeTicks, Space),
    head: Head,
    (body, encoded_length): (Vec<u8>, u64),
) -> Reply {
    Reply {
        timing: timing(began, &head.timing),
        encoded_length,
        status: head.status,
        protocol: match head.connection_info {
            HttpConnectionInfo::Http0_9 => Protocol::Http09,
            HttpConnectionInfo::Http1_0 => Protocol::Http10,
            HttpConnectionInfo::Http1_1 => Protocol::Http11,
            HttpConnectionInfo::Http2 => Protocol::H2,
            HttpConnectionInfo::Unknown => {
                unreachable!("the job asserts a response states its protocol")
            }
        },
        headers: head
            .headers
            .into_iter()
            .map(|(name, value)| Header { name, value })
            .collect(),
        status_text: head.status_text,
        body,
        space,
    }
}

/// The times of a load that began then.
fn timing(began: TimeTicks, of: &LoadTimingInfo) -> LoadTiming {
    // A time that was not taken is that of the beginning, and so is one before it, as of a connection that was asked for by another.
    let since = |time: TimeTicks| u64::try_from((time - began).in_microseconds()).unwrap_or(0);
    let connect = &of.connect_timing;
    let has = |time: TimeTicks| !time.is_null();
    LoadTiming {
        connection: has(connect.connect_start).then(|| ConnectTiming {
            lookup: has(connect.domain_lookup_start).then(|| {
                [
                    since(connect.domain_lookup_start),
                    since(connect.domain_lookup_end),
                ]
            }),
            connect: [since(connect.connect_start), since(connect.connect_end)],
            secure: has(connect.ssl_start).then(|| since(connect.ssl_start)),
        }),
        request_start: since(of.send_start),
        response_start: since(of.receive_headers_start),
        head_start: since(of.receive_non_informational_headers_start),
    }
}

/// A network error's answer: ErrorToString, with the zone's reason where it made no connection.
fn network_error(error: NetError, refusal: Option<String>) -> SendError {
    SendError::Network(match refusal {
        Some(why) => format!(
            "{}: the zone made no connection: {why}",
            error_to_string(error)
        ),
        None => error_to_string(error),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_net_stack::base::net_errors::{
        ERR_CONNECTION_RESET, ERR_PROXY_CONNECTION_FAILED,
    };

    /// A connect the zone refused states its reason beside the job's error; any other error is ErrorToString.
    #[test]
    fn a_refusal_names_the_zone_reason() {
        assert_eq!(
            network_error(ERR_PROXY_CONNECTION_FAILED, Some("refused".into())),
            SendError::Network(format!(
                "{}: the zone made no connection: refused",
                error_to_string(ERR_PROXY_CONNECTION_FAILED)
            ))
        );
        assert_eq!(
            network_error(ERR_CONNECTION_RESET, None),
            SendError::Network(error_to_string(ERR_CONNECTION_RESET))
        );
    }

    /// The zone's fields reach the transaction as they are: method, URL, each header in order, the body as one
    /// element, and the privacy mode.
    #[test]
    fn request_info_carries_the_zone_fields() {
        let request = Request {
            method: "POST".into(),
            url: "https://example.test/a".into(),
            headers: vec![Header {
                name: b"User-Agent".to_vec(),
                value: b"t".to_vec(),
            }],
            body: Some(b"x".to_vec()),
            priority: apiclient_net::RequestPriority::Medium,
            priority_incremental: true,
        };
        let info = request_info(&request, PrivacyMode::Enabled);
        assert_eq!(info.url.as_str(), "https://example.test/a");
        assert_eq!(info.method, b"POST");
        assert_eq!(
            info.extra_headers.get_header(b"User-Agent"),
            Some(&b"t"[..])
        );
        assert!(info.upload_data_stream.is_some());
        assert!(info.priority_incremental);
        assert_eq!(info.privacy_mode, PrivacyMode::Enabled);
    }

    /// Each protocol a response states is the Reply's, and its fields keep their order.
    #[test]
    fn reply_maps_the_protocol_and_keeps_field_order() {
        let head = Head {
            status: 200,
            status_text: Vec::new(),
            connection_info: HttpConnectionInfo::Http2,
            headers: vec![
                (b"b".to_vec(), b"1".to_vec()),
                (b"a".to_vec(), b"2".to_vec()),
            ],
            timing: LoadTimingInfo {
                send_start: TimeTicks::from_microseconds(70),
                ..LoadTimingInfo::default()
            },
        };
        let r = reply(
            (TimeTicks::from_microseconds(50), Space::Local),
            head,
            (b"ok".to_vec(), 2),
        );
        assert_eq!((r.timing.request_start, r.timing.connection), (20, None));
        assert_eq!(r.protocol, Protocol::H2);
        assert_eq!(r.headers[0].name, b"b");
        assert_eq!(r.headers[1].name, b"a");
        assert_eq!(r.body, b"ok");
    }
}
