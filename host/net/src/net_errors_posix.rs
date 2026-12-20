//! Chromium net/base/net_errors_posix.cc's MapSystemError at 155.0.8059.84, and socket_posix.cc's MapConnectError
//! over it: the net error an OS call's errno is reported as. The zone maps its connect's errors and the network
//! process its sockets' reads and writes, so both report what Chrome's would.

use apiclient_net_stack::base::net_errors::*;

/// MapSystemError: `os_error`, an errno, as a net error; an errno the table does not list is ERR_FAILED.
pub fn map_system_error(os_error: i32) -> NetError {
    match os_error {
        0 => OK,
        libc::EAGAIN => ERR_IO_PENDING,
        libc::EACCES => ERR_ACCESS_DENIED,
        libc::ENETDOWN => ERR_INTERNET_DISCONNECTED,
        libc::ETIMEDOUT => ERR_TIMED_OUT,
        // ENETRESET is keep-alive's.
        libc::ECONNRESET | libc::ENETRESET | libc::EPIPE => ERR_CONNECTION_RESET,
        libc::ECONNABORTED => ERR_CONNECTION_ABORTED,
        libc::ECONNREFUSED => ERR_CONNECTION_REFUSED,
        libc::EHOSTUNREACH | libc::EHOSTDOWN | libc::ENETUNREACH | libc::EAFNOSUPPORT => {
            ERR_ADDRESS_UNREACHABLE
        }
        libc::EADDRNOTAVAIL => ERR_ADDRESS_INVALID,
        libc::EMSGSIZE => ERR_MSG_TOO_BIG,
        libc::ENOTCONN => ERR_SOCKET_NOT_CONNECTED,
        libc::EISCONN => ERR_SOCKET_IS_CONNECTED,
        libc::EINVAL | libc::E2BIG | libc::EFAULT | libc::ENODEV => ERR_INVALID_ARGUMENT,
        libc::EADDRINUSE => ERR_ADDRESS_IN_USE,
        libc::EBADF => ERR_INVALID_HANDLE,
        libc::EBUSY | libc::EDEADLK | libc::ENFILE | libc::ENOLCK | libc::EUSERS | libc::EMFILE => {
            ERR_INSUFFICIENT_RESOURCES
        }
        libc::ECANCELED => ERR_ABORTED,
        libc::EDQUOT | libc::ENOSPC => ERR_FILE_NO_SPACE,
        libc::EEXIST => ERR_FILE_EXISTS,
        libc::EFBIG => ERR_FILE_TOO_BIG,
        libc::EISDIR | libc::EPERM | libc::EROFS | libc::ETXTBSY => ERR_ACCESS_DENIED,
        libc::ENAMETOOLONG => ERR_FILE_PATH_TOO_LONG,
        libc::ENOBUFS => ERR_NO_BUFFER_SPACE,
        libc::ENOENT | libc::ENOTDIR => ERR_FILE_NOT_FOUND,
        libc::ENOMEM => ERR_OUT_OF_MEMORY,
        libc::ENOSYS | libc::ENOTSUP | libc::ENOPROTOOPT => ERR_NOT_IMPLEMENTED,
        _ => ERR_FAILED,
    }
}

/// MapConnectError: a connect's errno, where EACCES and ETIMEDOUT read as the connection's and any other the
/// table leaves at ERR_FAILED is ERR_CONNECTION_FAILED. (EINPROGRESS, which a non-blocking connect answers while it
/// runs, is never a finished connect's error.)
pub fn map_connect_error(os_error: i32) -> NetError {
    match os_error {
        libc::EACCES => ERR_NETWORK_ACCESS_DENIED,
        libc::ETIMEDOUT => ERR_CONNECTION_TIMED_OUT,
        e => match map_system_error(e) {
            ERR_FAILED => ERR_CONNECTION_FAILED,
            net_error => net_error,
        },
    }
}

/// An I/O error as MapSystemError reads it: its errno, or ERR_FAILED for one the OS did not report.
pub fn map_io_error(e: &std::io::Error) -> NetError {
    e.raw_os_error().map_or(ERR_FAILED, map_system_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rows a TCP client meets, and the two MapConnectError reads its own way.
    #[test]
    fn the_table() {
        assert_eq!(map_system_error(libc::ECONNREFUSED), ERR_CONNECTION_REFUSED);
        assert_eq!(map_system_error(libc::EWOULDBLOCK), ERR_IO_PENDING);
        assert_eq!(map_system_error(libc::EPIPE), ERR_CONNECTION_RESET);
        assert_eq!(map_system_error(libc::ENOTCONN), ERR_SOCKET_NOT_CONNECTED);
        assert_eq!(map_system_error(libc::ETIMEDOUT), ERR_TIMED_OUT);
        assert_eq!(map_system_error(libc::EIO), ERR_FAILED);
        assert_eq!(
            map_connect_error(libc::ECONNREFUSED),
            ERR_CONNECTION_REFUSED
        );
        assert_eq!(map_connect_error(libc::ETIMEDOUT), ERR_CONNECTION_TIMED_OUT);
        assert_eq!(map_connect_error(libc::EACCES), ERR_NETWORK_ACCESS_DENIED);
        assert_eq!(map_connect_error(libc::EPERM), ERR_ACCESS_DENIED);
        assert_eq!(map_connect_error(libc::EIO), ERR_CONNECTION_FAILED);
        assert_eq!(
            map_connect_error(libc::ENETUNREACH),
            ERR_ADDRESS_UNREACHABLE
        );
    }
}
