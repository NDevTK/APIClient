//! A connected socket the zone hands a sandboxed process over its channel, so a process whose sandbox refuses it
//! socket creation, connect and name resolution still speaks to the one peer the zone connected for it (the
//! socket broker of crbug.com/841001). On Linux and macOS the descriptor travels as SCM_RIGHTS ancillary data with
//! the first byte of the frame that names it; on Windows the zone duplicates the socket into the process
//! (WSADuplicateSocketW) and the frame carries the WSAPROTOCOL_INFOW the process opens it from (WSASocketW).
//!
//! The frame's protocol decides which frames carry a socket; this module only moves it. A receiver takes the
//! sockets of the frames that carry one in the order their frames arrive.

use std::net::TcpStream;

use crate::backend;

/// One socket on its way to a peer: the bytes its frame carries for it (empty where the OS moves it beside the
/// bytes) and, where it does, the descriptor that goes with the frame.
pub struct HandOff {
    pub bytes: Vec<u8>,
    pub(crate) os: backend::socket::Attached,
}

/// The process's OS handle of a socket it was handed, which it owns: curl takes it as its `curl_socket_t`.
pub type RawSocket = backend::socket::RawSocket;

/// The sockets that arrived beside a channel's bytes and were not yet taken, oldest first.
#[derive(Default)]
pub struct Inbox(backend::socket::Inbox);

impl HandOff {
    /// Prepares the connected `socket` for the process whose pid is `target`; the zone's own handle is closed
    /// once the peer holds its copy. Err where the OS could not give the process a copy (it has ended).
    pub fn new(socket: TcpStream, target: u32) -> std::io::Result<HandOff> {
        let (bytes, os) = backend::socket::hand_off(socket, target)?;
        Ok(HandOff { bytes, os })
    }
}

impl crate::Channel {
    /// Reads what has arrived into `buf`, as `Read::read` does, keeping any socket that arrived with it in
    /// `inbox`.
    pub fn read_receiving(&self, buf: &mut [u8], inbox: &mut Inbox) -> std::io::Result<usize> {
        backend::socket::read_receiving(&self.0, buf, &mut inbox.0)
    }
}

impl Inbox {
    /// The socket a frame carrying `bytes` for it was handed, which the caller now owns. The sender is the zone,
    /// whose frames this process trusts: a frame naming a socket that did not arrive is a broken contract.
    pub fn take(&mut self, bytes: &[u8]) -> RawSocket {
        backend::socket::take(&mut self.0, bytes)
    }
}
