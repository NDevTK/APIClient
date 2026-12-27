//! Chromium net/spdy/spdy_http_utils_unittest.cc at 159.0.8154.112, case for case. The response cases are
//! parameterized in Chrome over the raw-string and Builder arms with the same expectations; only the raw-string
//! arm, the one Chrome 155 runs by default, is ported, so each runs once. request.extra_headers is a local
//! HttpRequestHeaders, which is what the C++ cases pass.

use super::spdy_http_utils::*;
use crate::base::ip_address::IpAddress;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::net_errors::*;
use crate::base::request_priority::{DEFAULT_PRIORITY, RequestPriority};
use crate::http::http_request_headers::HttpRequestHeaders;
use crate::http::http_request_info::HttpRequestInfo;
use crate::http::http_response_headers::HttpResponseHeaders;
use crate::http::http_response_headers_test_util::http_response_headers_to_simple_string;
use crate::http::http_response_info::HttpResponseInfo;
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;
use crate::quiche::http2::core::spdy_protocol::{HTTP2_METHOD_HEADER, HTTP2_STATUS_HEADER};
use url::Url;

use RequestPriority::*;

/// Pseudo-header fields precede the other fields (RFC 9113 §8.3 HTTP Control Data).
fn check_ordering(headers: &HttpHeaderBlock) {
    let mut seen_http_header = false;
    for (name, _) in headers.iter() {
        if name.starts_with(b":") {
            assert!(!seen_http_header, "Header order is incorrect:\n{headers:?}");
        } else {
            seen_http_header = true;
        }
    }
}

/// headers[name], for a name that is present.
fn get<'h>(headers: &'h HttpHeaderBlock, name: &str) -> &'h [u8] {
    headers
        .find(name.as_bytes())
        .unwrap_or_else(|| panic!("{name} is present"))
        .1
}

fn request(method: &str, priority_incremental: bool) -> (HttpRequestInfo, HttpRequestHeaders) {
    let info = HttpRequestInfo {
        method: method.as_bytes().to_vec(),
        priority_incremental,
        ..HttpRequestInfo::new(
            Url::parse("https://www.google.com/index.html", None).expect("an address"),
        )
    };
    let mut extra_headers = HttpRequestHeaders::new();
    extra_headers.set_header(b"User-Agent", b"Chrome/1.1");
    (info, extra_headers)
}

#[test]
fn convert_request_priority_to_spdy3_priority() {
    assert_eq!(0, convert_request_priority_to_spdy_priority(Highest));
    assert_eq!(1, convert_request_priority_to_spdy_priority(Medium));
    assert_eq!(2, convert_request_priority_to_spdy_priority(Low));
    assert_eq!(3, convert_request_priority_to_spdy_priority(Lowest));
    assert_eq!(4, convert_request_priority_to_spdy_priority(Idle));
    assert_eq!(5, convert_request_priority_to_spdy_priority(Throttled));
}

#[test]
fn convert_spdy3_priority_to_request_priority() {
    assert_eq!(Highest, convert_spdy_priority_to_request_priority(0));
    assert_eq!(Medium, convert_spdy_priority_to_request_priority(1));
    assert_eq!(Low, convert_spdy_priority_to_request_priority(2));
    assert_eq!(Lowest, convert_spdy_priority_to_request_priority(3));
    assert_eq!(Idle, convert_spdy_priority_to_request_priority(4));
    assert_eq!(Throttled, convert_spdy_priority_to_request_priority(5));
    // Invalid values, which still map.
    for i in 6..u8::MAX {
        assert_eq!(Idle, convert_spdy_priority_to_request_priority(i));
    }
}

#[test]
fn create_spdy_headers_from_http_request_http2() {
    let (request, extra_headers) = request("GET", true);
    let mut headers = HttpHeaderBlock::new();
    create_spdy_headers_from_http_request(&request, Some(Highest), &extra_headers, &mut headers);
    check_ordering(&headers);
    assert_eq!(b"GET", get(&headers, ":method"));
    assert_eq!(b"https", get(&headers, ":scheme"));
    assert_eq!(b"www.google.com", get(&headers, ":authority"));
    assert_eq!(b"/index.html", get(&headers, ":path"));
    assert_eq!(b"u=0, i", get(&headers, "priority"));
    assert!(headers.find(b":version").is_none());
    assert_eq!(b"Chrome/1.1", get(&headers, "user-agent"));
}

#[test]
fn create_spdy_headers_from_http_request_for_extended_connect_test() {
    let (request, extra_headers) = request("CONNECT", true);
    let mut headers = HttpHeaderBlock::new();
    create_spdy_headers_from_http_request_for_extended_connect(
        &request,
        Some(Highest),
        b"connect-ftp",
        &extra_headers,
        &mut headers,
    );
    check_ordering(&headers);
    assert_eq!(b"CONNECT", get(&headers, ":method"));
    assert_eq!(b"https", get(&headers, ":scheme"));
    assert_eq!(b"www.google.com", get(&headers, ":authority"));
    assert_eq!(b"connect-ftp", get(&headers, ":protocol"));
    assert_eq!(b"/index.html", get(&headers, ":path"));
    assert_eq!(b"u=0, i", get(&headers, "priority"));
    assert_eq!(b"Chrome/1.1", get(&headers, "user-agent"));
}

#[test]
fn create_spdy_headers_with_default_priority() {
    let (request, extra_headers) = request("GET", false);
    let mut headers = HttpHeaderBlock::new();
    create_spdy_headers_from_http_request(
        &request,
        Some(DEFAULT_PRIORITY),
        &extra_headers,
        &mut headers,
    );
    check_ordering(&headers);
    assert_eq!(b"GET", get(&headers, ":method"));
    assert_eq!(b"https", get(&headers, ":scheme"));
    assert_eq!(b"www.google.com", get(&headers, ":authority"));
    assert_eq!(b"/index.html", get(&headers, ":path"));
    assert!(!headers.contains(HTTP2_PRIORITY_HEADER));
    assert!(!headers.contains(b":version"));
    assert_eq!(b"Chrome/1.1", get(&headers, "user-agent"));
}

#[test]
fn create_spdy_headers_with_existing_priority() {
    let (request, mut extra_headers) = request("GET", true);
    extra_headers.set_header(HTTP2_PRIORITY_HEADER, b"explicit-priority");
    let mut headers = HttpHeaderBlock::new();
    create_spdy_headers_from_http_request(&request, Some(Highest), &extra_headers, &mut headers);
    check_ordering(&headers);
    assert_eq!(b"GET", get(&headers, ":method"));
    assert_eq!(b"https", get(&headers, ":scheme"));
    assert_eq!(b"www.google.com", get(&headers, ":authority"));
    assert_eq!(b"/index.html", get(&headers, ":path"));
    assert_eq!(b"explicit-priority", get(&headers, "priority"));
    assert!(headers.find(b":version").is_none());
    assert_eq!(b"Chrome/1.1", get(&headers, "user-agent"));
}

#[test]
fn create_spdy_headers_from_http_request_connect_http2() {
    let (request, extra_headers) = request("CONNECT", true);
    let mut headers = HttpHeaderBlock::new();
    create_spdy_headers_from_http_request(
        &request,
        Some(DEFAULT_PRIORITY),
        &extra_headers,
        &mut headers,
    );
    check_ordering(&headers);
    assert_eq!(b"CONNECT", get(&headers, ":method"));
    assert!(headers.find(b":scheme").is_none());
    assert_eq!(b"www.google.com:443", get(&headers, ":authority"));
    assert!(headers.find(b":path").is_none());
    assert!(headers.find(b":version").is_none());
    assert_eq!(b"Chrome/1.1", get(&headers, "user-agent"));
}

/// Not in Chrome's file: the block's order is the order on the wire, which docs/net-stack-design.md's
/// pseudo-header row records for Chrome 155.
#[test]
fn create_spdy_headers_pseudo_header_order() {
    let (request, extra_headers) = request("GET", true);
    let mut headers = HttpHeaderBlock::new();
    create_spdy_headers_from_http_request(&request, Some(Highest), &extra_headers, &mut headers);
    let names: Vec<&[u8]> = headers.iter().map(|(name, _)| name).collect();
    assert_eq!(
        vec![
            &b":method"[..],
            b":authority",
            b":scheme",
            b":path",
            b"user-agent",
            b"priority"
        ],
        names
    );
}

fn to_simple_string(headers: &HttpResponseHeaders) -> String {
    String::from_utf8(http_response_headers_to_simple_string(headers)).unwrap()
}

#[test]
fn spdy_headers_to_http_response_test() {
    const EXPECTED_SIMPLE_STRING: &str = "HTTP/1.1 200\n\
         content-type: text/html\n\
         cache-control: no-cache, no-store\n\
         set-cookie: test_cookie=1234567890; Max-Age=3600; Secure; HttpOnly\n\
         set-cookie: session_id=abcdefghijklmnopqrstuvwxyz; Path=/; HttpOnly\n";
    let mut input = HttpHeaderBlock::new();
    input.value_proxy(HTTP2_STATUS_HEADER).assign(b"200");
    input.value_proxy(b"content-type").assign(b"text/html");
    input
        .value_proxy(b"cache-control")
        .assign(b"no-cache, no-store");
    input.append_value_or_add_header(
        b"set-cookie",
        b"test_cookie=1234567890; Max-Age=3600; Secure; HttpOnly",
    );
    input.append_value_or_add_header(
        b"set-cookie",
        b"session_id=abcdefghijklmnopqrstuvwxyz; Path=/; HttpOnly",
    );

    let endpoint = IpEndPoint::new(IpAddress::from_bytes(&[127, 0, 0, 1]), 80);
    let mut output = HttpResponseInfo {
        remote_endpoint: endpoint.clone(),
        ..Default::default()
    };

    assert_eq!(OK, spdy_headers_to_http_response(&input, &mut output));

    // This is set.
    assert!(output.was_fetched_via_spdy);

    // This is untouched.
    assert_eq!(endpoint, output.remote_endpoint);

    assert_eq!(
        EXPECTED_SIMPLE_STRING,
        to_simple_string(output.headers.as_ref().unwrap())
    );
}

fn perform_conversion(headers: &HttpHeaderBlock) -> Result<String, NetError> {
    spdy_headers_to_http_response_headers_using_raw_string(headers).map(|h| to_simple_string(&h))
}

fn status_200() -> HttpHeaderBlock {
    let mut headers = HttpHeaderBlock::new();
    headers.value_proxy(HTTP2_STATUS_HEADER).assign(b"200");
    headers
}

#[test]
fn no_status() {
    let headers = HttpHeaderBlock::new();
    assert_eq!(
        Err(ERR_INCOMPLETE_HTTP2_HEADERS),
        perform_conversion(&headers)
    );
}

#[test]
fn empty_status() {
    let mut headers = HttpHeaderBlock::new();
    headers.value_proxy(b":status").assign(b"");
    assert_eq!(
        Ok("HTTP/1.1 200\n".to_string()),
        perform_conversion(&headers)
    );
}

#[test]
fn plain_200() {
    // ":status" does not appear as a header in the output.
    assert_eq!(
        Ok("HTTP/1.1 200\n".to_string()),
        perform_conversion(&status_200())
    );
}

#[test]
fn multiple_location() {
    let mut headers = HttpHeaderBlock::new();
    headers.value_proxy(HTTP2_STATUS_HEADER).assign(b"304");
    headers
        .value_proxy(b"Location")
        .assign(b"https://example.com/1");
    headers.append_value_or_add_header(b"location", b"https://example.com/2");
    assert_eq!(
        Err(ERR_RESPONSE_HEADERS_MULTIPLE_LOCATION),
        perform_conversion(&headers)
    );
}

#[test]
fn spaces_among_values() {
    let mut headers = status_200();
    headers.value_proxy(b"spaces").assign(b"foo  ,   bar");
    assert_eq!(
        Ok("HTTP/1.1 200\nspaces: foo  ,   bar\n".to_string()),
        perform_conversion(&headers)
    );
}

#[test]
fn repeated_header() {
    let mut headers = status_200();
    headers.append_value_or_add_header(b"name", b"value1");
    headers.append_value_or_add_header(b"name", b"value2");
    assert_eq!(
        Ok("HTTP/1.1 200\nname: value1\nname: value2\n".to_string()),
        perform_conversion(&headers)
    );
}

#[test]
fn empty_value() {
    let mut headers = status_200();
    headers.append_value_or_add_header(b"empty", b"");
    assert_eq!(
        Ok("HTTP/1.1 200\nempty: \n".to_string()),
        perform_conversion(&headers)
    );
}

#[test]
fn pseudo_headers_are_dropped() {
    let mut headers = status_200();
    headers.value_proxy(HTTP2_METHOD_HEADER).assign(b"GET");
    headers.value_proxy(b"Content-Length").assign(b"5");
    headers.value_proxy(b":fake").assign(b"ignored");
    assert_eq!(
        Ok("HTTP/1.1 200\nContent-Length: 5\n".to_string()),
        perform_conversion(&headers)
    );
}

#[test]
fn double_empty_location_header() {
    let mut headers = status_200();
    headers.append_value_or_add_header(b"location", b"");
    headers.append_value_or_add_header(b"location", b"");
    assert_eq!(
        Ok("HTTP/1.1 200\nlocation: \nlocation: \n".to_string()),
        perform_conversion(&headers)
    );
}

#[test]
fn different_location_header_triggers_error() {
    let mut headers = status_200();
    headers.append_value_or_add_header(b"location", b"https://same/");
    headers.append_value_or_add_header(b"location", b"https://same/");
    headers.append_value_or_add_header(b"location", b"https://different/");
    assert_eq!(
        Err(ERR_RESPONSE_HEADERS_MULTIPLE_LOCATION),
        perform_conversion(&headers)
    );
}

#[test]
fn location_equivalence_ignores_surrounding_space() {
    let mut headers = status_200();
    headers.append_value_or_add_header(b"location", b" https://same/");
    headers.append_value_or_add_header(b"location", b"https://same/ ");
    assert_eq!(
        Ok("HTTP/1.1 200\nlocation: https://same/\nlocation: https://same/\n".to_string()),
        perform_conversion(&headers)
    );
}

#[test]
fn multiple_content_disposition() {
    let mut headers = status_200();
    headers
        .value_proxy(b"content-disposition")
        .assign(b"inline");
    headers.append_value_or_add_header(b"content-disposition", b"attachment; filename=foo.html");
    assert_eq!(
        Err(ERR_RESPONSE_HEADERS_MULTIPLE_CONTENT_DISPOSITION),
        perform_conversion(&headers)
    );
}

#[test]
fn identical_content_disposition_allowed() {
    let mut headers = status_200();
    headers.append_value_or_add_header(b"content-disposition", b"inline");
    headers.append_value_or_add_header(b"content-disposition", b"inline");
    assert_eq!(
        Ok("HTTP/1.1 200\ncontent-disposition: inline\ncontent-disposition: inline\n".to_string()),
        perform_conversion(&headers)
    );
}

#[test]
fn comma_separated_content_disposition_rejected() {
    let mut headers = status_200();
    headers.append_value_or_add_header(
        b"content-disposition",
        b"inline, attachment; filename=foo.html",
    );
    assert_eq!(
        Err(ERR_RESPONSE_HEADERS_MULTIPLE_CONTENT_DISPOSITION),
        perform_conversion(&headers)
    );
}

/// The armed control: h2 0.4.12's pseudo-header order, which the wire row records against Chrome's, fails the
/// order check.
#[test]
#[should_panic(expected = "assertion `left == right` failed")]
fn negative_control_h2_pseudo_header_order() {
    let (request, extra_headers) = request("GET", false);
    let mut headers = HttpHeaderBlock::new();
    create_spdy_headers_from_http_request(&request, None, &extra_headers, &mut headers);
    let names: Vec<&[u8]> = headers.iter().map(|(name, _)| name).take(4).collect();
    assert_eq!(
        vec![&b":method"[..], b":scheme", b":authority", b":path"],
        names
    );
}
