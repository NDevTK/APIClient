//! Chromium net/socket/stream_socket_handle.h at 155.0.8059.84: a connected socket handed to a stream, and
//! whether it carried an earlier request. The zone keeps the pool, so the handle holds the socket the Send named.

use super::stream_socket::StreamSocket;

/// SocketReuseType.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SocketReuseType {
    /// A socket that just finished connecting.
    #[default]
    Unused,
    /// A socket that connected and then waited idle.
    UnusedIdle,
    /// A socket that carried an earlier request.
    ReusedIdle,
}

pub struct StreamSocketHandle<S: StreamSocket> {
    socket: Option<S>,
    reuse_type: SocketReuseType,
}

impl<S: StreamSocket> StreamSocketHandle<S> {
    /// A handle holding `socket`.
    pub fn new(socket: S, reuse_type: SocketReuseType) -> Self {
        Self {
            socket: Some(socket),
            reuse_type,
        }
    }

    pub fn socket(&self) -> Option<&S> {
        self.socket.as_ref()
    }

    pub fn socket_mut(&mut self) -> Option<&mut S> {
        self.socket.as_mut()
    }

    /// PassSocket.
    pub fn pass_socket(&mut self) -> Option<S> {
        self.socket.take()
    }

    pub fn reuse_type(&self) -> SocketReuseType {
        self.reuse_type
    }

    pub fn set_reuse_type(&mut self, reuse_type: SocketReuseType) {
        self.reuse_type = reuse_type;
    }

    /// Reset: the handle lets go of its socket.
    pub fn reset(&mut self) {
        self.socket = None;
        self.reuse_type = SocketReuseType::Unused;
    }
}
