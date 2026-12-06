//! The followed Chrome's wire, as libcurl-impersonate options: the TLS ClientHello, the HTTP/2 preface and the
//! stream priority Chrome 155 (CfT 155.0.8059.84, testing/harness.js) sends. Each value is measured against that
//! Chrome with testing/wire_native.mjs; a difference the stack cannot express is named at its option.

use std::ffi::{c_int, c_long, c_void};
use std::sync::OnceLock;

use crate::boringssl;
use crate::curl::*;
use crate::stack::Easy;

/// The trust anchor IDs Chrome 155 requests (draft-ietf-tls-trust-anchor-ids), in the order it sends them.
const TRUST_ANCHORS: &str = "44947.2.1,44947.2.6,44947.2.13,44947.2.14,44947.2.15,44947.2.18,44947.2.19,44947.2.20,\
    52580.200109.1.7,52580.200109.1.8,52580.200109.1.9,52580.200109.1.10,52580.200109.1.11,52580.200109.1.12,\
    52580.200109.1.13,52580.200109.1.18,52580.200109.1.19,11129.9.1,11129.9.4,11129.9.5,11129.9.6,11129.9.7,\
    11129.9.8,11129.9.10,11129.9.11,11129.9.12,11129.9.13,11129.9.15";

/// `ids` as SSL_CTX_set1_requested_trust_anchors takes them: each ID a non-empty 8-bit-length-prefixed relative
/// OID, its arcs in base 128 with the high bit set on every byte but an arc's last (X.690 §8.20 Encoding of a
/// relative object identifier value).
fn encode_trust_anchors(ids: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for id in ids.split(',') {
        let mut enc: Vec<u8> = Vec::new();
        for arc in id.split('.') {
            let mut v: u32 = arc
                .parse()
                .expect("a trust anchor ID arc is a decimal number");
            let mut bytes = vec![(v & 0x7f) as u8];
            v >>= 7;
            while v > 0 {
                bytes.push((v & 0x7f) as u8 | 0x80);
                v >>= 7;
            }
            enc.extend(bytes.iter().rev());
        }
        out.push(u8::try_from(enc.len()).expect("a trust anchor ID is at most 255 bytes"));
        out.extend(enc);
    }
    out
}

/// Runs at each handshake's start, before BoringSSL writes the ClientHello: the server_padding request
/// (extension 0x12e0) with 0 bytes, which BoringSSL sets only per SSL.
extern "C" fn on_info(ssl: *const c_void, event: c_int, _value: c_int) {
    if event == boringssl::SSL_CB_HANDSHAKE_START {
        // SAFETY: BoringSSL passes the SSL whose handshake is starting, which it owns and keeps alive for the
        // call; the setter writes that SSL's handshake configuration, which this callback is given to adjust.
        unsafe { boringssl::SSL_set_server_padding_request(ssl.cast_mut(), 0) };
    }
}

/// curl's CURLOPT_SSL_CTX_FUNCTION: runs on each connection's SSL_CTX after curl's own TLS options and before
/// the SSL is made from it.
extern "C" fn on_ssl_ctx(_h: *mut Curl, ctx: *mut c_void, _user: *mut c_void) -> c_int {
    static IDS: OnceLock<Vec<u8>> = OnceLock::new();
    let ids = IDS.get_or_init(|| encode_trust_anchors(TRUST_ANCHORS));
    // SAFETY: `ctx` is the live SSL_CTX curl hands this callback for the duration of the call; BoringSSL
    // copies the ID list, and the info callback is a static function.
    unsafe {
        boringssl::SSL_CTX_set_grease_sigalgs_enabled(ctx, 1);
        assert!(
            boringssl::SSL_CTX_set1_requested_trust_anchors(ctx, ids.as_ptr(), ids.len()) == 1,
            "BoringSSL refused the trust anchor ID list"
        );
        boringssl::SSL_CTX_set_info_callback(ctx, Some(on_info));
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
    // GREASE in signature_algorithms, the server_padding request and the trust anchor order, which no
    // curl-impersonate option reaches, are set on each connection's SSL_CTX.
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

#[cfg(test)]
mod tests {
    use super::encode_trust_anchors;

    /// X.690 §8.20.5's example, {8571 3 2} as C2 7B 03 02, behind its length; and the 186-byte trust_anchors
    /// extension Chrome 155 sends is these IDs behind its 2-byte list length.
    #[test]
    fn relative_oids() {
        assert_eq!(encode_trust_anchors("8571.3.2"), [4, 0xc2, 0x7b, 3, 2]);
        assert_eq!(
            encode_trust_anchors("44947.2.1"),
            [5, 0x82, 0xdf, 0x13, 2, 1]
        );
        assert_eq!(encode_trust_anchors(super::TRUST_ANCHORS).len() + 2, 186);
    }
}
