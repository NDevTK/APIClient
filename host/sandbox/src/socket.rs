//! A connected socket, a TCP stream's or a UDP one's, that the zone hands a sandboxed process over its channel, so a process whose sandbox refuses it
//! socket creation, connect and name resolution still speaks to the one peer the zone connected for it (the
//! socket broker of crbug.com/841001). On Linux and macOS the descriptor travels as SCM_RIGHTS ancillary data with
//! the first byte of the frame that names it; on Windows the zone duplicates the socket into the process
//! (WSADuplicateSocketW) and the frame carries the WSAPROTOCOL_INFOW the process opens it from (WSASocketW).
//!
//! The frame's protocol decides which frames carry a socket; this module only moves it. A receiver takes the
//! sockets of the frames that carry one in the order their frames arrive.

use std::net::{TcpStream, UdpSocket};

use crate::backend;

/// One socket on its way to a peer: the bytes its frame carries for it (empty where the OS moves it beside the
/// bytes) and, where it does, the descriptor that goes with the frame.
pub struct HandOff {
    pub bytes: Vec<u8>,
    pub(crate) os: backend::socket::Attached,
}

/// The OS handle of a socket.
pub type RawSocket = backend::socket::RawSocket;

/// The sockets that arrived beside a channel's bytes and were not yet taken, oldest first.
#[derive(Default)]
pub struct Inbox(backend::socket::Inbox);

impl HandOff {
    /// Prepares the connected `socket` for the process whose pid is `target`; the zone's own handle is closed
    /// once the peer holds its copy. Err where the OS could not give the process a copy (it has ended).
    pub fn new(socket: TcpStream, target: u32) -> std::io::Result<HandOff> {
        let (bytes, os) = backend::socket::hand_off(socket.into(), target)?;
        Ok(HandOff { bytes, os })
    }

    /// As `new`, a connected datagram socket.
    pub fn new_datagram(socket: UdpSocket, target: u32) -> std::io::Result<HandOff> {
        let (bytes, os) = backend::socket::hand_off(socket.into(), target)?;
        Ok(HandOff { bytes, os })
    }
}

impl crate::Channel {
    /// Writes `frame`, which carries `h`'s bytes, with the socket `h` moves beside them, waiting until the channel
    /// takes it all: for a zone thread that holds its peer outside a `Pump` (`Peer::send_handing` otherwise).
    pub fn write_handing(&self, frame: Vec<u8>, h: HandOff) -> std::io::Result<()> {
        backend::socket::write_handing(&self.0, frame, h.os)
    }

    /// Reads what has arrived into `buf`, as `Read::read` does, keeping any socket that arrived with it in
    /// `inbox`.
    pub fn read_receiving(&self, buf: &mut [u8], inbox: &mut Inbox) -> std::io::Result<usize> {
        crate::read_or_end(backend::socket::read_receiving(&self.0, buf, &mut inbox.0))
    }
}

/// The open files the zone handed over beside a channel's bytes and that were not yet taken, oldest first.
#[cfg(target_os = "linux")]
#[derive(Default)]
pub struct FileInbox(backend::socket::Inbox);

#[cfg(target_os = "linux")]
impl FileInbox {
    pub fn take(&mut self) -> Option<std::fs::File> {
        backend::socket::take_any(&mut self.0).map(Into::into)
    }
}

#[cfg(target_os = "linux")]
impl crate::Channel {
    /// Writes `frame` with `file` beside its first byte, for a sandboxed process that opens no file of its own.
    pub fn write_handing_file(&self, frame: Vec<u8>, file: std::fs::File) -> std::io::Result<()> {
        backend::socket::write_handing(&self.0, frame, Some(file.into()))
    }

    /// As `read_receiving`, of files: more at once than a read takes are an error, and the ones past it are closed.
    pub fn read_receiving_files(
        &self,
        buf: &mut [u8],
        inbox: &mut FileInbox,
    ) -> std::io::Result<usize> {
        crate::read_or_end(
            match backend::socket::read_attached(&self.0, buf, &mut inbox.0) {
                Ok((_, true)) => Err(std::io::ErrorKind::InvalidData.into()),
                read => read.map(|(n, _)| n),
            },
        )
    }
}

impl Inbox {
    /// The socket a frame carrying `bytes` for it was handed, non-blocking, which the caller now owns. The sender is the zone,
    /// whose frames this process trusts: a frame naming a socket that did not arrive is a broken contract.
    pub fn take(&mut self, bytes: &[u8]) -> TcpStream {
        backend::socket::take(&mut self.0, bytes).into()
    }

    /// As `take`, a datagram socket, which the frame's own field says it is.
    pub fn take_datagram(&mut self, bytes: &[u8]) -> UdpSocket {
        backend::socket::take(&mut self.0, bytes).into()
    }
}
