//! What this kernel lets host/sandbox build, one row per layer. Each row runs an armed case, which the layer
//! must refuse, beside a control, the same act with the layer not engaged (or with an invented target the
//! layer does not name), which must succeed; a row whose two cases agree is a probe that measured nothing.
//!
//!   cargo run -p apiclient-sandbox --example sandbox_probe
//!
//! Prints `<layer>\t<armed outcome>\t<control outcome>\t<verdict>` per row and exits 1 if any row is not
//! `holds`. The spawned rows start this binary through `Sandboxed::spawn` in the renderer role (armed) and the
//! network role (control), as the zone spawns its processes. The pump's and the sealed policy's rows run on
//! every backend; the layer rows are each backend's own.

/// The rows every backend shares: the pump's bounds, and each role's sealed policy refusing another program.
mod common {
    use std::ffi::OsStr;
    use std::io::Write;
    use std::path::Path;

    use apiclient_sandbox::pump::{Next, PeerEvent, Pump};
    use apiclient_sandbox::{
        END_GRACE, Exit, Priority, Role, Sandboxed, Spec, channel, lockdown, policy_kill,
    };

    pub struct Row {
        layer: &'static str,
        armed: String,
        control: String,
        holds: bool,
    }

    pub fn row(
        layer: &'static str,
        armed: impl std::fmt::Debug,
        control: impl std::fmt::Debug,
        holds: bool,
    ) -> Row {
        Row {
            layer,
            armed: format!("{armed:?}"),
            control: format!("{control:?}"),
            holds,
        }
    }

    /// Spawns this binary in the renderer role with `mode` and hands it to `pump`.
    pub fn peer(pump: &Pump, mode: &str) -> apiclient_sandbox::pump::Peer {
        let (zone, child) = channel();
        let exe = std::env::current_exe().expect("this binary's path");
        let s = Sandboxed::spawn(Spec {
            role: Role::Renderer,
            program: &exe,
            args: &[
                OsStr::new("sandbox_probe"),
                OsStr::new("--peer"),
                OsStr::new(mode),
            ],
            env: &[],
            read: &[],
            channel: child,
            region: None,
            priority: Priority::UserBlocking,
        })
        .unwrap_or_else(|r| panic!("{}", r.0));
        pump.add(s, zone)
    }

    /// A peer's events up to its Ended, its bytes joined into one event.
    pub fn conversation(p: &mut apiclient_sandbox::pump::Peer) -> Vec<PeerEvent> {
        let mut out: Vec<PeerEvent> = Vec::new();
        loop {
            let ev = p.next_event();
            let last = matches!(ev, PeerEvent::Ended(_));
            match (out.last_mut(), ev) {
                (Some(PeerEvent::Bytes(have)), PeerEvent::Bytes(more)) => have.extend(more),
                (_, ev) => out.push(ev),
            }
            if last {
                return out;
            }
        }
    }

    /// How long a `silent-exit` peer says nothing before it exits.
    const SILENT_FOR: std::time::Duration = std::time::Duration::from_secs(3);

    /// The peer modes: a program that closes its channel and then exits or sleeps, one that never reads or
    /// writes it (for an hour, or for SILENT_FOR and then exits), one that says ready and sleeps, and one that
    /// says hello and exits.
    fn peer_main(mode: &str) -> ! {
        let mut locked = lockdown(Role::Renderer, &[]);
        let mut chan = locked.channel();
        match mode {
            "close-exit" => {
                chan.close();
                std::process::exit(0);
            }
            "close-sleep" => {
                chan.close();
                std::thread::sleep(std::time::Duration::from_secs(3600));
            }
            "silent" => std::thread::sleep(std::time::Duration::from_secs(3600)),
            "silent-exit" => {
                std::thread::sleep(SILENT_FOR);
                std::process::exit(0);
            }
            "ready" => {
                chan.write_all(b"ready").expect("the ready");
                std::thread::sleep(std::time::Duration::from_secs(3600));
            }
            "hello" => {
                chan.write_all(b"hello").expect("the hello");
                std::process::exit(0);
            }
            m => panic!("no peer mode {m}"),
        }
        panic!("a peer slept an hour");
    }

    /// A peer that closes its channel and sleeps is killed once its grace runs out; one that exits after
    /// closing reports its own exit.
    fn probe_closed_peer() -> Row {
        let pump = Pump::new();
        let armed = conversation(&mut peer(&pump, "close-sleep"));
        let control = conversation(&mut peer(&pump, "close-exit"));
        row(
            "pump: a peer that closed its channel and sleeps is killed after its grace",
            &armed,
            &control,
            armed == [PeerEvent::Closed, PeerEvent::Ended(Exit::Killed)]
                && control == [PeerEvent::Closed, PeerEvent::Ended(Exit::Code(0))],
        )
    }

    /// A peer that neither reads nor writes, with 16 MiB queued for it, does not hold another peer's
    /// conversation; the control is that conversation with no silent peer beside it.
    fn probe_silent_peer() -> Row {
        let pump = Pump::new();
        let silent = peer(&pump, "silent");
        silent.send(vec![0u8; 16 << 20]);
        let armed = conversation(&mut peer(&pump, "hello"));
        let silent_end = silent.end_and_reap(std::time::Duration::ZERO);
        let control = conversation(&mut peer(&Pump::new(), "hello"));
        let want = [
            PeerEvent::Bytes(b"hello".to_vec()),
            PeerEvent::Closed,
            PeerEvent::Ended(Exit::Code(0)),
        ];
        row(
            "pump: a silent peer holds no other peer",
            (&armed, silent_end),
            &control,
            armed == want && control == want && silent_end == Exit::Killed,
        )
    }

    /// A wait until a time ends at it while the pump's only peer says nothing; the control is the same wait whose
    /// peer writes before it.
    fn probe_wait_until() -> Row {
        let wait = |mode: &str| {
            let pump = Pump::new();
            let _peer = peer(&pump, mode);
            pump.next_any(Some(std::time::Instant::now() + SILENT_FOR))
        };
        let (armed, control) = (wait("silent"), wait("hello"));
        row(
            "pump: a wait until a time ends at it, whatever its silent peer does",
            &armed,
            &control,
            armed == Some(Next::Due) && matches!(control, Some(Next::Peer(_, PeerEvent::Bytes(_)))),
        )
    }

    /// Who has something due at each of its waits hears its peer all the same; the control is a peer that says nothing.
    fn probe_always_due() -> Row {
        let hears = |mode: &str| {
            let pump = Pump::new();
            let _peer = peer(&pump, mode);
            let begun = std::time::Instant::now();
            let mut waits = std::iter::repeat_with(|| pump.next_any(Some(begun)));
            waits.find(|next| *next != Some(Next::Due) || begun.elapsed() > SILENT_FOR)
        };
        let (armed, control) = (hears("hello"), hears("silent"));
        row(
            "pump: who is always due hears its peers",
            &armed,
            &control,
            matches!(&armed, Some(Some(Next::Peer(_, PeerEvent::Bytes(_)))))
                && control == Some(Some(Next::Due)),
        )
    }

    /// The person's stop wakes a pump whose only peer says nothing, at once; the control is the same wait with
    /// no stop, which only the peer's own exit ends. It runs last: the stop request stays raised in this
    /// process.
    pub fn probe_stop_wakes() -> Row {
        apiclient_sandbox::platform::arm_stop_request();
        let wait = |stop: bool| {
            let pump = Pump::new();
            let _peer = peer(&pump, "silent-exit");
            let t = std::time::Instant::now();
            let raiser = stop.then(|| {
                std::thread::spawn(|| {
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    apiclient_sandbox::platform::raise_close_request();
                })
            });
            let first = pump.next_any(None);
            if let Some(r) = raiser {
                r.join().expect("the raising thread ended");
            }
            (first, t.elapsed() < SILENT_FOR)
        };
        let control = wait(false);
        let armed = wait(true);
        row(
            "pump: the person's stop wakes a pump waiting on a silent peer",
            &armed,
            &control,
            armed == (Some(Next::Stop), true)
                && matches!(control.0, Some(Next::Peer(_, PeerEvent::Closed))),
        )
    }

    /// The modes a spawned probe runs in, which never return; anything else returns to the probe's main.
    pub fn enter_mode() {
        let args: Vec<String> = std::env::args().collect();
        if args.len() == 3 && args[1] == "--peer" {
            peer_main(&args[2]);
        }
        if args.len() == 2 && args[1] == "--reads-stderr" {
            std::process::exit(reads_stderr());
        }
        if args.len() == 2 && args[1] == "--spawns-reader" {
            let exe = std::env::current_exe().expect("this binary's path");
            let end = spawned_reader(&exe);
            std::process::exit(match end {
                Exit::Code(code) => code,
                _ => 1,
            });
        }
        if args.len() == 3 && args[1] == "--handed-socket" {
            handed_socket_main(args[2].parse().expect("a port"));
        }
        if let Some(role) = args.iter().find_map(|a| match a.as_str() {
            "--sealed-renderer" => Some(Role::Renderer),
            "--sealed-network" => Some(Role::Network),
            _ => None,
        }) {
            let sealed = lockdown(role, &[]).seal();
            if args.iter().any(|a| a == "--exec") {
                sealed.attempt_exec_for_test();
            }
            if args.iter().any(|a| a == "--network-acts") {
                std::process::exit(network_acts());
            }
            if args.iter().any(|a| a == "--reads-stderr") {
                std::process::exit(reads_stderr());
            }
            std::process::exit(0);
        }
    }

    /// The name the network rows look up: one only a resolver answers.
    const LOOKUP: &str = "example.com";

    /// A socket of this process's own and a lookup of LOOKUP, as an exit code: 10, plus 1 where the socket
    /// opened and 2 where the lookup answered.
    fn network_acts() -> i32 {
        let socket = std::net::UdpSocket::bind("0.0.0.0:0").is_ok();
        let lookup = std::net::ToSocketAddrs::to_socket_addrs(&(LOOKUP, 443)).is_ok();
        10 + i32::from(socket) + 2 * i32::from(lookup)
    }

    /// The socket broker's row: the sealed network role opens no socket of its own and resolves no name, since
    /// the zone connects every socket it uses (armed, exit 10); this probe, unsandboxed, does both (the control,
    /// 13).
    fn probe_network_acts(exe: &Path) -> Row {
        let armed = Sandboxed::spawn(Spec {
            role: Role::Network,
            program: exe,
            args: &[
                OsStr::new("sandbox_probe"),
                OsStr::new("--sealed-network"),
                OsStr::new("--network-acts"),
            ],
            env: &[],
            read: &[],
            channel: channel().1,
            region: None,
            priority: Priority::UserBlocking,
        })
        .unwrap_or_else(|r| panic!("{}", r.0))
        .end(END_GRACE);
        let control = network_acts();
        row(
            "network role sealed: own socket and name lookup",
            armed,
            control,
            armed == Exit::Code(10) && control == 13,
        )
    }

    /// Reads what this process writes its records to, as an exit code: 10, plus 1 where something came of it.
    fn reads_stderr() -> i32 {
        use std::io::Read;
        #[cfg(unix)]
        let taken = std::os::fd::AsRawFd::as_raw_fd(&std::io::stderr());
        #[cfg(windows)]
        let taken = std::os::windows::io::AsRawHandle::as_raw_handle(&std::io::stderr());
        #[cfg(unix)]
        use std::os::fd::FromRawFd as _;
        #[cfg(windows)]
        use std::os::windows::io::FromRawHandle as _;
        // SAFETY: the process ends behind this, and nothing else closes what it takes.
        #[cfg(unix)]
        let mut stderr = unsafe { std::fs::File::from_raw_fd(taken) };
        // SAFETY: as above.
        #[cfg(windows)]
        let mut stderr = unsafe { std::fs::File::from_raw_handle(taken) };
        10 + i32::from(matches!(stderr.read(&mut [0; 16]), Ok(count) if count > 0))
    }

    /// How the sealed network role ends that reads its stderr.
    fn spawned_reader(exe: &Path) -> Exit {
        let reader = Sandboxed::spawn(Spec {
            role: Role::Network,
            program: exe,
            args: &[
                OsStr::new("sandbox_probe"),
                OsStr::new("--sealed-network"),
                OsStr::new("--reads-stderr"),
            ],
            env: &[],
            read: &[],
            channel: channel().1,
            region: None,
            priority: Priority::UserBlocking,
        });
        reader.unwrap_or_else(|r| panic!("{}", r.0)).end(END_GRACE)
    }

    /// The host writes its records to a terminal, which a process that has it reads the person's keys from, as this file is read: the network
    /// process has no more than an end that is written to (armed, 10), and the host itself reads it (the control, 11).
    fn probe_stderr(exe: &Path) -> Row {
        let name = format!("sandbox-probe-stderr-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, "typed").expect("a file of its own");
        let runs = |args: &[&str]| {
            let mut options = std::fs::OpenOptions::new();
            let stderr = options.read(true).write(true).open(&path);
            let mut program = std::process::Command::new(exe);
            let program = program.args(args).stderr(stderr.expect("just written"));
            program.status().expect("this binary starts").code()
        };
        let (armed, control) = (runs(&["--spawns-reader"]), runs(&["--reads-stderr"]));
        std::fs::remove_file(&path).expect("it is there");
        row(
            "network role sealed: the terminal that the host writes to is not read",
            armed,
            control,
            armed == Some(10) && control == Some(11),
        )
    }

    /// `ok`, or the OS error code of what `r` refused.
    fn outcome<T>(r: std::io::Result<T>) -> String {
        match r {
            Ok(_) => "ok".to_owned(),
            Err(e) => e
                .raw_os_error()
                .map_or_else(|| format!("{:?}", e.kind()), |c| c.to_string()),
        }
    }

    /// The sealed network role handed a socket: it reads one frame, a little-endian u16 length and the socket's
    /// bytes, takes the socket that came with it, sends `ping` and reads `pong` on it, then connects to loopback
    /// `port` on a socket of its own, and reports `handed=<outcome> own=<outcome>` on its channel.
    fn handed_socket_main(port: u16) -> ! {
        use std::io::Read;
        let mut locked = lockdown(Role::Network, &[]);
        let mut chan = locked.channel();
        let _sealed = locked.seal();
        let mut inbox = apiclient_sandbox::socket::Inbox::default();
        let mut frame = Vec::new();
        let mut buf = [0u8; 1024];
        while frame.len() < 2
            || frame.len() < 2 + usize::from(u16::from_le_bytes([frame[0], frame[1]]))
        {
            let n = chan
                .read_receiving(&mut buf, &mut inbox)
                .expect("the zone's channel reads");
            assert!(
                n > 0,
                "the zone closed its channel before it handed a socket"
            );
            frame.extend_from_slice(&buf[..n]);
        }
        // Inbox::take hands the socket non-blocking, for a pump, and the sealed policy leaves no call that makes
        // it blocking (std's set_nonblocking is ioctl FIONBIO), so the read spins on WouldBlock.
        let mut s = inbox.take(&frame[2..]);
        let handed = outcome(s.write_all(b"ping").and_then(|()| {
            let mut b = [0u8; 4];
            let mut got = 0;
            while got < b.len() {
                match s.read(&mut b[got..]) {
                    Ok(0) => return Err(std::io::ErrorKind::UnexpectedEof.into()),
                    Ok(n) => got += n,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::hint::spin_loop(),
                    Err(e) => return Err(e),
                }
            }
            if &b == b"pong" {
                Ok(())
            } else {
                Err(std::io::Error::other(format!("the peer answered {b:?}")))
            }
        }));
        let own = outcome(std::net::TcpStream::connect(("127.0.0.1", port)));
        write!(chan, "handed={handed} own={own}").expect("the report");
        std::process::exit(0);
    }

    /// The socket broker's hand-off: the sealed network role sends and receives on a TCP socket the zone
    /// connected to a loopback listener and handed over (armed: `handed=ok`), while its own connect to the same
    /// listener is refused; the control is this probe, unsandboxed, connecting there itself.
    fn probe_handed_socket(exe: &Path) -> Row {
        use std::io::Read;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
        let port = listener.local_addr().expect("its address").port();
        let pump = Pump::new();
        let (zone, child) = channel();
        let port_arg = port.to_string();
        let s = Sandboxed::spawn(Spec {
            role: Role::Network,
            program: exe,
            args: &[
                OsStr::new("sandbox_probe"),
                OsStr::new("--handed-socket"),
                OsStr::new(&port_arg),
            ],
            env: &[],
            read: &[],
            channel: child,
            region: None,
            priority: Priority::UserBlocking,
        })
        .unwrap_or_else(|r| panic!("{}", r.0));
        let mut peer = pump.add(s, zone);
        let socket = std::net::TcpStream::connect(("127.0.0.1", port)).expect("the zone's connect");
        let accepting = listener.try_clone().expect("the listener's second handle");
        let served = std::thread::spawn(move || {
            let (mut c, _) = accepting.accept().expect("the handed socket's peer");
            c.set_read_timeout(Some(std::time::Duration::from_secs(30)))
                .expect("a read timeout");
            let mut b = [0u8; 4];
            let read = c.read_exact(&mut b).map(|()| b);
            if read.as_ref().is_ok_and(|b| b == b"ping") {
                c.write_all(b"pong").expect("the listener's answer");
            }
            outcome(read.map(|b| String::from_utf8_lossy(&b).into_owned()))
        });
        let h = peer
            .hand_off(socket)
            .expect("the hand-off to a running sandbox");
        let mut frame = u16::try_from(h.bytes.len())
            .expect("a socket's bytes fit a u16 length")
            .to_le_bytes()
            .to_vec();
        frame.extend_from_slice(&h.bytes);
        peer.send_handing(frame, h);
        let events = conversation(&mut peer);
        let read = served.join().expect("the listener's thread");
        let report = match events.first() {
            Some(PeerEvent::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
            _ => String::new(),
        };
        let control = outcome(std::net::TcpStream::connect(("127.0.0.1", port)));
        drop(listener);
        let has = |k: &str| report.split(' ').any(|f| f == k);
        row(
            "network role sealed: a handed socket sends and receives, its own connect is refused",
            (&report, events.last(), &read),
            &control,
            has("handed=ok")
                && report.contains("own=")
                && !has("own=ok")
                && matches!(events.last(), Some(PeerEvent::Ended(Exit::Code(0))))
                && control == "ok",
        )
    }

    /// Each role's final policy, sealed: running another program ends the process as the backend's refusal
    /// does (SIGSYS on Linux, the job's process limit on Windows, Seatbelt's EPERM on macOS), and the same
    /// sealed process exiting is the control.
    pub fn rows(exe: &Path) -> Vec<Row> {
        let mut rows = vec![
            probe_closed_peer(),
            probe_silent_peer(),
            probe_wait_until(),
            probe_always_due(),
            probe_network_acts(exe),
            probe_stderr(exe),
            probe_handed_socket(exe),
        ];
        for (role, flag) in [
            (Role::Renderer, "--sealed-renderer"),
            (Role::Network, "--sealed-network"),
        ] {
            let sealed = |exec: bool| {
                let mut args = vec![OsStr::new("sandbox_probe"), OsStr::new(flag)];
                if exec {
                    args.push(OsStr::new("--exec"));
                }
                Sandboxed::spawn(Spec {
                    role,
                    program: exe,
                    args: &args,
                    env: &[],
                    read: &[],
                    channel: channel().1,
                    region: None,
                    priority: Priority::UserBlocking,
                })
                .unwrap_or_else(|r| panic!("{}", r.0))
                .end(END_GRACE)
            };
            let (armed, control) = (sealed(true), sealed(false));
            rows.push(row(
                if role == Role::Renderer {
                    "renderer role sealed: exec"
                } else {
                    "network role sealed: exec"
                },
                armed,
                control,
                armed == policy_kill() && control == Exit::Code(0),
            ));
        }
        rows
    }

    /// Prints the rows and exits 1 unless every one holds.
    pub fn report(rows: &[Row]) -> ! {
        let mut ok = true;
        for r in rows {
            println!(
                "{}\t{}\t{}\t{}",
                r.layer,
                r.armed,
                r.control,
                if r.holds { "holds" } else { "REFUSED" }
            );
            ok &= r.holds;
        }
        std::io::stdout().flush().expect("stdout");
        std::process::exit(i32::from(!ok));
    }
}

/// The Linux backend's rows: each kernel layer alone, then the spawned sandbox.
#[cfg(target_os = "linux")]
mod probe {
    use super::common::{self, Row, row};
    use std::ffi::OsStr;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::path::Path;

    use apiclient_sandbox::linux::landlock::{self, Grants};
    use apiclient_sandbox::linux::seccomp::{ArgMask, Filter};
    use apiclient_sandbox::{
        END_GRACE, Exit, Priority, Role, Sandboxed, Spec, channel, enter_reaper_if_requested,
        lockdown,
    };

    /// How a forked case ended.
    #[derive(Debug, PartialEq, Eq)]
    enum End {
        Exit(i32),
        Signal(i32),
    }

    /// Runs `f` in a forked child (this binary is single-threaded at each call) and answers how it ended.
    fn forked(f: impl FnOnce() -> i32) -> End {
        // SAFETY: the process is single-threaded here; the child runs `f` and exits.
        let pid = unsafe { libc::fork() };
        assert!(pid >= 0, "fork failed");
        if pid == 0 {
            let code = f();
            // SAFETY: ends the child without running the parent's exit handlers.
            unsafe { libc::_exit(code) };
        }
        let mut st = 0;
        // SAFETY: `st` is writable and `pid` this process's child.
        let r = unsafe { libc::waitpid(pid, &mut st, 0) };
        assert!(r == pid, "waitpid failed");
        if libc::WIFSIGNALED(st) {
            End::Signal(libc::WTERMSIG(st))
        } else {
            End::Exit(libc::WEXITSTATUS(st))
        }
    }

    fn errno() -> i32 {
        std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
    }

    /// 0 where `open` of `p` succeeds, else its errno.
    fn open_errno(p: &Path) -> i32 {
        match std::fs::File::open(p) {
            Ok(_) => 0,
            Err(e) => e.raw_os_error().unwrap_or(-1),
        }
    }

    const NOT_PRIVS: Grants<'static> = Grants {
        read: &[],
        tcp_connect: false,
    };

    fn probe_no_new_privs() -> Row {
        // SAFETY: integer arguments only.
        let get = || unsafe { libc::prctl(libc::PR_GET_NO_NEW_PRIVS, 0, 0, 0, 0) };
        let armed = forked(|| {
            apiclient_sandbox::linux::no_new_privs();
            get()
        });
        let control = forked(get);
        row(
            "no_new_privs",
            &armed,
            &control,
            armed == End::Exit(1) && control == End::Exit(0),
        )
    }

    fn probe_seccomp() -> Row {
        let mut kill_getppid = Filter::new();
        kill_getppid
            .allow(libc::SYS_exit_group)
            .allow(libc::SYS_exit);
        // An allowlist without getppid: the armed case calls it and must die by SIGSYS.
        let armed = forked(|| {
            kill_getppid.install();
            // SAFETY: getppid takes no argument.
            unsafe { libc::syscall(libc::SYS_getppid) };
            0
        });
        // The same allowlist with getppid added: the call returns and the case exits 0.
        let mut with_getppid = Filter::new();
        with_getppid
            .allow(libc::SYS_exit_group)
            .allow(libc::SYS_exit)
            .allow(libc::SYS_getppid);
        let control = forked(|| {
            with_getppid.install();
            // SAFETY: as above.
            unsafe { libc::syscall(libc::SYS_getppid) };
            0
        });
        row(
            "seccomp-bpf allowlist",
            &armed,
            &control,
            armed == End::Signal(libc::SIGSYS) && control == End::Exit(0),
        )
    }

    fn probe_seccomp_args() -> Row {
        // A rule on an argument: getpriority(PRIO_PROCESS, 0) allowed, any other `which` killed.
        let mut f = Filter::new();
        f.allow(libc::SYS_exit_group).allow_if(
            libc::SYS_getpriority,
            &[ArgMask::eq(0, libc::PRIO_PROCESS as u64)],
        );
        let armed = forked(|| {
            f.install();
            // SAFETY: integer arguments.
            unsafe { libc::syscall(libc::SYS_getpriority, libc::PRIO_USER, 0) };
            0
        });
        let control = forked(|| {
            f.install();
            // SAFETY: as above.
            unsafe { libc::syscall(libc::SYS_getpriority, libc::PRIO_PROCESS, 0) };
            0
        });
        row(
            "seccomp-bpf argument rule",
            &armed,
            &control,
            armed == End::Signal(libc::SIGSYS) && control == End::Exit(0),
        )
    }

    fn probe_landlock_fs(file: &Path) -> Row {
        let armed = forked(|| {
            landlock::restrict(&NOT_PRIVS);
            open_errno(file)
        });
        let control = forked(|| {
            landlock::restrict(&Grants {
                read: &[file],
                tcp_connect: false,
            });
            open_errno(file)
        });
        row(
            "landlock filesystem",
            &armed,
            &control,
            armed == End::Exit(libc::EACCES) && control == End::Exit(0),
        )
    }

    fn probe_landlock_tcp() -> Row {
        let l = TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
        let at = l.local_addr().expect("its address");
        let connect = || match TcpStream::connect(at) {
            Ok(_) => 0,
            Err(e) => e.raw_os_error().unwrap_or(-1),
        };
        let armed = forked(|| {
            landlock::restrict(&NOT_PRIVS);
            connect()
        });
        let control = forked(|| {
            landlock::restrict(&Grants {
                read: &[],
                tcp_connect: true,
            });
            connect()
        });
        row(
            "landlock TCP connect",
            &armed,
            &control,
            armed == End::Exit(libc::EACCES) && control == End::Exit(0),
        )
    }

    fn probe_landlock_signal() -> Row {
        // SAFETY: getpid cannot fail.
        let parent = unsafe { libc::getpid() };
        let probe = || {
            // SAFETY: signal 0 checks permission and delivers nothing.
            let r = unsafe { libc::kill(parent, 0) };
            if r == 0 { 0 } else { errno() }
        };
        let armed = forked(|| {
            landlock::restrict(&NOT_PRIVS);
            probe()
        });
        let control = forked(probe);
        row(
            "landlock signal scope",
            &armed,
            &control,
            armed == End::Exit(libc::EPERM) && control == End::Exit(0),
        )
    }

    /// The facts a spawned probe child reports over its channel, one line. It runs as the renderer role (an empty
    /// root) or the network role (/etc/hostname granted); neither has the host's network.
    fn child_facts() {
        let network = std::env::args().any(|a| a == "--network");
        // SAFETY: getpid and getuid cannot fail.
        let (pid, uid) = unsafe { (libc::getpid(), libc::getuid()) };
        let before = open_errno(Path::new("/etc/hostname"));
        let mut locked = if network {
            lockdown(Role::Network, &[Path::new("/etc/hostname")])
        } else {
            lockdown(Role::Renderer, &[])
        };
        let mut chan = locked.channel();
        let mut b = [0u8; 16];
        let n = chan.read(&mut b).expect("the port");
        let port: u16 = std::str::from_utf8(&b[..n])
            .expect("ascii")
            .parse()
            .expect("a port");
        let after = open_errno(Path::new("/etc/hostname"));
        // UDP, which Landlock does not confine: only the network namespace decides whether loopback is reachable.
        let udp = match std::net::UdpSocket::bind("0.0.0.0:0")
            .and_then(|u| u.connect(("127.0.0.1", port)))
        {
            Ok(()) => 0,
            Err(e) => e.raw_os_error().unwrap_or(-1),
        };
        let tcp = match TcpStream::connect(("127.0.0.1", port)) {
            Ok(_) => 0,
            Err(e) => e.raw_os_error().unwrap_or(-1),
        };
        // capget(2) v3: the effective and permitted sets, two 32-bit words each, read after lockdown.
        let header: [u32; 2] = [0x2008_0522, 0];
        let mut data = [0u32; 6];
        // SAFETY: a live v3 header and room for its two data structs.
        let r = unsafe { libc::syscall(libc::SYS_capget, header.as_ptr(), data.as_mut_ptr()) };
        assert!(r == 0, "capget failed");
        let caps = format!("{:x}", data[0] | data[1] | data[3] | data[4]);
        writeln!(
            chan,
            "pid={pid} uid={uid} open_before={before} open_after={after} udp={udp} tcp={tcp} capeff={caps}"
        )
        .expect("the report");
    }

    fn spawned(role: Role, port: u16) -> (String, Exit) {
        let (mut zone, child) = channel();
        let exe = std::env::current_exe().expect("this binary's path");
        let mut args: Vec<&OsStr> = vec![OsStr::new("sandbox_probe"), OsStr::new("--child")];
        if role == Role::Network {
            args.push(OsStr::new("--network"));
        }
        let hostname: &[&Path] = if role == Role::Network {
            &[Path::new("/etc/hostname")]
        } else {
            &[]
        };
        let s = Sandboxed::spawn(Spec {
            role,
            program: &exe,
            args: &args,
            env: &[],
            read: hostname,
            channel: child,
            region: None,
            priority: Priority::UserBlocking,
        })
        .unwrap_or_else(|r| panic!("{}", r.0));
        write!(zone, "{port}").expect("the port");
        let mut out = String::new();
        zone.read_to_string(&mut out).expect("the report");
        (out.trim().to_owned(), s.end(END_GRACE))
    }

    pub fn main() {
        enter_reaper_if_requested();
        apiclient_check::install();
        if std::env::args().any(|a| a == "--abort") {
            std::process::abort();
        }
        common::enter_mode();
        if std::env::args().any(|a| a == "--child") {
            child_facts();
            return;
        }
        let me = std::env::current_exe().expect("this binary's path");
        println!("landlock ABI\t{:?}", landlock::abi());
        let mut rows = vec![
            probe_no_new_privs(),
            probe_seccomp(),
            probe_seccomp_args(),
            probe_landlock_fs(&me),
            probe_landlock_tcp(),
            probe_landlock_signal(),
        ];
        rows.extend(common::rows(&me));
        let l = TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
        let port = l.local_addr().expect("its address").port();
        // Armed: an empty root. Control: /etc/hostname granted.
        let (armed, armed_exit) = spawned(Role::Renderer, port);
        let (control, control_exit) = spawned(Role::Network, port);
        let has = |s: &str, k: &str| s.split(' ').any(|f| f == k);
        rows.push(row(
            "namespaces: pid 2 under an init, uid 0 mapped, no capabilities",
            &armed,
            &control,
            has(&armed, "pid=2")
                && has(&armed, "uid=0")
                && has(&armed, "capeff=0")
                && has(&control, "pid=2"),
        ));
        // Every role has a network namespace of its own; this probe, in the host's, reaches the listener.
        let here = match std::net::UdpSocket::bind("0.0.0.0:0")
            .and_then(|u| u.connect(("127.0.0.1", port)))
        {
            Ok(()) => 0,
            Err(e) => e.raw_os_error().unwrap_or(-1),
        };
        let unreachable = format!("udp={}", libc::ENETUNREACH);
        rows.push(row(
            "network namespace",
            (&armed, &control),
            here,
            has(&armed, &unreachable) && has(&control, &unreachable) && here == 0,
        ));
        rows.push(row(
            "empty root",
            &armed,
            &control,
            has(&armed, "open_before=0")
                && has(&armed, &format!("open_after={}", libc::ENOENT))
                && has(&control, "open_after=0"),
        ));
        rows.push(row(
            "init reports the program's exit",
            armed_exit,
            control_exit,
            armed_exit == Exit::Code(0) && control_exit == Exit::Code(0),
        ));
        // The init reports a program that died by a signal as that signal, not as its own exit.
        let exe = std::env::current_exe().expect("this binary's path");
        let aborted = Sandboxed::spawn(Spec {
            role: Role::Renderer,
            program: &exe,
            args: &[OsStr::new("sandbox_probe"), OsStr::new("--abort")],
            env: &[],
            read: &[],
            channel: channel().1,
            region: None,
            priority: Priority::UserBlocking,
        })
        .unwrap_or_else(|r| panic!("{}", r.0))
        .end(END_GRACE);
        rows.push(row(
            "init reports the program's signal",
            aborted,
            control_exit,
            aborted == Exit::Terminated(libc::SIGABRT) && control_exit == Exit::Code(0),
        ));
        rows.push(common::probe_stop_wakes());
        common::report(&rows);
    }
}

/// The Windows backend's rows: the restricted and lockdown tokens refuse files, win32k lockdown, the alternate
/// desktop, and the network role's AppContainer, beside the shared rows.
#[cfg(windows)]
mod probe {
    use std::ffi::OsStr;
    use std::io::{Read, Write};
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::AsRawHandle;
    use std::ptr::{null, null_mut};

    use windows_sys::Wdk::Foundation::OBJECT_ATTRIBUTES;
    use windows_sys::Wdk::Storage::FileSystem::{NtCreateDirectoryObject, NtCreateSection};
    use windows_sys::Win32::Foundation::{
        CloseHandle, DuplicateHandle, GENERIC_ALL, HANDLE, INVALID_HANDLE_VALUE, LocalFree,
        UNICODE_STRING,
    };
    use windows_sys::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW, EXPLICIT_ACCESS_W, GRANT_ACCESS,
        GetSecurityInfo, NO_MULTIPLE_TRUSTEE, SE_KERNEL_OBJECT, SetEntriesInAclW, TRUSTEE_IS_GROUP,
        TRUSTEE_IS_SID, TRUSTEE_W,
    };
    use windows_sys::Win32::Security::{
        ACCESS_ALLOWED_ACE, ACL, DACL_SECURITY_INFORMATION, EqualSid, GetAce, GetTokenInformation,
        PSID, SECURITY_ATTRIBUTES, SetTokenInformation, TOKEN_ADJUST_DEFAULT, TOKEN_DEFAULT_DACL,
        TOKEN_GROUPS, TOKEN_QUERY, TokenDefaultDacl, TokenLogonSid,
    };
    use windows_sys::Win32::Storage::FileSystem::{FILE_READ_DATA, SYNCHRONIZE};
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, SEC_COMMIT, SECTION_MAP_READ,
        VirtualAlloc, VirtualFree,
    };
    use windows_sys::Win32::System::Threading::{
        CreateEventW, EVENT_MODIFY_STATE, GetCurrentProcess, GetProcessMitigationPolicy,
        OpenProcessToken, PROCESS_MITIGATION_POLICY, ProcessDynamicCodePolicy,
        ProcessExtensionPointDisablePolicy, ProcessFontDisablePolicy, ProcessImageLoadPolicy,
        ProcessSideChannelIsolationPolicy, ProcessSignaturePolicy, ProcessStrictHandleCheckPolicy,
        ProcessSystemCallDisablePolicy,
    };

    use super::common::{self, row};
    use apiclient_sandbox::{
        END_GRACE, Priority, Role, Sandboxed, Spec, channel, lockdown, open_objects_for_probe,
    };

    /// A renderer-role child that opens the file named on its command line under its initial token and again
    /// after its lockdown, and reports `<before>|<after>`, each the OS error or 0 for success.
    fn open_child(path: &str) -> ! {
        let before = open_code(path);
        let mut locked = lockdown(Role::Renderer, &[]);
        let mut chan = locked.channel();
        write!(chan, "{before}|{}", open_code(path)).expect("the report");
        std::process::exit(0);
    }

    /// Whether this process's token is an AppContainer token (TokenIsAppContainer), as 1 or 0.
    fn is_app_container() -> u32 {
        use windows_sys::Win32::Security::{GetTokenInformation, TokenIsAppContainer};
        let mut v = 0u32;
        let mut n = 0u32;
        // SAFETY: GetCurrentProcessToken's pseudo-handle (-4) and a writable DWORD of the size passed.
        let r = unsafe {
            GetTokenInformation(
                -4isize as windows_sys::Win32::Foundation::HANDLE,
                TokenIsAppContainer,
                (&mut v as *mut u32).cast(),
                4,
                &mut n,
            )
        };
        assert!(
            r != 0,
            "TokenIsAppContainer: {}",
            std::io::Error::last_os_error()
        );
        v
    }

    /// 0 where opening `path` for reading succeeds, else the OS error.
    fn open_code(path: &str) -> i32 {
        match std::fs::File::open(path) {
            Ok(_) => 0,
            Err(e) => e.raw_os_error().unwrap_or(-1),
        }
    }

    /// A network-role child that reports opening a file every app package may read (`packages`) under its
    /// initial token, an ordinary AppContainer token, and after lockdown; then whether its token is an
    /// AppContainer token, and opening the file its spawner granted it and one it did not.
    fn app_container_child(packages: &str, granted: &str, ungranted: &str) -> ! {
        let before = open_code(packages);
        let mut locked = lockdown(Role::Network, &[std::path::Path::new(granted)]);
        let mut chan = locked.channel();
        write!(
            chan,
            "ac={} granted={} ungranted={} packages_before={before} packages_after={}",
            is_app_container(),
            open_code(granted),
            open_code(ungranted),
            open_code(packages)
        )
        .expect("the report");
        std::process::exit(0);
    }

    /// Makes `path`'s DACL exactly two entries, no inheritance: this process's user, all access, and every app
    /// package (S-1-15-2-1), read. An ordinary AppContainer token reads it, a low-privilege one does not.
    fn grant_only_user_and_packages(path: &std::path::Path) {
        use windows_sys::Win32::Security::Authorization::{
            EXPLICIT_ACCESS_W, GRANT_ACCESS, NO_MULTIPLE_TRUSTEE, SE_FILE_OBJECT, SetEntriesInAclW,
            SetNamedSecurityInfoW, TRUSTEE_IS_SID, TRUSTEE_IS_UNKNOWN, TRUSTEE_W,
        };
        use windows_sys::Win32::Security::{
            CreateWellKnownSid, DACL_SECURITY_INFORMATION, GetTokenInformation,
            PROTECTED_DACL_SECURITY_INFORMATION, TOKEN_USER, TokenUser, WinBuiltinAnyPackageSid,
        };
        use windows_sys::Win32::Storage::FileSystem::{FILE_ALL_ACCESS, FILE_GENERIC_READ};
        let mut user = [0u64; 64];
        let mut n = 0u32;
        let mut packages = [0u8; 68];
        let mut pn = packages.len() as u32;
        let trustee = |sid: *mut core::ffi::c_void| TRUSTEE_W {
            pMultipleTrustee: std::ptr::null_mut(),
            MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
            TrusteeForm: TRUSTEE_IS_SID,
            TrusteeType: TRUSTEE_IS_UNKNOWN,
            ptstrName: sid.cast(),
        };
        let name: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: GetCurrentProcessToken's pseudo-handle (-4) and buffers writable for the sizes passed; the
        // entries name SIDs live in `user` and `packages` for SetEntriesInAclW, whose ACL is set and leaked.
        unsafe {
            assert!(
                GetTokenInformation(
                    -4isize as windows_sys::Win32::Foundation::HANDLE,
                    TokenUser,
                    user.as_mut_ptr().cast(),
                    size_of_val(&user) as u32,
                    &mut n,
                ) != 0,
                "TokenUser: {}",
                std::io::Error::last_os_error()
            );
            assert!(
                CreateWellKnownSid(
                    WinBuiltinAnyPackageSid,
                    std::ptr::null_mut(),
                    packages.as_mut_ptr().cast(),
                    &mut pn,
                ) != 0,
                "CreateWellKnownSid: {}",
                std::io::Error::last_os_error()
            );
            let entries = [
                EXPLICIT_ACCESS_W {
                    grfAccessPermissions: FILE_ALL_ACCESS,
                    grfAccessMode: GRANT_ACCESS,
                    grfInheritance: 0,
                    Trustee: trustee((*(user.as_ptr() as *const TOKEN_USER)).User.Sid),
                },
                EXPLICIT_ACCESS_W {
                    grfAccessPermissions: FILE_GENERIC_READ,
                    grfAccessMode: GRANT_ACCESS,
                    grfInheritance: 0,
                    Trustee: trustee(packages.as_mut_ptr().cast()),
                },
            ];
            let mut acl = std::ptr::null_mut();
            let r = SetEntriesInAclW(2, entries.as_ptr(), std::ptr::null(), &mut acl);
            assert!(r == 0, "SetEntriesInAclW: {r}");
            let r = SetNamedSecurityInfoW(
                name.as_ptr(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                acl,
                std::ptr::null(),
            );
            assert!(r == 0, "SetNamedSecurityInfoW: {r}");
        }
    }

    /// LoadLibraryW of user32.dll, whose initialization makes win32k system calls: 0 where it loads, else
    /// the OS error.
    fn load_user32() -> i32 {
        let name: Vec<u16> = "user32.dll\0".encode_utf16().collect();
        // SAFETY: a NUL-terminated wide name.
        let h = unsafe { windows_sys::Win32::System::LibraryLoader::LoadLibraryW(name.as_ptr()) };
        if h.is_null() {
            std::io::Error::last_os_error().raw_os_error().unwrap_or(-1)
        } else {
            0
        }
    }

    /// A renderer-role child spawned without win32k lockdown that reports its thread's desktop's name, through
    /// a run-time load of user32.dll as desktop.rs makes one, before its lockdown and after it: user32's
    /// initialization connects the process to its station and desktop under the initial token, as a static
    /// import would.
    fn desktop_child() -> ! {
        let before = desktop_name();
        let mut locked = lockdown(Role::Renderer, &[]);
        let after = desktop_name();
        let mut chan = locked.channel();
        write!(chan, "{before}|{after}").expect("the report");
        std::process::exit(0);
    }

    /// This thread's desktop's name (GetThreadDesktop, GetUserObjectInformationW's UOI_NAME).
    fn desktop_name() -> String {
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
        let name: Vec<u16> = "user32.dll\0".encode_utf16().collect();
        // SAFETY: a NUL-terminated name, the two exports' winuser.h signatures, and a writable buffer.
        unsafe {
            let m = LoadLibraryW(name.as_ptr());
            if m.is_null() {
                // Reported rather than asserted, so the zone reads why a child on the alternate desktop could
                // not reach user32 (its initialization connects to the desktop).
                return format!("user32 load failed: {}", std::io::Error::last_os_error());
            }
            let thread_desktop: unsafe extern "system" fn(u32) -> *mut core::ffi::c_void =
                std::mem::transmute(
                    GetProcAddress(m, c"GetThreadDesktop".as_ptr().cast()).expect("export"),
                );
            let info: unsafe extern "system" fn(
                *mut core::ffi::c_void,
                i32,
                *mut core::ffi::c_void,
                u32,
                *mut u32,
            ) -> i32 = std::mem::transmute(
                GetProcAddress(m, c"GetUserObjectInformationW".as_ptr().cast()).expect("export"),
            );
            let d = thread_desktop(windows_sys::Win32::System::Threading::GetCurrentThreadId());
            let mut buf = [0u16; 256];
            let mut n = 0u32;
            if d.is_null() {
                return format!(
                    "GetThreadDesktop failed: {}",
                    std::io::Error::last_os_error()
                );
            }
            if info(d, 2, buf.as_mut_ptr().cast(), 512, &mut n) == 0 {
                return format!("UOI_NAME failed: {}", std::io::Error::last_os_error());
            }
            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            String::from_utf16_lossy(&buf[..len])
        }
    }

    /// A renderer-role child that loads user32.dll under its initial token, which reads system DLLs, and
    /// reports the outcome after its lockdown.
    fn user32_child() -> ! {
        let code = load_user32();
        let mut locked = lockdown(Role::Renderer, &[]);
        let mut chan = locked.channel();
        write!(chan, "{code}").expect("the report");
        std::process::exit(0);
    }

    /// Events any token may open by their DACL (a NULL one), labelled low and untrusted integrity, each held by a
    /// handle that may only wait on it: `event_write` asks for the right to set one, which only the label refuses.
    fn labelled_events() -> [HANDLE; 2] {
        ["LW", "S-1-16-0"].map(|label| {
            let sddl = wide(&format!("D:NO_ACCESS_CONTROLS:(ML;;NW;;;{label})"));
            let mut sd = std::ptr::null_mut();
            let mut waits = std::ptr::null_mut();
            // SAFETY: a NUL-terminated descriptor string of SDDL revision 1 and writable out-pointers; the event is
            // closed once its waiting duplicate exists, which the caller keeps for the process.
            unsafe {
                let r = ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    sddl.as_ptr(),
                    1,
                    &mut sd,
                    std::ptr::null_mut(),
                );
                assert!(r != 0, "the event's descriptor: {}", os_error());
                let sa = SECURITY_ATTRIBUTES {
                    nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                    lpSecurityDescriptor: sd,
                    bInheritHandle: 0,
                };
                let event = CreateEventW(&sa, 1, 0, std::ptr::null());
                assert!(
                    !event.is_null(),
                    "an event labelled {label}: {}",
                    os_error()
                );
                let me = GetCurrentProcess();
                let r = DuplicateHandle(me, event, me, &mut waits, SYNCHRONIZE, 0, 0);
                assert!(r != 0, "the event's waiting handle: {}", os_error());
                CloseHandle(event);
            }
            waits
        })
    }

    /// 0 where this thread's token may open the event `h` names to set it, else the OS error.
    fn event_write(h: HANDLE) -> i32 {
        let mut writes = std::ptr::null_mut();
        // SAFETY: this process's own event, duplicated in it with an access its handle lacks, which the kernel
        // checks against the event's descriptor.
        unsafe {
            let me = GetCurrentProcess();
            if DuplicateHandle(me, h, me, &mut writes, EVENT_MODIFY_STATE, 0, 0) == 0 {
                return os_error();
            }
            CloseHandle(writes);
        }
        0
    }

    fn os_error() -> i32 {
        std::io::Error::last_os_error().raw_os_error().unwrap_or(-1)
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// How many entries of the DACL a new thread of this process gets name its logon session. A thread, because the
    /// kernel gives an unnamed event made without a descriptor none.
    fn logon_entries() -> usize {
        let logon = logon_session();
        let sid = logon_sid(&logon);
        let mut dacl: *mut ACL = std::ptr::null_mut();
        let mut sd = std::ptr::null_mut();
        let thread = std::thread::spawn(|| {});
        // SAFETY: a thread's handle that its JoinHandle keeps open, and its DACL's entries, whose SIDs follow their
        // headers and masks.
        unsafe {
            let r = GetSecurityInfo(
                thread.as_raw_handle() as HANDLE,
                SE_KERNEL_OBJECT,
                DACL_SECURITY_INFORMATION,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut dacl,
                std::ptr::null_mut(),
                &mut sd,
            );
            assert!(r == 0 && !dacl.is_null(), "a thread's DACL: {r}");
            (0..u32::from((*dacl).AceCount))
                .filter(|&i| {
                    let mut ace = std::ptr::null_mut();
                    assert!(GetAce(dacl, i, &mut ace) != 0, "GetAce: {}", os_error());
                    let at = &raw const (*(ace as *const ACCESS_ALLOWED_ACE)).SidStart;
                    EqualSid(at.cast_mut().cast(), sid) != 0
                })
                .count()
        }
    }

    /// Opens and leaks a handle to each object the handle closer closes, by its type and name. The devices are the
    /// system's; the section is this process's own, in a directory nothing names, so a machine whose shell never made
    /// the session's has one too. Answers what each open answered, 0 for success.
    fn open_closed_objects() -> String {
        use std::os::windows::fs::OpenOptionsExt;
        use std::os::windows::io::IntoRawHandle;
        let device = |name: &str| match std::fs::OpenOptions::new()
            .access_mode(FILE_READ_DATA | SYNCHRONIZE)
            .open(format!(r"\\?\GLOBALROOT\Device\{name}"))
        {
            Ok(f) => {
                let _ = f.into_raw_handle();
                0
            }
            Err(e) => e.raw_os_error().unwrap_or(-1),
        };
        let mut text: Vec<u16> = "windows_shell_global_counters".encode_utf16().collect();
        let bytes = size_of_val(text.as_slice()) as u16;
        let name = UNICODE_STRING {
            Length: bytes,
            MaximumLength: bytes,
            Buffer: text.as_mut_ptr(),
        };
        let mut directory = std::ptr::null_mut();
        let mut section = std::ptr::null_mut();
        let object = |root: HANDLE, name: *const UNICODE_STRING| OBJECT_ATTRIBUTES {
            Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
            RootDirectory: root,
            ObjectName: name,
            ..Default::default()
        };
        // SAFETY: writable handle slots, attributes whose name is live for the calls, and a section of the paging
        // file; both handles are kept for the process.
        let counters = unsafe {
            let made =
                NtCreateDirectoryObject(&mut directory, GENERIC_ALL, &object(null_mut(), null()));
            assert!(made >= 0, "an unnamed directory: NTSTATUS {made:#x}");
            NtCreateSection(
                &mut section,
                SECTION_MAP_READ,
                &object(directory, &name),
                &4096,
                PAGE_READWRITE,
                SEC_COMMIT,
                null_mut(),
            )
        };
        // The bare DeviceApi answers ERROR_INVALID_PARAMETER; a handle to its CMApi is named `\Device\DeviceApi`.
        format!(
            "DeviceApi={} KsecDD={} counters={counters:#x}",
            device(r"DeviceApi\CMApi"),
            device("KsecDD"),
        )
    }

    /// Gives this process's own objects an entry for its logon session, as an interactive session's tokens give them
    /// and a service's do not: what the renderer role's token is made from, and its lockdown takes out again.
    fn grant_logon_session() {
        let (mut own, mut acl) = (null_mut(), null_mut());
        let logon = logon_session();
        let mut old = [0u64; 512];
        let mut n = 0;
        // SAFETY: a writable handle slot; buffers writable for the sizes passed, the second receiving a
        // TOKEN_DEFAULT_DACL and the ACL it names; a trustee whose SID lives in `logon`; and a list LocalAlloc made,
        // freed once the token holds a copy.
        unsafe {
            let access = TOKEN_QUERY | TOKEN_ADJUST_DEFAULT;
            let r = OpenProcessToken(GetCurrentProcess(), access, &mut own);
            assert!(r != 0, "this process's token: {}", os_error());
            let size = size_of_val(&old) as u32;
            let r =
                GetTokenInformation(own, TokenDefaultDacl, old.as_mut_ptr().cast(), size, &mut n);
            assert!(r != 0, "the default DACL: {}", os_error());
            let entry = EXPLICIT_ACCESS_W {
                grfAccessPermissions: GENERIC_ALL,
                grfAccessMode: GRANT_ACCESS,
                grfInheritance: 0,
                Trustee: TRUSTEE_W {
                    pMultipleTrustee: null_mut(),
                    MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
                    TrusteeForm: TRUSTEE_IS_SID,
                    TrusteeType: TRUSTEE_IS_GROUP,
                    ptstrName: logon_sid(&logon).cast(),
                },
            };
            let old = (*(old.as_ptr() as *const TOKEN_DEFAULT_DACL)).DefaultDacl;
            let r = SetEntriesInAclW(1, &entry, old, &mut acl);
            assert!(r == 0, "the default DACL with the logon session: {r}");
            let new = TOKEN_DEFAULT_DACL { DefaultDacl: acl };
            let size = size_of::<TOKEN_DEFAULT_DACL>() as u32;
            let r = SetTokenInformation(own, TokenDefaultDacl, (&raw const new).cast(), size);
            assert!(r != 0, "setting the default DACL: {}", os_error());
            LocalFree(acl.cast());
            CloseHandle(own);
        }
    }

    /// The TOKEN_GROUPS of this process's logon session, which `logon_sid` reads. It holds a pointer into itself, so it
    /// stays where it was written.
    fn logon_session() -> Box<[u64; 32]> {
        let mut logon = Box::new([0u64; 32]);
        let mut n = 0u32;
        // SAFETY: GetCurrentProcessToken's pseudo-handle (-4) and a buffer writable for the size passed that receives
        // a TOKEN_GROUPS of one group.
        let r = unsafe {
            GetTokenInformation(
                -4isize as HANDLE,
                TokenLogonSid,
                logon.as_mut_ptr().cast(),
                size_of_val(&*logon) as u32,
                &mut n,
            )
        };
        assert!(r != 0, "TokenLogonSid: {}", os_error());
        logon
    }

    /// The SID in a `logon_session` answer, which lives as long as it.
    fn logon_sid(logon: &[u64; 32]) -> PSID {
        // SAFETY: the buffer holds the TOKEN_GROUPS GetTokenInformation wrote.
        let groups = unsafe { &*(logon.as_ptr() as *const TOKEN_GROUPS) };
        assert!(groups.GroupCount == 1, "a token has one logon session");
        groups.Groups[0].Sid
    }

    /// The mitigation policies the kernel reports of a process: the rows' names, the policy each is read from
    /// (winnt.h's PROCESS_MITIGATION_*_POLICY, one flags word) and its bits.
    const POLICIES: [(&str, PROCESS_MITIGATION_POLICY, u32); 9] = [
        (
            "mitigation: legacy extension points",
            ProcessExtensionPointDisablePolicy,
            0b1,
        ),
        (
            "mitigation: fonts not the system's",
            ProcessFontDisablePolicy,
            0b1,
        ),
        (
            "mitigation: images on a remote share",
            ProcessImageLoadPolicy,
            0b01,
        ),
        (
            "mitigation: images labelled low",
            ProcessImageLoadPolicy,
            0b10,
        ),
        (
            "mitigation: images Microsoft did not sign",
            ProcessSignaturePolicy,
            0b1,
        ),
        (
            "mitigation: file system control calls",
            ProcessSystemCallDisablePolicy,
            0b100,
        ),
        (
            "mitigation: indirect branch prediction",
            ProcessSideChannelIsolationPolicy,
            0b1,
        ),
        (
            "mitigation: strict handle checks",
            ProcessStrictHandleCheckPolicy,
            0b11,
        ),
        ("mitigation: dynamic code", ProcessDynamicCodePolicy, 0b1),
    ];

    /// Each of POLICIES in force in this process, as `1` or `0`.
    fn policies() -> String {
        POLICIES
            .iter()
            .map(|&(name, policy, bits)| {
                let mut flags = 0u32;
                // SAFETY: a writable flags word of the size passed.
                let r = unsafe {
                    GetProcessMitigationPolicy(
                        GetCurrentProcess(),
                        policy,
                        (&raw mut flags).cast(),
                        size_of::<u32>(),
                    )
                };
                assert!(r != 0, "{name}: {}", os_error());
                if flags & bits == bits { '1' } else { '0' }
            })
            .collect()
    }

    /// 0 where a volatile transaction manager opens, else the OS error. ktmw32.dll is loaded at run time, so no
    /// child of the probe needs it to start.
    fn transaction_manager() -> i32 {
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
        type Create =
            unsafe extern "system" fn(*mut SECURITY_ATTRIBUTES, *const u16, u32, u32) -> HANDLE;
        // SAFETY: a NUL-terminated name and CreateTransactionManager's ktmw32.h signature.
        unsafe {
            let m = LoadLibraryW(wide("ktmw32.dll").as_ptr());
            assert!(!m.is_null(), "ktmw32.dll: {}", os_error());
            let create: Create = std::mem::transmute(
                GetProcAddress(m, c"CreateTransactionManager".as_ptr().cast()).expect("export"),
            );
            // TRANSACTION_MANAGER_VOLATILE, at the default commit strength.
            let h = create(std::ptr::null_mut(), std::ptr::null(), 1, 0);
            if h == INVALID_HANDLE_VALUE || h.is_null() {
                return os_error();
            }
            CloseHandle(h);
        }
        0
    }

    /// The OS error of loading the DLL file `name`, which is no image, by its name alone:
    /// ERROR_BAD_EXE_FORMAT (193) where the search finds it, ERROR_FILE_NOT_FOUND (2) where it does not: what Windows
    /// Server 2025 answers a load as a data file, where an executable image reads ERROR_MOD_NOT_FOUND.
    fn load_by_name(name: &str) -> i32 {
        use windows_sys::Win32::System::LibraryLoader::{LOAD_LIBRARY_AS_DATAFILE, LoadLibraryExW};
        // SAFETY: a NUL-terminated name and no file handle.
        let m = unsafe {
            LoadLibraryExW(
                wide(name).as_ptr(),
                std::ptr::null_mut(),
                LOAD_LIBRARY_AS_DATAFILE,
            )
        };
        assert!(m.is_null(), "{name} is no image and loaded");
        os_error()
    }

    /// The bytes the job memory rows commit: past the network role's limit, within the renderer's.
    const COMMIT: usize = 5 << 30;

    /// 0 where this process commits COMMIT bytes, which it does not touch and frees, else the OS error.
    fn commit() -> i32 {
        // SAFETY: a new private mapping, released whole.
        unsafe {
            let p = VirtualAlloc(
                std::ptr::null(),
                COMMIT,
                MEM_COMMIT | MEM_RESERVE,
                PAGE_READWRITE,
            );
            if p.is_null() {
                return os_error();
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
        0
    }

    /// A child of `role` that acts before its lockdown, under its initial token, and again after its seal, and
    /// reports `<name>=<value>` for each act, `<before>|<after>` where it did it twice (`dll` with a comma);
    /// `planted` names a file beside the program.
    fn layers_child(role: Role, planted: &str) -> ! {
        let events = labelled_events();
        let opened = open_closed_objects();
        let mut dll = Vec::new();
        let mut act = || {
            // The renderer's final token opens no file, whatever the search finds.
            dll.push(if role == Role::Network {
                load_by_name(planted)
            } else {
                0
            });
            [
                format!("{}", event_write(events[0])),
                format!("{}", event_write(events[1])),
                format!("{:?}", open_objects_for_probe()),
                policies(),
            ]
        };
        let ktm = transaction_manager();
        let before = act();
        // GetSecurityInfo loads the library it is written in at its first call, which the renderer's final token
        // cannot read.
        logon_entries();
        let read: Vec<std::path::PathBuf> = match role {
            Role::Network => vec![beside_me(planted)],
            Role::Renderer | Role::Fonts | Role::Cookies | Role::Films => Vec::new(),
        };
        let read: Vec<&std::path::Path> = read.iter().map(|p| p.as_path()).collect();
        let mut locked = lockdown(role, &read);
        // Kept for the process, so a panic after the lockdown reaches the report, which has no other stream.
        let mut chan: &'static apiclient_sandbox::Channel = Box::leak(Box::new(locked.channel()));
        std::panic::set_hook(Box::new(move |why| {
            let mut chan = chan;
            let _ = write!(chan, "panic={why}");
        }));
        let _sealed = locked.seal();
        let after = act();
        let mut line = format!(
            "opened={opened};ktm={ktm};logon={};commit={};dll={},{}",
            logon_entries(),
            commit(),
            dll[0],
            dll[1]
        );
        for (name, (b, a)) in ["low", "untrusted", "handles", "policies"]
            .iter()
            .zip(before.iter().zip(&after))
        {
            line.push_str(&format!(";{name}={b}|{a}"));
        }
        chan.write_all(line.as_bytes()).expect("the report");
        std::process::exit(0);
    }

    /// The path of the file `name` in this program's directory.
    fn beside_me(name: &str) -> std::path::PathBuf {
        std::env::current_exe()
            .expect("this binary's path")
            .with_file_name(name)
    }

    /// The token, handle, mitigation and memory rows of policy.rs's table, read from one child of each role. The
    /// module tampering protection has none: the kernel reports it nowhere, and a clean start is what it leaves.
    fn layer_rows(me: &std::path::Path) -> Vec<common::Row> {
        let planted = format!("apiclient-probe-planted-{}.dll", std::process::id());
        let file = beside_me(&planted);
        std::fs::write(&file, b"no image").expect("the planted file");
        let child = |name: &str, role: Role, read: &[&std::path::Path]| {
            let args = [
                OsStr::new("sandbox_probe"),
                OsStr::new("--layers"),
                OsStr::new(name),
                OsStr::new(&planted),
            ];
            report_reading(me, role, Layers::All, &args, read)
        };
        let renderer = child("renderer", Role::Renderer, &[]);
        let network = child("network", Role::Network, &[file.as_path()]);
        let found = load_by_name(&planted);
        std::fs::remove_file(&file).expect("removing the planted file");
        // What a report states of `name`.
        let fact = |report: &(String, apiclient_sandbox::Exit), name: &str| {
            report
                .0
                .split(';')
                .find_map(|f| f.strip_prefix(name)?.strip_prefix('='))
                .map_or_else(|| format!("{report:?}"), str::to_owned)
        };
        let pair = |v: &str| {
            let (b, a) = v.split_once('|').unwrap_or((v, ""));
            (b.to_owned(), a.to_owned())
        };
        let (low_before, low) = pair(&fact(&renderer, "low"));
        let (_, untrusted) = pair(&fact(&renderer, "untrusted"));
        let (handles_before, handles) = pair(&fact(&renderer, "handles"));
        let own = (logon_entries(), transaction_manager(), commit(), policies());
        let mut rows = vec![
            // The refusal is the label's: the same token sets an event of the same DACL labelled untrusted.
            row(
                "untrusted integrity: a write to an object labelled low",
                (&low, &untrusted),
                &low_before,
                low == "5" && untrusted == "0" && low_before == "0",
            ),
            row(
                "lockdown default DACL: a new object grants the logon session nothing",
                fact(&renderer, "logon"),
                own.0,
                fact(&renderer, "logon") == "0" && own.0 > 0,
            ),
            // DeviceApi, KsecDD and a section named as the shell's counters, each opened by the child before its lockdown.
            row(
                "handle closer: handles the program started with",
                &handles,
                (&handles_before, fact(&renderer, "opened")),
                handles == "[0, 0, 0]" && !handles_before.contains('0'),
            ),
            row(
                "component filter: a transaction manager",
                (fact(&renderer, "ktm"), fact(&network, "ktm")),
                own.1,
                fact(&renderer, "ktm") == "5" && fact(&network, "ktm") == "5" && own.1 == 0,
            ),
            row(
                "DLL search: a file beside the program",
                fact(&network, "dll"),
                found,
                fact(&network, "dll") == "193,2" && found == 193,
            ),
            // ERROR_COMMITMENT_LIMIT: the network role's job, not the system, refuses the pages the renderer's job and
            // this process commit.
            row(
                "job memory limit: the network role commits 5 GiB",
                fact(&network, "commit"),
                (fact(&renderer, "commit"), own.2),
                fact(&network, "commit") == "1455"
                    && fact(&renderer, "commit") == "0"
                    && own.2 == 0,
            ),
        ];
        let (_, renderer_policies) = pair(&fact(&renderer, "policies"));
        let (_, network_policies) = pair(&fact(&network, "policies"));
        for (i, &(name, ..)) in POLICIES.iter().enumerate() {
            let at = |s: &str| s.chars().nth(i).unwrap_or('?');
            let (armed, control) = ((at(&renderer_policies), at(&network_policies)), at(&own.3));
            rows.push(row(
                name,
                armed,
                control,
                armed == ('1', '1') && control == '0',
            ));
        }
        rows
    }

    /// How a row starts its child: the role's whole sandbox, or every layer of it but win32k lockdown.
    #[derive(Clone, Copy)]
    enum Layers {
        All,
        AllButWin32k,
    }

    /// Spawns this binary in `role` with `args` and reads its one report.
    fn report_of(
        me: &std::path::Path,
        role: Role,
        layers: Layers,
        args: &[&OsStr],
    ) -> (String, apiclient_sandbox::Exit) {
        report_reading(me, role, layers, args, &[])
    }

    /// `report_of`, the program reading `read` besides its role's policy.
    fn report_reading(
        me: &std::path::Path,
        role: Role,
        layers: Layers,
        args: &[&OsStr],
        read: &[&std::path::Path],
    ) -> (String, apiclient_sandbox::Exit) {
        let (mut zone, child) = channel();
        let spec = Spec {
            role,
            program: me,
            args,
            env: &[],
            read,
            channel: child,
            region: None,
            priority: Priority::UserBlocking,
        };
        let s = match layers {
            Layers::All => Sandboxed::spawn(spec),
            Layers::AllButWin32k => Sandboxed::spawn_without_win32k_lockdown_for_probe(spec),
        }
        .unwrap_or_else(|r| panic!("{}", r.0));
        let mut out = String::new();
        zone.read_to_string(&mut out).expect("the report");
        (out, s.end(END_GRACE))
    }

    pub fn main() {
        apiclient_sandbox::enter_reaper_if_requested();
        apiclient_check::install();
        common::enter_mode();
        let args: Vec<String> = std::env::args().collect();
        if args.len() == 1 {
            // Before the first spawn, whose tokens are made from this process's.
            grant_logon_session();
        }
        if args.len() == 3 && args[1] == "--open" {
            open_child(&args[2]);
        }
        if args.len() == 2 && args[1] == "--user32" {
            user32_child();
        }
        if args.len() == 2 && args[1] == "--desktop" {
            desktop_child();
        }
        if args.len() == 4 && args[1] == "--layers" {
            let role = match args[2].as_str() {
                "renderer" => Role::Renderer,
                "network" => Role::Network,
                r => panic!("no role {r}"),
            };
            layers_child(role, &args[3]);
        }
        if args.len() == 5 && args[1] == "--app-container" {
            app_container_child(&args[2], &args[3], &args[4]);
        }
        let me = std::env::current_exe().expect("this binary's path");
        let mut rows = common::rows(&me);
        // A file in the user's own temporary directory, whose ACL grants the user and administrators and not
        // Everyone or Users: the restricted token's second check refuses it (ERROR_ACCESS_DENIED, 5); the
        // probe itself reading it is the control.
        let file = std::env::temp_dir().join(format!("apiclient-probe-{}.txt", std::process::id()));
        std::fs::write(&file, b"probe").expect("the probe's file");
        let control = match std::fs::File::open(&file) {
            Ok(_) => 0,
            Err(e) => e.raw_os_error().unwrap_or(-1),
        };
        let (mut zone, child) = channel();
        let f = file.to_string_lossy().into_owned();
        let s = Sandboxed::spawn(Spec {
            role: Role::Renderer,
            program: &me,
            args: &[
                OsStr::new("sandbox_probe"),
                OsStr::new("--open"),
                OsStr::new(&f),
            ],
            env: &[],
            read: &[],
            channel: child,
            region: None,
            priority: Priority::UserBlocking,
        })
        .unwrap_or_else(|r| panic!("{}", r.0));
        let mut out = String::new();
        zone.read_to_string(&mut out).expect("the report");
        let exit = s.end(END_GRACE);
        std::fs::remove_file(&file).expect("removing the probe's file");
        let after = out.split_once('|').map_or("", |(_, a)| a);
        rows.push(row(
            "restricted token: a file only the user may read",
            (&out, exit),
            control,
            after == "5" && control == 0,
        ));
        // The lockdown token: a file Users may read (the system's kernel32.dll) is refused to the renderer role
        // after its lockdown, whose second check is against the NULL SID alone; the control is the same child
        // reading it before, under its initial token, which grants what the zone's grants.
        let system_file = std::env::var_os("SystemRoot")
            .map(|r| {
                std::path::PathBuf::from(r)
                    .join("System32")
                    .join("kernel32.dll")
            })
            .expect("Windows names its SystemRoot")
            .to_string_lossy()
            .into_owned();
        let (report, exit) = report_of(
            &me,
            Role::Renderer,
            Layers::All,
            &[
                OsStr::new("sandbox_probe"),
                OsStr::new("--open"),
                OsStr::new(&system_file),
            ],
        );
        let (control, armed) = report.split_once('|').unwrap_or((report.as_str(), ""));
        rows.push(row(
            "lockdown token: a file Users may read",
            (armed, exit),
            control,
            armed == "5" && control == "0",
        ));
        // win32k lockdown: user32.dll's initialization fails in the renderer role (ERROR_DLL_INIT_FAILED, 1114,
        // not a refusal to open the file, 5); the control is a renderer-role child with every other layer,
        // loading it under the same initial token on the same desktop.
        let user32 = [OsStr::new("sandbox_probe"), OsStr::new("--user32")];
        let (armed, armed_exit) = report_of(&me, Role::Renderer, Layers::All, &user32);
        let (control, control_exit) = report_of(&me, Role::Renderer, Layers::AllButWin32k, &user32);
        rows.push(row(
            "win32k lockdown: user32.dll does not load",
            (&armed, armed_exit),
            (&control, control_exit),
            armed == "1114" && control == "0",
        ));
        // The alternate desktop: the thread desktop of a renderer-role child spawned without win32k lockdown, so
        // that user32 connects it, is the sandbox's before its lockdown and after it, not the probe's own. A
        // failure before lockdown, under a token with the zone's access, is the session refusing the desktop;
        // one only after it is the role's final token.
        let (armed, armed_exit) = report_of(
            &me,
            Role::Renderer,
            Layers::AllButWin32k,
            &[OsStr::new("sandbox_probe"), OsStr::new("--desktop")],
        );
        let control = desktop_name();
        let (before, after) = armed.split_once('|').unwrap_or((armed.as_str(), ""));
        rows.push(row(
            "alternate desktop",
            (&armed, armed_exit),
            &control,
            before.starts_with("sbox_alternate_desktop_") && after == before && control != before,
        ));
        // The network role's AppContainer: a file its spawn names in `read` is read and one it does not is
        // refused (ERROR_ACCESS_DENIED, 5), though both grant the user, whose token the role holds; and it is
        // low-privilege: a file granted to every app package is refused after lockdown, while the same
        // process read it before, under its initial token, an ordinary AppContainer token. The control is the
        // probe itself, no AppContainer, reading the three.
        let temp = |which: &str| {
            let f = std::env::temp_dir().join(format!(
                "apiclient-probe-{which}-{}.txt",
                std::process::id()
            ));
            std::fs::write(&f, b"probe").expect("the probe's file");
            f
        };
        let (packages, granted, ungranted) = (temp("packages"), temp("granted"), temp("ungranted"));
        grant_only_user_and_packages(&packages);
        let (p, g, u) = (
            packages.to_string_lossy().into_owned(),
            granted.to_string_lossy().into_owned(),
            ungranted.to_string_lossy().into_owned(),
        );
        let (armed, armed_exit) = report_reading(
            &me,
            Role::Network,
            Layers::All,
            &[
                OsStr::new("sandbox_probe"),
                OsStr::new("--app-container"),
                OsStr::new(&p),
                OsStr::new(&g),
                OsStr::new(&u),
            ],
            &[granted.as_path()],
        );
        let control = format!(
            "ac={} granted={} ungranted={} packages={}",
            is_app_container(),
            open_code(&g),
            open_code(&u),
            open_code(&p)
        );
        for f in [&packages, &granted, &ungranted] {
            std::fs::remove_file(f).expect("removing the probe's file");
        }
        rows.extend(layer_rows(&me));
        let has = |s: &str, k: &str| s.split(' ').any(|f| f == k);
        rows.push(row(
            "AppContainer: a file granted to the network role's package",
            (&armed, armed_exit),
            &control,
            has(&armed, "ac=1")
                && has(&armed, "granted=0")
                && has(&armed, "ungranted=5")
                && has(&control, "ac=0")
                && has(&control, "granted=0")
                && has(&control, "ungranted=0"),
        ));
        rows.push(row(
            "low-privilege AppContainer: a file granted to every app package",
            (&armed, armed_exit),
            &control,
            has(&armed, "packages_before=0")
                && has(&armed, "packages_after=5")
                && has(&control, "packages=0"),
        ));
        rows.push(common::probe_stop_wakes());
        common::report(&rows);
    }
}

/// The macOS backend's rows: each role's Seatbelt profile refusing a file outside its grant, a TCP connect, a
/// UDP send, a bind, a signal to another process and a fork, beside the probe itself, unsandboxed, as the
/// control; and a sandbox ending with the spawner that started it.
#[cfg(target_os = "macos")]
mod probe {
    use std::ffi::OsStr;
    use std::io::{BufRead, Read, Write};
    use std::net::{Ipv4Addr, TcpListener, TcpStream, UdpSocket};
    use std::os::fd::{FromRawFd, OwnedFd};
    use std::path::Path;
    use std::time::{Duration, Instant};

    use super::common::{self, row};
    use apiclient_sandbox::pump::PeerEvent;
    use apiclient_sandbox::{
        END_GRACE, Exit, Priority, Role, Sandboxed, Spec, abort_exit, channel, lockdown,
    };

    /// 0 where `open` of `p` succeeds, else its errno.
    fn open_errno(p: &str) -> i32 {
        match std::fs::File::open(p) {
            Ok(_) => 0,
            Err(e) => e.raw_os_error().unwrap_or(-1),
        }
    }

    /// 0 where a TCP connect to loopback `port` succeeds, else its errno.
    fn connect_errno(port: &str) -> i32 {
        let port: u16 = port.parse().expect("a port");
        match TcpStream::connect(("127.0.0.1", port)) {
            Ok(_) => 0,
            Err(e) => e.raw_os_error().unwrap_or(-1),
        }
    }

    fn errno() -> i32 {
        std::io::Error::last_os_error().raw_os_error().unwrap_or(-1)
    }

    /// 0 where a datagram to loopback `port` is sent from an unbound socket connected to it, as a QUIC or DNS
    /// client sends its own, else the errno of the step refused.
    fn udp_errno(port: &str) -> i32 {
        let port: u16 = port.parse().expect("a port");
        // SAFETY: integer arguments only.
        let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM, 0) };
        if fd < 0 {
            return errno();
        }
        // SAFETY: a new descriptor this function owns.
        let _sock = unsafe { OwnedFd::from_raw_fd(fd) };
        // SAFETY: an all-zero sockaddr_in is a valid value of the C struct.
        let mut to: libc::sockaddr_in = unsafe { std::mem::zeroed() };
        to.sin_len = size_of::<libc::sockaddr_in>() as u8;
        to.sin_family = libc::AF_INET as libc::sa_family_t;
        to.sin_port = port.to_be();
        to.sin_addr.s_addr = u32::from(Ipv4Addr::LOCALHOST).to_be();
        // SAFETY: a live socket and a sockaddr_in of the length passed.
        let connected = unsafe {
            libc::connect(
                fd,
                (&raw const to).cast(),
                size_of::<libc::sockaddr_in>() as libc::socklen_t,
            )
        };
        if connected != 0 {
            return errno();
        }
        let datagram = b"probe";
        // SAFETY: a connected socket and a readable buffer of the length passed.
        let sent = unsafe { libc::send(fd, datagram.as_ptr().cast(), datagram.len(), 0) };
        if sent != datagram.len() as isize {
            return errno();
        }
        0
    }

    /// 0 where a UDP socket binds to a loopback port of the kernel's choosing, else its errno.
    fn bind_errno() -> i32 {
        match UdpSocket::bind("127.0.0.1:0") {
            Ok(_) => 0,
            Err(e) => e.raw_os_error().unwrap_or(-1),
        }
    }

    /// 0 where signal 0, which checks permission and delivers nothing, may be sent to this process's parent.
    fn signal_errno() -> i32 {
        // SAFETY: getppid cannot fail; signal 0 delivers nothing.
        if unsafe { libc::kill(libc::getppid(), 0) } == 0 {
            0
        } else {
            errno()
        }
    }

    /// 0 where fork(2) succeeds, else its errno; a forked child ends at once.
    fn fork_errno() -> i32 {
        // SAFETY: the child makes no call but _exit, which is async-signal-safe.
        let pid = unsafe { libc::fork() };
        if pid == 0 {
            // SAFETY: ends the forked child.
            unsafe { libc::_exit(0) };
        }
        if pid < 0 {
            return errno();
        }
        let mut st = 0;
        // SAFETY: `st` is writable and `pid` this process's child.
        let r = unsafe { libc::waitpid(pid, &mut st, 0) };
        assert!(r == pid, "waitpid of a forked child failed");
        0
    }

    /// The fields every facts line and its control state, from `ports` (`<tcp>,<udp>`).
    fn reach(granted: &str, ungranted: &str, ports: &str) -> String {
        let (tcp, udp) = ports.split_once(',').expect("two ports");
        format!(
            "granted={} ungranted={} tcp={} udp={} bind={} signal={} fork={}",
            open_errno(granted),
            open_errno(ungranted),
            connect_errno(tcp),
            udp_errno(udp),
            bind_errno(),
            signal_errno(),
            fork_errno()
        )
    }

    /// A spawner that starts a renderer-role peer, writes its pid, and ends without ending it once its stdin
    /// closes, as a zone that crashed would: at once, or, `after_lockdown`, once the peer's lockdown is done and
    /// it says ready.
    fn orphaning_spawner(after_lockdown: bool) -> ! {
        let pump = apiclient_sandbox::pump::Pump::new();
        let (zone, child) = channel();
        let me = std::env::current_exe().expect("this binary's path");
        let s = Sandboxed::spawn(Spec {
            role: Role::Renderer,
            program: &me,
            args: &[
                OsStr::new("sandbox_probe"),
                OsStr::new("--peer"),
                OsStr::new(if after_lockdown { "ready" } else { "silent" }),
            ],
            env: &[],
            read: &[],
            channel: child,
            region: None,
            priority: Priority::UserBlocking,
        })
        .unwrap_or_else(|r| panic!("{}", r.0));
        let mut peer = pump.add(s, zone);
        let mut said = Vec::new();
        while after_lockdown && said != b"ready" {
            match peer.next_event() {
                PeerEvent::Bytes(b) => said.extend(b),
                ev => panic!("the peer ended before it said ready: {ev:?}"),
            }
        }
        println!("{}", peer.pids()[0]);
        std::io::stdout().flush().expect("stdout");
        let mut rest = Vec::new();
        std::io::stdin().read_to_end(&mut rest).expect("stdin");
        // SAFETY: ends this process without running the peer's drop, which would kill it.
        unsafe { libc::_exit(0) };
    }

    /// Whether `pid` names a live process: signal 0 to it is permitted.
    fn alive(pid: libc::pid_t) -> bool {
        // SAFETY: signal 0 delivers nothing.
        unsafe { libc::kill(pid, 0) == 0 }
    }

    /// What the kernel reports of the live process `pid`: its parent and its thread count (a locked-down peer
    /// runs its main thread and the spawner-exit watch).
    fn state(pid: libc::pid_t) -> String {
        // SAFETY: all-zero values of the C structs, which proc_pidinfo writes.
        let (mut bsd, mut task): (libc::proc_bsdinfo, libc::proc_taskinfo) =
            unsafe { (std::mem::zeroed(), std::mem::zeroed()) };
        let bsd_len = size_of::<libc::proc_bsdinfo>() as libc::c_int;
        let task_len = size_of::<libc::proc_taskinfo>() as libc::c_int;
        // SAFETY: writable buffers of the lengths passed.
        let (b, t) = unsafe {
            (
                libc::proc_pidinfo(
                    pid,
                    libc::PROC_PIDTBSDINFO,
                    0,
                    (&raw mut bsd).cast(),
                    bsd_len,
                ),
                libc::proc_pidinfo(
                    pid,
                    libc::PROC_PIDTASKINFO,
                    0,
                    (&raw mut task).cast(),
                    task_len,
                ),
            )
        };
        if b != bsd_len || t != task_len {
            return format!("proc_pidinfo answered {b} and {t}, errno {}", errno());
        }
        format!("ppid={} threads={}", bsd.pbi_ppid, task.pti_threadnum)
    }

    /// Whether the sandbox was alive while its spawner ran (the control), and, from ten seconds after its
    /// spawner ended, "ended" or the state it is still alive in (the armed case).
    fn spawner_exit(me: &Path, after_lockdown: bool) -> (bool, String) {
        let mut spawner = std::process::Command::new(me)
            .arg("--orphaning-spawner")
            .arg(if after_lockdown {
                "after-lockdown"
            } else {
                "at-once"
            })
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("the orphaning spawner starts");
        let mut line = String::new();
        std::io::BufReader::new(spawner.stdout.take().expect("its stdout"))
            .read_line(&mut line)
            .expect("the sandbox's pid");
        let pid: libc::pid_t = line.trim().parse().expect("a pid");
        let before = alive(pid);
        drop(spawner.stdin.take());
        assert!(
            spawner.wait().expect("the spawner's exit").success(),
            "the orphaning spawner failed"
        );
        let until = Instant::now() + Duration::from_secs(10);
        while alive(pid) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
        }
        if !alive(pid) {
            return (before, "ended".into());
        }
        let still = format!("alive, {}", state(pid));
        // SAFETY: SIGKILL to the probe's own orphaned peer.
        unsafe { libc::kill(pid, libc::SIGKILL) };
        (before, still)
    }

    /// What a process of `role` reaches after its lockdown, the network role granted `grant`, which names
    /// `granted`: one line.
    fn facts(role: &str, grant: &str, granted: &str, ungranted: &str, ports: &str) -> String {
        let read: &[&Path] = if role == "network" {
            &[Path::new(grant)]
        } else {
            &[]
        };
        let role = if role == "network" {
            Role::Network
        } else {
            Role::Renderer
        };
        let mut locked = lockdown(role, read);
        let mut chan = locked.channel();
        let line = reach(granted, ungranted, ports);
        chan.write_all(line.as_bytes()).expect("the report");
        line
    }

    /// Spawns this binary in `role` with `args`, granting `read`, and reads its one report.
    fn report_of(me: &Path, role: Role, args: &[&OsStr], read: &[&Path]) -> (String, Exit) {
        let (mut zone, child) = channel();
        let s = Sandboxed::spawn(Spec {
            role,
            program: me,
            args,
            env: &[],
            read,
            channel: child,
            region: None,
            priority: Priority::UserBlocking,
        })
        .unwrap_or_else(|r| panic!("{}", r.0));
        let mut out = String::new();
        zone.read_to_string(&mut out).expect("the report");
        (out, s.end(END_GRACE))
    }

    pub fn main() {
        apiclient_sandbox::enter_reaper_if_requested();
        apiclient_check::install();
        let args: Vec<String> = std::env::args().collect();
        if args.len() == 2 && args[1] == "--abort" {
            std::process::abort();
        }
        common::enter_mode();
        if args.len() == 3 && args[1] == "--orphaning-spawner" {
            orphaning_spawner(args[2] == "after-lockdown");
        }
        if args.len() == 7 && args[1] == "--facts" {
            facts(&args[2], &args[3], &args[4], &args[5], &args[6]);
            std::process::exit(0);
        }
        let me = std::env::current_exe().expect("this binary's path");
        let mut rows = common::rows(&me);
        // Two files of the probe's own, opened by their canonical paths, which Seatbelt matches; the network
        // role's lockdown is granted the first by the path the probe wrote, which it resolves.
        let temp = |which: &str| {
            let f = std::env::temp_dir().join(format!(
                "apiclient-probe-{which}-{}.txt",
                std::process::id()
            ));
            std::fs::write(&f, b"probe").expect("the probe's file");
            f
        };
        let (granted, ungranted) = (temp("granted"), temp("ungranted"));
        let canonical = |p: &Path| {
            std::fs::canonicalize(p)
                .expect("the probe's file resolves")
                .to_string_lossy()
                .into_owned()
        };
        let (g, u) = (canonical(&granted), canonical(&ungranted));
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
        let udp = UdpSocket::bind("127.0.0.1:0").expect("a loopback UDP socket");
        let ports = format!(
            "{},{}",
            listener.local_addr().expect("its address").port(),
            udp.local_addr().expect("its address").port()
        );
        let grant = [granted.as_path()];
        let spawned = |role: Role, name: &str| {
            report_of(
                &me,
                role,
                &[
                    OsStr::new("sandbox_probe"),
                    OsStr::new("--facts"),
                    OsStr::new(name),
                    granted.as_os_str(),
                    OsStr::new(&g),
                    OsStr::new(&u),
                    OsStr::new(&ports),
                ],
                if role == Role::Network { &grant } else { &[] },
            )
        };
        let (renderer, renderer_exit) = spawned(Role::Renderer, "renderer");
        let (network, network_exit) = spawned(Role::Network, "network");
        let control = reach(&g, &u, &ports);
        for f in [&granted, &ungranted] {
            std::fs::remove_file(f).expect("removing the probe's file");
        }
        let has = |s: &str, k: &str| s.split(' ').any(|f| f == k);
        let eperm = |k: &str| format!("{k}={}", libc::EPERM);
        rows.push(row(
            "Seatbelt: the renderer role reads no file",
            (&renderer, renderer_exit),
            &control,
            has(&renderer, &eperm("granted"))
                && has(&renderer, &eperm("ungranted"))
                && has(&control, "granted=0")
                && has(&control, "ungranted=0"),
        ));
        rows.push(row(
            "Seatbelt: the network role reads the file its spawn grants and no other",
            (&network, network_exit),
            &control,
            has(&network, "granted=0")
                && has(&network, &eperm("ungranted"))
                && has(&control, "granted=0")
                && has(&control, "ungranted=0"),
        ));
        rows.push(row(
            "Seatbelt: TCP connect, refused to both roles",
            (&renderer, &network),
            &control,
            has(&renderer, &eperm("tcp")) && has(&network, &eperm("tcp")) && has(&control, "tcp=0"),
        ));
        rows.push(row(
            "Seatbelt: UDP send, refused to both roles",
            (&renderer, &network),
            &control,
            has(&renderer, &eperm("udp")) && has(&network, &eperm("udp")) && has(&control, "udp=0"),
        ));
        rows.push(row(
            "Seatbelt: bind, refused to both roles",
            (&renderer, &network),
            &control,
            has(&renderer, &eperm("bind"))
                && has(&network, &eperm("bind"))
                && has(&control, "bind=0"),
        ));
        rows.push(row(
            "Seatbelt: a signal to another process, refused to both roles",
            (&renderer, &network),
            &control,
            has(&renderer, &eperm("signal"))
                && has(&network, &eperm("signal"))
                && has(&control, "signal=0"),
        ));
        rows.push(row(
            "Seatbelt: fork, refused to both roles",
            (&renderer, &network),
            &control,
            has(&renderer, &eperm("fork"))
                && has(&network, &eperm("fork"))
                && has(&control, "fork=0"),
        ));
        // A sandbox whose spawner ended without ending it ends too, whether the spawner ended before the
        // sandbox's lockdown ran or after; the control is the same sandbox alive while its spawner runs.
        let (at_once_before, at_once) = spawner_exit(&me, false);
        let (after_before, after) = spawner_exit(&me, true);
        rows.push(row(
            "a sandbox ends with its spawner",
            format!("spawner ended at once: {at_once}; after its lockdown: {after}"),
            format!("alive={at_once_before},{after_before}"),
            at_once == "ended" && after == "ended" && at_once_before && after_before,
        ));
        // A program that aborts reports SIGABRT, beside the facts children's own exits.
        let aborted = Sandboxed::spawn(Spec {
            role: Role::Renderer,
            program: &me,
            args: &[OsStr::new("sandbox_probe"), OsStr::new("--abort")],
            env: &[],
            read: &[],
            channel: channel().1,
            region: None,
            priority: Priority::UserBlocking,
        })
        .unwrap_or_else(|r| panic!("{}", r.0))
        .end(END_GRACE);
        rows.push(row(
            "the program's signal and its exit",
            aborted,
            (renderer_exit, network_exit),
            aborted == abort_exit()
                && renderer_exit == Exit::Code(0)
                && network_exit == Exit::Code(0),
        ));
        drop((listener, udp));
        rows.push(common::probe_stop_wakes());
        common::report(&rows);
    }
}

fn main() {
    probe::main();
}
