//! Chromium net/spdy/spdy_http_utils.cc at 155.0.8059.84: an HTTP/2 request's header block made from the request,
//! and a response's header block read into HttpResponseHeaders. The request's pseudo-header fields come first, in
//! Chrome's order :method, :authority, :scheme, :path (the pseudo-header wire row of docs/net-stack-design.md
//! step 6), then its headers in order, then its RFC 9218 Priority field.

use crate::base::net_errors::{
    ERR_INCOMPLETE_HTTP2_HEADERS, ERR_RESPONSE_HEADERS_MULTIPLE_CONTENT_DISPOSITION,
    ERR_RESPONSE_HEADERS_MULTIPLE_LOCATION, NetError, OK,
};
use crate::base::request_priority::{MAXIMUM_PRIORITY, MINIMUM_PRIORITY, RequestPriority};
use crate::base::url_util::{get_host_and_optional_port, get_host_and_port};
use crate::http::http_request_headers::HttpRequestHeaders;
use crate::http::http_request_info::HttpRequestInfo;
use crate::http::http_response_headers::HttpResponseHeaders;
use crate::http::http_response_info::HttpResponseInfo;
use crate::http::http_util::headers_contain_multiple_copies_of_field;
use crate::quic::quic_http_utils::convert_request_priority_to_quic_priority;
use crate::quiche::common::http::http_header_block::{HttpHeaderBlock, InsertResult};
use crate::quiche::http2::core::spdy_protocol::{
    HTTP2_AUTHORITY_HEADER, HTTP2_METHOD_HEADER, HTTP2_PATH_HEADER, HTTP2_PROTOCOL_HEADER,
    HTTP2_SCHEME_HEADER, HTTP2_STATUS_HEADER, SpdyPriority, V3_HIGHEST_PRIORITY,
};
use crate::quiche::quic::core::quic_stream_priority::{
    HttpStreamPriority, serialize_priority_field_value,
};

/// The RFC 9218 Priority field's name, lower case as HTTP/2 writes it.
pub const HTTP2_PRIORITY_HEADER: &[u8] = b"priority";

/// Adds `name: value` to `headers`, which has no header `name` yet.
fn add_unique_spdy_header(name: &[u8], value: &[u8], headers: &mut HttpHeaderBlock) {
    let insert_result = headers.insert((name, value));
    assert_eq!(
        insert_result,
        InsertResult::Inserted,
        "{} is added once",
        String::from_utf8_lossy(name)
    );
}

/// GURL::PathForRequest: the path and query.
fn path_for_request(url: &url::Url) -> &[u8] {
    url[url::Position::BeforePath..url::Position::AfterQuery].as_bytes()
}

/// SpdyHeadersToHttpResponse: sets `response`'s headers from `headers` and marks it fetched over HTTP/2, or
/// returns the error SpdyHeadersToHttpResponseHeadersUsingRawString gives and leaves `response` as it was.
///
/// Chrome 155 reads kSpdyHeadersToHttpResponseUseBuilder, disabled by default, to pick
/// HttpResponseHeaders::Builder over the raw-string parse. The two give the same headers
/// (spdy_http_utils_unittest runs every case through both), so this is the raw-string arm alone.
pub fn spdy_headers_to_http_response(
    headers: &HttpHeaderBlock,
    response: &mut HttpResponseInfo,
) -> NetError {
    match spdy_headers_to_http_response_headers_using_raw_string(headers) {
        Ok(response_headers) => {
            response.headers = Some(response_headers);
            response.was_fetched_via_spdy = true;
            OK
        }
        Err(error) => error,
    }
}

/// SpdyHeadersToHttpResponseHeadersUsingRawString: a status line from :status, then a line for each value of each
/// regular header (a NUL in a value separates values), parsed as an HTTP/1.1 head. Two different Location or
/// Content-Disposition values are refused as a smuggling attempt.
pub fn spdy_headers_to_http_response_headers_using_raw_string(
    headers: &HttpHeaderBlock,
) -> Result<HttpResponseHeaders, NetError> {
    let Some((_, status)) = headers.find(HTTP2_STATUS_HEADER) else {
        return Err(ERR_INCOMPLETE_HTTP2_HEADERS);
    };

    let mut raw_headers = [&b"HTTP/1.1 "[..], status, &b"\0"[..]].concat();
    for (name, value) in headers.iter() {
        debug_assert!(!name.is_empty(), "a header block's names are not empty");
        // Pseudo-header fields are not headers (RFC 9113 §8.3 HTTP Control Data).
        if name[0] == b':' {
            continue;
        }
        for tval in value.split(|&c| c == 0) {
            raw_headers.extend_from_slice(name);
            raw_headers.push(b':');
            raw_headers.extend_from_slice(tval);
            raw_headers.push(0);
        }
    }

    let response_headers = HttpResponseHeaders::new(&raw_headers);

    if headers_contain_multiple_copies_of_field(&response_headers, b"location") {
        return Err(ERR_RESPONSE_HEADERS_MULTIPLE_LOCATION);
    }
    if headers_contain_multiple_copies_of_field(&response_headers, b"content-disposition") {
        return Err(ERR_RESPONSE_HEADERS_MULTIPLE_CONTENT_DISPOSITION);
    }
    Ok(response_headers)
}

/// CreateSpdyHeadersFromHttpRequest: adds `info`'s pseudo-header fields to `headers` (for CONNECT, :method and
/// an :authority with the port), then `request_headers` lower-cased, less the connection-specific ones RFC 9113
/// §8.2.2 forbids and Host, then the Priority field `priority` and `info.priority_incremental` give, unless the
/// request set one or it states only defaults.
pub fn create_spdy_headers_from_http_request(
    info: &HttpRequestInfo,
    priority: Option<RequestPriority>,
    request_headers: &HttpRequestHeaders,
    headers: &mut HttpHeaderBlock,
) {
    headers.insert((HTTP2_METHOD_HEADER, &info.method));
    if info.method == b"CONNECT" {
        headers.insert((
            HTTP2_AUTHORITY_HEADER,
            get_host_and_port(&info.url).as_bytes(),
        ));
    } else {
        headers.insert((
            HTTP2_AUTHORITY_HEADER,
            get_host_and_optional_port(&info.url).as_bytes(),
        ));
        headers.insert((HTTP2_SCHEME_HEADER, info.url.scheme().as_bytes()));
        headers.insert((HTTP2_PATH_HEADER, path_for_request(&info.url)));
    }

    for header in request_headers.headers() {
        let name = header.key.to_ascii_lowercase();
        if matches!(
            &name[..],
            [] | [b':', ..] | b"connection" | b"proxy-connection" | b"transfer-encoding" | b"host"
        ) {
            continue;
        }
        add_unique_spdy_header(&name, &header.value, headers);
    }

    // The Priority field, unless the request set one. QUIC's helpers write it; its value is the same over HTTP/2.
    if let Some(priority) = priority {
        if !headers.contains(HTTP2_PRIORITY_HEADER) {
            let quic_priority = HttpStreamPriority {
                urgency: i32::from(convert_request_priority_to_quic_priority(priority)),
                incremental: info.priority_incremental,
            };
            let serialized_priority = serialize_priority_field_value(quic_priority);
            if !serialized_priority.is_empty() {
                add_unique_spdy_header(
                    HTTP2_PRIORITY_HEADER,
                    serialized_priority.as_bytes(),
                    headers,
                );
            }
        }
    }
}

/// CreateSpdyHeadersFromHttpRequestForExtendedConnect: an extended CONNECT (RFC 8441 §4 The Extended CONNECT
/// Method) for `ext_connect_protocol`, whose :scheme and :path lead, and whose :authority omits a default port.
/// `info`'s method is CONNECT.
pub fn create_spdy_headers_from_http_request_for_extended_connect(
    info: &HttpRequestInfo,
    priority: Option<RequestPriority>,
    ext_connect_protocol: &[u8],
    request_headers: &HttpRequestHeaders,
    headers: &mut HttpHeaderBlock,
) {
    assert_eq!(info.method, b"CONNECT", "an extended CONNECT is a CONNECT");

    headers.insert((HTTP2_SCHEME_HEADER, info.url.scheme().as_bytes()));
    headers.insert((HTTP2_PATH_HEADER, path_for_request(&info.url)));
    headers.insert((HTTP2_PROTOCOL_HEADER, ext_connect_protocol));

    create_spdy_headers_from_http_request(info, priority, request_headers, headers);

    // Replaces the :authority CONNECT wrote, in place, so it stays among the pseudo-header fields.
    headers.insert((
        HTTP2_AUTHORITY_HEADER,
        get_host_and_optional_port(&info.url).as_bytes(),
    ));
}

/// CreateSpdyHeadersFromHttpRequestForWebSocket: a WebSocket's extended CONNECT (RFC 8441 §5 Using Extended
/// CONNECT to Bootstrap the WebSocket Protocol), with `request_headers` as create_spdy_headers_from_http_request
/// adds them, less Upgrade.
pub fn create_spdy_headers_from_http_request_for_websocket(
    url: &url::Url,
    request_headers: &HttpRequestHeaders,
    headers: &mut HttpHeaderBlock,
) {
    headers.insert((HTTP2_METHOD_HEADER, b"CONNECT"));
    headers.insert((
        HTTP2_AUTHORITY_HEADER,
        get_host_and_optional_port(url).as_bytes(),
    ));
    headers.insert((HTTP2_SCHEME_HEADER, b"https"));
    headers.insert((HTTP2_PATH_HEADER, path_for_request(url)));
    headers.insert((HTTP2_PROTOCOL_HEADER, b"websocket"));

    for header in request_headers.headers() {
        let name = header.key.to_ascii_lowercase();
        if matches!(
            &name[..],
            [] | [b':', ..]
                | b"upgrade"
                | b"connection"
                | b"proxy-connection"
                | b"transfer-encoding"
                | b"host"
        ) {
            continue;
        }
        add_unique_spdy_header(&name, &header.value, headers);
    }
}

const _: () = assert!(
    (RequestPriority::Highest as u8 - RequestPriority::Lowest as u8) < 4
        && (RequestPriority::Highest as u8 - MINIMUM_PRIORITY as u8) < 6,
    "request priority incompatible with spdy"
);

/// ConvertRequestPriorityToSpdyPriority: HIGHEST is SPDY/3 priority 0, and each lower priority one more.
pub fn convert_request_priority_to_spdy_priority(priority: RequestPriority) -> SpdyPriority {
    MAXIMUM_PRIORITY as SpdyPriority - priority as SpdyPriority + V3_HIGHEST_PRIORITY
}

/// ConvertSpdyPriorityToRequestPriority: the inverse, with a SPDY/3 priority past THROTTLED's read as IDLE.
pub fn convert_spdy_priority_to_request_priority(priority: SpdyPriority) -> RequestPriority {
    let steps = priority - V3_HIGHEST_PRIORITY;
    if steps > MAXIMUM_PRIORITY as SpdyPriority - MINIMUM_PRIORITY as SpdyPriority {
        return RequestPriority::Idle;
    }
    RequestPriority::ALL[usize::from(MAXIMUM_PRIORITY as SpdyPriority - steps)]
}
