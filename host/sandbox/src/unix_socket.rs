//! socket.rs on Linux and macOS: a descriptor passed as SCM_RIGHTS over the channel's AF_UNIX stream (unix(7)).

use std::collections::VecDeque;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;

pub(crate) type RawSocket = RawFd;

/// The descriptor that goes out with its frame's first byte.
pub(crate) type Attached = Option<OwnedFd>;

#[derive(Default)]
pub(crate) struct Inbox(VecDeque<OwnedFd>);

/// The most descriptors one read takes: the zone sends one per frame, and a read stops at a message carrying
/// rights, so one is all that arrives at once; the room above it lets a truncation be told from a full buffer.
const MAX_FDS: usize = 4;

pub(crate) fn hand_off(socket: OwnedFd, _target: u32) -> std::io::Result<(Vec<u8>, Attached)> {
    Ok((Vec::new(), Some(socket)))
}

/// A frame queued for a channel, and the descriptor that goes out with its first byte.
pub(crate) struct Outgoing {
    pub bytes: Vec<u8>,
    pub fd: Attached,
}

/// One send of `o`'s bytes from `off` on `sock`, flags as send(2)'s, its descriptor attached when the first byte
/// goes and then closed here; answers send(2)'s return value.
pub(crate) fn send_part(sock: RawFd, o: &mut Outgoing, off: usize, flags: libc::c_int) -> isize {
    let rest = &o.bytes[off..];
    let n = match (&o.fd, off) {
        (Some(fd), 0) => send_with_fd(sock, rest, fd.as_raw_fd(), flags),
        // SAFETY: a live buffer of its length.
        _ => unsafe { libc::send(sock, rest.as_ptr().cast(), rest.len(), flags) },
    };
    if n > 0 {
        o.fd = None;
    }
    n
}

/// All of `bytes` on the blocking `chan`, `fd` with the first of them.
pub(crate) fn write_handing(
    chan: &UnixStream,
    bytes: Vec<u8>,
    fd: Attached,
) -> std::io::Result<()> {
    let mut outgoing = Outgoing { bytes, fd };
    let mut off = 0;
    #[cfg(target_os = "linux")]
    let flags = libc::MSG_NOSIGNAL;
    #[cfg(not(target_os = "linux"))]
    let flags = 0;
    while off < outgoing.bytes.len() {
        let n = send_part(chan.as_raw_fd(), &mut outgoing, off, flags);
        match usize::try_from(n) {
            Ok(n) => off += n,
            Err(_) => {
                let e = std::io::Error::last_os_error();
                if e.kind() != std::io::ErrorKind::Interrupted {
                    return Err(e);
                }
            }
        }
    }
    Ok(())
}

/// One sendmsg of `bytes` with `fd` as SCM_RIGHTS, flags as send(2)'s; answers its return value.
fn send_with_fd(sock: RawFd, bytes: &[u8], fd: RawFd, flags: libc::c_int) -> isize {
    // SAFETY: CMSG_SPACE is a pure size computation.
    let space = unsafe { libc::CMSG_SPACE(std::mem::size_of::<RawFd>() as u32) } as usize;
    let mut control = vec![0u8; space];
    let mut iov = libc::iovec {
        iov_base: bytes.as_ptr().cast_mut().cast(),
        iov_len: bytes.len(),
    };
    // SAFETY: a zeroed msghdr is valid; every field read is set below.
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_iov = &mut iov;
    msg.msg_iovlen = 1;
    msg.msg_control = control.as_mut_ptr().cast();
    msg.msg_controllen = space as _;
    // SAFETY: `msg` names a control buffer of CMSG_SPACE for one descriptor, so its first header and data fit.
    unsafe {
        let c = libc::CMSG_FIRSTHDR(&msg);
        (*c).cmsg_level = libc::SOL_SOCKET;
        (*c).cmsg_type = libc::SCM_RIGHTS;
        (*c).cmsg_len = libc::CMSG_LEN(std::mem::size_of::<RawFd>() as u32) as _;
        std::ptr::write_unaligned(libc::CMSG_DATA(c).cast::<RawFd>(), fd);
        libc::sendmsg(sock, &msg, flags)
    }
}

pub(crate) fn read_receiving(
    chan: &UnixStream,
    buf: &mut [u8],
    inbox: &mut Inbox,
) -> std::io::Result<usize> {
    let (n, truncated) = read_attached(chan, buf, inbox)?;
    assert!(
        !truncated,
        "the zone's channel delivered more descriptors at once than one frame carries"
    );
    Ok(n)
}

/// One read into `buf` with the descriptors beside it into `inbox`, and whether there were more than a read takes.
pub(crate) fn read_attached(
    chan: &UnixStream,
    buf: &mut [u8],
    inbox: &mut Inbox,
) -> std::io::Result<(usize, bool)> {
    // SAFETY: CMSG_SPACE is a pure size computation.
    let space =
        unsafe { libc::CMSG_SPACE((MAX_FDS * std::mem::size_of::<RawFd>()) as u32) } as usize;
    let mut control = vec![0u8; space];
    let mut iov = libc::iovec {
        iov_base: buf.as_mut_ptr().cast(),
        iov_len: buf.len(),
    };
    // SAFETY: a zeroed msghdr is valid; every field read is set below.
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_iov = &mut iov;
    msg.msg_iovlen = 1;
    msg.msg_control = control.as_mut_ptr().cast();
    msg.msg_controllen = space as _;
    #[cfg(target_os = "linux")]
    let flags = libc::MSG_CMSG_CLOEXEC;
    #[cfg(not(target_os = "linux"))]
    let flags = 0;
    let n = loop {
        // SAFETY: `msg` names live buffers of the lengths it states.
        let n = unsafe { libc::recvmsg(chan.as_raw_fd(), &mut msg, flags) };
        if n >= 0 {
            break n as usize;
        }
        let e = std::io::Error::last_os_error();
        if e.kind() != std::io::ErrorKind::Interrupted {
            return Err(e);
        }
    };
    // SAFETY: the kernel wrote `msg_controllen` bytes of well-formed headers; each SCM_RIGHTS header's data is
    // its descriptors, now this process's to own.
    unsafe {
        let mut c = libc::CMSG_FIRSTHDR(&msg);
        while !c.is_null() {
            if (*c).cmsg_level == libc::SOL_SOCKET && (*c).cmsg_type == libc::SCM_RIGHTS {
                let data = libc::CMSG_DATA(c);
                let len = (*c).cmsg_len as usize - (data as usize - c as usize);
                for i in 0..len / std::mem::size_of::<RawFd>() {
                    let fd = std::ptr::read_unaligned(data.cast::<RawFd>().add(i));
                    inbox.0.push_back(OwnedFd::from_raw_fd(fd));
                }
            }
            c = libc::CMSG_NXTHDR(&msg, c);
        }
    }
    Ok((n, msg.msg_flags & libc::MSG_CTRUNC != 0))
}

/// The oldest descriptor that arrived.
#[cfg(target_os = "linux")]
pub(crate) fn take_any(inbox: &mut Inbox) -> Option<OwnedFd> {
    inbox.0.pop_front()
}

/// The socket a frame named, non-blocking (O_NONBLOCK through fcntl(2), which the network role's policy allows,
/// where std's set_nonblocking would ask ioctl(2)).
pub(crate) fn take(inbox: &mut Inbox, bytes: &[u8]) -> OwnedFd {
    assert!(
        bytes.is_empty(),
        "a socket handed over a Unix channel carries no bytes in its frame, and this one carries {}",
        bytes.len()
    );
    let fd = inbox
        .0
        .pop_front()
        .expect("the zone's frame names a socket, which arrives with the frame's first byte");
    // SAFETY: fcntl on a descriptor this process owns; F_GETFL takes no argument.
    let flags = unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_GETFL) };
    assert!(
        flags >= 0,
        "fcntl(F_GETFL) on a handed socket failed: {}",
        std::io::Error::last_os_error()
    );
    // SAFETY: as above; F_SETFL takes the flags as an int.
    let rc = unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_SETFL, flags | libc::O_NONBLOCK) };
    assert!(
        rc == 0,
        "fcntl(F_SETFL) on a handed socket failed: {}",
        std::io::Error::last_os_error()
    );
    fd
}
