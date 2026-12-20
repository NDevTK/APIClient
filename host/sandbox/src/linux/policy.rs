//! Each role's Linux policy, as Chromium's sandbox/policy/linux states one per process type: the files it reads
//! and its seccomp-bpf allowlist. No role keeps the host's network: each has a network namespace of its own, and
//! the network role speaks only over sockets the zone connected and handed it (socket.rs). An allowlist is the set of syscalls
//! strace(1) recorded the role's process making after the point it seals, plus the abort path; nothing in one
//! runs another program, maps executable memory, or opens a file for writing.

use super::seccomp::{ArgMask, Filter};
use crate::Role;

/// The files `role` reads besides the ones its program names. The network stack's traces opened the certificate
/// directory OpenSSL-style hashed lookups (`<hash>.0`) read; a file that does not exist is granted nothing and its
/// open still answers ENOENT. The resolver's configuration is not among them: the zone resolves every name.
pub(super) fn files(role: Role) -> &'static [&'static str] {
    match role {
        Role::Network => &["/etc/ssl/certs"],
        Role::Engine | Role::Chrome => &[],
    }
}

/// The rules every role shares: the allocator's memory calls without PROT_EXEC, the runtime's signals,
/// randomness, the clock, and abort(3), which raises SIGABRT on its own thread (a CHECK).
fn common() -> Filter {
    let mut f = Filter::new();
    let no_exec = [ArgMask::clear(2, libc::PROT_EXEC as u64)];
    for nr in [
        libc::SYS_close,
        libc::SYS_brk,
        libc::SYS_munmap,
        libc::SYS_mremap,
        libc::SYS_madvise,
        libc::SYS_futex,
        libc::SYS_getrandom,
        libc::SYS_clock_gettime,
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
    f.allow_if(libc::SYS_mmap, &no_exec)
        .allow_if(libc::SYS_mprotect, &no_exec)
        .allow_if(libc::SYS_tgkill, &[ArgMask::eq(2, libc::SIGABRT as u64)])
        .allow_if(libc::SYS_fcntl, &[ArgMask::eq(1, libc::F_GETFD as u64)]);
    f
}

/// The network process, traced over testing/wire_native.mjs's replay, one send through an HTTP proxy and
/// one direct send: files opened read-only, the channel's reads with the sockets the zone hands beside them
/// (recvmsg), and the stack's calls on those sockets, getpeername among them for a connection's peer
/// (TCPClientSocket's GetPeerAddress). socket(2) is answered EPERM, which the stack's resolver
/// reads as a lookup that failed (c-ares asks a socket for the HTTPS record curl looks up before a TLS
/// connection), and connect(2) is not allowed: the process makes no connection of its own. The loop's
/// MessagePumpEpoll waits with epoll_wait and registers with epoll_ctl; its epoll set and eventfd are made before
/// the seal. poll(2) stays for libcurl's own readiness checks until curl leaves the process.
fn network_filter() -> Filter {
    let mut f = common();
    for nr in [
        libc::SYS_read,
        libc::SYS_write,
        libc::SYS_fstat,
        libc::SYS_newfstatat,
        libc::SYS_lseek,
        libc::SYS_poll,
        libc::SYS_eventfd2,
        libc::SYS_epoll_ctl,
        libc::SYS_epoll_wait,
        libc::SYS_recvmsg,
        libc::SYS_getsockname,
        libc::SYS_getpeername,
        libc::SYS_getsockopt,
        libc::SYS_setsockopt,
        libc::SYS_sendto,
        libc::SYS_recvfrom,
        libc::SYS_uname,
    ] {
        f.allow(nr);
    }
    f.allow_if(
        libc::SYS_openat,
        &[ArgMask::clear(
            2,
            (libc::O_ACCMODE | libc::O_CREAT | libc::O_TRUNC | libc::O_APPEND | libc::O_TMPFILE)
                as u64,
        )],
    );
    f.errno(libc::SYS_socket, libc::EPERM);
    for cmd in [libc::F_GETFL, libc::F_SETFL, libc::F_SETFD] {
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

pub(super) fn filter(role: Role) -> Filter {
    match role {
        Role::Network => network_filter(),
        // The chrome process is an engine instance over the chrome's own document, so it makes the engine's
        // calls and no other.
        Role::Engine | Role::Chrome => engine_filter(),
    }
}
