//! BoringSSL's C interface, the part the wire sets that curl-impersonate's options do not reach. The library is
//! the one libcurl-impersonate links (its lib/deps/libssl.a), whose pinned include/openssl/ssl.h these follow.
//! Its SSL_CTX and SSL are opaque here.

use std::ffi::{c_int, c_void};

/// ssl.h `SSL_CB_HANDSHAKE_START`: the info callback's event at the start of a handshake.
pub const SSL_CB_HANDSHAKE_START: c_int = 0x10;

/// ssl.h `SSL_CTX_set_info_callback`'s callback shape.
pub type InfoCallback = extern "C" fn(ssl: *const c_void, event: c_int, value: c_int);

unsafe extern "C" {
    pub fn SSL_CTX_set_grease_sigalgs_enabled(ctx: *mut c_void, enabled: c_int);
    pub fn SSL_CTX_set1_requested_trust_anchors(
        ctx: *mut c_void,
        ids: *const u8,
        ids_len: usize,
    ) -> c_int;
    pub fn SSL_CTX_set_info_callback(ctx: *mut c_void, cb: Option<InfoCallback>);
    pub fn SSL_set_server_padding_request(ssl: *mut c_void, num_bytes: u16);
}
