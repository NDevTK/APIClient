//! Chromium net/socket/socks5_client_socket.cc at 159.0.8154.112: a tunnel through a SOCKS5 proxy (RFC 1928 SOCKS
//! Protocol Version 5) over the connection to the proxy. Connect greets the proxy offering no authentication
//! (§3), sends CONNECT naming the destination by its domain name so the proxy resolves it (§4, ATYP 0x03), and
//! reads the reply (§6), whose bound address it skips. Once the handshake completes, reads and writes pass to
//! the transport.
//!
//! The transport belongs to this socket, and its owner reports the transport's readiness here while Connect
//! waits: `on_transport_read_ready` once a ReadIfReady that answered ERR_IO_PENDING can be retried,
//! `on_transport_write_complete` once a pending Write finished. Each returns Connect's result once it completes.
//! Chrome's handshake reads are Reads into a retained buffer; here each is a ReadIfReady issued again into the
//! same free space on readiness, as HttpStreamParser's are.

use crate::base::host_port_pair::HostPortPair;
use crate::base::io_buffer::GrowableIoBuffer;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::net_errors::*;
use crate::ssl::ssl_config::NextProto;
use crate::ssl::ssl_info::SslInfo;

use super::stream_socket::StreamSocket;

/// kGreetReadHeaderSize: the version and the chosen method.
const K_GREET_READ_HEADER_SIZE: usize = 2;
/// kReadHeaderSize: the reply up to the first byte of BND.ADDR, which for a domain name is its length.
const K_READ_HEADER_SIZE: usize = 5;
const K_SOCKS5_VERSION: u8 = 0x05;
/// kTunnelCommand: CONNECT.
const K_TUNNEL_COMMAND: u8 = 0x01;
const K_NULL_BYTE: u8 = 0x00;

/// SocksEndPointAddressType: ATYP.
const K_END_POINT_DOMAIN: u8 = 0x03;
const K_END_POINT_RESOLVED_IPV4: u8 = 0x01;
const K_END_POINT_RESOLVED_IPV6: u8 = 0x04;

/// kSOCKS5GreetWriteData: version 5, one method, no authentication required (0x00).
const K_SOCKS5_GREET_WRITE_DATA: [u8; 3] = [0x05, 0x01, 0x00];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    None,
    GreetWrite,
    GreetWriteComplete,
    GreetRead,
    GreetReadComplete,
    HandshakeWrite,
    HandshakeWriteComplete,
    HandshakeRead,
    HandshakeReadComplete,
}

/// DrainableIOBuffer over a request: the bytes not yet written start at `consumed`.
struct WriteBuffer {
    data: Vec<u8>,
    consumed: usize,
}

pub struct Socks5ClientSocket {
    next_state: State,
    /// user_callback_: Connect answered ERR_IO_PENDING.
    user_callback_pending: bool,
    transport_socket: Box<dyn StreamSocket>,
    completed_handshake: bool,
    write_buf: Option<WriteBuffer>,
    read_buf: Option<GrowableIoBuffer>,
    was_ever_used: bool,
    /// The destination the proxy connects to, which it resolves.
    destination: HostPortPair,
}

impl Socks5ClientSocket {
    /// A tunnel to `destination` over `transport_socket`, a connection to the proxy.
    pub fn new(transport_socket: Box<dyn StreamSocket>, destination: &HostPortPair) -> Self {
        Self {
            next_state: State::None,
            user_callback_pending: false,
            transport_socket,
            completed_handshake: false,
            write_buf: None,
            read_buf: None,
            was_ever_used: false,
            destination: destination.clone(),
        }
    }

    /// Connect: OK once the proxy confirms the tunnel, an error, or ERR_IO_PENDING.
    pub fn connect(&mut self) -> NetError {
        debug_assert_eq!(self.next_state, State::None);
        debug_assert!(!self.user_callback_pending);
        if self.completed_handshake {
            return OK;
        }
        self.next_state = State::GreetWrite;
        self.write_buf = None;
        self.read_buf = None;
        let rv = self.do_loop(OK);
        if rv == ERR_IO_PENDING {
            self.user_callback_pending = true;
        }
        rv
    }

    /// The transport's owner: a handshake read that answered ERR_IO_PENDING may be issued again (OK) or failed.
    /// Connect's result once it completes.
    pub fn on_transport_read_ready(&mut self, result: NetError) -> Option<NetError> {
        assert!(
            matches!(
                self.next_state,
                State::GreetReadComplete | State::HandshakeReadComplete
            ),
            "a handshake read waits for readiness"
        );
        let rv = if result == OK { self.read() } else { result };
        self.on_io_complete(rv)
    }

    /// The transport's owner: a handshake write that answered ERR_IO_PENDING wrote `result` bytes or failed.
    /// Connect's result once it completes.
    pub fn on_transport_write_complete(&mut self, result: NetError) -> Option<NetError> {
        assert!(
            matches!(
                self.next_state,
                State::GreetWriteComplete | State::HandshakeWriteComplete
            ),
            "a handshake write waits for its completion"
        );
        self.on_io_complete(result)
    }

    /// OnIOComplete, then DoCallback once the loop no longer waits.
    fn on_io_complete(&mut self, result: NetError) -> Option<NetError> {
        if result == ERR_IO_PENDING {
            return None;
        }
        let rv = self.do_loop(result);
        if rv == ERR_IO_PENDING {
            return None;
        }
        assert!(
            std::mem::take(&mut self.user_callback_pending),
            "a completed Connect was pending"
        );
        Some(rv)
    }

    fn do_loop(&mut self, last_io_result: NetError) -> NetError {
        debug_assert_ne!(self.next_state, State::None);
        let mut rv = last_io_result;
        loop {
            let state = std::mem::replace(&mut self.next_state, State::None);
            rv = match state {
                State::GreetWrite => {
                    debug_assert_eq!(rv, OK);
                    self.do_greet_write()
                }
                State::GreetWriteComplete => {
                    self.do_write_complete(rv, State::GreetWrite, State::GreetRead)
                }
                State::GreetRead => {
                    debug_assert_eq!(rv, OK);
                    self.do_read(State::GreetReadComplete, K_GREET_READ_HEADER_SIZE)
                }
                State::GreetReadComplete => self.do_greet_read_complete(rv),
                State::HandshakeWrite => {
                    debug_assert_eq!(rv, OK);
                    self.do_handshake_write()
                }
                State::HandshakeWriteComplete => {
                    self.do_write_complete(rv, State::HandshakeWrite, State::HandshakeRead)
                }
                State::HandshakeRead => {
                    debug_assert_eq!(rv, OK);
                    self.do_read(State::HandshakeReadComplete, K_READ_HEADER_SIZE)
                }
                State::HandshakeReadComplete => self.do_handshake_read_complete(rv),
                State::None => unreachable!("the loop runs only between states"),
            };
            if rv == ERR_IO_PENDING || self.next_state == State::None {
                return rv;
            }
        }
    }

    /// The pending request's remaining bytes to the transport.
    fn write(&mut self) -> NetError {
        let write_buf = self.write_buf.as_ref().expect("a request is being written");
        self.transport_socket
            .write(&write_buf.data[write_buf.consumed..])
    }

    /// A read into the free space of the reply's buffer.
    fn read(&mut self) -> NetError {
        let read_buf = self.read_buf.as_mut().expect("a reply is being read");
        self.transport_socket.read_if_ready(read_buf.span_mut())
    }

    /// DoGreetWrite. A domain name's length is one byte, so a longer host cannot be sent.
    fn do_greet_write(&mut self) -> NetError {
        if self.destination.host().len() > 0xff {
            return ERR_SOCKS_CONNECTION_FAILED;
        }
        if self.write_buf.is_none() {
            self.write_buf = Some(WriteBuffer {
                data: K_SOCKS5_GREET_WRITE_DATA.to_vec(),
                consumed: 0,
            });
        }
        self.next_state = State::GreetWriteComplete;
        self.write()
    }

    /// DoGreetWriteComplete and DoHandshakeWriteComplete: the request's rest is written again, or the reply is
    /// read once it is all written. A write of 0 bytes is a spurious completion, after which the rest is written
    /// again.
    fn do_write_complete(&mut self, result: NetError, again: State, then: State) -> NetError {
        if result < 0 {
            return result;
        }
        let write_buf = self.write_buf.as_mut().expect("a request is being written");
        write_buf.consumed += usize::try_from(result).expect("a write's count");
        if write_buf.consumed == write_buf.data.len() {
            self.write_buf = None;
            self.next_state = then;
        } else {
            self.next_state = again;
        }
        OK
    }

    /// DoGreetRead and DoHandshakeRead: a read into the reply's buffer, made with `header_size` bytes of room.
    fn do_read(&mut self, complete: State, header_size: usize) -> NetError {
        self.next_state = complete;
        if self.read_buf.is_none() {
            let mut read_buf = GrowableIoBuffer::new();
            read_buf.set_capacity(header_size);
            self.read_buf = Some(read_buf);
        }
        self.read()
    }

    /// DoGreetReadComplete: the method selection (RFC 1928 §3) must be version 5 with no authentication.
    fn do_greet_read_complete(&mut self, result: NetError) -> NetError {
        if result < 0 {
            return result;
        }
        if result == 0 {
            return ERR_SOCKS_CONNECTION_FAILED;
        }
        let read_buf = self.read_buf.as_mut().expect("the greeting is being read");
        read_buf.did_consume(usize::try_from(result).expect("a read's count"));
        if read_buf.remaining_capacity() > 0 {
            self.next_state = State::GreetRead;
            return OK;
        }
        let read_data = read_buf.span_before_offset();
        if read_data[0] != K_SOCKS5_VERSION || read_data[1] != 0x00 {
            return ERR_SOCKS_CONNECTION_FAILED;
        }
        self.read_buf = None;
        self.next_state = State::HandshakeWrite;
        OK
    }

    /// BuildHandshakeWriteBuffer: the version, the connect command, the reserved byte, the domain-name address
    /// type, the name's length and bytes, and the port in network order.
    fn build_handshake_write_buffer(&self) -> WriteBuffer {
        let host = self.destination.host().as_bytes();
        let mut handshake = Vec::with_capacity(7 + host.len());
        handshake.extend_from_slice(&[
            K_SOCKS5_VERSION,
            K_TUNNEL_COMMAND,
            K_NULL_BYTE,
            K_END_POINT_DOMAIN,
        ]);
        handshake.push(u8::try_from(host.len()).expect("DoGreetWrite refused a longer host"));
        handshake.extend_from_slice(host);
        handshake.extend_from_slice(&self.destination.port().to_be_bytes());
        WriteBuffer {
            data: handshake,
            consumed: 0,
        }
    }

    fn do_handshake_write(&mut self) -> NetError {
        self.next_state = State::HandshakeWriteComplete;
        if self.write_buf.is_none() {
            self.write_buf = Some(self.build_handshake_write_buffer());
        }
        self.write()
    }

    /// DoHandshakeReadComplete: the reply (RFC 1928 §6) must be version 5, REP succeeded and RSV zero. Its first
    /// five bytes give BND.ADDR's type, and for a domain name its length, from which the rest's length follows;
    /// the bound address and port are read and dropped, since a tunnel has no use for them.
    fn do_handshake_read_complete(&mut self, result: NetError) -> NetError {
        if result < 0 {
            return result;
        }
        if result == 0 {
            return ERR_SOCKS_CONNECTION_FAILED;
        }
        let read_buf = self.read_buf.as_mut().expect("the reply is being read");
        read_buf.did_consume(usize::try_from(result).expect("a read's count"));

        if read_buf.offset() == K_READ_HEADER_SIZE {
            let read_data = read_buf.span_before_offset();
            if read_data[0] != K_SOCKS5_VERSION || read_data[2] != K_NULL_BYTE {
                return ERR_SOCKS_CONNECTION_FAILED;
            }
            if read_data[1] != 0x00 {
                return ERR_SOCKS_CONNECTION_FAILED;
            }
            // For an IP address the fifth byte is the address's first, so one fewer remains.
            let address_bytes_expected = match read_data[3] {
                K_END_POINT_DOMAIN => usize::from(read_data[4]),
                K_END_POINT_RESOLVED_IPV4 => 4 - 1,
                K_END_POINT_RESOLVED_IPV6 => 16 - 1,
                _ => return ERR_SOCKS_CONNECTION_FAILED,
            };
            // The port follows the address.
            read_buf.set_capacity(K_READ_HEADER_SIZE + address_bytes_expected + 2);
            self.next_state = State::HandshakeRead;
            return OK;
        }

        if read_buf.remaining_capacity() == 0 {
            self.completed_handshake = true;
            self.read_buf = None;
            self.next_state = State::None;
            return OK;
        }
        self.next_state = State::HandshakeRead;
        OK
    }
}

/// The tunnel is the byte stream to the destination that the TLS socket runs over.
impl StreamSocket for Socks5ClientSocket {
    fn read_if_ready(&mut self, buf: &mut [u8]) -> NetError {
        debug_assert!(self.completed_handshake);
        debug_assert_eq!(self.next_state, State::None);
        debug_assert!(!self.user_callback_pending);
        let rv = self.transport_socket.read_if_ready(buf);
        if rv > 0 {
            self.was_ever_used = true;
        }
        rv
    }

    fn write(&mut self, buf: &[u8]) -> NetError {
        debug_assert!(self.completed_handshake);
        debug_assert_eq!(self.next_state, State::None);
        debug_assert!(!self.user_callback_pending);
        let rv = self.transport_socket.write(buf);
        if rv > 0 {
            self.was_ever_used = true;
        }
        rv
    }

    /// Disconnect: the transport closes and the handshake's states are reset, so Connect may run again.
    fn disconnect(&mut self) {
        self.completed_handshake = false;
        self.transport_socket.disconnect();
        self.next_state = State::None;
        self.user_callback_pending = false;
    }

    fn is_connected(&self) -> bool {
        self.completed_handshake && self.transport_socket.is_connected()
    }

    fn is_connected_and_idle(&self) -> bool {
        self.completed_handshake && self.transport_socket.is_connected_and_idle()
    }

    fn get_peer_address(&self) -> Result<IpEndPoint, NetError> {
        self.transport_socket.get_peer_address()
    }

    /// GetSSLInfo: the transport's.
    /// WasEverUsed: counted from Read and Write once connected, as SOCKS5ClientSocket's was_ever_used_ is.
    fn was_ever_used(&self) -> bool {
        self.was_ever_used
    }

    fn get_ssl_info(&self) -> Option<SslInfo> {
        self.transport_socket.get_ssl_info()
    }

    /// GetNegotiatedProtocol: the transport's.
    fn get_negotiated_protocol(&self) -> Option<NextProto> {
        self.transport_socket.get_negotiated_protocol()
    }
}
