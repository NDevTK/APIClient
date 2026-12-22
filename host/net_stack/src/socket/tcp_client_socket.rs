//! Chromium net/socket/tcp_client_socket.cc at 159.0.8154.112 over a connection the zone connected and handed
//! over: each StreamSocket call is the TCPSocket's (tcp_socket.rs), which the pool shares with the owner its
//! readiness reaches. The connect, bind and retry halves are not ported: the zone connects.

use std::rc::Rc;

use crate::base::ip_endpoint::IpEndPoint;
use crate::base::net_errors::NetError;
use crate::socket::stream_socket::StreamSocket;
use crate::socket::tcp_socket::TcpSocket;
use crate::ssl::ssl_info::SslInfo;

/// TCPClientSocket over a shared TCPSocket.
pub struct TcpClientSocket(pub Rc<TcpSocket>);

impl StreamSocket for TcpClientSocket {
    fn read_if_ready(&mut self, buf: &mut [u8]) -> NetError {
        self.0.read_if_ready(buf)
    }

    fn write(&mut self, buf: &[u8]) -> NetError {
        self.0.write(buf)
    }

    /// Disconnect: the socket is closed now, whoever else holds it; a pending read or write is abandoned.
    fn disconnect(&mut self) {
        self.0.close();
    }

    fn is_connected(&self) -> bool {
        self.0.is_connected()
    }

    fn is_connected_and_idle(&self) -> bool {
        self.0.is_connected_and_idle()
    }

    fn get_peer_address(&self) -> Result<IpEndPoint, NetError> {
        self.0.get_peer_address()
    }

    fn was_ever_used(&self) -> bool {
        self.0.was_ever_used()
    }

    fn get_ssl_info(&self) -> Option<SslInfo> {
        None
    }
}
