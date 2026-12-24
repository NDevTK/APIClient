//! The zone's event loop over its sandboxed processes, as Chromium's IO thread message pump is: each peer is a
//! sandboxed process and the zone's end of its channel; the pump reads, writes and reaps every peer whichever
//! one the zone waits on, so no peer's silence or flood holds another. The API is completion-shaped so epoll
//! (Linux) and one I/O completion port (Windows) both serve it. A peer that closes its channel has END_GRACE
//! to end itself and is then killed, as Chromium's EnsureProcessTerminated (base/process/kill_posix.cc) does.
//!
//! The host's session (host/src/session.rs) sends every running instance its step and takes the answers by
//! `Pump::next_any`, which the person's stop request also wakes, so a stop is seen while every peer is silent.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::{Channel, END_GRACE, Exit, Sandboxed, backend, platform};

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

/// The most bytes a peer may have unread in the zone: the pump stops reading one that has, so its next write waits for
/// the zone to take them, and no peer fills the zone's memory by sending what nobody asked for.
const INBOX_MOST: usize = 4 << 20;

/// What a peer sent, or what became of it, that its owner has not taken.
pub(crate) struct Inbox {
    events: VecDeque<PeerEvent>,
    bytes: usize,
    /// When the peer last said something, or was taken into the pump.
    heard: Instant,
}

impl Default for Inbox {
    fn default() -> Inbox {
        Inbox {
            events: VecDeque::new(),
            bytes: 0,
            heard: Instant::now(),
        }
    }
}

impl Inbox {
    pub(crate) fn push(&mut self, ev: PeerEvent) {
        if let PeerEvent::Bytes(b) = &ev {
            self.bytes += b.len();
        }
        self.heard = Instant::now();
        self.events.push_back(ev);
    }

    pub(crate) fn pop(&mut self) -> Option<PeerEvent> {
        let ev = self.events.pop_front()?;
        if let PeerEvent::Bytes(b) = &ev {
            self.bytes -= b.len();
        }
        Some(ev)
    }

    pub(crate) fn heard(&self) -> Instant {
        self.heard
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// Whether the peer is read no further until its owner takes something.
    pub(crate) fn full(&self) -> bool {
        self.bytes >= INBOX_MOST
    }
}

/// What `Pump::next_any` reports.
#[derive(Debug, PartialEq, Eq)]
pub enum Next {
    /// One peer's event, with the id its `Peer::id` answers.
    Peer(u64, PeerEvent),
    /// The person asked the host to stop (platform::arm_stop_request). Each request wakes each pump once,
    /// whichever peer it waits on.
    Stop,
    /// A `Waker` of this pump was woken since the last report: another thread of the zone handed this one
    /// something. Any number of wakes before a report is reported once.
    Woken,
    /// The time `Pump::next_any` was asked to wait until has passed.
    Due,
}

/// Wakes the pump that made it from any thread (`Pump::waker`), as the window's thread wakes the session's.
#[derive(Clone)]
pub struct Waker(backend::Waker);

impl Waker {
    pub fn wake(&self) {
        self.0.wake();
    }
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

    /// A waker of this pump, for another thread.
    pub fn waker(&self) -> Waker {
        Waker(self.0.borrow().waker())
    }

    /// Takes `child` and the zone's end of its channel into the pump.
    pub fn add(&self, child: Sandboxed, chan: Channel) -> Peer {
        let id = self.0.borrow_mut().add(child.process, chan.0);
        Peer {
            id,
            pump: self.clone(),
            ended: false,
        }
    }

    /// The next event of any peer, every peer with an event served in turn, or the person's stop request
    /// once it arrives, or Due once `until` has passed with neither; None when no peer is left to report one. A
    /// peer read here is not also read by its handle.
    pub fn next_any(&self, until: Option<Instant>) -> Option<Next> {
        self.0.borrow_mut().next_any(until)
    }

    /// The person's stop or a `Waker`'s wake, for a zone whose window still takes the person's acts once
    /// `next_any` has answered that no peer is left.
    pub fn next_wake(&self) -> Next {
        self.0.borrow_mut().next_wake()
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

    /// The OS process ids of the peer's sandbox as this process sees them (on Linux its init, then the
    /// program), so a kill the OS reports by pid can be attributed; empty once it is reaped.
    pub fn pids(&self) -> Vec<u32> {
        self.pump.0.borrow_mut().pids(self.id)
    }

    /// The bytes the peer's sandbox may still commit under the limits the OS holds its processes to, the least over
    /// them, beside what they hold now; u64::MAX where none binds, or once the sandbox is reaped.
    pub fn commit_room(&self) -> u64 {
        self.pump.0.borrow_mut().commit_room(self.id)
    }

    /// Queues `bytes` for the channel. After the conversation ended they are dropped, and the peer's own
    /// events say why.
    pub fn send(&self, bytes: Vec<u8>) {
        self.pump
            .0
            .borrow_mut()
            .send(self.id, bytes, Default::default());
    }

    /// How many of the frames sent the channel has not taken whole.
    pub fn unsent(&self) -> usize {
        self.pump.0.borrow_mut().unsent(self.id)
    }

    /// Prepares the connected `socket` for this peer's program (socket.rs), whose frame then carries
    /// `HandOff::bytes`; Err where the OS could not give the program a copy.
    pub fn hand_off(&self, socket: std::net::TcpStream) -> std::io::Result<crate::socket::HandOff> {
        let program = *self
            .pids()
            .last()
            .expect("a socket is handed to a peer whose sandbox is running");
        crate::socket::HandOff::new(socket, program)
    }

    /// Queues `frame`, which carries `h`'s bytes, with the socket `h` moves beside them (`send` otherwise).
    pub fn send_handing(&self, frame: Vec<u8>, h: crate::socket::HandOff) {
        self.pump.0.borrow_mut().send(self.id, frame, h.os);
    }

    /// The peer's next event, serving every other peer while it waits.
    pub fn next_event(&mut self) -> PeerEvent {
        assert!(!self.ended, "a peer's Ended is its last event");
        let ev = self.pump.0.borrow_mut().next(self.id);
        self.ended = matches!(ev, PeerEvent::Ended(_));
        ev
    }

    /// `next_event` for a zone that waits for this peer alone, and None once the browser is to end and the peer said
    /// nothing for `grace` of that. A peer that speaks has `grace` from its last word, and one that was silent until now
    /// END_GRACE to answer what it was just asked, so silent ones do not each hold the browser for a `grace`.
    pub fn next_event_or_close(&mut self, grace: Duration) -> Option<PeerEvent> {
        let asked = Instant::now();
        loop {
            let until = platform::closing_since().map(|since| {
                let heard = self.pump.0.borrow_mut().heard(self.id);
                (since.max(heard) + grace).max(asked + END_GRACE)
            });
            let ev = self.pump.0.borrow_mut().turn_for(self.id, until);
            if ev.is_some() {
                self.ended = matches!(ev, Some(PeerEvent::Ended(_)));
                return ev;
            }
            if until.is_some_and(|t| t <= Instant::now()) {
                return None;
            }
        }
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
