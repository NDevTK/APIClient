//! The Windows pump: one I/O completion port over every peer's pipe and job. Each open pipe has one overlapped
//! read outstanding and, while bytes are queued, one overlapped write; each job posts its
//! JOB_OBJECT_MSG_ACTIVE_PROCESS_ZERO to the port when its process ends. An operation's OVERLAPPED and buffer
//! are boxed in its peer's entry and live until the port reports the operation done, even after the pipe is
//! closed (which cancels it), so an entry leaves the pump only once nothing of it is outstanding. A peer's
//! ending is reported after its pipe has closed, so no byte the program wrote is lost behind its exit. The
//! stop request's console handler posts a completion to every pump's port (platform.rs), which wakes it once.

use std::collections::{BTreeMap, VecDeque};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    ERROR_IO_PENDING, HANDLE, INVALID_HANDLE_VALUE, WAIT_TIMEOUT,
};
use windows_sys::Win32::Storage::FileSystem::{ReadFile, WriteFile};
use windows_sys::Win32::System::IO::{
    CreateIoCompletionPort, GetQueuedCompletionStatusEx, OVERLAPPED, OVERLAPPED_ENTRY,
    PostQueuedCompletionStatus,
};
use windows_sys::Win32::System::JobObjects::{
    JOBOBJECT_ASSOCIATE_COMPLETION_PORT, JobObjectAssociateCompletionPortInformation,
    SetInformationJobObject,
};
use windows_sys::Win32::System::SystemServices::JOB_OBJECT_MSG_ACTIVE_PROCESS_ZERO;
use windows_sys::Win32::System::Threading::{INFINITE, WaitForSingleObject};

use super::spawn::Process;
use super::{Stream, last_error};
use crate::pump::{Inbox, Next, PeerEvent};

/// The completion key of the stop request's wake, which no peer's key is: a peer id stays below 2^63 - 1.
pub(crate) const STOP_KEY: usize = usize::MAX;
/// The completion key a `Waker` posts; no peer's key either.
const WAKE_KEY: usize = usize::MAX - 1;

/// Wakes one pump from any thread: a completion posted to its port, which the waker holds open.
#[derive(Clone)]
pub(crate) struct Waker(std::sync::Arc<OwnedHandle>);

impl Waker {
    pub(crate) fn wake(&self) {
        // SAFETY: a completion port this waker holds open; no OVERLAPPED is posted.
        let ok = unsafe {
            PostQueuedCompletionStatus(
                self.0.as_raw_handle() as HANDLE,
                0,
                WAKE_KEY,
                std::ptr::null(),
            )
        };
        assert!(
            ok != 0,
            "PostQueuedCompletionStatus failed: {}",
            last_error()
        );
    }
}

/// A completion key: the peer's id, and whether the completion is its job's message.
fn key(id: u64, job: bool) -> usize {
    usize::try_from((id << 1) | u64::from(job)).expect("a peer id fits a completion key")
}

/// One overlapped operation's state, boxed so its address is stable while the OS holds it.
struct Op {
    ov: OVERLAPPED,
    buf: Vec<u8>,
    pending: bool,
}

impl Op {
    fn new(len: usize) -> Box<Op> {
        Box::new(Op {
            // SAFETY: an all-zero OVERLAPPED is its documented initial state.
            ov: unsafe { std::mem::zeroed() },
            buf: vec![0u8; len],
            pending: false,
        })
    }
}

struct Entry {
    pipe: Option<Stream>,
    process: Option<Process>,
    read: Box<Op>,
    write: Box<Op>,
    /// Frames queued for the pipe, the first `out_off` bytes of the front one written.
    out: VecDeque<Vec<u8>>,
    out_off: usize,
    inbox: Inbox,
    deadline: Option<Instant>,
    abandoned: bool,
    /// The job reported its process gone; its ending is reported once the pipe is closed.
    exited: bool,
}

impl Entry {
    fn idle(&self) -> bool {
        !self.read.pending && !self.write.pending
    }
}

pub(crate) struct Pump {
    port: std::sync::Arc<OwnedHandle>,
    peers: BTreeMap<u64, Entry>,
    next_id: u64,
    last_served: u64,
    /// A stop request woke the pump and `next_any` has not reported it.
    stop_woke: bool,
    /// A `Waker` woke the pump and `next_any` has not reported it.
    woke: bool,
}

impl Pump {
    pub(crate) fn new() -> Pump {
        // SAFETY: a new completion port associated with no handle yet.
        let port =
            unsafe { CreateIoCompletionPort(INVALID_HANDLE_VALUE, std::ptr::null_mut(), 0, 1) };
        assert!(
            !port.is_null(),
            "CreateIoCompletionPort failed: {}",
            last_error()
        );
        super::platform::add_stop_port(port as usize);
        Pump {
            // SAFETY: a new handle this pump and its wakers own.
            port: std::sync::Arc::new(unsafe { OwnedHandle::from_raw_handle(port) }),
            peers: BTreeMap::new(),
            next_id: 0,
            last_served: u64::MAX,
            stop_woke: false,
            woke: false,
        }
    }

    pub(crate) fn waker(&self) -> Waker {
        Waker(self.port.clone())
    }

    fn port(&self) -> HANDLE {
        self.port.as_raw_handle() as HANDLE
    }

    pub(crate) fn add(&mut self, process: Process, pipe: Stream) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        // SAFETY: associating this pump's pipe end with its port, keyed by the peer.
        let r = unsafe { CreateIoCompletionPort(pipe.handle(), self.port(), key(id, false), 0) };
        assert!(
            !r.is_null(),
            "associating a pipe with the port failed: {}",
            last_error()
        );
        let assoc = JOBOBJECT_ASSOCIATE_COMPLETION_PORT {
            CompletionKey: key(id, true) as *mut core::ffi::c_void,
            CompletionPort: self.port(),
        };
        // SAFETY: a live struct of the size passed.
        let r = unsafe {
            SetInformationJobObject(
                process.job(),
                JobObjectAssociateCompletionPortInformation,
                (&assoc as *const JOBOBJECT_ASSOCIATE_COMPLETION_PORT).cast(),
                size_of::<JOBOBJECT_ASSOCIATE_COMPLETION_PORT>() as u32,
            )
        };
        assert!(
            r != 0,
            "associating a job with the port failed: {}",
            last_error()
        );
        // A process that ended before the association posted its message to no port.
        // SAFETY: a process handle the entry owns.
        if unsafe { WaitForSingleObject(process.process(), 0) } != WAIT_TIMEOUT {
            self.post_exit(id);
        }
        self.peers.insert(
            id,
            Entry {
                pipe: Some(pipe),
                process: Some(process),
                read: Op::new(1 << 16),
                write: Op::new(0),
                out: VecDeque::new(),
                out_off: 0,
                inbox: Inbox::default(),
                deadline: None,
                abandoned: false,
                exited: false,
            },
        );
        self.start_read(id);
        id
    }

    fn post_exit(&self, id: u64) {
        // SAFETY: a completion this pump reads as the job's message.
        let r = unsafe {
            PostQueuedCompletionStatus(
                self.port(),
                JOB_OBJECT_MSG_ACTIVE_PROCESS_ZERO,
                key(id, true),
                std::ptr::null(),
            )
        };
        assert!(
            r != 0,
            "PostQueuedCompletionStatus failed: {}",
            last_error()
        );
    }

    fn entry(&mut self, id: u64) -> &mut Entry {
        self.peers
            .get_mut(&id)
            .unwrap_or_else(|| panic!("peer {id} is not in this pump"))
    }

    fn start_read(&mut self, id: u64) {
        let e = self.entry(id);
        let Some(pipe) = &e.pipe else { return };
        if e.read.pending || e.inbox.full() {
            return;
        }
        let op = &mut *e.read;
        // SAFETY: an all-zero OVERLAPPED for a new operation.
        op.ov = unsafe { std::mem::zeroed() };
        // SAFETY: `op` is boxed in the entry, which outlives the operation's completion.
        let ok = unsafe {
            ReadFile(
                pipe.handle(),
                op.buf.as_mut_ptr(),
                op.buf.len() as u32,
                std::ptr::null_mut(),
                &mut op.ov,
            )
        };
        if ok != 0 || last_error().raw_os_error() == Some(ERROR_IO_PENDING as i32) {
            op.pending = true;
        } else {
            self.close(id, true);
        }
    }

    fn start_write(&mut self, id: u64) {
        let e = self.entry(id);
        let Some(pipe) = &e.pipe else { return };
        if e.write.pending {
            return;
        }
        let Some(front) = e.out.front() else { return };
        let rest = &front[e.out_off..];
        let n = rest.len().min(u32::MAX as usize) as u32;
        let op = &mut *e.write;
        // SAFETY: an all-zero OVERLAPPED for a new operation.
        op.ov = unsafe { std::mem::zeroed() };
        // SAFETY: the front frame stays queued, unmoved, until this write completes.
        let ok = unsafe {
            WriteFile(
                pipe.handle(),
                rest.as_ptr(),
                n,
                std::ptr::null_mut(),
                &mut op.ov,
            )
        };
        if ok != 0 || last_error().raw_os_error() == Some(ERROR_IO_PENDING as i32) {
            op.pending = true;
        } else {
            self.takes_no_more(id);
        }
    }

    /// The peer closed its end, so nothing goes there any more. What it wrote before that is read all the same, as a renderer that crashes says why,
    /// and the read behind it finds the end.
    fn takes_no_more(&mut self, id: u64) {
        let e = self.entry(id);
        debug_assert!(!e.write.pending, "its front frame is written");
        e.out.clear();
        e.out_off = 0;
    }

    pub(crate) fn send(&mut self, id: u64, frame: Vec<u8>, _: super::socket::Attached) {
        let e = self.entry(id);
        if e.pipe.is_none() {
            return;
        }
        e.out.push_back(frame);
        self.start_write(id);
    }

    /// Closes the pipe, which cancels its outstanding operations; `seen` when the peer closed it.
    fn close(&mut self, id: u64, seen: bool) {
        let e = self.entry(id);
        let Some(pipe) = e.pipe.take() else { return };
        drop(pipe);
        if e.write.pending {
            // The front frame is read by the cancelled write until its completion arrives.
        } else {
            e.out.clear();
            e.out_off = 0;
        }
        if seen && !e.abandoned {
            e.inbox.push(PeerEvent::Closed);
        }
        if seen && e.process.is_some() {
            e.deadline.get_or_insert(Instant::now() + crate::END_GRACE);
        }
        self.report_end(id);
    }

    pub(crate) fn end(&mut self, id: u64, grace: Duration) {
        self.close(id, false);
        let e = self.entry(id);
        let at = Instant::now() + grace;
        if e.process.is_some() && !e.exited && e.deadline.is_none_or(|d| at < d) {
            e.deadline = Some(at);
        }
        self.enforce(id);
    }

    pub(crate) fn abandon(&mut self, id: u64) {
        self.end(id, Duration::ZERO);
        let e = self.entry(id);
        e.abandoned = true;
        e.inbox = Inbox::default();
        self.remove_if_done(id);
    }

    fn remove_if_done(&mut self, id: u64) {
        let e = self.entry(id);
        if e.process.is_none() && e.idle() && e.abandoned {
            self.peers.remove(&id);
        }
    }

    /// Once the job reported its process gone and the pipe is closed: reaped, and its ending reported.
    fn report_end(&mut self, id: u64) {
        let e = self.entry(id);
        if !e.exited || e.pipe.is_some() {
            return;
        }
        let Some(p) = e.process.as_mut() else { return };
        let exit = p.try_reap().unwrap_or_else(|| {
            // SAFETY: the job reported its one process gone; its handle signals.
            unsafe { WaitForSingleObject(p.process(), INFINITE) };
            p.try_reap().expect("a signaled process has ended")
        });
        e.process = None;
        e.deadline = None;
        if !e.abandoned {
            e.inbox.push(PeerEvent::Ended(exit));
        }
        self.remove_if_done(id);
    }

    fn enforce(&mut self, id: u64) {
        let e = self.entry(id);
        if let (Some(d), Some(p)) = (e.deadline, &e.process)
            && Instant::now() >= d
        {
            p.kill();
            e.deadline = None;
        }
    }

    fn completed(&mut self, entry: &OVERLAPPED_ENTRY) {
        if entry.lpCompletionKey == STOP_KEY {
            self.stop_woke |= crate::platform::stop_requested();
            return;
        }
        if entry.lpCompletionKey == WAKE_KEY {
            self.woke = true;
            return;
        }
        let k = entry.lpCompletionKey as u64;
        let (id, job) = (k >> 1, k & 1 == 1);
        if !self.peers.contains_key(&id) {
            return;
        }
        if job {
            if entry.dwNumberOfBytesTransferred == JOB_OBJECT_MSG_ACTIVE_PROCESS_ZERO {
                let e = self.entry(id);
                e.exited = true;
                e.deadline = None;
                self.report_end(id);
            }
            return;
        }
        let e = self.entry(id);
        let n = entry.dwNumberOfBytesTransferred as usize;
        if std::ptr::eq(entry.lpOverlapped.cast_const(), &e.read.ov) {
            e.read.pending = false;
            // SAFETY: the operation is done; its status sits in the OVERLAPPED's Internal field.
            let ok = e.read.ov.Internal == 0;
            if ok && n > 0 && e.pipe.is_some() {
                if !e.abandoned {
                    e.inbox.push(PeerEvent::Bytes(e.read.buf[..n].to_vec()));
                }
                self.start_read(id);
            } else {
                self.close(id, true);
            }
        } else {
            assert!(
                std::ptr::eq(entry.lpOverlapped.cast_const(), &e.write.ov),
                "a completion names an operation of no peer"
            );
            e.write.pending = false;
            let ok = e.write.ov.Internal == 0;
            if e.pipe.is_none() {
                e.out.clear();
                e.out_off = 0;
            } else if !ok {
                self.takes_no_more(id);
            } else {
                e.out_off += n;
                if e.out.front().is_some_and(|f| e.out_off == f.len()) {
                    e.out.pop_front();
                    e.out_off = 0;
                }
                self.start_write(id);
            }
        }
        self.remove_if_done(id);
    }

    /// One wait on the port, at most until the nearest grace runs out or `until` (or not at all with `block`
    /// false), and the handling of what it reports.
    fn turn(&mut self, block: bool, until: Option<Instant>) {
        let graces = self.peers.values().filter_map(|e| e.deadline);
        let nearest = graces.chain(until).min();
        let ms = match (block, nearest) {
            (false, _) => 0,
            (true, None) => INFINITE,
            (true, Some(t)) => {
                let left = t.saturating_duration_since(Instant::now());
                u32::try_from(left.as_micros().div_ceil(1000)).unwrap_or(INFINITE - 1)
            }
        };
        let mut entries = [OVERLAPPED_ENTRY::default(); 64];
        let mut n = 0u32;
        // SAFETY: a live port and a writable array of its length.
        let ok = unsafe {
            GetQueuedCompletionStatusEx(
                self.port(),
                entries.as_mut_ptr(),
                entries.len() as u32,
                &mut n,
                ms,
                0,
            )
        };
        if ok == 0 {
            let e = last_error();
            assert!(
                e.raw_os_error() == Some(WAIT_TIMEOUT as i32),
                "GetQueuedCompletionStatusEx failed: {e}"
            );
            n = 0;
        }
        for entry in &entries[..n as usize] {
            self.completed(entry);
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
            self.start_read(id);
        }
        ev
    }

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
        e.abandoned = true;
        e.inbox = Inbox::default();
        self.remove_if_done(id);
    }
}

impl Drop for Pump {
    /// Every sandbox is killed, then the port is drained until no operation of any entry is outstanding, so
    /// no OVERLAPPED is freed while the OS holds it; the port leaves the stop request's list before it closes,
    /// so no wake is posted to a closed handle.
    fn drop(&mut self) {
        let ids: Vec<u64> = self.peers.keys().copied().collect();
        for id in ids {
            self.abandon(id);
        }
        while !self.peers.is_empty() {
            self.turn(true, None);
        }
        super::platform::forget_stop_port(self.port() as usize);
    }
}
