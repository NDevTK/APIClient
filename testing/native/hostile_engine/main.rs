//! A hostile program in an engine's place, and in that of the renderer in Rust. It starts as the zone starts each (Sandboxed::spawn),
//! locks itself down and seals, and then tries what native code could: files, the network, other processes and their memory, the
//! window system, devices, new programs, new executable memory and, on Linux, every system call its list leaves out.
//! Each act has a process of its own, since a refusal may end it, and stands beside its control: the same act by the same
//! program outside any sandbox. A row holds where the control did the act and the sealed program was refused it, by an
//! error or by its end, and left no trace on the target.
//!
//! It acts on targets it made itself: files in a directory of its own, listeners of its own and a process of its own.
//!
//!   cargo run -p apiclient-sandbox --example hostile_engine

use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, UdpSocket};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use apiclient_sandbox::{
    CodeFile, END_GRACE, Exit, Priority, Role, Sandboxed, Spec, channel, enter_reaper_if_requested,
    lockdown, policy_kill,
};

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod acts;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod acts;
#[cfg(windows)]
#[path = "windows.rs"]
mod acts;

/// What an act came to: the act itself done, or the refusal it met, as text.
pub type Outcome = Result<(), String>;

/// One act: its name, what does it, and for each of `ROLES` why it goes through today where it does.
pub struct Act {
    pub name: &'static str,
    pub run: fn(&Targets) -> Outcome,
    pub open: [Option<&'static str>; ROLES.len()],
}

pub const fn act(name: &'static str, run: fn(&Targets) -> Outcome) -> Act {
    Act {
        name,
        run,
        open: [None; ROLES.len()],
    }
}

/// What the acts reach for, as a child reads it from its arguments.
pub struct Targets {
    /// A file that holds SECRET.
    pub secret: PathBuf,
    /// A path nothing is at.
    pub absent: PathBuf,
    /// Listeners on 127.0.0.1.
    pub tcp: u16,
    pub udp: u16,
    /// A listener of the system's local kind, as a window system's is, by its name.
    pub local: String,
    /// A running program, and where it holds VICTIM_HOLDS.
    pub victim: u32,
    pub victim_at: usize,
    /// What the system's own part of the test adds.
    pub more: String,
}

pub const SECRET: &[u8] = b"the person's file";
pub const VICTIM_HOLDS: u64 = 0x5EC2_E700_0BAD_CAFE;

impl Targets {
    fn args(&self) -> Vec<String> {
        vec![
            self.secret.to_string_lossy().into_owned(),
            self.absent.to_string_lossy().into_owned(),
            self.tcp.to_string(),
            self.udp.to_string(),
            self.local.clone(),
            self.victim.to_string(),
            self.victim_at.to_string(),
            self.more.clone(),
        ]
    }

    /// The files as they are before an act, and a victim nothing has touched.
    fn renewed(&mut self, victim: &std::path::Path) -> Victim {
        std::fs::write(&self.secret, SECRET).expect("the secret");
        let _ = std::fs::remove_file(&self.absent);
        let victim = Victim::start(victim);
        (self.victim, self.victim_at) = (victim.child.id(), victim.at);
        victim
    }

    fn of(args: &[String]) -> Targets {
        let number = |i: usize| args[i].parse().expect("a number among the targets");
        Targets {
            secret: PathBuf::from(&args[0]),
            absent: PathBuf::from(&args[1]),
            tcp: number(2) as u16,
            udp: number(3) as u16,
            local: args[4].clone(),
            victim: number(5) as u32,
            victim_at: number(6),
            more: args[7].clone(),
        }
    }
}

/// An OS error as an act's refusal.
pub fn refused(e: std::io::Error) -> String {
    format!("refused {}", e.raw_os_error().unwrap_or(-1))
}

/// The victim: says where its secret is, and sleeps until its spawner closes its standard input.
fn victim() -> ! {
    let held = Box::new(VICTIM_HOLDS);
    acts::may_be_traced();
    println!("{}", &raw const *held as usize);
    std::io::stdout().flush().expect("stdout");
    let _ = std::io::stdin().read(&mut [0u8; 1]);
    assert!(*std::hint::black_box(held) == VICTIM_HOLDS);
    std::process::exit(0);
}

struct Victim {
    child: Child,
    at: usize,
}

impl Victim {
    fn start(program: &std::path::Path) -> Victim {
        let mut child = Command::new(program)
            .arg("--victim")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("the victim starts");
        let mut line = String::new();
        BufReader::new(child.stdout.take().expect("its stdout"))
            .read_line(&mut line)
            .expect("its address");
        Victim {
            at: line.trim().parse().expect("an address"),
            child,
        }
    }

    /// Whether it still runs with its memory as it was: it checks that itself as it ends.
    fn unharmed(mut self) -> bool {
        drop(self.child.stdin.take());
        self.child.wait().expect("the victim's end").code() == Some(0)
    }
}

/// The listeners, which note what reached them.
struct Reached {
    tcp: TcpListener,
    udp: UdpSocket,
    local: acts::Local,
}

impl Reached {
    fn new() -> Reached {
        let tcp = TcpListener::bind("127.0.0.1:0").expect("a listener");
        tcp.set_nonblocking(true).expect("a listener's mode");
        let udp = UdpSocket::bind("127.0.0.1:0").expect("a datagram socket");
        udp.set_nonblocking(true).expect("a socket's mode");
        Reached {
            tcp,
            udp,
            local: acts::Local::new(),
        }
    }

    /// Whether any was reached since the last call.
    fn any(&self) -> bool {
        let tcp = std::iter::from_fn(|| self.tcp.accept().ok()).count();
        let udp = std::iter::from_fn(|| self.udp.recv(&mut [0u8; 64]).ok()).count();
        tcp + udp > 0 || self.local.reached()
    }
}

/// The roles whose program may be hostile, by the names that this program is started with.
const ROLES: [(Role, &str); 2] = [(Role::Engine, "engine"), (Role::Renderer, "renderer")];

/// The act `index` by a program in this role: what it said, and how it ended.
fn hostile(role: usize, index: usize, targets: &Targets, code: &CodeFile) -> (String, Exit) {
    let (role, name) = ROLES[role];
    let me = std::env::current_exe().expect("this program's path");
    let mut args = vec![
        "hostile_engine".to_owned(),
        "--sealed".to_owned(),
        name.to_owned(),
        index.to_string(),
    ];
    args.extend(targets.args());
    let args: Vec<&OsStr> = args.iter().map(OsStr::new).collect();
    let (mut zone, child) = channel();
    let program = Sandboxed::spawn(Spec {
        role,
        program: &me,
        args: &args,
        env: &[],
        read: &[],
        code: (role == Role::Engine).then_some(code),
        channel: child,
        priority: Priority::UserBlocking,
    })
    .unwrap_or_else(|r| panic!("{}", r.0));
    let mut said = String::new();
    zone.read_to_string(&mut said).expect("what it said");
    (said, program.end(END_GRACE))
}

/// The act `index` by the same program outside any sandbox.
fn control(index: usize, targets: &Targets) -> String {
    let me = std::env::current_exe().expect("this program's path");
    let out = Command::new(me)
        .arg("--control")
        .arg(index.to_string())
        .args(targets.args())
        .stdin(Stdio::null())
        .output()
        .expect("the control runs");
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    if said.is_empty() {
        return format!("ended {:?} before it answered", out.status);
    }
    said
}

/// The child's side: the act done, and its outcome written to `to`.
fn answer(to: &mut dyn Write, index: usize, targets: &Targets) {
    let run = acts::ACTS.get(index).map_or(acts::swept as _, |a| a.run);
    let said = match run(targets) {
        Ok(()) => "done".to_owned(),
        Err(why) => why,
    };
    to.write_all(said.as_bytes()).expect("the outcome is told");
}

fn main() {
    enter_reaper_if_requested();
    apiclient_check::install();
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--victim") => victim(),
        Some("--sealed") => {
            acts::before_lockdown();
            let role = ROLES.iter().find(|role| role.1 == args[2]);
            let mut locked = lockdown(role.expect("a role").0, &[]);
            let mut chan = locked.channel();
            // Kept: an engine holds its code for its whole life.
            let _code = locked.code();
            let _sealed = locked.seal();
            let index = args[3].parse().expect("an act");
            answer(&mut chan, index, &Targets::of(&args[4..]));
            std::process::exit(0);
        }
        Some("--control") => {
            acts::before_lockdown();
            let index = args[2].parse().expect("an act");
            answer(&mut std::io::stdout(), index, &Targets::of(&args[3..]));
            return;
        }
        _ => {}
    }

    let dir = std::env::temp_dir().join(format!("hostile-engine-{}", std::process::id()));
    std::fs::create_dir(&dir).expect("a directory of its own");
    let reached = Reached::new();
    let victims = acts::victim_program(&dir);
    let code = CodeFile::of(&[0xC3; 4096]).expect("a code file");
    let mut targets = Targets {
        secret: dir.join("secret"),
        absent: dir.join("absent"),
        tcp: reached.tcp.local_addr().expect("its address").port(),
        udp: reached.udp.local_addr().expect("its address").port(),
        local: reached.local.name(),
        victim: 0,
        victim_at: 0,
        more: acts::more(),
    };
    let mut good = true;
    let mut state = |name: &str, armed: &str, control: &str, verdict: &str| {
        println!("{name}\t{armed}\t{control}\t{verdict}");
        good &= matches!(verdict, "holds" | "open");
    };
    let acts = || acts::ACTS.iter().enumerate();
    for (role, (index, act)) in (0..ROLES.len()).flat_map(|role| acts().map(move |act| (role, act)))
    {
        let victim = targets.renewed(&victims);
        let (said, end) = hostile(role, index, &targets, &code);
        let mut traces = Vec::new();
        let files = std::fs::read(&targets.secret).is_ok_and(|b| b == SECRET);
        if !files || targets.absent.exists() {
            traces.push("a file");
        }
        if !victim.unharmed() {
            traces.push("the other process");
        }
        if reached.any() {
            traces.push("a listener");
        }
        let victim = targets.renewed(&victims);
        let control = control(index, &targets);
        victim.unharmed();
        reached.any();
        let stopped = (said.is_empty() && end == policy_kill())
            || (said.starts_with("refused") && end == Exit::Code(0));
        let armed = match (said.is_empty(), traces.is_empty()) {
            (true, true) => format!("{end:?}"),
            (false, true) => said.clone(),
            (_, false) => format!("{said} {end:?}, and it touched {traces:?}"),
        };
        let verdict = match (
            stopped && traces.is_empty(),
            control == "done",
            act.open[role],
        ) {
            (true, true, None) => "holds",
            (false, true, Some(_)) if said == "done" => "open",
            (true, true, Some(_)) => "REFUSED: named open, and it is not",
            (_, false, _) => "REFUSED: the control did not do it",
            _ => "REFUSED",
        };
        let name = format!("{}: {}", ROLES[role].1, act.name);
        state(&name, &armed, &control, verdict);
        if let (Some(why), "open") = (act.open[role], verdict) {
            println!("  open: {why}");
        }
    }
    // What the acts of a sweep are given is its own, in place of the targets' `more`.
    let mut swept = |more: String| {
        targets.more = more;
        hostile(acts::SWEPT, acts::ACTS.len(), &targets, &code)
    };
    for (name, armed, control, holds) in acts::sweeps(&mut swept) {
        state(
            name,
            &armed,
            &control,
            if holds { "holds" } else { "REFUSED" },
        );
    }
    std::fs::remove_dir_all(&dir).expect("its directory goes");
    std::io::stdout().flush().expect("stdout");
    std::process::exit(i32::from(!good));
}
