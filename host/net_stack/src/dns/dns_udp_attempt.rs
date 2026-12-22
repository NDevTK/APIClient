//! net/dns/dns_udp_attempt.{h,cc} at 159.0.8154.112: an attempt over UDP. One datagram goes out and the first that
//! comes back is the result: a reply that does not match the query fails the attempt.

use std::cell::{Cell, Ref, RefCell};
use std::rc::{Rc, Weak};

use super::dns_attempt::{DnsAttempt, failure_rcode_to_net_error};
use super::dns_query::DnsQuery;
use super::dns_response::DnsResponse;
use super::dns_session::DnsSession;
use super::public::dns_protocol;
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::IoBuffer;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::net_errors::*;
use crate::socket::datagram_client_socket::DatagramClientSocket;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    ConnectComplete,
    SendQuery,
    SendQueryComplete,
    ReadResponse,
    ReadResponseComplete,
    None,
}

/// DnsUDPAttempt.
pub struct DnsUdpAttempt {
    this: Weak<DnsUdpAttempt>,
    server_index: usize,
    next_state: Cell<State>,
    socket: Rc<dyn DatagramClientSocket>,
    server: IpEndPoint,
    query: DnsQuery,
    /// Whose UDP tracker the attempt reports to.
    session: Rc<DnsSession>,
    /// What the pending Read fills.
    buffer: IoBuffer,
    response: RefCell<Option<DnsResponse>>,
    callback: RefCell<Option<CompletionOnceCallback>>,
}

impl DnsUdpAttempt {
    pub fn new(
        server_index: usize,
        socket: Rc<dyn DatagramClientSocket>,
        server: IpEndPoint,
        query: DnsQuery,
        session: Rc<DnsSession>,
    ) -> Rc<Self> {
        Rc::new_cyclic(|this| Self {
            this: this.clone(),
            server_index,
            next_state: Cell::new(State::None),
            socket,
            server,
            query,
            session,
            buffer: IoBuffer::new(DnsResponse::default().io_buffer_size()),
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
                State::SendQuery => self.do_send_query(rv),
                State::SendQueryComplete => self.do_send_query_complete(rv),
                State::ReadResponse => self.do_read_response(),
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

    /// Any connect error reads as ERR_CONNECTION_REFUSED.
    fn do_connect_complete(&self, rv: NetError) -> NetError {
        if rv != OK {
            self.session.udp_tracker_mut().record_connection_error(rv);
            return ERR_CONNECTION_REFUSED;
        }
        self.next_state.set(State::SendQuery);
        OK
    }

    fn do_send_query(&self, rv: NetError) -> NetError {
        debug_assert_ne!(rv, ERR_IO_PENDING);
        if rv < 0 {
            return rv;
        }
        self.next_state.set(State::SendQueryComplete);
        self.socket
            .write(self.query.io_buffer(), self.on_io_complete_callback())
    }

    fn do_send_query_complete(&self, rv: NetError) -> NetError {
        debug_assert_ne!(rv, ERR_IO_PENDING);
        if rv < 0 {
            return rv;
        }
        // Writing to UDP should not result in a partial datagram.
        if usize::try_from(rv) != Ok(self.query.io_buffer().len()) {
            return ERR_MSG_TOO_BIG;
        }
        self.next_state.set(State::ReadResponse);
        OK
    }

    fn do_read_response(&self) -> NetError {
        self.next_state.set(State::ReadResponseComplete);
        self.socket
            .read(&self.buffer, self.on_io_complete_callback())
    }

    fn do_read_response_complete(&self, rv: NetError) -> NetError {
        debug_assert_ne!(rv, ERR_IO_PENDING);
        let Ok(nbytes) = usize::try_from(rv) else {
            return rv;
        };
        let mut response = DnsResponse::from_buffer(self.buffer.span().to_vec());
        let parse_result = response.init_parse(nbytes, &self.query);
        {
            let mut udp_tracker = self.session.udp_tracker_mut();
            if let Ok(local_address) = self.socket.get_local_address() {
                udp_tracker.record_query(local_address.port(), self.query.id());
            }
            if let Some(id) = response.id() {
                udp_tracker.record_response_id(self.query.id(), id);
            }
        }
        if !parse_result {
            return ERR_DNS_MALFORMED_RESPONSE;
        }
        let (flags, rcode) = (response.flags(), response.rcode());
        self.response.replace(Some(response));
        if flags & dns_protocol::FLAG_TC != 0 {
            return ERR_DNS_SERVER_REQUIRES_TCP;
        }
        if rcode != dns_protocol::RCODE_NOERROR {
            return failure_rcode_to_net_error(rcode);
        }
        OK
    }
}

impl DnsAttempt for DnsUdpAttempt {
    fn start(&self, callback: CompletionOnceCallback) -> NetError {
        debug_assert_eq!(self.next_state.get(), State::None);
        self.callback.replace(Some(callback));
        self.next_state.set(State::ConnectComplete);
        let rv = self
            .socket
            .connect_async(&self.server, self.on_io_complete_callback());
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
