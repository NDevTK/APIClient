//! The followed Chrome's wire, as libcurl-impersonate options: the TLS ClientHello, the HTTP/2 preface and the
//! stream priority Chrome 155 (CfT 155.0.8059.84, testing/harness.js) sends. Each value is measured against that
//! Chrome with testing/wire_native.mjs; a difference the stack cannot express is named at its option.

use std::ffi::{c_int, c_long, c_void};
use std::sync::OnceLock;

use apiclient_net_stack::ssl::ssl_config::SslContextConfig;

use crate::boringssl;
use crate::curl::*;
use crate::stack::Easy;

/// curl's CURLOPT_SSL_CTX_FUNCTION: runs on each connection's SSL_CTX after curl's own TLS options and before
/// the SSL is made from it.
extern "C" fn on_ssl_ctx(_h: *mut Curl, ctx: *mut c_void, _user: *mut c_void) -> c_int {
    static IDS: OnceLock<Vec<u8>> = OnceLock::new();
    let ids = IDS.get_or_init(|| SslContextConfig::chrome().trust_anchor_ids);
    // SAFETY: `ctx` is the live SSL_CTX curl hands this callback for the duration of the call; BoringSSL
    // copies the ID list.
    unsafe {
        boringssl::SSL_CTX_set_grease_sigalgs_enabled(ctx, 1);
        assert!(
            boringssl::SSL_CTX_set1_requested_trust_anchors(ctx, ids.as_ptr(), ids.len()) == 1,
            "BoringSSL refused the trust anchor ID list"
        );
    }
    code(CURLE_OK)
}

/// Applies the wire to the send handle `p`, which has no other TLS or HTTP/2 option set.
pub(crate) fn apply(p: &Easy) {
    // ClientHello: cipher suites, groups (X25519MLKEM768 first, two key shares), signature algorithms with
    // ML-DSA, brotli certificate compression, ALPN h2/http1.1, ALPS on its new codepoint 0x44cd, session
    // tickets, SCT and OCSP status requests, GREASE, and BoringSSL's per-connection extension permutation.
    p.set_long(
        CURLOPT_SSLVERSION,
        (CURL_SSLVERSION_TLSv1_2 | CURL_SSLVERSION_MAX_DEFAULT) as c_long,
    );
    p.set_static_str(
        CURLOPT_SSL_CIPHER_LIST,
        c"TLS_AES_128_GCM_SHA256:TLS_AES_256_GCM_SHA384:TLS_CHACHA20_POLY1305_SHA256:ECDHE-ECDSA-AES128-GCM-SHA256:\
          ECDHE-RSA-AES128-GCM-SHA256:ECDHE-ECDSA-AES256-GCM-SHA384:ECDHE-RSA-AES256-GCM-SHA384:\
          ECDHE-ECDSA-CHACHA20-POLY1305:ECDHE-RSA-CHACHA20-POLY1305:ECDHE-RSA-AES128-SHA:ECDHE-RSA-AES256-SHA:\
          AES128-GCM-SHA256:AES256-GCM-SHA384:AES128-SHA:AES256-SHA",
    );
    p.set_static_str(CURLOPT_SSL_EC_CURVES, c"X25519MLKEM768:X25519:P-256:P-384");
    p.set_long(CURLOPT_TLS_KEY_SHARES_LIMIT, 2);
    p.set_static_str(
        CURLOPT_SSL_SIGNATURE_ALGORITHMS,
        c"mldsa44:mldsa65:mldsa87:ecdsa_secp256r1_sha256:rsa_pss_rsae_sha256:rsa_pkcs1_sha256:ecdsa_secp384r1_sha384:\
          rsa_pss_rsae_sha384:rsa_pkcs1_sha384:rsa_pss_rsae_sha512:rsa_pkcs1_sha512",
    );
    p.set_static_str(CURLOPT_SSL_CERT_COMPRESSION, c"brotli");
    p.set_long(CURLOPT_SSL_ENABLE_ALPN, 1);
    p.set_long(CURLOPT_SSL_ENABLE_ALPS, 1);
    p.set_long(CURLOPT_TLS_USE_NEW_ALPS_CODEPOINT, 1);
    p.set_long(CURLOPT_SSL_ENABLE_TICKET, 1);
    p.set_long(CURLOPT_TLS_SIGNED_CERT_TIMESTAMPS, 1);
    p.set_long(CURLOPT_TLS_STATUS_REQUEST, 1);
    p.set_long(CURLOPT_TLS_GREASE, 1);
    p.set_long(CURLOPT_SSL_PERMUTE_EXTENSIONS, 1);
    // The encrypted_client_hello extension (0xfe0d) as GREASE, which Chrome 155 sends in every ClientHello
    // on Linux, Windows and macOS (host-matrix's measure job). A machine whose Chrome policy sets
    // EncryptedClientHelloEnabled to false captures it without one.
    p.set_static_str(CURLOPT_ECH, c"grease");
    // GREASE in signature_algorithms and the trust anchor order, which no curl-impersonate option reaches, are
    // set on each connection's SSL_CTX.
    p.set_ssl_ctx_callback(on_ssl_ctx);
    // HTTP/2 (RFC 9113 §3.4 HTTP/2 Connection Preface, §6.5 SETTINGS, §6.9 WINDOW_UPDATE): SETTINGS 1:65536
    // 2:0 4:6291456 6:262144, a connection WINDOW_UPDATE of 15663105, pseudo-headers :method :authority :scheme
    // :path, and an exclusive dependency on stream 0.
    // Named residual. Not covered: HTTP/3, which Chrome moves an origin to after an Alt-Svc advertisement. Next
    // diff: the QUIC transport parameters and HTTP/3 settings measured against Chrome on a QUIC endpoint. Its
    // absence shows as an origin advertising h3 receiving this host's requests over TCP where Chrome's arrive
    // over QUIC.
    p.set_static_str(CURLOPT_HTTP2_SETTINGS, c"1:65536;2:0;4:6291456;6:262144");
    p.set_long(CURLOPT_HTTP2_WINDOW_UPDATE, 15663105);
    p.set_static_str(CURLOPT_HTTP2_PSEUDO_HEADERS_ORDER, c"masp");
    p.set_long(CURLOPT_STREAM_EXCLUSIVE, 1);
}
