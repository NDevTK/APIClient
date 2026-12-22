//! net/socket/client_socket_factory.h at 159.0.8154.112: where a transaction's sockets come from. The zone's
//! implementation opens each one and has a sandboxed process read and write it; a test's is a mock.

use std::rc::Rc;

use super::datagram_client_socket::{BindType, DatagramClientSocket};
use super::transport_client_socket::TransportClientSocket;
use crate::base::ip_endpoint::IpEndPoint;

/// ClientSocketFactory.
pub trait ClientSocketFactory {
    /// CreateDatagramClientSocket: a UDP socket, not yet open.
    fn create_datagram_client_socket(&self, bind_type: BindType) -> Rc<dyn DatagramClientSocket>;
    /// CreateTransportClientSocket: a TCP socket for `addresses`, not yet connected.
    fn create_transport_client_socket(
        &self,
        addresses: &[IpEndPoint],
    ) -> Rc<dyn TransportClientSocket>;
}
