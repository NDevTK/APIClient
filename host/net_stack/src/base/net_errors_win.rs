//! Chromium net/base/net_errors_win.cc's MapSystemError at 159.0.8154.112, and tcp_socket_win.cc's MapConnectError
//! over it: the net error a Winsock or Win32 error is reported as. The zone maps its connect's errors and the
//! network process its sockets' reads and writes, so both report what Chrome's would.

use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_BAD_DEVICE, ERROR_BROKEN_PIPE,
    ERROR_BUFFER_OVERFLOW, ERROR_BUSY, ERROR_CALL_NOT_IMPLEMENTED, ERROR_DIR_NOT_EMPTY,
    ERROR_DISK_FULL, ERROR_FILE_EXISTS, ERROR_FILE_NOT_FOUND, ERROR_FILE_TOO_LARGE,
    ERROR_FILENAME_EXCED_RANGE, ERROR_HANDLE_DISK_FULL, ERROR_HANDLE_EOF, ERROR_INVALID_HANDLE,
    ERROR_INVALID_NAME, ERROR_INVALID_PARAMETER, ERROR_IO_DEVICE, ERROR_LOCK_VIOLATION,
    ERROR_NOT_ENOUGH_MEMORY, ERROR_OUTOFMEMORY, ERROR_PATH_NOT_FOUND, ERROR_POSSIBLE_DEADLOCK,
    ERROR_SHARING_VIOLATION, ERROR_SUCCESS, ERROR_TOO_MANY_OPEN_FILES, ERROR_VIRUS_INFECTED,
    ERROR_WRITE_PROTECT,
};
use windows_sys::Win32::Networking::WinSock::{
    WSA_IO_INCOMPLETE, WSA_IO_PENDING, WSAEACCES, WSAEADDRINUSE, WSAEADDRNOTAVAIL, WSAEAFNOSUPPORT,
    WSAECONNABORTED, WSAECONNREFUSED, WSAECONNRESET, WSAEDISCON, WSAEHOSTUNREACH, WSAEINVAL,
    WSAEISCONN, WSAEMSGSIZE, WSAENETDOWN, WSAENETRESET, WSAENETUNREACH, WSAENOBUFS, WSAENOTCONN,
    WSAETIMEDOUT, WSAEWOULDBLOCK,
};

use crate::base::net_errors::*;

/// MapSystemError: `os_error`, a Winsock or Win32 error code, as a net error; a code the table does not list
/// is ERR_FAILED.
pub fn map_system_error(os_error: i32) -> NetError {
    match os_error {
        WSAEWOULDBLOCK | WSA_IO_PENDING => ERR_IO_PENDING,
        WSAEACCES => ERR_ACCESS_DENIED,
        WSAENETDOWN => ERR_INTERNET_DISCONNECTED,
        WSAETIMEDOUT => ERR_TIMED_OUT,
        // WSAENETRESET is keep-alive's.
        WSAECONNRESET | WSAENETRESET => ERR_CONNECTION_RESET,
        WSAECONNABORTED => ERR_CONNECTION_ABORTED,
        WSAECONNREFUSED => ERR_CONNECTION_REFUSED,
        WSA_IO_INCOMPLETE | WSAEDISCON => ERR_CONNECTION_CLOSED,
        WSAEISCONN => ERR_SOCKET_IS_CONNECTED,
        WSAEHOSTUNREACH | WSAENETUNREACH => ERR_ADDRESS_UNREACHABLE,
        WSAEADDRNOTAVAIL => ERR_ADDRESS_INVALID,
        WSAEMSGSIZE => ERR_MSG_TOO_BIG,
        WSAENOTCONN => ERR_SOCKET_NOT_CONNECTED,
        WSAEAFNOSUPPORT => ERR_ADDRESS_UNREACHABLE,
        WSAEINVAL => ERR_INVALID_ARGUMENT,
        WSAEADDRINUSE => ERR_ADDRESS_IN_USE,
        WSAENOBUFS => ERR_NO_BUFFER_SPACE,
        _ => u32::try_from(os_error).map_or(ERR_FAILED, map_win32_error),
    }
}

/// The table's system-error rows, Win32 error codes being unsigned.
fn map_win32_error(os_error: u32) -> NetError {
    match os_error {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => ERR_FILE_NOT_FOUND,
        ERROR_TOO_MANY_OPEN_FILES => ERR_INSUFFICIENT_RESOURCES,
        ERROR_ACCESS_DENIED => ERR_ACCESS_DENIED,
        ERROR_INVALID_HANDLE => ERR_INVALID_HANDLE,
        ERROR_NOT_ENOUGH_MEMORY | ERROR_OUTOFMEMORY => ERR_OUT_OF_MEMORY,
        ERROR_WRITE_PROTECT | ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION => ERR_ACCESS_DENIED,
        ERROR_HANDLE_EOF => ERR_FAILED,
        ERROR_HANDLE_DISK_FULL => ERR_FILE_NO_SPACE,
        ERROR_FILE_EXISTS => ERR_FILE_EXISTS,
        ERROR_INVALID_PARAMETER => ERR_INVALID_ARGUMENT,
        ERROR_BUFFER_OVERFLOW => ERR_FILE_PATH_TOO_LONG,
        ERROR_DISK_FULL => ERR_FILE_NO_SPACE,
        ERROR_CALL_NOT_IMPLEMENTED => ERR_NOT_IMPLEMENTED,
        ERROR_INVALID_NAME => ERR_INVALID_ARGUMENT,
        ERROR_DIR_NOT_EMPTY => ERR_FAILED,
        ERROR_BUSY => ERR_ACCESS_DENIED,
        ERROR_ALREADY_EXISTS => ERR_FILE_EXISTS,
        ERROR_FILENAME_EXCED_RANGE => ERR_FILE_PATH_TOO_LONG,
        ERROR_FILE_TOO_LARGE => ERR_FILE_NO_SPACE,
        ERROR_VIRUS_INFECTED => ERR_FILE_VIRUS_INFECTED,
        ERROR_IO_DEVICE | ERROR_POSSIBLE_DEADLOCK => ERR_ACCESS_DENIED,
        ERROR_BAD_DEVICE => ERR_INVALID_ARGUMENT,
        ERROR_BROKEN_PIPE => ERR_CONNECTION_RESET,
        ERROR_SUCCESS => OK,
        _ => ERR_FAILED,
    }
}

/// tcp_socket_win.cc's MapConnectError: a connect's Winsock error, where WSAEACCES (Windows Firewall blocked the
/// connection) and WSAETIMEDOUT read as the connection's and any other the table leaves at ERR_FAILED is
/// ERR_CONNECTION_FAILED.
///
/// Named residual. Not covered: NetworkChangeNotifier::IsOffline's ERR_INTERNET_DISCONNECTED in place of
/// ERR_ADDRESS_UNREACHABLE. Next diff: the zone's network change notifier. Absence shows as an unreachable
/// connect on an offline machine reported ERR_ADDRESS_UNREACHABLE where Chrome reports ERR_INTERNET_DISCONNECTED.
pub fn map_connect_error(os_error: i32) -> NetError {
    match os_error {
        WSAEACCES => ERR_NETWORK_ACCESS_DENIED,
        WSAETIMEDOUT => ERR_CONNECTION_TIMED_OUT,
        e => match map_system_error(e) {
            ERR_FAILED => ERR_CONNECTION_FAILED,
            net_error => net_error,
        },
    }
}

/// An I/O error as MapSystemError reads it: its Winsock or Win32 code, or ERR_FAILED for one the OS did not
/// report.
pub fn map_io_error(e: &std::io::Error) -> NetError {
    e.raw_os_error().map_or(ERR_FAILED, map_system_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rows a TCP client meets, a system error's row, and the two MapConnectError reads its own way.
    #[test]
    fn the_table() {
        assert_eq!(map_system_error(WSAECONNREFUSED), ERR_CONNECTION_REFUSED);
        assert_eq!(map_system_error(WSAEWOULDBLOCK), ERR_IO_PENDING);
        assert_eq!(map_system_error(WSA_IO_PENDING), ERR_IO_PENDING);
        assert_eq!(map_system_error(WSAEDISCON), ERR_CONNECTION_CLOSED);
        assert_eq!(map_system_error(WSAENOTCONN), ERR_SOCKET_NOT_CONNECTED);
        assert_eq!(map_system_error(WSAETIMEDOUT), ERR_TIMED_OUT);
        assert_eq!(
            map_system_error(ERROR_BROKEN_PIPE as i32),
            ERR_CONNECTION_RESET
        );
        assert_eq!(map_system_error(0), OK);
        assert_eq!(map_system_error(-1), ERR_FAILED);
        assert_eq!(map_connect_error(WSAECONNREFUSED), ERR_CONNECTION_REFUSED);
        assert_eq!(map_connect_error(WSAETIMEDOUT), ERR_CONNECTION_TIMED_OUT);
        assert_eq!(map_connect_error(WSAEACCES), ERR_NETWORK_ACCESS_DENIED);
        assert_eq!(
            map_connect_error(ERROR_HANDLE_EOF as i32),
            ERR_CONNECTION_FAILED
        );
        assert_eq!(map_connect_error(WSAENETUNREACH), ERR_ADDRESS_UNREACHABLE);
    }
}
