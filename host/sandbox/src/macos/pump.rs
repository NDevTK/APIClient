//! The macOS pump: one kqueue(2) over every peer's channel and its program's ended queue (spawn.rs), as
//! linux/pump.rs is one epoll set over channels and pidfds. Channels are non-blocking; a read takes what has
//! arrived, a write what the peer's buffer takes, and the rest waits for EVFILT_WRITE. A peer's channel is
//! drained before its ending is reported, so no byte the program wrote is lost behind its exit. Closing a
//! descriptor removes its events from the kqueue, so a closed channel needs no deletion. The kqueue also
//! watches SIGTERM, SIGINT and SIGHUP (EVFILT_SIGNAL, which records a delivery beside the stop request's handler), so
//! each request wakes the pump once.

use std::collections::{BTreeMap, VecDeque};
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use super::spawn::{Process, kevent_change, new_kqueue, timespec_until};
use crate::pump::{Inbox, Next, PeerEvent};

/// The udata of the stop request's signal events, which no peer's key is: a peer id stays below 2^63 - 1.
const STOP_KEY: u64 = u64::MAX;
/// The udata of the pump's user event, which its `Waker`s trigger; no peer's key either.
const WAKE_KEY: u64 = u64::MAX - 1;
/// The ident of that EVFILT_USER event in the pump's kqueue.
const WAKE_IDENT: usize = 1;

/// Wakes one pump from any thread: NOTE_TRIGGER on the user event of the pump's kqueue, through a descriptor
/// of its own for that kqueue.
#[derive(Clone)]
pub(crate) struct Waker(std::sync::Arc<OwnedFd>);

impl Waker {
    pub(crate) fn wake(&self) {
        let ev = libc::kevent {
            ident: WAKE_IDENT,
            filter: libc::EVFILT_USER,
            flags: 0,
            fflags: libc::NOTE_TRIGGER,
            data: 0,
            udata: WAKE_KEY as usize as *mut libc::c_void,
        };
        kevent_change(self.0.as_raw_fd(), &[ev]).unwrap_or_else(|e| {
            panic!(
                "triggering a pump's user event failed: {}",
                std::io::Error::from_raw_os_error(e)
            )
        });
    }
}

/// The kevent udata of a peer's channel and of its ended queue.
fn key(id: u64, ended: bool) -> u64 {
    (id << 1) | u64::from(ended)
}

struct Entry {
    chan: Option<UnixStream>,
    process: Option<Process>,
    /// Frames queued for the channel, the first `out_off` bytes of the front one written.
    out: VecDeque<crate::unix_socket::Outgoing>,
    out_off: usize,
    writing: bool,
    reading: bool,
    inbox: Inbox,
    /// When the program's grace to end itself runs out; set once its conversation is over.
    deadline: Option<Instant>,
    /// The owner dropped its handle: nothing is delivered, and the entry goes once its sandbox is reaped.
    abandoned: bool,
}

pub(crate) struct Pump {
    kq: OwnedFd,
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

/// Registers (EV_ADD) or removes (EV_DELETE) `filter` on `fd` with `udata`.
fn change(kq: &OwnedFd, fd: RawFd, filter: i16, flags: u16, udata: u64) {
    let ev = libc::kevent {
        ident: fd as usize,
        filter,
        flags,
        fflags: 0,
        data: 0,
        udata: udata as usize as *mut libc::c_void,
    };
    kevent_change(kq.as_raw_fd(), &[ev]).unwrap_or_else(|e| {
        panic!(
            "kevent (filter {filter}, flags {flags:#x}) on descriptor {fd} failed: {}",
            std::io::Error::from_raw_os_error(e)
        )
    });
}

impl Pump {
    pub(crate) fn new() -> Pump {
        let kq = new_kqueue();
        for sig in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            change(&kq, sig, libc::EVFILT_SIGNAL, libc::EV_ADD, STOP_KEY);
        }
        change(
            &kq,
            WAKE_IDENT as RawFd,
            libc::EVFILT_USER,
            libc::EV_ADD | libc::EV_CLEAR,
            WAKE_KEY,
        );
        // SAFETY: a live kqueue descriptor; dup(2) answers a second descriptor for the same kqueue.
        let fd = unsafe { libc::dup(kq.as_raw_fd()) };
        assert!(
            fd >= 0,
            "dup of the pump's kqueue failed: {}",
            std::io::Error::last_os_error()
        );
        // SAFETY: a new descriptor the pump's wakers own.
        let wake =
            std::sync::Arc::new(unsafe { <OwnedFd as std::os::fd::FromRawFd>::from_raw_fd(fd) });
        Pump {
            kq,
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
        change(
            &self.kq,
            chan.as_raw_fd(),
            libc::EVFILT_READ,
            libc::EV_ADD,
            key(id, false),
        );
        change(
            &self.kq,
            process.ended_fd(),
            libc::EVFILT_READ,
            libc::EV_ADD,
            key(id, true),
        );
        self.peers.insert(
            id,
            Entry {
                chan: Some(chan),
                process: Some(process),
                out: VecDeque::new(),
                out_off: 0,
                writing: false,
                reading: true,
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
        let e = self.entry(id);
        if e.chan.take().is_none() {
            return;
        }
        e.out.clear();
        e.out_off = 0;
        e.writing = false;
        if seen && !e.abandoned {
            e.inbox.push(PeerEvent::Closed);
        }
        if seen && e.process.is_some() {
            e.deadline.get_or_insert(Instant::now() + crate::END_GRACE);
        }
    }

    /// Writes what the channel takes now, and asks for EVFILT_WRITE while anything is left.
    fn flush(&mut self, id: u64) {
        let mut broken = false;
        {
            let e = self.entry(id);
            let Some(chan) = &e.chan else { return };
            let fd = chan.as_raw_fd();
            while let Some(front) = e.out.front_mut() {
                let n = crate::unix_socket::send_part(fd, front, e.out_off, 0);
                if n < 0 {
                    let err = std::io::Error::last_os_error();
                    match err.raw_os_error() {
                        Some(libc::EAGAIN) => break,
                        Some(libc::EINTR) => continue,
                        // The peer closed its end; the read side reports it.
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
            self.close(id, true);
            return;
        }
        let kq = &self.kq;
        let e = self.peers.get_mut(&id).expect("the peer was just flushed");
        let want = !e.out.is_empty();
        if want != e.writing {
            let chan = e.chan.as_ref().expect("an open channel was just flushed");
            let flags = if want { libc::EV_ADD } else { libc::EV_DELETE };
            change(
                kq,
                chan.as_raw_fd(),
                libc::EVFILT_WRITE,
                flags,
                key(id, false),
            );
            e.writing = want;
        }
    }

    /// Reads the peer's channel while the zone has room for its bytes.
    fn watch(&mut self, id: u64) {
        let kq = &self.kq;
        let e = self
            .peers
            .get_mut(&id)
            .expect("a watched peer is in the pump");
        let Some(chan) = &e.chan else { return };
        let want = !e.inbox.full();
        if want != e.reading {
            let flags = if want {
                libc::EV_ENABLE
            } else {
                libc::EV_DISABLE
            };
            change(
                kq,
                chan.as_raw_fd(),
                libc::EVFILT_READ,
                flags,
                key(id, false),
            );
            e.reading = want;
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

    /// The program has ended: what it wrote is read, then it is reaped and its ending reported.
    fn exited(&mut self, id: u64) {
        self.drain(id, true);
        self.close(id, true);
        let e = self.entry(id);
        let Some(mut p) = e.process.take() else {
            return;
        };
        let exit = p.reap();
        // Dropping the reaped process closes its ended queue, which leaves the pump's kqueue with it.
        drop(p);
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

    /// One wait on the kqueue, at most until the nearest grace runs out or `until` (or not at all with `block`
    /// false), and the handling of what it reports.
    fn turn(&mut self, block: bool, until: Option<Instant>) {
        let graces = self.peers.values().filter_map(|e| e.deadline);
        let nearest = graces.chain(until).min();
        let ts = match (block, nearest) {
            (false, _) => Some(libc::timespec {
                tv_sec: 0,
                tv_nsec: 0,
            }),
            (true, None) => None,
            (true, Some(t)) => Some(timespec_until(t)),
        };
        let blank = libc::kevent {
            ident: 0,
            filter: 0,
            flags: 0,
            fflags: 0,
            data: 0,
            udata: std::ptr::null_mut(),
        };
        let mut events = [blank; 64];
        // SAFETY: a live kqueue, no changes, and a writable array of its length.
        let n = unsafe {
            libc::kevent(
                self.kq.as_raw_fd(),
                std::ptr::null(),
                0,
                events.as_mut_ptr(),
                events.len() as libc::c_int,
                ts.as_ref().map_or(std::ptr::null(), |t| t as *const _),
            )
        };
        if n < 0 {
            let err = std::io::Error::last_os_error();
            assert!(
                err.raw_os_error() == Some(libc::EINTR),
                "kevent failed: {err}"
            );
        }
        for ev in &events[..n.max(0) as usize] {
            let (flags, filter, udata) = (ev.flags, ev.filter, ev.udata as usize as u64);
            assert!(
                flags & libc::EV_ERROR == 0,
                "the pump's kqueue reported an error event on a wait with no changes"
            );
            if filter == libc::EVFILT_SIGNAL {
                self.stop_woke |= crate::platform::stop_requested();
                continue;
            }
            if filter == libc::EVFILT_USER {
                self.woke = true;
                continue;
            }
            let (id, ended) = (udata >> 1, udata & 1 == 1);
            if !self.peers.contains_key(&id) {
                continue;
            }
            if ended {
                self.exited(id);
            } else if filter == libc::EVFILT_WRITE {
                self.flush(id);
            } else {
                self.drain(id, flags & libc::EV_EOF != 0);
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

    /// The OS ids of the peer's processes, empty once it is reaped.
    pub(crate) fn pids(&mut self, id: u64) -> Vec<u32> {
        self.entry(id)
            .process
            .as_ref()
            .map_or_else(Vec::new, Process::pids)
    }

    /// When the peer was last heard (Inbox::heard).
    pub(crate) fn heard(&mut self, id: u64) -> Instant {
        self.entry(id).inbox.heard()
    }

    /// Peer::unsent.
    pub(crate) fn unsent(&mut self, id: u64) -> usize {
        self.entry(id).out.len()
    }

    /// Peer::commit_room.
    pub(crate) fn commit_room(&mut self, id: u64) -> u64 {
        self.entry(id)
            .process
            .as_ref()
            .map_or(u64::MAX, Process::commit_room)
    }

    /// Serves every peer once without waiting.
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
