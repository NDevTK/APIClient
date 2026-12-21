//! TCPSocket::SetDefaultOptionsForClient (Chromium net/socket/tcp_socket_posix.cc and tcp_socket_win.cc at
//! 159.0.8154.112), which TCPClientSocket::OpenSocket calls on every client socket it opens: no Nagle delay, and
//! TCP keep-alive probes after 45 seconds of silence and 45 seconds apart. The zone opens every socket, so it
//! sets them; the process a socket is handed to may make no setsockopt call. A socket works without either
//! option, so, as in Chrome, a failure is not an error of the connection.

#[cfg(unix)]
use std::os::fd::{AsRawFd as _, BorrowedFd};
#[cfg(windows)]
use std::os::windows::io::{AsRawSocket as _, BorrowedSocket};

/// kTCPKeepAliveSeconds.
const TCP_KEEP_ALIVE_SECONDS: u32 = 45;

/// setsockopt(2) of an int.
#[cfg(unix)]
fn set_option(
    fd: BorrowedFd<'_>,
    level: libc::c_int,
    name: libc::c_int,
    value: libc::c_int,
) -> bool {
    // SAFETY: a live socket and an int option.
    let rc = unsafe {
        libc::setsockopt(
            fd.as_raw_fd(),
            level,
            name,
            (&raw const value).cast(),
            size_of::<libc::c_int>() as libc::socklen_t,
        )
    };
    rc == 0
}

/// TCPSocketPosix::SetDefaultOptionsForClient. SetTCPKeepAlive stops at the first option the kernel refuses.
#[cfg(unix)]
pub(crate) fn set_default_options_for_client(socket: BorrowedFd<'_>) {
    let delay = TCP_KEEP_ALIVE_SECONDS as libc::c_int;
    set_option(socket, libc::IPPROTO_TCP, libc::TCP_NODELAY, 1);
    if !set_option(socket, libc::SOL_SOCKET, libc::SO_KEEPALIVE, 1) {
        return;
    }
    #[cfg(target_os = "linux")]
    let _ = set_option(socket, libc::IPPROTO_TCP, libc::TCP_KEEPIDLE, delay)
        && set_option(socket, libc::IPPROTO_TCP, libc::TCP_KEEPINTVL, delay);
    #[cfg(target_os = "macos")]
    set_option(socket, libc::IPPROTO_TCP, libc::TCP_KEEPALIVE, delay);
}

/// TCPSocketWin::SetDefaultOptionsForClient, its keep-alive delays in milliseconds.
#[cfg(windows)]
pub(crate) fn set_default_options_for_client(socket: BorrowedSocket<'_>) {
    use windows_sys::Win32::Networking::WinSock::{
        IPPROTO_TCP, SIO_KEEPALIVE_VALS, SOCKET, TCP_NODELAY, WSAIoctl, setsockopt, tcp_keepalive,
    };
    let socket = socket.as_raw_socket() as SOCKET;
    let on: i32 = 1;
    let delay = TCP_KEEP_ALIVE_SECONDS * 1000;
    let keepalive = tcp_keepalive {
        onoff: 1,
        keepalivetime: delay,
        keepaliveinterval: delay,
    };
    let mut returned = 0;
    // SAFETY: a live socket; each input is a live value of the size stated, and no output is asked for.
    let rv = unsafe {
        setsockopt(
            socket,
            IPPROTO_TCP,
            TCP_NODELAY,
            (&raw const on).cast(),
            size_of::<i32>() as i32,
        );
        WSAIoctl(
            socket,
            SIO_KEEPALIVE_VALS,
            (&raw const keepalive).cast(),
            size_of::<tcp_keepalive>() as u32,
            std::ptr::null_mut(),
            0,
            &mut returned,
            std::ptr::null_mut(),
            None,
        )
    };
    debug_assert!(
        rv == 0,
        "SIO_KEEPALIVE_VALS: {}",
        std::io::Error::last_os_error()
    );
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::fd::AsFd as _;

    fn option(fd: BorrowedFd<'_>, level: libc::c_int, name: libc::c_int) -> libc::c_int {
        let (mut value, mut len) = (
            0 as libc::c_int,
            size_of::<libc::c_int>() as libc::socklen_t,
        );
        // SAFETY: a live socket, and an int with its length.
        let rc = unsafe {
            libc::getsockopt(
                fd.as_raw_fd(),
                level,
                name,
                (&raw mut value).cast(),
                &mut len,
            )
        };
        assert_eq!(rc, 0, "{}", std::io::Error::last_os_error());
        value
    }

    /// The socket the broker connects carries them, and one std connects carries neither.
    #[test]
    fn a_connected_socket_carries_chromes_options() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("binds");
        let at = listener.local_addr().expect("an address");
        let peer = crate::broker::Peer {
            host: at.ip().to_string(),
            port: at.port(),
        };
        let made = crate::broker::connect(&peer, vec![at]).unwrap_or_else(|e| panic!("{}", e.why));
        let plain = std::net::TcpStream::connect(at).expect("connects");
        let read = |s: &std::net::TcpStream| {
            #[cfg(target_os = "linux")]
            let timers = vec![libc::TCP_KEEPIDLE, libc::TCP_KEEPINTVL];
            #[cfg(target_os = "macos")]
            let timers = vec![libc::TCP_KEEPALIVE];
            (
                option(s.as_fd(), libc::IPPROTO_TCP, libc::TCP_NODELAY) != 0,
                option(s.as_fd(), libc::SOL_SOCKET, libc::SO_KEEPALIVE) != 0,
                timers
                    .into_iter()
                    .all(|t| option(s.as_fd(), libc::IPPROTO_TCP, t) == 45),
            )
        };
        assert_eq!(read(&made.stream), (true, true, true));
        assert_eq!(read(&plain), (false, false, false));
    }
}
