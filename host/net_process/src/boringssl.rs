//! BoringSSL's C interface, the part the wire sets that curl-impersonate's options do not reach. The library is
//! the one libcurl-impersonate links (its lib/deps/libssl.a), whose pinned include/openssl/ssl.h these follow.
//! Its SSL_CTX and SSL are opaque here.

use std::ffi::{c_int, c_void};

unsafe extern "C" {
    pub fn SSL_CTX_set_grease_sigalgs_enabled(ctx: *mut c_void, enabled: c_int);
    pub fn SSL_CTX_set1_requested_trust_anchors(
        ctx: *mut c_void,
        ids: *const u8,
        ids_len: usize,
    ) -> c_int;
}
