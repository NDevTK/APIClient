//! A host of its own for a test, with a program in the renderer's place beside it, and the server that its pages come from.

use apiclient_messages::records::Long;
use apiclient_messages::visit::Did;
use apiclient_messages::windows::{Change, Entered, Navigable};
use apiclient_messages::{Bytes, Document, Str, ToHost};
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

const RENDERER: &str = "apiclient-renderer-process";
/// How long anything of one is waited for.
const PATIENCE: Duration = Duration::from_secs(60);

/// Numbers that a seed decides (Steele, Lea and Flood's SplitMix64).
pub struct Chance(pub u64);

impl Chance {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut of = self.0;
        of = (of ^ (of >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        of = (of ^ (of >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        of ^ (of >> 31)
    }

    pub fn below(&mut self, count: usize) -> usize {
        (self.next() % count as u64) as usize
    }

    pub fn one<T: Clone>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())].clone()
    }
}

/// Whether this program is started in the renderer's place.
pub fn is_renderer() -> bool {
    let itself = std::env::current_exe().expect("a program has a path");
    itself.file_stem().is_some_and(|name| name == RENDERER)
}

/// A directory with a host, its network process and this program in the renderer's place, which goes with it.
pub struct Programs(PathBuf);

impl Programs {
    /// The directory of the profile of this name.
    pub fn profile(&self, name: &str) -> PathBuf {
        self.0.join(format!("profile-{name}"))
    }

    /// `beside`: a program of the workspace, which the others stand beside.
    pub fn new(beside: &str) -> Programs {
        let beside = Path::new(beside);
        let itself = std::env::current_exe().expect("a program has a path");
        let name = itself.file_stem().expect("a program has a name");
        let name = format!("{}-{}", name.display(), std::process::id());
        // Where the rules of a system that says which programs make a sandbox name them (host/sandbox/apparmor). A program that was stopped
        // left its own there, and its number may be this one's.
        let own = (0..)
            .map(|of| beside.with_file_name(format!("{name}-{of}")))
            .find(|own| match std::fs::create_dir(own) {
                Err(why) if why.kind() == ErrorKind::AlreadyExists => false,
                made => {
                    made.expect("a directory of its own");
                    true
                }
            });
        let own = own.expect("one of all numbers is free");
        let suffix = std::env::consts::EXE_SUFFIX;
        let named = |name: &str| format!("{name}{suffix}");
        let (host, network) = (named("apiclient-host"), named("apiclient-net-process"));
        for (from, to) in [
            (beside.with_file_name(&host), host),
            (beside.with_file_name(&network), network),
            (itself, named(RENDERER)),
        ] {
            std::fs::copy(&from, own.join(to)).unwrap_or_else(|why| {
                panic!("{} is there with --workspace: {why}", from.display())
            });
        }
        Programs(own)
    }
}

impl Programs {
    /// How many sandboxes for renderers its hosts have, where the system says so in files. Of each its first process counts, since the renderer
    /// itself comes when the machine has time for it.
    pub fn renderers(&self) -> Option<usize> {
        let program = self.0.join(RENDERER);
        let program = program.to_str().expect("a path of ours");
        let of = |entry: std::io::Result<std::fs::DirEntry>| {
            let line = std::fs::read(entry.ok()?.path().join("cmdline")).ok()?;
            let line = String::from_utf8_lossy(&line);
            (line.contains(program) && !line.starts_with(program)).then_some(())
        };
        Some(std::fs::read_dir("/proc").ok()?.filter_map(of).count())
    }
}

impl Drop for Programs {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

/// A request that came to the server.
pub struct Asked {
    pub method: String,
    pub path: String,
    /// Its fields, with their names in lower case.
    pub headers: Vec<(String, String)>,
}

/// What the server sends for one, and whether it closes the connection behind that.
pub struct Sends {
    pub bytes: Vec<u8>,
    pub closes: bool,
}

/// What the test sees of a host.
#[derive(Debug)]
pub enum Seen {
    Asked(String),
    /// A line of its own output.
    Said(String),
    Ended(ExitStatus),
}

pub type Server = Arc<dyn Fn(&Asked) -> Sends + Send + Sync>;

/// Reads the requests of a connection and answers each. None where the connection ends.
fn answer(mut stream: TcpStream, server: &Server, seen: &Sender<Seen>) -> Option<()> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    loop {
        let mut lines = Vec::new();
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).ok()? == 0 {
                return None;
            }
            match line.trim_end() {
                "" => break,
                line => lines.push(line.to_owned()),
            }
        }
        let mut first = lines.first()?.split(' ').map(str::to_owned);
        let (method, path) = (first.next()?, first.next()?);
        let fields = lines[1..].iter().filter_map(|line| line.split_once(':'));
        let field =
            |(name, value): (&str, &str)| (name.to_ascii_lowercase(), value.trim().to_owned());
        let headers: Vec<_> = fields.map(field).collect();
        let length = headers.iter().find(|(name, _)| name == "content-length");
        let length = length.map_or(0, |(_, value)| value.parse().expect("a length"));
        let mut body = vec![0; length];
        reader.read_exact(&mut body).ok()?;
        let asked = Asked {
            method,
            path,
            headers,
        };
        let sends = server(&asked);
        // The page may be gone, and the host's connection with it.
        let _ = stream.write_all(&sends.bytes);
        seen.send(Seen::Asked(asked.path)).ok()?;
        if sends.closes {
            return stream.shutdown(Shutdown::Both).ok();
        }
    }
}

/// Its server on a port of its own.
pub fn serve(server: Server) -> (u16, Sender<Seen>, Receiver<Seen>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("it has an address").port();
    let (seen, sees) = channel();
    let tells = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let (stream, server, seen) =
                (stream.expect("a connection"), server.clone(), tells.clone());
            std::thread::spawn(move || answer(stream, &server, &seen));
        }
    });
    (port, seen, sees)
}

/// What of a host differs from one run to another.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Has {
    /// Each page has a solver beside its visit.
    pub solver: bool,
    /// The person widened the server's origins to all that can be asked of them, so that forced requests leave too. A socket has no
    /// origin that can be.
    pub grants: bool,
    /// It has a window without a screen, whose person moves over it and clicks.
    pub window: bool,
    /// The same, whose person does what the test says: `Host::person`.
    pub by_hand: bool,
}

/// What they do (host/window/src/scripted.rs): in the page, on the rows of the panel beside it, and on what those open.
const PERSON: &str = "resize 1200 800\nwait 300\nmove 200 300\npress\nrelease\nwheel 0 200\nmove 1000 200\npress\nrelease\nwait 200
wheel 0 300\npress\nrelease\nmove 1000 400\nwait 100\npress\nrelease\nkey Tab Tab 9\nkey Enter Enter 13 \\r\n";

/// All that a grant can name (host/zone/src/egress_policy.rs).
const SIGNALS: [(&str, &str); 13] = [
    ("role", "person solving person-send"),
    ("destination", "program subresource value"),
    ("actor", "page tool drive"),
    ("provenance", "observed derived forced"),
    ("doc-reach", "observed derived forced"),
    ("cookies", "yes no"),
    ("header-authority", "none unknown"),
    ("witness", "pinned unpinned"),
    ("bytes", "concrete example"),
    ("url-authority", "present unknown"),
    ("lineage", "unknown"),
    ("reaches", "attacker-site another-party"),
    ("method", "GET HEAD POST PUT PATCH DELETE OPTIONS other"),
];

/// Writes a profile's table of them (host/src/grant_store.rs) for these origins.
fn grant(profile: &Path, origins: [String; 2]) {
    let mut table = "apiclient-egress-grants/1\n".to_owned();
    for origin in &origins {
        for (signal, values) in SIGNALS {
            table.push_str(&format!("{origin}\t{signal}\t{values}\n"));
        }
    }
    let profile = profile.join("Default");
    std::fs::create_dir_all(&profile).expect("a profile of its own");
    std::fs::write(profile.join("Egress Grants"), table).expect("it is our own");
}

pub struct Host {
    child: Child,
    sees: Receiver<Seen>,
    until: Instant,
    hand: Option<ChildStdin>,
    /// The lines that it said, and the paths that its pages asked for. Two that a page asks for one behind the other come in any order, as each
    /// may have a connection of its own.
    pub said: Vec<String>,
    pub asked: Vec<String>,
}

impl Host {
    /// Starts one at a path of the server's, with a profile of this name.
    pub fn start(programs: &Programs, name: &str, server: Server, path: &str, has: Has) -> Host {
        let (port, seen, sees) = serve(server);
        let directory = &programs.0;
        let program = format!("apiclient-host{}", std::env::consts::EXE_SUFFIX);
        let profile = programs.profile(name);
        if has.grants {
            let origins = ["localhost", "far.test"].map(|host| format!("http://{host}:{port}"));
            grant(&profile, origins);
        }
        let mut command = Command::new(directory.join(program));
        command
            .arg("--user-data-dir")
            .arg(&profile)
            .args(["--host-resolver-rules", "MAP * 127.0.0.1"])
            .args(["--seed", &format!("http://localhost:{port}{path}")]);
        if !has.solver {
            command.arg("--disable-solver");
        }
        if has.window {
            let script = directory.join(format!("person-{name}"));
            std::fs::write(&script, PERSON).expect("it is our own");
            command.arg("--scripted-window").arg(script);
        }
        command.stdin(Stdio::null()).stdout(Stdio::null());
        if has.by_hand {
            command.args(["--scripted-window", "-"]);
            command.stdin(Stdio::piped());
        }
        let mut child = command
            .stderr(Stdio::piped())
            .spawn()
            .expect("the host starts");
        let errors = BufReader::new(child.stderr.take().expect("it is piped"));
        std::thread::spawn(move || {
            for line in errors.lines().map_while(Result::ok) {
                if seen.send(Seen::Said(line)).is_err() {
                    return;
                }
            }
        });
        Host {
            hand: child.stdin.take(),
            child,
            sees,
            until: Instant::now() + PATIENCE,
            said: Vec::new(),
            asked: Vec::new(),
        }
    }

    /// The person does this, in the lines of a script.
    pub fn person(&mut self, acts: &str) {
        let hand = self.hand.as_mut().expect("it was started for this");
        // A host that has ended is seen by who waits for what it does.
        let _ = hand.write_all(acts.as_bytes()).and_then(|()| hand.flush());
    }

    /// The next thing that it does, or none where nothing comes for as long as a test may take, or for `rest`.
    pub fn next(&mut self, rest: Duration) -> Option<Seen> {
        let rest = (Instant::now() + rest).min(self.until);
        loop {
            let left = rest.saturating_duration_since(Instant::now());
            match self.sees.recv_timeout(left.min(Duration::from_millis(50))) {
                Ok(Seen::Said(line)) => {
                    self.said.push(line.clone());
                    return Some(Seen::Said(line));
                }
                Ok(seen) => {
                    if let Seen::Asked(path) = &seen {
                        self.asked.push(path.clone());
                    }
                    return Some(seen);
                }
                Err(RecvTimeoutError::Disconnected) => unreachable!("its server has an end"),
                Err(RecvTimeoutError::Timeout) => {}
            }
            if let Some(status) = self.child.try_wait().expect("it is ours") {
                // What it said last may stand in the pipe yet.
                while let Ok(seen) = self.sees.recv_timeout(Duration::from_millis(20)) {
                    if let Seen::Said(line) = seen {
                        self.said.push(line);
                    }
                }
                return Some(Seen::Ended(status));
            }
            if left.is_zero() {
                return None;
            }
        }
    }

    /// Asks it to end, as a person's shell does, and waits for that. Windows has no such asking, so it is ended there.
    pub fn stop(&mut self) -> Result<(), String> {
        if cfg!(unix) {
            let pid = self.child.id().to_string();
            let status = Command::new("kill").args(["-TERM", &pid]).status();
            status.expect("there is kill(1)");
        } else {
            self.child.kill().ok();
        }
        self.until = Instant::now() + PATIENCE;
        while let Some(seen) = self.next(PATIENCE) {
            if let Seen::Ended(status) = seen {
                return self.is_well(status);
            }
        }
        Err(self.states("it does not end".to_owned()))
    }

    /// Why this is no end of a host that no page can end.
    pub fn is_well(&self, status: ExitStatus) -> Result<(), String> {
        let is_well = status.success() || cfg!(windows) && status.code() == Some(1);
        is_well
            .then_some(())
            .ok_or_else(|| self.states(format!("the host ended with {status}")))
    }

    /// The same behind what it said last, but for what it says of each request.
    pub fn states(&self, why: String) -> String {
        let is_of_request = |line: &str| {
            ["@SEND ", "@SOCKET ", "@OBSERVED "]
                .iter()
                .any(|of| line.contains(of))
        };
        let said: Vec<_> = self
            .said
            .iter()
            .map(|line| &line[..])
            .filter(|line| !is_of_request(line))
            .collect();
        let last = said.len().saturating_sub(8);
        format!("{why}\n    {}", said[last..].join("\n    "))
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.child.kill().ok();
        self.child.wait().expect("it is ours");
    }
}

/// Runs each of these on as many threads as `at_once`, and says what failed.
pub fn all<T: Sync>(
    at_once: usize,
    of: &[T],
    runs: impl Fn(&T) -> Result<(), String> + Sync,
) -> Vec<String> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let (to, from) = channel();
    std::thread::scope(|scope| {
        for _ in 0..at_once {
            let (next, runs, to) = (&next, &runs, to.clone());
            scope.spawn(move || {
                while let Some(one) =
                    of.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    if let Err(why) = runs(one) {
                        to.send(why).expect("it is read behind them");
                    }
                }
            });
        }
    });
    drop(to);
    from.into_iter().collect()
}

/// What a renderer says as a frame comes into this document of its page: the window that the frame has.
pub fn enters(document: Document, window: Navigable) -> ToHost {
    let name = Str::new("").expect("it is short");
    let (around, place) = (Navigable::OWN, 0);
    let change = Change::Enters {
        window,
        around,
        place,
        name,
        entered: Entered::Asks,
    };
    let did = Did::Windows { change };
    let bytes = Long::Did { at: 0, did }.bytes().expect("it is short");
    ToHost::Part {
        document,
        bytes: Bytes::new(bytes).expect("it is short"),
        last: true,
    }
}
