//! Chromium net/socket/stream_socket.h at 159.0.8154.112: the byte stream a layered socket runs over, here the
//! transport under SSLClientSocketImpl. The stack opens no socket, so the network process implements this
//! over the connection the zone handed it.
//!
//! Chrome completes a pending operation by running its callback. Here the owner of the transport does: once a
//! ReadIfReady that answered ERR_IO_PENDING can be retried, it calls the layer's `on_transport_read_ready`, and
//! once a Write that answered ERR_IO_PENDING finished, `on_transport_write_complete` with its result.

use crate::base::ip_endpoint::IpEndPoint;
use crate::base::net_errors::{NetError, OK};
use crate::ssl::ssl_config::NextProto;
use crate::ssl::ssl_info::SslInfo;

/// A connected byte stream. Results follow //net's convention: a count of bytes, 0 for the peer's end of
/// stream on a read, ERR_IO_PENDING, or another net error.
pub trait StreamSocket {
    /// ReadIfReady: bytes into `buf` if any can be read now; otherwise ERR_IO_PENDING, after which the owner
    /// signals readiness and the caller reads again. `buf` is not empty.
    fn read_if_ready(&mut self, buf: &mut [u8]) -> NetError;

    /// Write: how many of `buf`'s bytes were written; or ERR_IO_PENDING, when the transport keeps the bytes
    /// and the owner reports how many it wrote once it finishes. `buf` is not empty, and no other write is
    /// pending.
    fn write(&mut self, buf: &[u8]) -> NetError;

    /// Disconnect: closes the stream; any pending operation is abandoned.
    fn disconnect(&mut self);

    /// IsConnected: the stream is open and the peer has not ended it, as far as is known.
    fn is_connected(&self) -> bool;

    /// IsConnectedAndIdle: connected, and no unread byte is waiting.
    fn is_connected_and_idle(&self) -> bool;

    /// GetPeerAddress: the address the stream is connected to; ERR_SOCKET_NOT_CONNECTED once it is not.
    fn get_peer_address(&self) -> Result<IpEndPoint, NetError>;

    /// WasEverUsed: whether this socket ever carried the data of its user, which a layered socket counts from
    /// its own reads and writes, not its handshake's. The pool reads it to tell a reused idle socket from one
    /// never used.
    fn was_ever_used(&self) -> bool;

    /// GetSSLInfo: what a TLS socket established; None for a stream that is not TLS.
    fn get_ssl_info(&self) -> Option<SslInfo>;

    /// ConfirmHandshake: OK once the handshake is confirmed, which a stream with no handshake always is.
    fn confirm_handshake(&mut self) -> NetError {
        OK
    }

    /// GetNegotiatedProtocol: the protocol ALPN negotiated; None (kProtoUnknown) for a stream that is not TLS.
    fn get_negotiated_protocol(&self) -> Option<NextProto> {
        None
    }

    /// GetPeerApplicationSettings: the server's ALPS data for the negotiated protocol; None for a stream that is
    /// not TLS or a connection that negotiated no ALPS.
    fn get_peer_application_settings(&self) -> Option<Vec<u8>> {
        None
    }
}

/// A boxed socket is the socket it holds, so a StreamSocketHandle can hold a socket of any type.
impl<S: StreamSocket + ?Sized> StreamSocket for Box<S> {
    fn read_if_ready(&mut self, buf: &mut [u8]) -> NetError {
        (**self).read_if_ready(buf)
    }

    fn write(&mut self, buf: &[u8]) -> NetError {
        (**self).write(buf)
    }

    fn disconnect(&mut self) {
        (**self).disconnect();
    }

    fn is_connected(&self) -> bool {
        (**self).is_connected()
    }

    fn is_connected_and_idle(&self) -> bool {
        (**self).is_connected_and_idle()
    }

    fn get_peer_address(&self) -> Result<IpEndPoint, NetError> {
        (**self).get_peer_address()
    }

    fn was_ever_used(&self) -> bool {
        (**self).was_ever_used()
    }

    fn get_ssl_info(&self) -> Option<SslInfo> {
        (**self).get_ssl_info()
    }

    fn confirm_handshake(&mut self) -> NetError {
        (**self).confirm_handshake()
    }

    fn get_negotiated_protocol(&self) -> Option<NextProto> {
        (**self).get_negotiated_protocol()
    }

    fn get_peer_application_settings(&self) -> Option<Vec<u8>> {
        (**self).get_peer_application_settings()
    }
}
