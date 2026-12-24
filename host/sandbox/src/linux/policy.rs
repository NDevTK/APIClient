//! Each role's Linux policy, as Chromium's sandbox/policy/linux states one per process type: its seccomp-bpf
//! allowlist; no role reads a file its program does not name. No role keeps the host's network: each has a
//! network namespace of its own, and the network role speaks only over sockets the zone connected and handed it
//! (socket.rs). An allowlist is the set of syscalls
//! strace(1) recorded the role's process making after the point it seals, plus the abort path; nothing in one
//! runs another program, maps executable memory, or opens a file for writing.

use super::seccomp::{ArgMask, Filter};
use crate::Role;

/// linux/mman.h's MAP_DROPPABLE, which the vDSO's getrandom maps its state with.
const MAP_DROPPABLE: libc::c_int = 0x08;

/// The rules every role shares: the allocator's memory calls without PROT_EXEC, the runtime's signals,
/// randomness, the clock, and abort(3), which raises SIGABRT on its own thread (a CHECK). What a call's flags, operation,
/// advice or clock may be is what Chromium 159.0.8154.112's renderer holds it to
/// (sandbox/linux/seccomp-bpf-helpers/syscall_parameters_restrictions.cc and baseline_policy.cc), or less.
fn common() -> Filter {
    let mut f = Filter::new();
    let read_write = ArgMask::clear(2, !(libc::PROT_READ | libc::PROT_WRITE) as u64);
    // RestrictMmapFlags, which names MAP_HUGETLB and MAP_POPULATE as left out on purpose.
    let mapped = libc::MAP_SHARED
        | libc::MAP_PRIVATE
        | libc::MAP_FIXED
        | libc::MAP_ANONYMOUS
        | libc::MAP_NORESERVE
        | libc::MAP_STACK
        | MAP_DROPPABLE;
    for nr in [
        libc::SYS_close,
        libc::SYS_brk,
        libc::SYS_munmap,
        libc::SYS_mremap,
        libc::SYS_rt_sigaction,
        libc::SYS_rt_sigprocmask,
        libc::SYS_rt_sigreturn,
        libc::SYS_sigaltstack,
        libc::SYS_gettid,
        libc::SYS_getpid,
        libc::SYS_exit,
        libc::SYS_exit_group,
    ] {
        f.allow(nr);
    }
    // Rust's OwnedFd drop checks the descriptor is open with F_GETFD before it closes it where debug
    // assertions are armed (the host-dev regime), which the probe's sealed engine role measured.
    f.allow_if(
        libc::SYS_mmap,
        &[read_write, ArgMask::clear(3, !mapped as u64)],
    )
    .allow_if(libc::SYS_mprotect, &[read_write])
    .allow_if(libc::SYS_tgkill, &[ArgMask::eq(2, libc::SIGABRT as u64)])
    .allow_if(libc::SYS_fcntl, &[ArgMask::eq(1, libc::F_GETFD as u64)])
    // RestrictGetRandom.
    .allow_if(
        libc::SYS_getrandom,
        &[ArgMask::int(
            2,
            0,
            (libc::GRND_NONBLOCK | libc::GRND_INSECURE) as i32,
        )],
    );
    // RestrictClockID: no clock of another process and none a descriptor names.
    for clock in [
        libc::CLOCK_REALTIME,
        libc::CLOCK_MONOTONIC,
        libc::CLOCK_PROCESS_CPUTIME_ID,
        libc::CLOCK_THREAD_CPUTIME_ID,
        libc::CLOCK_MONOTONIC_RAW,
        libc::CLOCK_REALTIME_COARSE,
        libc::CLOCK_MONOTONIC_COARSE,
        libc::CLOCK_BOOTTIME,
    ] {
        f.allow_if(libc::SYS_clock_gettime, &[ArgMask::int(0, clock, 0)]);
    }
    // RestrictFutex: none of the priority-inheriting operations, where the kernel's own faults have been.
    for op in [
        libc::FUTEX_WAIT,
        libc::FUTEX_WAKE,
        libc::FUTEX_REQUEUE,
        libc::FUTEX_CMP_REQUEUE,
        libc::FUTEX_WAKE_OP,
        libc::FUTEX_WAIT_BITSET,
        libc::FUTEX_WAKE_BITSET,
    ] {
        let either = libc::FUTEX_PRIVATE_FLAG | libc::FUTEX_CLOCK_REALTIME;
        f.allow_if(libc::SYS_futex, &[ArgMask::int(1, op, either)]);
    }
    // Any other advice answers EPERM, as there: merging pages with other processes' (MADV_MERGEABLE) is one.
    for advice in [
        libc::MADV_NORMAL,
        libc::MADV_RANDOM,
        libc::MADV_WILLNEED,
        libc::MADV_DONTNEED,
        libc::MADV_FREE,
        libc::MADV_REMOVE,
    ] {
        f.allow_if(libc::SYS_madvise, &[ArgMask::int(2, advice, 0)]);
    }
    f.errno(libc::SYS_madvise, libc::EPERM);
    f
}

/// The network process, traced over HTTP/2 and HTTP/1.1 over TLS, cleartext HTTP, a CONNECT tunnel through an
/// HTTP proxy, a send through a SOCKS5 proxy, and refused, closed, non-TLS, untrusted and 407 connections: the
/// channel's reads with the sockets the zone hands beside them (recvmsg), and the stack's calls on those
/// sockets, getpeername among them for a connection's peer (TCPClientSocket's GetPeerAddress). The loop's
/// MessagePumpEpoll waits with epoll_wait and registers with epoll_ctl; its epoll set and eventfd are made before
/// the seal. The process opens no file and no socket, and connect(2) is not allowed. The broker's sandbox
/// control (`--sandbox-control lookup:`) is a name lookup, which reads its refusal: socket(2), openat and
/// newfstatat answer EPERM, as Chromium's baseline policy answers a filesystem call (fs_denied_errno), and
/// glibc's resolver calls uname.
///
/// The zone also hands it datagram sockets (the DNS socket process), and the kernel lets a connected one send to any
/// other address named in the call, so sendto is allowed only without one; sendmsg and sendmmsg are not allowed.
fn network_filter() -> Filter {
    let mut f = common();
    for nr in [
        libc::SYS_read,
        libc::SYS_write,
        libc::SYS_epoll_ctl,
        libc::SYS_epoll_wait,
        libc::SYS_recvmsg,
        libc::SYS_getpeername,
        libc::SYS_recvfrom,
        libc::SYS_uname,
    ] {
        f.allow(nr);
    }
    f.allow_if(libc::SYS_sendto, &[ArgMask::eq(4, 0), ArgMask::eq(5, 0)]);
    for nr in [libc::SYS_socket, libc::SYS_openat, libc::SYS_newfstatat] {
        f.errno(nr, libc::EPERM);
    }
    for cmd in [libc::F_GETFL, libc::F_SETFL] {
        f.allow_if(libc::SYS_fcntl, &[ArgMask::eq(1, cmd as u64)]);
    }
    f
}

/// The engine process, traced over the native-host fixture after its instance existed (recvfrom, sendto,
/// mprotect, munmap, madvise, sigaltstack, getrandom, rt_sigprocmask, close, exit, exit_group): its channel,
/// which Rust's UnixStream reads and writes with recvfrom and sendto, on descriptor 3 alone, and memory.
/// openat is answered EPERM, as Chromium's baseline policy answers a filesystem call (baseline_policy.cc's
/// fs_denied_errno): glibc's check_may_shrink_heap (malloc-sysdep.h) opens /proc/sys/vm/overcommit_memory
/// the first time a thread arena's heap shrinks, traced at teardown after a park, and reads a refusal as
/// overcommit allowed, which madvise serves.
fn engine_filter() -> Filter {
    let mut f = common();
    let channel = [ArgMask::eq(0, super::CHANNEL_FD as u64)];
    f.allow_if(libc::SYS_sendto, &channel)
        .allow_if(libc::SYS_recvfrom, &channel)
        .errno(libc::SYS_openat, libc::EPERM);
    f
}

/// The font process: the engine's calls, and those that take a font file off its channel (recvmsg) and read it at places
/// (pread64, which Rust's read_exact_at is). It opens no file: what a page's fonts are is decided from what it answers, so it
/// reads what the zone handed it and nothing else.
fn fonts_filter() -> Filter {
    let mut f = engine_filter();
    f.allow_if(
        libc::SYS_recvmsg,
        &[ArgMask::eq(0, super::CHANNEL_FD as u64)],
    )
    .allow(libc::SYS_pread64);
    f
}

pub(super) fn filter(role: Role) -> Filter {
    match role {
        Role::Fonts => fonts_filter(),
        Role::Network => network_filter(),
        // The chrome process is an engine instance over the chrome's own document, so it makes the engine's
        // calls and no other.
        Role::Engine | Role::Chrome | Role::Renderer => engine_filter(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How a forked child ends after making syscall `nr` (arguments zero) under `role`'s filter: the signal
    /// that killed it, or the errno its call answered (0 for success).
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Under {
        Killed(i32),
        Answered(i32),
    }

    fn under_filter(role: Role, nr: libc::c_long, args: [libc::c_long; 3]) -> Under {
        // SAFETY: a syscall over integers.
        in_child(Some(role), || unsafe {
            libc::syscall(nr, args[0], args[1], args[2], 0, 0, 0)
        })
    }

    /// How a forked child ends after `call`, a syscall's return value, under `role`'s filter or none.
    fn in_child(role: Option<Role>, call: impl Fn() -> libc::c_long) -> Under {
        let role_filter = role.map(filter);
        let prog = role_filter.map(|f| f.program()).unwrap_or_default();
        let fprog = libc::sock_fprog {
            len: u16::try_from(prog.len()).expect("the filter's length fits sock_fprog's u16"),
            filter: prog.as_ptr().cast_mut(),
        };
        // SAFETY: the child makes only async-signal-safe calls (prctl, `call`'s syscall, _exit) on memory the
        // parent made before the fork.
        let pid = unsafe { libc::fork() };
        assert!(pid >= 0, "fork failed: {}", std::io::Error::last_os_error());
        if pid == 0 {
            // SAFETY: `fprog` points at `prog`, alive in this child's copy of the parent's memory; the syscall's
            // arguments are integers.
            unsafe {
                if !prog.is_empty()
                    && (libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0
                        || libc::syscall(
                            libc::SYS_seccomp,
                            libc::SECCOMP_SET_MODE_FILTER,
                            0,
                            &fprog,
                        ) != 0)
                {
                    libc::_exit(255);
                }
                libc::_exit(if call() == -1 {
                    *libc::__errno_location()
                } else {
                    0
                });
            }
        }
        let mut status = 0;
        // SAFETY: `pid` is this process's own child.
        assert_eq!(unsafe { libc::waitpid(pid, &mut status, 0) }, pid);
        if libc::WIFSIGNALED(status) {
            return Under::Killed(libc::WTERMSIG(status));
        }
        let code = libc::WEXITSTATUS(status);
        assert_ne!(code, 255, "the child could not install the filter");
        Under::Answered(code)
    }

    /// The calls no traced path of the network process makes end it, each one armed against a call its policy
    /// allows (getpid) and calls it answers EPERM.
    #[test]
    fn network_policy_kills_what_no_path_reaches() {
        let mut wrong = Vec::new();
        for (name, nr, args, want) in [
            (
                "fstat",
                libc::SYS_fstat,
                [0, 0, 0],
                Under::Killed(libc::SIGSYS),
            ),
            (
                "lseek",
                libc::SYS_lseek,
                [0, 0, 0],
                Under::Killed(libc::SIGSYS),
            ),
            (
                "eventfd2",
                libc::SYS_eventfd2,
                [0, 0, 0],
                Under::Killed(libc::SIGSYS),
            ),
            (
                "getsockname",
                libc::SYS_getsockname,
                [0, 0, 0],
                Under::Killed(libc::SIGSYS),
            ),
            (
                "getsockopt",
                libc::SYS_getsockopt,
                [0, 0, 0],
                Under::Killed(libc::SIGSYS),
            ),
            (
                "setsockopt",
                libc::SYS_setsockopt,
                [0, 0, 0],
                Under::Killed(libc::SIGSYS),
            ),
            (
                "connect",
                libc::SYS_connect,
                [0, 0, 0],
                Under::Killed(libc::SIGSYS),
            ),
            (
                "sendmsg",
                libc::SYS_sendmsg,
                [0, 0, 0],
                Under::Killed(libc::SIGSYS),
            ),
            (
                "fcntl F_SETFD",
                libc::SYS_fcntl,
                [0, libc::F_SETFD.into(), 0],
                Under::Killed(libc::SIGSYS),
            ),
            ("getpid", libc::SYS_getpid, [0, 0, 0], Under::Answered(0)),
            (
                "openat",
                libc::SYS_openat,
                [0, 0, 0],
                Under::Answered(libc::EPERM),
            ),
            (
                "newfstatat",
                libc::SYS_newfstatat,
                [0, 0, 0],
                Under::Answered(libc::EPERM),
            ),
            (
                "socket",
                libc::SYS_socket,
                [0, 0, 0],
                Under::Answered(libc::EPERM),
            ),
        ] {
            let got = under_filter(Role::Network, nr, args);
            if got != want {
                wrong.push(format!("{name}: {got:?}, not {want:?}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// The font role takes files and reads them, and has no way to open one, to hand one on or to reach anything else.
    #[test]
    fn fonts_policy_opens_nothing() {
        let path = c"/dev/zero".as_ptr() as libc::c_long;
        let at = libc::c_long::from(libc::AT_FDCWD);
        let killed = Under::Killed(libc::SIGSYS);
        let refused = |e| Under::Answered(e);
        let mut wrong = Vec::new();
        for (name, nr, args, want) in [
            (
                "openat",
                libc::SYS_openat,
                [at, path, 0],
                refused(libc::EPERM),
            ),
            (
                "pread64",
                libc::SYS_pread64,
                [-1, 0, 0],
                refused(libc::EBADF),
            ),
            (
                "recvmsg on another descriptor",
                libc::SYS_recvmsg,
                [4, 0, 0],
                killed,
            ),
            ("sendmsg", libc::SYS_sendmsg, [3, 0, 0], killed),
            ("read", libc::SYS_read, [0, 0, 0], killed),
            ("write", libc::SYS_write, [1, path, 0], killed),
            ("newfstatat", libc::SYS_newfstatat, [at, path, 0], killed),
            ("getdents64", libc::SYS_getdents64, [0, 0, 0], killed),
            ("memfd_create", libc::SYS_memfd_create, [path, 0, 0], killed),
            (
                "socket",
                libc::SYS_socket,
                [libc::AF_INET.into(), libc::SOCK_STREAM.into(), 0],
                killed,
            ),
            (
                "clone",
                libc::SYS_clone,
                [libc::SIGCHLD.into(), 0, 0],
                killed,
            ),
            ("ptrace", libc::SYS_ptrace, [0, 0, 0], killed),
        ] {
            let got = under_filter(Role::Fonts, nr, args);
            if got != want {
                wrong.push(format!("{name}: {got:?}, not {want:?}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// A datagram socket connected to one peer sends to another the call names, unless the network policy ends the
    /// process for it; to its peer it still sends. The kernel's own answer, without the policy, is the control.
    #[test]
    fn a_handed_datagram_socket_reaches_only_its_peer() {
        use std::net::{SocketAddr, UdpSocket};
        use std::os::fd::AsRawFd;
        let [peer, other, socket] = [(); 3].map(|()| UdpSocket::bind("127.0.0.1:0").unwrap());
        for s in [&peer, &other] {
            s.set_read_timeout(Some(std::time::Duration::from_millis(200)))
                .unwrap();
        }
        socket.connect(peer.local_addr().unwrap()).unwrap();
        let SocketAddr::V4(other_at) = other.local_addr().unwrap() else {
            unreachable!("an IPv4 socket's address")
        };
        let address = libc::sockaddr_in {
            sin_family: libc::AF_INET as libc::sa_family_t,
            sin_port: other_at.port().to_be(),
            sin_addr: libc::in_addr {
                s_addr: u32::from_ne_bytes(other_at.ip().octets()),
            },
            sin_zero: [0; 8],
        };
        let fd = socket.as_raw_fd();
        // SAFETY: a live socket, one octet and a live sockaddr_in, or no address.
        let send = |addressed: bool| unsafe {
            let (at, len) = if addressed {
                (&raw const address, size_of::<libc::sockaddr_in>())
            } else {
                (std::ptr::null(), 0)
            };
            libc::syscall(libc::SYS_sendto, fd, b"q".as_ptr(), 1usize, 0, at, len)
        };
        let received = |s: &UdpSocket| s.recv(&mut [0; 8]).is_ok();

        assert_eq!(in_child(None, || send(true)), Under::Answered(0));
        assert!(
            received(&other),
            "the kernel sends to an address the call names"
        );

        assert_eq!(
            in_child(Some(Role::Network), || send(true)),
            Under::Killed(libc::SIGSYS)
        );
        assert!(!received(&other), "the refused send left the process");

        assert_eq!(
            in_child(Some(Role::Network), || send(false)),
            Under::Answered(0)
        );
        assert!(received(&peer));
    }
}
