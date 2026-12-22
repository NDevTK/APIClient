//! Chromium net/socket/stream_socket_handle.h at 159.0.8154.112 with ClientSocketHandle's pool link: a connected
//! socket handed to a stream, whether it carried an earlier request, and when it connected. A handle a pool gave
//! out returns its socket to that pool when reset or dropped (ClientSocketHandle::ResetInternal's ReleaseSocket),
//! and the pool decides whether it stays idle.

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

/// ClientSocketPool::ReleaseSocket, bound to the pool and group the socket came from.
pub type ReleaseSocket<S> = Box<dyn FnOnce(S)>;

pub struct StreamSocketHandle<S: StreamSocket> {
    socket: Option<S>,
    /// The pool the socket returns to; None for a socket no pool gave out.
    release: Option<ReleaseSocket<S>>,
    reuse_type: SocketReuseType,
    /// The times of the connect that made the socket.
    connect_timing: ConnectTiming,
}

impl<S: StreamSocket> StreamSocketHandle<S> {
    /// A handle holding `socket`.
    pub fn new(socket: S, reuse_type: SocketReuseType) -> Self {
        Self {
            socket: Some(socket),
            release: None,
            reuse_type,
            connect_timing: ConnectTiming::default(),
        }
    }

    /// A handle holding `socket`, which `release` takes back on Reset.
    pub fn from_pool(socket: S, reuse_type: SocketReuseType, release: ReleaseSocket<S>) -> Self {
        let mut handle = Self::new(socket, reuse_type);
        handle.release = Some(release);
        handle
    }

    pub fn socket(&self) -> Option<&S> {
        self.socket.as_ref()
    }

    pub fn socket_mut(&mut self) -> Option<&mut S> {
        self.socket.as_mut()
    }

    /// PassSocket: the socket leaves the handle and its pool.
    pub fn pass_socket(&mut self) -> Option<S> {
        self.release = None;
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

    /// Reset: the handle lets go of its socket, back to its pool when a pool gave it out.
    pub fn reset(&mut self) {
        if let (Some(socket), Some(release)) = (self.socket.take(), self.release.take()) {
            release(socket);
        }
        self.release = None;
        self.reuse_type = SocketReuseType::Unused;
        self.connect_timing = ConnectTiming::default();
    }
}

/// ~ClientSocketHandle: Reset.
impl<S: StreamSocket> Drop for StreamSocketHandle<S> {
    fn drop(&mut self) {
        self.reset();
    }
}
