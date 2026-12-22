//! net/socket/datagram_client_socket.h at 159.0.8154.112: a UDP socket connected to one peer, the calls DnsUDPAttempt
//! makes on it. This crate opens no socket, so its implementation is the caller's (client_socket_factory.rs).

use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::IoBuffer;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::net_errors::NetError;

/// DatagramSocket::BindType: how the socket gets its source port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindType {
    /// RANDOM_BIND: a port the client draws, up to 10 draws, then one of the OS's.
    RandomBind,
    /// DEFAULT_BIND: the OS's, at connect.
    DefaultBind,
}

/// DatagramClientSocket. A call answers its result, or ERR_IO_PENDING and runs `callback` with it later; dropping
/// the socket drops a pending callback. One read and one write are pending at a time.
pub trait DatagramClientSocket {
    /// ConnectAsync: opens the socket in `address`'s family, binds it and connects it.
    fn connect_async(&self, address: &IpEndPoint, callback: CompletionOnceCallback) -> NetError;
    /// Read: one datagram into `buf`, answering its size; ERR_MSG_TOO_BIG for one longer than `buf`.
    fn read(&self, buf: &IoBuffer, callback: CompletionOnceCallback) -> NetError;
    /// Write: `buf` as one datagram, answering the bytes sent.
    fn write(&self, buf: &[u8], callback: CompletionOnceCallback) -> NetError;
    /// GetLocalAddress, once connected.
    fn get_local_address(&self) -> Result<IpEndPoint, NetError>;
}
