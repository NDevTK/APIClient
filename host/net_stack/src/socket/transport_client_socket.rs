//! net/socket/transport_client_socket.h at 159.0.8154.112: a TCP socket that connects itself, the StreamSocket calls
//! DnsTCPAttempt makes on it. stream_socket.rs is the connected stream a layered socket runs over.

use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::IoBuffer;
use crate::base::net_errors::NetError;

/// TransportClientSocket. A call answers its result, or ERR_IO_PENDING and runs `callback` with it later; dropping
/// the socket closes it and drops a pending callback.
pub trait TransportClientSocket {
    /// Connect: to the addresses the socket was made with, in turn.
    fn connect(&self, callback: CompletionOnceCallback) -> NetError;
    /// Read: bytes into `buf`, answering how many; 0 is the peer's end of stream.
    fn read(&self, buf: &IoBuffer, callback: CompletionOnceCallback) -> NetError;
    /// Write: bytes from the front of `buf`, answering how many.
    fn write(&self, buf: &[u8], callback: CompletionOnceCallback) -> NetError;
}
