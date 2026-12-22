//! net/dns/dns_tcp_attempt.{h,cc} at 159.0.8154.112: an attempt over TCP, on a connection of its own. Each message
//! follows its two-octet length (RFC 1035 §4.2.2 TCP usage), and the length and the query are two writes.

use std::cell::{Cell, Ref, RefCell};
use std::rc::{Rc, Weak};

use super::dns_attempt::{DnsAttempt, failure_rcode_to_net_error};
use super::dns_query::DnsQuery;
use super::dns_response::DnsResponse;
use super::public::dns_protocol;
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::{DrainableIoBuffer, IoBuffer};
use crate::base::net_errors::*;
use crate::socket::transport_client_socket::TransportClientSocket;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    ConnectComplete,
    SendLength,
    SendQuery,
    ReadLength,
    ReadLengthComplete,
    ReadResponse,
    ReadResponseComplete,
    None,
}

/// DnsTCPAttempt.
pub struct DnsTcpAttempt {
    this: Weak<DnsTcpAttempt>,
    server_index: usize,
    next_state: Cell<State>,
    socket: Rc<dyn TransportClientSocket>,
    query: DnsQuery,
    /// What is being written, then what a Read fills: the length, then the message.
    buffer: RefCell<DrainableIoBuffer>,
    response: RefCell<Option<DnsResponse>>,
    callback: RefCell<Option<CompletionOnceCallback>>,
}

/// A buffer of `bytes`, none of them consumed.
fn drainable(bytes: &[u8]) -> DrainableIoBuffer {
    let buffer = IoBuffer::new(bytes.len());
    buffer.span_mut().copy_from_slice(bytes);
    DrainableIoBuffer::new(buffer, bytes.len())
}

/// A buffer of `size` octets for a read to fill.
fn empty(size: usize) -> DrainableIoBuffer {
    DrainableIoBuffer::new(IoBuffer::new(size), size)
}

impl DnsTcpAttempt {
    pub fn new(
        server_index: usize,
        socket: Rc<dyn TransportClientSocket>,
        query: DnsQuery,
    ) -> Rc<Self> {
        Rc::new_cyclic(|this| Self {
            this: this.clone(),
            server_index,
            next_state: Cell::new(State::None),
            socket,
            query,
            buffer: RefCell::new(empty(0)),
            response: RefCell::new(None),
            callback: RefCell::new(None),
        })
    }

    /// The socket's callback, which does nothing once the attempt is dropped.
    fn on_io_complete_callback(&self) -> CompletionOnceCallback {
        let this = self.this.clone();
        Box::new(move |rv| {
            if let Some(this) = this.upgrade() {
                this.on_io_complete(rv);
            }
        })
    }

    fn on_io_complete(&self, rv: NetError) {
        let rv = self.do_loop(rv);
        if rv != ERR_IO_PENDING {
            let callback = self
                .callback
                .take()
                .expect("a pending attempt has its callback");
            callback(rv);
        }
    }

    fn do_loop(&self, result: NetError) -> NetError {
        assert_ne!(self.next_state.get(), State::None);
        let mut rv = result;
        loop {
            rv = match self.next_state.replace(State::None) {
                State::ConnectComplete => self.do_connect_complete(rv),
                State::SendLength => self.do_send_length(rv),
                State::SendQuery => self.do_send_query(rv),
                State::ReadLength => self.do_read_length(rv),
                State::ReadLengthComplete => self.do_read_length_complete(rv),
                State::ReadResponse => self.do_read_response(rv),
                State::ReadResponseComplete => self.do_read_response_complete(rv),
                State::None => unreachable!("the loop runs while there is a next state"),
            };
            if rv == ERR_IO_PENDING || self.next_state.get() == State::None {
                break;
            }
        }
        debug_assert!(rv == ERR_IO_PENDING || self.next_state.get() == State::None);
        rv
    }

    fn do_connect_complete(&self, rv: NetError) -> NetError {
        debug_assert_ne!(rv, ERR_IO_PENDING);
        if rv < 0 {
            return rv;
        }
        let query_size = u16::try_from(self.query.io_buffer().len())
            .expect("a query of one name and an OPT record is under 64 KiB");
        self.buffer.replace(drainable(&query_size.to_be_bytes()));
        self.next_state.set(State::SendLength);
        OK
    }

    /// Counts the `rv` bytes a write took and writes what remains, `state` again after it; None once all is written.
    fn write_remaining(&self, rv: NetError, state: State) -> Option<NetError> {
        debug_assert_ne!(rv, ERR_IO_PENDING);
        let Ok(written) = usize::try_from(rv) else {
            return Some(rv);
        };
        self.buffer.borrow_mut().did_consume(written);
        let remaining = self.buffer.borrow().data();
        if remaining.size() == 0 {
            return None;
        }
        self.next_state.set(state);
        let bytes = remaining.span().to_vec();
        Some(self.socket.write(&bytes, self.on_io_complete_callback()))
    }

    fn do_send_length(&self, rv: NetError) -> NetError {
        if let Some(rv) = self.write_remaining(rv, State::SendLength) {
            return rv;
        }
        self.buffer.replace(drainable(self.query.io_buffer()));
        self.next_state.set(State::SendQuery);
        OK
    }

    fn do_send_query(&self, rv: NetError) -> NetError {
        if let Some(rv) = self.write_remaining(rv, State::SendQuery) {
            return rv;
        }
        self.buffer.replace(empty(size_of::<u16>()));
        self.next_state.set(State::ReadLength);
        OK
    }

    fn do_read_length(&self, rv: NetError) -> NetError {
        debug_assert_eq!(rv, OK);
        self.next_state.set(State::ReadLengthComplete);
        self.read_into_buffer()
    }

    /// Counts the `rv` bytes a read brought: Err with the attempt's end, or whether the buffer is full, `state`
    /// next while it is not.
    fn did_read(&self, rv: NetError, state: State) -> Result<bool, NetError> {
        debug_assert_ne!(rv, ERR_IO_PENDING);
        let read = usize::try_from(rv).map_err(|_| rv)?;
        if read == 0 {
            return Err(ERR_CONNECTION_CLOSED);
        }
        let mut buffer = self.buffer.borrow_mut();
        buffer.did_consume(read);
        if buffer.bytes_remaining() > 0 {
            self.next_state.set(state);
            return Ok(false);
        }
        // Everything is read: the bytes from the buffer's start.
        buffer.set_offset(0);
        Ok(true)
    }

    fn do_read_length_complete(&self, rv: NetError) -> NetError {
        match self.did_read(rv, State::ReadLength) {
            Err(rv) => return rv,
            Ok(false) => return OK,
            Ok(true) => {}
        }
        let response_length = {
            let length = self.buffer.borrow().data();
            let length = length.span();
            usize::from(u16::from_be_bytes([length[0], length[1]]))
        };
        // Check if advertised response is too short. (Optimization only.)
        if response_length < self.query.io_buffer().len() {
            return ERR_DNS_MALFORMED_RESPONSE;
        }
        self.buffer.replace(empty(response_length));
        self.next_state.set(State::ReadResponse);
        OK
    }

    fn do_read_response(&self, rv: NetError) -> NetError {
        debug_assert_eq!(rv, OK);
        self.next_state.set(State::ReadResponseComplete);
        self.read_into_buffer()
    }

    fn do_read_response_complete(&self, rv: NetError) -> NetError {
        match self.did_read(rv, State::ReadResponse) {
            Err(rv) => return rv,
            Ok(false) => return OK,
            Ok(true) => {}
        }
        let message = self.buffer.borrow().data().span().to_vec();
        let nbytes = message.len();
        let mut response = DnsResponse::from_buffer(message);
        if !response.init_parse(nbytes, &self.query) {
            return ERR_DNS_MALFORMED_RESPONSE;
        }
        let (flags, rcode) = (response.flags(), response.rcode());
        self.response.replace(Some(response));
        if flags & dns_protocol::FLAG_TC != 0 {
            return ERR_UNEXPECTED;
        }
        if rcode != dns_protocol::RCODE_NOERROR {
            return failure_rcode_to_net_error(rcode);
        }
        OK
    }

    fn read_into_buffer(&self) -> NetError {
        let remaining = self.buffer.borrow().data();
        self.socket.read(&remaining, self.on_io_complete_callback())
    }
}

impl DnsAttempt for DnsTcpAttempt {
    fn start(&self, callback: CompletionOnceCallback) -> NetError {
        debug_assert_eq!(self.next_state.get(), State::None);
        self.callback.replace(Some(callback));
        self.next_state.set(State::ConnectComplete);
        let rv = self.socket.connect(self.on_io_complete_callback());
        if rv == ERR_IO_PENDING {
            return rv;
        }
        self.do_loop(rv)
    }

    fn get_query(&self) -> &DnsQuery {
        &self.query
    }

    fn get_response(&self) -> Option<Ref<'_, DnsResponse>> {
        Ref::filter_map(self.response.borrow(), Option::as_ref).ok()
    }

    fn server_index(&self) -> usize {
        self.server_index
    }

    fn is_pending(&self) -> bool {
        self.next_state.get() != State::None
    }
}
