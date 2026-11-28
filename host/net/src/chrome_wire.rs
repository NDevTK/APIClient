//! The followed Chrome's wire, as libcurl-impersonate options: the TLS ClientHello, the HTTP/2 preface and the
//! stream priority Chrome 155 (CfT 155.0.8059.84, testing/harness.js) sends. Each value is measured against that
//! Chrome with testing/wire_native.mjs; a difference the stack cannot express is named at its option.

use std::ffi::c_long;

use crate::Partition;
use crate::curl::*;

/// Applies the wire to `p`'s handle, which has no other TLS or HTTP/2 option set.
pub(crate) fn apply(p: &Partition) {
    // ClientHello: cipher suites, groups (X25519MLKEM768 first, two key shares), signature algorithms with
    // ML-DSA, brotli certificate compression, ALPN h2/http1.1, ALPS on its new codepoint 0x44cd, session
    // tickets, SCT and OCSP status requests, GREASE, and BoringSSL's per-connection extension permutation.
    p.set_long(CURLOPT_HTTP_VERSION, CURL_HTTP_VERSION_2_0 as c_long);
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
    // Named residual. Not covered: Chrome 155 puts a GREASE value first in signature_algorithms, which BoringSSL
    // does with SSL_CTX_set_grease_sigalgs_enabled and no curl option reaches. Next diff: a CURLOPT_SSL_CTX_FUNCTION
    // callback that calls it. Its absence shows in testing/wire_native.mjs as the signature_algorithms extension
    // differing by its first entry.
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
    // Chrome 155 sends no encrypted_client_hello GREASE (three captures).
    p.set_static_str(CURLOPT_ECH, c"false");
    // Named residual. Not covered: Chrome 155's server_padding request (extension 0x12e0, BoringSSL's
    // SSL_set_server_padding_request with 0 bytes) and its fixed trust anchor order, which curl-impersonate
    // shuffles per connection. Next diff: both set per SSL from the stack's callbacks. Its absence shows in
    // testing/wire_native.mjs as 0x12e0 only in Chrome and the trust_anchors extension differing in order.
    p.set_static_str(
        CURLOPT_TLS_TRUST_ANCHORS,
        c"44947.2.1,44947.2.6,44947.2.13,44947.2.14,44947.2.15,44947.2.18,44947.2.19,44947.2.20,52580.200109.1.7,\
          52580.200109.1.8,52580.200109.1.9,52580.200109.1.10,52580.200109.1.11,52580.200109.1.12,52580.200109.1.13,\
          52580.200109.1.18,52580.200109.1.19,11129.9.1,11129.9.4,11129.9.5,11129.9.6,11129.9.7,11129.9.8,11129.9.10,\
          11129.9.11,11129.9.12,11129.9.13,11129.9.15",
    );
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
