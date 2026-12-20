//! Chromium net/socket/stream_socket_handle.h at 155.0.8059.84: a connected socket handed to a stream, whether it
//! carried an earlier request, and when it connected. The zone keeps the pool, so the handle holds the socket the
//! Send named.

use super::stream_socket::StreamSocket;
use crate::base::load_timing_info::{ConnectTiming, LoadTimingInfo};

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
    /// The times of the connect that made the socket.
    connect_timing: ConnectTiming,
}

impl<S: StreamSocket> StreamSocketHandle<S> {
    /// A handle holding `socket`.
    pub fn new(socket: S, reuse_type: SocketReuseType) -> Self {
        Self {
            socket: Some(socket),
            reuse_type,
            connect_timing: ConnectTiming::default(),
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

    pub fn connect_timing(&self) -> &ConnectTiming {
        &self.connect_timing
    }

    pub fn set_connect_timing(&mut self, connect_timing: ConnectTiming) {
        self.connect_timing = connect_timing;
    }

    /// GetLoadTimingInfo: sets the reuse flag and, for a socket not reused, the connect's times; false, with
    /// nothing set, once the handle holds no socket.
    pub fn get_load_timing_info(
        &self,
        is_reused: bool,
        load_timing_info: &mut LoadTimingInfo,
    ) -> bool {
        if self.socket.is_none() {
            return false;
        }
        load_timing_info.socket_reused = is_reused;
        if !is_reused {
            load_timing_info.connect_timing = self.connect_timing;
        }
        true
    }

    /// Reset: the handle lets go of its socket.
    pub fn reset(&mut self) {
        self.socket = None;
        self.reuse_type = SocketReuseType::Unused;
        self.connect_timing = ConnectTiming::default();
    }
}
