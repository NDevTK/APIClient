//! The zone's event loop over its sandboxed processes, as Chromium's IO thread message pump is (epoll on
//! Linux, an I/O completion port on Windows). Each peer is one sandboxed process and the zone's end of its
//! channel. The pump reads what every peer writes as it arrives, writes what the zone queued as each peer
//! takes it, and reaps each sandbox as it ends, whichever peer the zone is waiting on, so no peer's
//! silence, slowness or flood holds another's conversation.
//!
//! The API is completion-shaped (bytes read, a channel closed, a process ended) rather than readiness-shaped,
//! so the Windows backend's overlapped reads and job-object notifications on one completion port serve it
//! as epoll does on Linux.
//!
//! A conversation that ends, from either side, ends its process within a bound: a peer that closes its
//! channel has `END_GRACE` to end itself and is then killed, as Chromium's EnsureProcessTerminated
//! (base/process/kill_posix.cc) kills a child that has not exited two seconds after its channel failed. The
//! zone never waits on a process without that bound.
//!
//! Named residual. Not covered: the zone drives one instance's calls at a time (host/src/main.rs seats one
//! instance), so a call on one instance waits for that instance even while the pump serves the rest. Next
//! diff: the zone's driver issuing each instance's calls and taking answers by `Pump::next_any`, once it
//! holds an instance per agent cluster. Its absence shows as instances of one run stepping in turn rather
//! than together.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use crate::{Channel, Exit, Sandboxed, backend};

/// What the pump reports of one peer, in the order it happened.
#[derive(Debug, PartialEq, Eq)]
pub enum PeerEvent {
    /// Bytes the process wrote on its channel.
    Bytes(Vec<u8>),
    /// The process closed its channel, or it broke. Its grace to end itself has started.
    Closed,
    /// The sandbox ended and is reaped; the peer's last event.
    Ended(Exit),
}

/// One pump per zone thread; every peer handle holds it.
#[derive(Clone)]
pub struct Pump(Rc<RefCell<backend::Pump>>);

impl Default for Pump {
    fn default() -> Pump {
        Pump::new()
    }
}

impl Pump {
    pub fn new() -> Pump {
        Pump(Rc::new(RefCell::new(backend::Pump::new())))
    }

    /// Takes `child` and the zone's end of its channel into the pump.
    pub fn add(&self, child: Sandboxed, chan: Channel) -> Peer {
        let id = self.0.borrow_mut().add(child.0, chan.0);
        Peer {
            id,
            pump: self.clone(),
            ended: false,
        }
    }

    /// The next event of any peer, every peer with an event served in turn, with the id its `Peer::id`
    /// answers; None when no peer is left to report one. A peer read here is not also read by its handle.
    pub fn next_any(&self) -> Option<(u64, PeerEvent)> {
        self.0.borrow_mut().next_any()
    }

    /// Serves every peer once without waiting: what arrived is read, queued bytes are written, ended
    /// sandboxes are reaped, and a peer whose grace ran out is killed.
    pub fn poll(&self) {
        self.0.borrow_mut().poll();
    }
}

/// The zone's handle on one peer. Dropping it before the peer ended kills its sandbox, which the pump reaps.
pub struct Peer {
    id: u64,
    pump: Pump,
    ended: bool,
}

impl Peer {
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Queues `bytes` for the channel. After the conversation ended they are dropped, and the peer's own
    /// events say why.
    pub fn send(&self, bytes: Vec<u8>) {
        self.pump.0.borrow_mut().send(self.id, bytes);
    }

    /// The peer's next event, serving every other peer while it waits.
    pub fn next_event(&mut self) -> PeerEvent {
        assert!(!self.ended, "a peer's Ended is its last event");
        let ev = self.pump.0.borrow_mut().next(self.id);
        self.ended = matches!(ev, PeerEvent::Ended(_));
        ev
    }

    /// The zone ends the conversation: the channel closes and the process has `grace` to end itself
    /// (Duration::ZERO kills it now). Its Ended follows within that bound.
    pub fn end(&self, grace: Duration) {
        self.pump.0.borrow_mut().end(self.id, grace);
    }

    /// `end(grace)`, then how the sandbox ended; anything it wrote meanwhile is discarded.
    pub fn end_and_reap(mut self, grace: Duration) -> Exit {
        assert!(!self.ended, "the peer has ended and its Ended was taken");
        self.end(grace);
        loop {
            if let PeerEvent::Ended(exit) = self.next_event() {
                return exit;
            }
        }
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        let mut p = self.pump.0.borrow_mut();
        if self.ended {
            p.forget(self.id);
        } else {
            p.abandon(self.id);
        }
    }
}
