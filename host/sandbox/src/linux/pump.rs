//! The Linux pump: one epoll(7) set over every peer's channel and pidfd. Channels are non-blocking; a read
//! takes what has arrived, a write what the peer's buffer takes, and the rest waits for EPOLLOUT. A pidfd is
//! readable once its sandbox's init has ended, and the peer's channel is drained before its ending is
//! reported, so no byte the program wrote is lost behind its exit. The stop request's eventfd is in the set
//! too, edge-triggered (platform.rs), so each request wakes the pump once.

use std::collections::{BTreeMap, VecDeque};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use super::spawn::{Process, remaining_ms};
use crate::pump::{Inbox, Next, PeerEvent};

/// The epoll data of the stop request's eventfd, which no peer's key is: a peer id stays below 2^63 - 1.
const STOP_KEY: u64 = u64::MAX;
/// The epoll data of the pump's own eventfd, which its `Waker`s write; no peer's key either.
const WAKE_KEY: u64 = u64::MAX - 1;

/// Wakes one pump from any thread: one write to the pump's eventfd, level-triggered in its set.
#[derive(Clone)]
pub(crate) struct Waker(std::sync::Arc<OwnedFd>);

impl Waker {
    pub(crate) fn wake(&self) {
        let one: u64 = 1;
        // SAFETY: an eventfd this waker holds open and an 8-byte value. A full counter (EAGAIN) still leaves the
        // descriptor readable, so the wake is not lost.
        unsafe { libc::write(self.0.as_raw_fd(), (&one as *const u64).cast(), 8) };
    }
}

/// The epoll data of a peer's channel and of its pidfd.
fn key(id: u64, pidfd: bool) -> u64 {
    (id << 1) | u64::from(pidfd)
}

struct Entry {
    chan: Option<UnixStream>,
    process: Option<Process>,
    /// Frames queued for the channel, the first `out_off` bytes of the front one written.
    out: VecDeque<crate::unix_socket::Outgoing>,
    out_off: usize,
    /// The channel's events the epoll set reports.
    watched: u32,
    inbox: Inbox,
    /// When the program's grace to end itself runs out; set once its conversation is over.
    deadline: Option<Instant>,
    /// The owner dropped its handle: nothing is delivered, and the entry goes once its sandbox is reaped.
    abandoned: bool,
}

pub(crate) struct Pump {
    epoll: OwnedFd,
    peers: BTreeMap<u64, Entry>,
    next_id: u64,
    /// The peer `next_any` served last, so every peer with an event is served in turn.
    last_served: u64,
    /// A stop request woke the pump and `next_any` has not reported it.
    stop_woke: bool,
    /// A `Waker` woke the pump and `next_any` has not reported it.
    woke: bool,
    wake: std::sync::Arc<OwnedFd>,
}

fn ctl(epoll: &OwnedFd, op: libc::c_int, fd: RawFd, events: u32, data: u64) {
    let mut ev = libc::epoll_event { events, u64: data };
    // SAFETY: a live epoll descriptor and event.
    let r = unsafe { libc::epoll_ctl(epoll.as_raw_fd(), op, fd, &mut ev) };
    assert!(
        r == 0,
        "epoll_ctl({op}) on descriptor {fd} failed: {}",
        std::io::Error::last_os_error()
    );
}

const READ: u32 = (libc::EPOLLIN | libc::EPOLLRDHUP) as u32;
const WRITE: u32 = libc::EPOLLOUT as u32;

impl Pump {
    pub(crate) fn new() -> Pump {
        // SAFETY: integer arguments only.
        let fd = unsafe { libc::epoll_create1(libc::EPOLL_CLOEXEC) };
        assert!(
            fd >= 0,
            "epoll_create1 failed: {}",
            std::io::Error::last_os_error()
        );
        // SAFETY: a new descriptor this pump owns.
        let epoll = unsafe { OwnedFd::from_raw_fd(fd) };
        ctl(
            &epoll,
            libc::EPOLL_CTL_ADD,
            super::platform::stop_event(),
            (libc::EPOLLIN | libc::EPOLLET) as u32,
            STOP_KEY,
        );
        // SAFETY: integer arguments only.
        let fd = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
        assert!(
            fd >= 0,
            "eventfd failed: {}",
            std::io::Error::last_os_error()
        );
        // SAFETY: a new descriptor this pump and its wakers own.
        let wake = std::sync::Arc::new(unsafe { OwnedFd::from_raw_fd(fd) });
        ctl(
            &epoll,
            libc::EPOLL_CTL_ADD,
            wake.as_raw_fd(),
            libc::EPOLLIN as u32,
            WAKE_KEY,
        );
        Pump {
            epoll,
            peers: BTreeMap::new(),
            next_id: 0,
            last_served: u64::MAX,
            stop_woke: false,
            woke: false,
            wake,
        }
    }

    pub(crate) fn waker(&self) -> Waker {
        Waker(self.wake.clone())
    }

    pub(crate) fn add(&mut self, process: Process, chan: UnixStream) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        chan.set_nonblocking(true)
            .unwrap_or_else(|e| panic!("a channel could not be made non-blocking: {e}"));
        ctl(
            &self.epoll,
            libc::EPOLL_CTL_ADD,
            chan.as_raw_fd(),
            READ,
            key(id, false),
        );
        ctl(
            &self.epoll,
            libc::EPOLL_CTL_ADD,
            process.pidfd(),
            libc::EPOLLIN as u32,
            key(id, true),
        );
        self.peers.insert(
            id,
            Entry {
                chan: Some(chan),
                process: Some(process),
                out: VecDeque::new(),
                out_off: 0,
                watched: READ,
                inbox: Inbox::default(),
                deadline: None,
                abandoned: false,
            },
        );
        id
    }

    fn entry(&mut self, id: u64) -> &mut Entry {
        self.peers
            .get_mut(&id)
            .unwrap_or_else(|| panic!("peer {id} is not in this pump"))
    }

    pub(crate) fn send(&mut self, id: u64, frame: Vec<u8>, fd: crate::unix_socket::Attached) {
        let e = self.entry(id);
        if e.chan.is_none() {
            // The conversation is over; the owner learns it from the peer's Closed or Ended.
            return;
        }
        e.out
            .push_back(crate::unix_socket::Outgoing { bytes: frame, fd });
        self.flush(id);
    }

    /// The owner's end of the conversation: the channel closes, and the program has `grace` to end itself.
    pub(crate) fn end(&mut self, id: u64, grace: Duration) {
        self.close(id, false);
        let e = self.entry(id);
        let at = Instant::now() + grace;
        if e.process.is_some() && e.deadline.is_none_or(|d| at < d) {
            e.deadline = Some(at);
        }
        self.enforce(id);
    }

    pub(crate) fn abandon(&mut self, id: u64) {
        self.end(id, Duration::ZERO);
        let e = self.entry(id);
        e.abandoned = true;
        e.inbox = Inbox::default();
        if e.process.is_none() {
            self.peers.remove(&id);
        }
    }

    /// Closes the channel; `seen` when the peer closed it, which is reported and starts its grace.
    fn close(&mut self, id: u64, seen: bool) {
        let epoll = &self.epoll;
        let e = self
            .peers
            .get_mut(&id)
            .unwrap_or_else(|| panic!("peer {id} is not in this pump"));
        let Some(chan) = e.chan.take() else { return };
        ctl(epoll, libc::EPOLL_CTL_DEL, chan.as_raw_fd(), 0, 0);
        e.out.clear();
        e.out_off = 0;
        if seen && !e.abandoned {
            e.inbox.push(PeerEvent::Closed);
        }
        if seen && e.process.is_some() {
            e.deadline.get_or_insert(Instant::now() + crate::END_GRACE);
        }
    }

    /// Writes what the channel takes now, and asks for EPOLLOUT while anything is left.
    fn flush(&mut self, id: u64) {
        let mut broken = false;
        {
            let e = self.entry(id);
            let Some(chan) = &e.chan else { return };
            let fd = chan.as_raw_fd();
            while let Some(front) = e.out.front_mut() {
                let n = crate::unix_socket::send_part(
                    fd,
                    front,
                    e.out_off,
                    libc::MSG_NOSIGNAL | libc::MSG_DONTWAIT,
                );
                if n < 0 {
                    let err = std::io::Error::last_os_error();
                    match err.raw_os_error() {
                        Some(libc::EAGAIN) => break,
                        Some(libc::EINTR) => continue,
                        // The peer closed its end.
                        _ => {
                            broken = true;
                            break;
                        }
                    }
                }
                e.out_off += n as usize;
                if e.out_off == front.bytes.len() {
                    e.out.pop_front();
                    e.out_off = 0;
                }
            }
        }
        if broken {
            // What it wrote before that is read all the same: a renderer that crashes says why.
            self.drain(id, true);
            self.close(id, true);
            return;
        }
        self.watch(id);
    }

    /// Asks the epoll set for what the peer's channel waits for: its bytes while the zone has room for them, and room
    /// of its own while anything is left to write.
    fn watch(&mut self, id: u64) {
        let epoll = &self.epoll;
        let e = self
            .peers
            .get_mut(&id)
            .expect("a watched peer is in the pump");
        let Some(chan) = &e.chan else { return };
        let events =
            if e.inbox.full() { 0 } else { READ } | if e.out.is_empty() { 0 } else { WRITE };
        if events != e.watched {
            ctl(
                epoll,
                libc::EPOLL_CTL_MOD,
                chan.as_raw_fd(),
                events,
                key(id, false),
            );
            e.watched = events;
        }
    }

    /// Reads what has arrived, as far as the zone has room for it, and all of it once the peer has `ended` and writes no
    /// more; the end of the stream or a read error closes the channel.
    fn drain(&mut self, id: u64, ended: bool) {
        let mut buf = vec![0u8; 1 << 16];
        let closed = loop {
            let e = self.entry(id);
            let Some(chan) = &e.chan else { return };
            if e.inbox.full() && !ended {
                break false;
            }
            // SAFETY: a live, writable buffer.
            let n = unsafe {
                libc::recv(
                    chan.as_raw_fd(),
                    buf.as_mut_ptr().cast(),
                    buf.len(),
                    libc::MSG_DONTWAIT,
                )
            };
            if n > 0 {
                if !e.abandoned {
                    e.inbox.push(PeerEvent::Bytes(buf[..n as usize].to_vec()));
                }
                continue;
            }
            if n == 0 {
                break true;
            }
            match std::io::Error::last_os_error().raw_os_error() {
                Some(libc::EAGAIN) => break false,
                Some(libc::EINTR) => {}
                _ => break true,
            }
        };
        if closed {
            self.close(id, true);
        } else {
            self.watch(id);
        }
    }

    /// The sandbox's init has ended: what it wrote is read, then it is reaped and its ending reported.
    fn exited(&mut self, id: u64) {
        self.drain(id, true);
        self.close(id, true);
        let epoll = &self.epoll;
        let e = self
            .peers
            .get_mut(&id)
            .expect("an ended peer is in the pump");
        let Some(p) = e.process.as_mut() else { return };
        let Some(exit) = p.try_reap() else { return };
        ctl(epoll, libc::EPOLL_CTL_DEL, p.pidfd(), 0, 0);
        e.process = None;
        e.deadline = None;
        if e.abandoned {
            self.peers.remove(&id);
        } else {
            e.inbox.push(PeerEvent::Ended(exit));
        }
    }

    /// Kills the sandbox if its grace ran out.
    fn enforce(&mut self, id: u64) {
        let e = self.entry(id);
        if let (Some(d), Some(p)) = (e.deadline, &e.process)
            && Instant::now() >= d
        {
            p.kill();
            e.deadline = None;
        }
    }

    /// One wait for the epoll set, at most until the nearest grace runs out or `until` (or not at all with `block`
    /// false), and the handling of what it reports.
    fn turn(&mut self, block: bool, until: Option<Instant>) {
        let graces = self.peers.values().filter_map(|e| e.deadline);
        let nearest = graces.chain(until).min();
        let ms = match (block, nearest) {
            (false, _) => 0,
            (true, None) => -1,
            (true, Some(t)) => remaining_ms(t),
        };
        let mut events = [libc::epoll_event { events: 0, u64: 0 }; 64];
        // SAFETY: a live epoll descriptor and a writable array of its length.
        let n = unsafe {
            libc::epoll_wait(
                self.epoll.as_raw_fd(),
                events.as_mut_ptr(),
                events.len() as i32,
                ms,
            )
        };
        if n < 0 {
            let err = std::io::Error::last_os_error();
            assert!(
                err.raw_os_error() == Some(libc::EINTR),
                "epoll_wait failed: {err}"
            );
        }
        for ev in &events[..n.max(0) as usize] {
            if ev.u64 == STOP_KEY {
                self.stop_woke |= crate::platform::stop_requested();
                continue;
            }
            if ev.u64 == WAKE_KEY {
                let mut n = 0u64;
                // SAFETY: the pump's eventfd and an 8-byte buffer; the read resets its counter.
                unsafe { libc::read(self.wake.as_raw_fd(), (&mut n as *mut u64).cast(), 8) };
                self.woke = true;
                continue;
            }
            let (id, pidfd) = (ev.u64 >> 1, ev.u64 & 1 == 1);
            if !self.peers.contains_key(&id) {
                continue;
            }
            if pidfd {
                self.exited(id);
                continue;
            }
            if ev.events & WRITE != 0 {
                self.flush(id);
            }
            if ev.events & !WRITE != 0 {
                self.drain(id, ev.events & libc::EPOLLHUP as u32 != 0);
            }
        }
        let ids: Vec<u64> = self.peers.keys().copied().collect();
        for id in ids {
            self.enforce(id);
        }
    }

    /// The peer's first event, and its channel read again where that made room.
    fn take(&mut self, id: u64) -> Option<PeerEvent> {
        let e = self.entry(id);
        let full = e.inbox.full();
        let ev = e.inbox.pop();
        if full && !e.inbox.full() {
            self.watch(id);
        }
        ev
    }

    /// The peer's next event, waiting for one while every other peer is served.
    pub(crate) fn next(&mut self, id: u64) -> PeerEvent {
        loop {
            if let Some(ev) = self.turn_for(id, None) {
                return ev;
            }
        }
    }

    /// The peer's next event, after one wait at most, which a stop, a wake or `until` ends too.
    pub(crate) fn turn_for(&mut self, id: u64, until: Option<Instant>) -> Option<PeerEvent> {
        assert!(!self.entry(id).abandoned, "an abandoned peer is not read");
        if let Some(ev) = self.take(id) {
            return Some(ev);
        }
        assert!(
            self.entry(id).process.is_some(),
            "peer {id} was read after its Ended, which is its last event"
        );
        self.turn(true, until);
        self.take(id)
    }

    /// The person's stop or a wake, waited for with no peer left to report anything.
    pub(crate) fn next_wake(&mut self) -> Next {
        loop {
            if std::mem::take(&mut self.stop_woke) {
                return Next::Stop;
            }
            if std::mem::take(&mut self.woke) {
                return Next::Woken;
            }
            self.turn(true, None);
        }
    }

    /// The next event of any peer, each peer with an event served in turn, or Due once `until` has passed; None
    /// when the pump holds no peer that can have one.
    pub(crate) fn next_any(&mut self, until: Option<Instant>) -> Option<Next> {
        loop {
            let after = self.peers.range(self.last_served.wrapping_add(1)..);
            let before = self.peers.range(..=self.last_served);
            let ready = after
                .chain(before)
                .find(|(_, e)| !e.inbox.is_empty())
                .map(|(&id, _)| id);
            if let Some(id) = ready {
                self.last_served = id;
                let ev = self.take(id).expect("found non-empty");
                return Some(Next::Peer(id, ev));
            }
            if !self
                .peers
                .values()
                .any(|e| !e.abandoned && e.process.is_some())
            {
                return None;
            }
            if std::mem::take(&mut self.stop_woke) {
                return Some(Next::Stop);
            }
            if std::mem::take(&mut self.woke) {
                return Some(Next::Woken);
            }
            if until.is_some_and(|t| Instant::now() >= t) {
                return Some(Next::Due);
            }
            self.turn(true, until);
        }
    }

    /// Serves every peer once without waiting.
    /// The OS ids of the peer's processes, empty once it is reaped.
    pub(crate) fn pids(&mut self, id: u64) -> Vec<u32> {
        self.entry(id)
            .process
            .as_ref()
            .map_or_else(Vec::new, |p| p.pids())
    }

    /// Peer::unsent.
    pub(crate) fn unsent(&mut self, id: u64) -> usize {
        self.entry(id).out.len()
    }

    pub(crate) fn poll(&mut self) {
        self.turn(false, None);
    }

    pub(crate) fn forget(&mut self, id: u64) {
        let e = self.entry(id);
        assert!(
            e.process.is_none(),
            "peer {id} is forgotten only after its Ended"
        );
        self.peers.remove(&id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::Shutdown;

    #[test]
    fn what_a_peer_wrote_last_is_read_though_it_takes_no_more() {
        let mut pump = Pump::new();
        let (ours, mut theirs) = UnixStream::pair().expect("a socket pair");
        ours.set_nonblocking(true).expect("it is open");
        ctl(
            &pump.epoll,
            libc::EPOLL_CTL_ADD,
            ours.as_raw_fd(),
            READ,
            key(0, false),
        );
        let entry = Entry {
            chan: Some(ours),
            process: None,
            out: VecDeque::new(),
            out_off: 0,
            watched: READ,
            inbox: Inbox::default(),
            deadline: None,
            abandoned: false,
        };
        pump.peers.insert(0, entry);
        theirs.write_all(b"why").expect("it is open");
        // And not by dropping it: a program that another test begins has it too until its exec.
        theirs.shutdown(Shutdown::Both).expect("it is open");
        pump.send(0, b"more".to_vec(), None);
        let inbox = &mut pump.entry(0).inbox;
        assert!(matches!(inbox.pop(), Some(PeerEvent::Bytes(of)) if of == b"why"));
        assert!(matches!(inbox.pop(), Some(PeerEvent::Closed)));
        assert!(inbox.pop().is_none());
    }
}
