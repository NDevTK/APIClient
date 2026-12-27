//! Chromium net/http/proxy_client_socket.cc at 159.0.8154.112: what every tunnelling proxy socket shares: the
//! CONNECT request's head (RFC 9110 §9.3.6 CONNECT) and the handling of a proxy's 407. The two auth functions are
//! the zone's half of a tunnel's round, since the zone holds the controller (docs/net-stack-design.md §3).

use super::http_auth_controller::HttpAuthController;
use super::http_request_headers::{
    HttpRequestHeaders, K_HOST, K_PROXY_AUTHORIZATION, K_PROXY_CONNECTION, K_USER_AGENT,
};
use super::http_request_info::HttpRequestInfo;
use super::http_response_info::HttpResponseInfo;
use crate::base::host_port_pair::HostPortPair;
use crate::base::net_errors::{ERR_IO_PENDING, ERR_PROXY_AUTH_REQUESTED, NetError, OK};
use crate::ssl::ssl_info::SslInfo;
use url::Url;

/// HttpProxyClientSocket's request_: the CONNECT to `endpoint`, as `https://` and the endpoint, which is what the
/// auth controller generates a token for.
pub fn tunnel_request_info(endpoint: &HostPortPair) -> HttpRequestInfo {
    HttpRequestInfo {
        method: b"CONNECT".to_vec(),
        ..HttpRequestInfo::new(
            Url::parse(&format!("https://{endpoint}"), None).expect("an address"),
        )
    }
}

/// The socket's DoGenerateAuthToken and DoCalculateHeaders as the zone runs them for one round of the tunnel to
/// `endpoint`: the `Proxy-Authorization` value `auth` has for its CONNECT, or none without an identity; Err with
/// the controller's error. A handler's posted task runs here, as the zone's loop would run it at once.
pub fn proxy_authorization_for_round(
    auth: &mut HttpAuthController,
    endpoint: &HostPortPair,
) -> Result<Option<Vec<u8>>, NetError> {
    let mut rv =
        auth.maybe_generate_auth_token(&tunnel_request_info(endpoint), &SslInfo::default());
    if rv == ERR_IO_PENDING {
        rv = auth
            .run_posted_tasks()
            .expect("a token that answered ERR_IO_PENDING completes through its posted task");
    }
    if rv != OK {
        return Err(rv);
    }
    if !auth.have_auth() {
        return Ok(None);
    }
    let mut authorization_headers = HttpRequestHeaders::new();
    auth.add_authorization_header(&mut authorization_headers);
    Ok(authorization_headers
        .get_header(K_PROXY_AUTHORIZATION)
        .map(<[u8]>::to_vec))
}

/// BuildTunnelRequest: `CONNECT host:port HTTP/1.1`, then `Host` first (RFC 9112 §3.2 asks that it lead),
/// `Proxy-Connection: keep-alive` for HTTP/1.0 proxies, `User-Agent` when there is one, then `extra_headers`.
pub fn build_tunnel_request(
    endpoint: &HostPortPair,
    extra_headers: &HttpRequestHeaders,
    user_agent: &[u8],
) -> (Vec<u8>, HttpRequestHeaders) {
    let host_and_port = endpoint.to_string();
    let request_line = format!("CONNECT {host_and_port} HTTP/1.1\r\n").into_bytes();
    let mut request_headers = HttpRequestHeaders::new();
    request_headers.set_header(K_HOST, host_and_port.as_bytes());
    request_headers.set_header(K_PROXY_CONNECTION, b"keep-alive");
    if !user_agent.is_empty() {
        request_headers.set_header(K_USER_AGENT, user_agent);
    }
    request_headers.merge_from(extra_headers);
    (request_line, request_headers)
}

/// HandleProxyAuthChallenge, the zone's half of a 407 the socket answered ERR_PROXY_AUTH_REQUESTED with: the
/// controller reads the sanitized 407's challenges, and the challenge to prompt for moves to `response`.
/// ERR_PROXY_AUTH_REQUESTED when a handler was chosen, whether or not an identity is ready to try; otherwise the
/// controller's error.
pub fn handle_proxy_auth_challenge(
    auth: &mut HttpAuthController,
    response: &mut HttpResponseInfo,
) -> NetError {
    let headers = response
        .headers
        .as_ref()
        .expect("a 407 response has its headers");
    // response->ssl_info: HttpStreamParser sets none on a tunnel's response, so it is SSLInfo's default.
    let rv = auth.handle_auth_challenge(headers, &SslInfo::default(), false, true);
    auth.take_auth_info(&mut response.auth_challenge);
    if rv == OK {
        return ERR_PROXY_AUTH_REQUESTED;
    }
    rv
}

/// The fields of a 407 that SanitizeProxyAuth keeps: the hop-by-hop ones, which decide whether the connection
/// can carry the next attempt, the length, and the challenge.
const K_HEADERS_TO_KEEP: [&[u8]; 8] = [
    b"connection",
    b"proxy-connection",
    b"keep-alive",
    b"trailer",
    b"transfer-encoding",
    b"upgrade",
    b"content-length",
    b"proxy-authenticate",
];

/// SanitizeProxyAuth: every other field of a proxy's 407 is dropped, so nothing the proxy (or an attacker on the
/// path to it) says reaches the page as if the origin had said it.
pub fn sanitize_proxy_auth(response: &mut HttpResponseInfo) {
    let headers = response
        .headers
        .as_mut()
        .expect("a 407 response has its headers");
    let mut headers_to_remove: Vec<Vec<u8>> = Vec::new();
    let mut iter = 0;
    while let Some((header_name, _)) = headers.enumerate_header_lines(&mut iter) {
        if !K_HEADERS_TO_KEEP
            .iter()
            .any(|keep| keep.eq_ignore_ascii_case(header_name))
        {
            headers_to_remove.push(header_name.to_vec());
        }
    }
    let names: Vec<&[u8]> = headers_to_remove.iter().map(Vec::as_slice).collect();
    headers.remove_headers(&names);
}
