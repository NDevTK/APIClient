//! The network service's URLLoader for one Send, as services/network/url_loader.cc sits over //net: the zone's
//! request as the HttpRequestInfo net_stack's URLRequestHttpJob runs, and the job's end as the protocol's Reply
//! or SendError.

use std::cell::RefCell;
use std::rc::Rc;

use apiclient_net::{Header, PrivacyMode, Protocol, Reply, Request, SendError};
use apiclient_net_stack::base::elements_upload_data_stream::ElementsUploadDataStream;
use apiclient_net_stack::base::net_errors::{NetError, error_to_string};
use apiclient_net_stack::base::upload_bytes_element_reader::UploadBytesElementReader;
use apiclient_net_stack::base::upload_data_stream::UploadDataStream;
use apiclient_net_stack::http::http_connection_info::HttpConnectionInfo;
use apiclient_net_stack::http::http_request_headers::HttpRequestHeaders;
use apiclient_net_stack::http::http_request_info::HttpRequestInfo;
use apiclient_net_stack::socket::transport_client_socket_pool::Pool;
use apiclient_net_stack::url_request::url_request_http_job::{Response, UrlRequestHttpJob};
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

/// Starts send `id` of `request` in `partition` at `privacy_mode`, its connections through `proxy`, on `pool`. `supports_spdy`: whether its
/// server is known to speak HTTP/2.
pub fn start(
    pool: &Rc<Pool>,
    id: u64,
    partition: &str,
    privacy_mode: PrivacyMode,
    request: &Request,
    proxy: Option<&str>,
    supports_spdy: bool,
) -> UrlRequestHttpJob {
    UrlRequestHttpJob::start(
        pool,
        id,
        partition,
        request_info(request, privacy_mode),
        request.priority,
        supports_spdy,
        apiclient_net::proxy::proxy_chain(proxy),
    )
}

/// Send `id`'s answer once its job ended, None while it runs: the reply, or the job's error with the zone's
/// reason where the zone made no connection for it.
pub fn take_answer(
    job: &UrlRequestHttpJob,
    pool: &Pool,
    id: u64,
) -> Option<Result<Reply, SendError>> {
    Some(match job.take_answer()? {
        Ok(response) => Ok(reply(response)),
        Err(error) => Err(network_error(error, pool.take_refusal(id))),
    })
}

/// The protocol's Reply of a job's response. Chrome reads no trailer field.
fn reply(response: Response) -> Reply {
    Reply {
        status: response.status,
        protocol: match response.connection_info {
            HttpConnectionInfo::Http0_9 => Protocol::Http09,
            HttpConnectionInfo::Http1_0 => Protocol::Http10,
            HttpConnectionInfo::Http1_1 => Protocol::Http11,
            HttpConnectionInfo::Http2 => Protocol::H2,
            HttpConnectionInfo::Unknown => {
                unreachable!("the job asserts a response states its protocol")
            }
        },
        headers: response
            .headers
            .into_iter()
            .map(|(name, value)| Header { name, value })
            .collect(),
        trailers: Vec::new(),
        body: response.body,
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
        let r = reply(Response {
            status: 200,
            connection_info: HttpConnectionInfo::Http2,
            headers: vec![
                (b"b".to_vec(), b"1".to_vec()),
                (b"a".to_vec(), b"2".to_vec()),
            ],
            body: b"ok".to_vec(),
        });
        assert_eq!(r.protocol, Protocol::H2);
        assert_eq!(r.headers[0].name, b"b");
        assert_eq!(r.headers[1].name, b"a");
        assert_eq!(r.body, b"ok");
    }
}
