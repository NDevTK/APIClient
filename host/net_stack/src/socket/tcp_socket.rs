//! Chromium net/socket/tcp_socket.h at 159.0.8154.112: TCPSocket is this OS's socket, TCPSocketPosix or
//! TCPSocketWin, and what a connection's owner is told on its readiness.

use std::rc::Rc;

use crate::base::net_errors::NetError;

/// What a connection's owner is told on its readiness: the kept write's result, once the socket took it or
/// failed, and whether a waiting read may be issued again.
pub type OnReady<S> = Box<dyn Fn(&Rc<S>, Option<NetError>, bool)>;

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use crate::socket::tcp_socket_posix::TcpSocketPosix as TcpSocket;
#[cfg(windows)]
pub use crate::socket::tcp_socket_win::TcpSocketWin as TcpSocket;
