//! libcurl's C interface, the part the send uses. Constants come from the linked stack's own curl.h, evaluated
//! by build.rs. A `CURLoption`'s number encodes its argument type (curl.h `CURLOPTTYPE_*`): below 10000 a
//! `long`, from 10000 an object pointer, from 20000 a function pointer, from 30000 a `curl_off_t`.

use std::ffi::{c_char, c_int, c_long, c_uint, c_void};

/// The constants under curl.h's own names, which spell some in mixed case (`CURL_SSLVERSION_TLSv1_2`).
#[allow(non_upper_case_globals)]
mod consts {
    include!(concat!(env!("OUT_DIR"), "/curl_consts.rs"));
}
pub use consts::*;

/// curl.h `CURL`: an easy handle, opaque.
#[repr(C)]
pub struct Curl {
    _opaque: [u8; 0],
}

/// multi.h `CURLM`: a multi handle, opaque.
#[repr(C)]
pub struct Multi {
    _opaque: [u8; 0],
}

/// curl.h `CURLSH`: a share handle, opaque.
#[repr(C)]
pub struct Share {
    _opaque: [u8; 0],
}

/// multi.h `struct CURLMsg`'s data: a pointer, or the transfer's CURLcode for CURLMSG_DONE.
#[repr(C)]
pub union MsgData {
    pub whatever: *mut c_void,
    pub result: c_int,
}

/// multi.h `struct CURLMsg`: what a multi handle reports of one transfer.
#[repr(C)]
pub struct Msg {
    pub msg: c_int,
    pub easy_handle: *mut Curl,
    pub data: MsgData,
}

/// multi.h `struct curl_waitfd`: a descriptor curl_multi_poll waits on beside its own, the events asked
/// (CURL_WAIT_POLLIN, CURL_WAIT_POLLOUT) and those that happened.
#[repr(C)]
pub struct WaitFd {
    pub fd: Socket,
    pub events: std::ffi::c_short,
    pub revents: std::ffi::c_short,
}

/// curl.h `struct curl_slist`: a singly linked list of C strings, which curl_slist_append copies in.
#[repr(C)]
pub struct Slist {
    _data: *mut c_char,
    _next: *mut Slist,
}

/// curl.h `curl_socket_t`: a descriptor on Unix, a SOCKET on Windows.
#[cfg(unix)]
pub type Socket = c_int;
#[cfg(windows)]
pub type Socket = usize;

/// curl.h `CURL_SOCKET_BAD`: -1, or Winsock's INVALID_SOCKET (all bits set).
#[cfg(unix)]
pub const SOCKET_BAD: Socket = -1;
#[cfg(windows)]
pub const SOCKET_BAD: Socket = usize::MAX;

/// curl.h `curl_opensocket_callback`: CURLOPT_OPENSOCKETDATA, the purpose, and the address curl resolved.
pub type OpenSocketCallback = extern "C" fn(*mut c_void, c_int, *mut c_void) -> Socket;

/// curl.h `curl_sockopt_callback`: CURLOPT_SOCKOPTDATA, the socket, and its purpose.
pub type SockoptCallback = extern "C" fn(*mut c_void, Socket, c_int) -> c_int;

/// curl.h `curl_write_callback`, the shape of CURLOPT_WRITEFUNCTION and CURLOPT_HEADERFUNCTION.
pub type WriteCallback = extern "C" fn(*const c_char, usize, usize, *mut c_void) -> usize;

/// curl.h `curl_debug_callback`, the shape of CURLOPT_DEBUGFUNCTION: the handle, the curl_infotype (an enum,
/// passed as an int), the bytes and their length, and CURLOPT_DEBUGDATA; answers 0.
pub type DebugCallback =
    extern "C" fn(*mut Curl, c_int, *const c_char, usize, *mut c_void) -> c_int;

/// curl.h `curl_ssl_ctx_callback`, the shape of CURLOPT_SSL_CTX_FUNCTION: the handle, the connection's SSL_CTX
/// (BoringSSL's here), and CURLOPT_SSL_CTX_DATA; answers a CURLcode.
pub type SslCtxCallback = extern "C" fn(*mut Curl, *mut c_void, *mut c_void) -> c_int;

unsafe extern "C" {
    pub fn curl_global_init(flags: c_long) -> c_int;
    pub fn curl_easy_init() -> *mut Curl;
    pub fn curl_easy_cleanup(h: *mut Curl);
    pub fn curl_easy_setopt(h: *mut Curl, option: c_int, ...) -> c_int;
    pub fn curl_easy_getinfo(h: *mut Curl, info: c_int, ...) -> c_int;
    pub fn curl_easy_strerror(code: c_int) -> *const c_char;
    pub fn curl_multi_init() -> *mut Multi;
    pub fn curl_multi_setopt(m: *mut Multi, option: c_int, ...) -> c_int;
    pub fn curl_multi_add_handle(m: *mut Multi, h: *mut Curl) -> c_int;
    pub fn curl_multi_remove_handle(m: *mut Multi, h: *mut Curl) -> c_int;
    pub fn curl_multi_perform(m: *mut Multi, running: *mut c_int) -> c_int;
    pub fn curl_multi_poll(
        m: *mut Multi,
        extra: *mut WaitFd,
        extra_n: c_uint,
        timeout_ms: c_int,
        n: *mut c_int,
    ) -> c_int;
    pub fn curl_multi_wakeup(m: *mut Multi) -> c_int;
    pub fn curl_multi_info_read(m: *mut Multi, left: *mut c_int) -> *mut Msg;
    pub fn curl_multi_cleanup(m: *mut Multi) -> c_int;
    pub fn curl_share_init() -> *mut Share;
    pub fn curl_share_setopt(s: *mut Share, option: c_int, ...) -> c_int;
    pub fn curl_share_cleanup(s: *mut Share) -> c_int;
    pub fn curl_slist_append(list: *mut Slist, s: *const c_char) -> *mut Slist;
    pub fn curl_slist_free_all(list: *mut Slist);
}

/// A constant as the C `int` an option, info or code argument is passed as.
pub fn code(v: i64) -> c_int {
    c_int::try_from(v).expect("a curl.h option, info or error number fits an int")
}
