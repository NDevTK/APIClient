//! The native host: the person's top-level document seated in a sandboxed engine process of the shipped WASM
//! build, every agent cluster its navigables reach in one of its own (session.rs), each stepped until done, every
//! request paid through the zone; the top-level result printed as `@RESULT <json>`. The same binary is the engine
//! process when started with `--type=engine`, and the font process with `--type=fonts`.
//!
//!   apiclient-host --engine <qjs.cwasm | qjs.wasm --store <object store>> --user-data-dir <profile root>
//!                  --net-process <apiclient-net-process> [--additional-trust-anchors <pem>] --seed <url>
//!
//! `--engine-native <qjs-native>` in place of both runs the native engine build as the engine process, unsandboxed
//! for a debugger: a development vehicle its `@DEVENGINE` record states. The shipped path is the WASM engine.
//!
//! The zone navigates to the seed, the address a person named, as a browser loads a typed address, and seats the document its
//! reply is (session.rs's navigate_seed).

mod answer_record;
mod bad_message;
mod bitmap_font;
mod chrome;
mod chrome_document;
mod clipboard_access;
mod confirmation;
mod context_menu;
mod egress_list;
mod environment;
mod error_page;
mod fetch;
mod gap_list;
mod grant_store;
mod menu_surface;
mod navigation_controller;
mod notice;
mod operations;
mod page_cursor;
mod panel_document;
mod panel_width;
mod pay;
mod permissions_policy;
mod person_send;
mod plain_words;
mod poc_page;
mod poc_steps;
mod pointer;
mod process_singleton;
mod profile;
mod quit_watch;
mod random_key;
mod record_detail;
mod record_list;
mod record_row;
mod registry;
mod request_text;
mod requests;
mod scrolled;
mod send_form;
mod session;
mod shipped_engine;
mod solving;
mod text_edit;
mod text_filter;
mod ui;
mod web_test;
mod wire_body;

use std::path::Path;
use std::sync::Arc;

use apiclient_engine::engine_process;
use apiclient_engine::process::{EngineFailure, EngineProcess, Limits};
use apiclient_engine::spill_store::DiskTier;
use apiclient_fonts::FontTable;
#[cfg(target_os = "linux")]
use apiclient_fonts::font_process;
use apiclient_net::NetProcess;
use apiclient_sandbox::Refused;
use apiclient_sandbox::pump::Pump;
use apiclient_window::Cursor;

use apiclient_zone::record_store::RecordStore;
use process_singleton::{Asked, ProcessSingleton};
use session::{EngineBinary, Session};

/// HTML §8.1.3.5 Secure contexts for a document's environment whose top-level creation URL is `url`.
pub fn secure_context(url: &str) -> bool {
    !url.starts_with("data:") && apiclient_zone::request_referrer::url_potentially_trustworthy(url)
}

/// `--engine-native`: the development vehicle (EngineProcess::spawn_native_for_dev), a command-line option as
/// Chromium's `--no-sandbox` is, in either build regime so the vehicle stage compares both. Its record precedes
/// everything the run writes, so no reading of the run is taken for the shipped engine's.
/// Answers the engine and its digest; the session spawns each instance of it.
fn native_engine(program: &str) -> (EngineBinary, String) {
    // The vehicle is the native engine build, which this host builds on Linux only: elsewhere it is refused,
    // and nothing runs.
    #[cfg(not(target_os = "linux"))]
    {
        let _ = program;
        refused(&Refused(
            "the native engine vehicle (--engine-native) is built on Linux only; run the shipped engine \
             with --engine"
                .to_owned(),
        ))
    }
    #[cfg(target_os = "linux")]
    {
        use sha2::Digest;

        let bytes = std::fs::read(program)
            .unwrap_or_else(|e| panic!("the engine program {program} could not be read: {e}"));
        let digest: String = sha2::Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        apiclient_check::emit(&format!(
            "@DEVENGINE {{\"program\":{},\"digest\":\"{digest}\",\"sandboxed\":false}}\n",
            serde_json::Value::String(program.to_owned())
        ));
        (EngineBinary::Native(program.into()), digest)
    }
}

fn main() {
    // The source revision this binary was compiled from (build_revision.rs), which engine/native_host.mjs reads
    // back after installing it.
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("apiclient-host {}", env!("APICLIENT_REVISION"));
        return;
    }
    apiclient_sandbox::enter_reaper_if_requested();
    if let Some(role) = std::env::args()
        .nth(1)
        .and_then(|a| engine_process::role_of(&a))
    {
        engine_process::main(role);
    }
    #[cfg(target_os = "linux")]
    if std::env::args().nth(1).as_deref() == Some(font_process::SWITCH) {
        font_process::main(&std::env::args().collect::<Vec<_>>());
    }
    apiclient_check::install();
    if std::env::args().any(|a| a == "--sandbox-selftest") {
        sandbox_selftest();
    }
    // The host presents the OS it runs on, as a person's Chrome there does, and only one the followed Chrome
    // was measured on.
    if let Err(why) = apiclient_zone::followed_chromium::identity() {
        panic!("{why}");
    }
    apiclient_sandbox::platform::arm_stop_request();
    if std::env::args().any(|a| a == "--window" || a == SCRIPT) {
        // Asked before a window opens, so a start another host takes shows none of its own.
        let held = match ask_for_profile(true) {
            Asked::Finishing => None,
            other => match taken(other) {
                None => return,
                held => held,
            },
        };
        window_main(held);
    }
    if let Err(f) = host_main(None, None) {
        engine_failed(&f);
    }
}

/// The user data directory the command line names asked for, by a start with a window (`window`) or none.
fn ask_for_profile(window: bool) -> Asked {
    let args: Vec<String> = std::env::args().collect();
    let opt = |name: &str| args.windows(2).find(|w| w[0] == name).map(|w| w[1].clone());
    let start = process_singleton::Start {
        window,
        seed: opt("--seed"),
    };
    process_singleton::ask(Path::new(&opt("--user-data-dir").expect(USAGE)), &start)
}

/// The hold `asked` came to; None for a start another host took, which then has nothing to do. A directory another
/// host does not let go of ends this process: two would write one profile.
fn taken(asked: Asked) -> Option<ProcessSingleton> {
    match asked {
        Asked::Held(p) => Some(p),
        Asked::Handed => {
            println!("Opening in existing browser session.");
            None
        }
        Asked::Refused(why) => {
            eprintln!("[host] the user data directory is in use: {why}");
            std::process::exit(1);
        }
        Asked::Finishing => unreachable!("the caller waits for a finishing host"),
    }
}

/// The user data directory, once the host finishing on it let go of it; None where another start took it first and
/// this one's address, or the person closed the window meanwhile.
fn profile_once_free(window: bool) -> Option<ProcessSingleton> {
    loop {
        match ask_for_profile(window) {
            Asked::Finishing if apiclient_sandbox::platform::stop_requested() => return None,
            Asked::Finishing => std::thread::sleep(process_singleton::RETRY_EVERY),
            other => return taken(other),
        }
    }
}

/// The engine failed and the zone did not: the failure is reported, and the run has no result.
fn engine_failed(f: &EngineFailure) -> ! {
    apiclient_check::emit(&apiclient_check::record(
        "@E",
        "engine",
        "EngineFailure",
        file!(),
        line!(),
        &f.0,
    ));
    std::process::exit(1);
}

/// The switch that opens a window with no screen.
const SCRIPT: &str = "--scripted-window";

/// The host's window, a platform's or a `script`'s, until its loop ends.
fn open_window<S: apiclient_window::Shell>(
    script: Option<Box<dyn std::io::BufRead + Send>>,
    make: impl FnOnce(apiclient_window::Waker) -> S,
) {
    match script {
        Some(s) => apiclient_window::run_scripted(s, make),
        None => apiclient_window::run(
            apiclient_window::Spec {
                title: "APIClient".to_owned(),
            },
            make,
        ),
    }
}

/// `--window`: the session shown in the host's window. The window's event loop keeps this thread, as macOS
/// requires of its first thread; the session runs on the zone's thread, handing each frame of the person's
/// world to the UI (ui.rs). The person's world lives while the window is open, so the session begins to end at
/// the person's stop: closing the window, or the OS's stop request. The session closes the window then and does the
/// rest of its end with none, and the host ends when both have ended. `held` is this process's hold on the profile,
/// None while the host of the last session is finishing: the window opens at once and the zone waits for it.
fn window_main(held: Option<ProcessSingleton>) -> ! {
    // The width the person gave the panel is the window's to lay out from the start; the zone writes the next.
    let args: Vec<String> = std::env::args().collect();
    let profile = args.windows(2).find(|w| w[0] == "--user-data-dir");
    let panel_width = profile.and_then(|w| {
        let kept = profile::Profile::open(Path::new(&w[1])).panel_width();
        panel_width::PanelWidth::at(&kept).read()
    });
    let mut held = Some(held);
    let (to_ui, pages) = std::sync::mpsc::channel();
    let (chrome_to_ui, chromes) = std::sync::mpsc::channel();
    let (to_zone, environments) = std::sync::mpsc::channel::<ui::Environments>();
    let (to_chrome, chrome_inputs) =
        std::sync::mpsc::channel::<chrome::ChromeInput<chrome_document::ChromeState>>();
    let ui_to_chrome = to_chrome.clone();
    let (panel_to_ui, panel_frames) = std::sync::mpsc::channel();
    let (to_panel, panel_inputs) =
        std::sync::mpsc::channel::<chrome::ChromeInput<panel_document::Panel>>();
    let ui_to_panel = to_panel.clone();
    let (dock, docked) = std::sync::mpsc::channel();
    let (say, said) = std::sync::mpsc::channel();
    let (to_pointer, cursors) = std::sync::mpsc::channel();
    let (ask, asks) = std::sync::mpsc::channel();
    let (answer, answers) = std::sync::mpsc::channel();
    let (to_session, acts) = std::sync::mpsc::channel();
    let (to_window, zone_waker) = std::sync::mpsc::channel();
    let mut zone = None;
    // A test switch: the file, or `-` for the standard input, holds what a person does in a window, which stands in the
    // window's own place (host/window's scripted.rs), so a run with no screen shows what their acts lead to.
    let args: Vec<String> = std::env::args().collect();
    let script = args.windows(2).find(|w| w[0] == SCRIPT).map(|w| {
        let from: Box<dyn std::io::BufRead + Send> = match w[1].as_str() {
            "-" => Box::new(std::io::BufReader::new(std::io::stdin())),
            path => {
                let file = std::fs::File::open(path);
                let file = file
                    .unwrap_or_else(|e| panic!("the window's script {path} is unreadable: {e}"));
                Box::new(std::io::BufReader::new(file))
            }
        };
        from
    });
    open_window(script, |waker| {
        let (closer, stopper, raiser) = (waker.clone(), waker.clone(), waker.clone());
        let quit = quit_watch::QuitWatch::new(move || {
            stopper.close();
        });
        let zone_quit = quit.clone();
        let held = held.take().expect("the loop makes its shell once");
        let frame = |p: apiclient_engine::protocol::Picture| {
            assert!(
                p.layers.is_empty(),
                "the chrome's picture embeds a surface no zone composes"
            );
            apiclient_compositor::Frame::new(p.width, p.height, p.rgba)
                .expect("a picture the protocol admitted is a frame")
        };
        // The toolbar's pictures, each with the menu it holds the words of.
        let show_chrome = {
            let waker = waker.clone();
            move |p, state: &chrome_document::ChromeState| {
                if chrome_to_ui.send((frame(p), state.menu.clone())).is_ok() {
                    waker.wake();
                }
            }
        };
        let show_panel = {
            let waker = waker.clone();
            move |p: apiclient_engine::protocol::Picture| {
                if panel_to_ui.send(frame(p)).is_ok() {
                    waker.wake();
                }
            }
        };
        // Whether the zone docks the solver panel, which the window composites and routes clicks by.
        let layout = {
            let waker = waker.clone();
            move |open: bool| {
                if dock.send(open).is_ok() {
                    waker.wake();
                }
            }
        };
        // The confirmation the zone asks the person, which the window's thread draws itself.
        let confirm = {
            let waker = waker.clone();
            move |c: Option<confirmation::Confirmation>| {
                if ask.send(c).is_ok() {
                    waker.wake();
                }
            }
        };
        let starting = {
            let waker = waker.clone();
            move |text: &'static str| {
                if say.send(text).is_ok() {
                    waker.wake();
                }
            }
        };
        let repaint = waker.clone();
        // What the pointer looks like over each area, as that area's documents say.
        let dress = |area: pointer::Area| {
            let (to, waker) = (to_pointer.clone(), waker.clone());
            move |c: Cursor| {
                if to.send((area, c)).is_ok() {
                    waker.wake();
                }
            }
        };
        let (dress_page, dress_chrome, dress_panel) = (
            dress(pointer::Area::Page),
            dress(pointer::Area::Chrome),
            dress(pointer::Area::Panel),
        );
        // The person's world's pictures, or None while it has none (a crashed tab).
        let show = {
            let (to, waker) = (to_ui, waker);
            move |p: Option<apiclient_engine::protocol::Picture>| {
                let f = p.map(|p| {
                    assert!(
                        p.layers.is_empty(),
                        "the session shows only composed pictures"
                    );
                    let [r, g, b] = p.canvas;
                    ui::Page {
                        frame: apiclient_compositor::Frame::new(p.width, p.height, p.rgba)
                            .expect("a picture the protocol admitted is a frame"),
                        canvas: u32::from_be_bytes([0, r, g, b]),
                    }
                });
                if to.send(f).is_ok() {
                    waker.wake();
                }
            }
        };
        zone = Some(
            std::thread::Builder::new()
                .name("zone".to_owned())
                .spawn(move || {
                    // The person's display, stated to every instance before the first starts.
                    let environment = environments
                        .recv()
                        .expect("the window opens before its loop ends");
                    let window = Window {
                        show: Box::new(show),
                        quit: zone_quit,
                        starting: Box::new(starting),
                        raise: Box::new(move || {
                            raiser.raise();
                        }),
                        dress: Box::new(dress_page),
                        dress_chrome: Box::new(dress_chrome),
                        dress_panel: Box::new(dress_panel),
                        show_chrome: Box::new(show_chrome),
                        chrome: (to_chrome, chrome_inputs),
                        show_panel: Box::new(show_panel),
                        panel: (to_panel, panel_inputs),
                        layout: Box::new(layout),
                        confirm: Box::new(confirm),
                        answers,
                        environment,
                        acts,
                        waker: to_window,
                    };
                    let ended = host_main(Some(window), held);
                    // A session that failed never reached the stop that closes its window.
                    closer.close();
                    ended
                })
                .expect("the OS refused the zone's thread"),
        );
        ui::Ui::new(
            (pages, chromes, said, cursors),
            to_zone,
            ui::ActLink {
                acts: to_session,
                zone: zone_waker,
                quit,
            },
            ui_to_chrome,
            ui::PanelLink {
                width: panel_width.unwrap_or(panel_document::WIDTH),
                frames: panel_frames,
                docked,
                acts: ui_to_panel,
            },
            ui::ConfirmLink {
                asks,
                answers: answer,
                repaint,
            },
        )
    });
    let ended = zone
        .expect("the window's loop made the zone's thread")
        .join()
        .expect("a panic in the zone's thread is fatal before it unwinds");
    if let Err(f) = ended {
        engine_failed(&f);
    }
    std::process::exit(0);
}

/// `apiclient-host --sandbox-selftest [--net-process <apiclient-net-process>]`: the network process named
/// refused its own socket and name lookup under its sealed sandbox (`network_selftest`), then this binary's own
/// engine role started, sealed and ended under its sandbox (engine_process::SELFTEST), and its fonts role as a visit
/// starts it, so what the real binaries load at startup meets each role's policy.
fn sandbox_selftest() -> ! {
    apiclient_sandbox::available().unwrap_or_else(|r| refused(&r));
    let me = std::env::current_exe().expect("this binary's path");
    let args: Vec<String> = std::env::args().collect();
    if let Some(net) = args.windows(2).find(|w| w[0] == "--net-process")
        && !network_selftest(Path::new(&net[1]))
    {
        std::process::exit(1);
    }
    #[cfg(target_os = "linux")]
    match FontTable::of_the_machine(None) {
        Ok(f) if f.made.refused.is_empty() => println!(
            "sandbox selftest: the fonts role started, sealed and read {} fonts of the machine's",
            f.made.fonts
        ),
        Err(why) if why == apiclient_fonts::NO_FONTS => {
            println!("sandbox selftest: this machine has no fonts, and the fonts role did not run");
        }
        Ok(f) => {
            println!("sandbox selftest: {}", f.made.refused.join("; "));
            std::process::exit(1);
        }
        Err(why) => {
            println!("sandbox selftest: {why}");
            std::process::exit(1);
        }
    }
    let pump = Pump::new();
    let mut inst = EngineProcess::spawn_program_for_test(
        &pump,
        &me,
        &[
            std::ffi::OsStr::new("apiclient-engine"),
            std::ffi::OsStr::new(engine_process::SWITCH),
            std::ffi::OsStr::new(engine_process::SELFTEST),
        ],
        None,
    )
    .unwrap_or_else(|r| refused(&r));
    match inst.qjs_teardown() {
        Ok(()) => {
            println!("sandbox selftest: the engine role started, sealed and ended Code(0)");
            std::process::exit(0);
        }
        Err(f) => {
            println!("sandbox selftest: {}", f.0);
            std::process::exit(1);
        }
    }
}

/// The name the network selftest looks up: one only a resolver answers, which the zone itself resolves as the
/// row's control.
const SELFTEST_NAME: &str = "example.com";

/// The broker's row: the sealed network process `net` opens a socket of its own and looks up SELFTEST_NAME, both
/// of which its sandbox refuses (armed); the zone making the same socket and lookup is the control. Prints the row
/// and answers whether it holds.
fn network_selftest(net: &Path) -> bool {
    let zone = match std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|_| std::net::ToSocketAddrs::to_socket_addrs(&(SELFTEST_NAME, 443)))
    {
        Ok(_) => "ok".to_owned(),
        Err(e) => e.to_string(),
    };
    let (mut chan, child) = apiclient_sandbox::channel();
    let control = format!("lookup:{SELFTEST_NAME}");
    let argv = [
        net.as_os_str(),
        std::ffi::OsStr::new("--sandbox-control"),
        std::ffi::OsStr::new(&control),
    ];
    let p = apiclient_sandbox::Sandboxed::spawn(apiclient_sandbox::Spec {
        role: apiclient_sandbox::Role::Network,
        program: net,
        args: &argv,
        env: &[],
        read: &[net],
        code: None,
        channel: child,
        priority: apiclient_sandbox::Priority::UserBlocking,
    })
    .unwrap_or_else(|r| refused(&r));
    let mut line = String::new();
    std::io::Read::read_to_string(&mut chan, &mut line).expect("the network process's report");
    let exit = p.end(apiclient_sandbox::END_GRACE);
    let has = |k: &str| line.split_whitespace().any(|f| f == k);
    let holds = exit == apiclient_sandbox::Exit::Code(0)
        && line.contains("socket=")
        && !has("socket=ok")
        && line.contains("lookup=")
        && !has("lookup=ok")
        && zone == "ok";
    println!(
        "sandbox selftest: network role: {} | zone socket and lookup of {SELFTEST_NAME}: {zone} | {exit:?} | {}",
        line.trim(),
        if holds { "holds" } else { "FAILS" }
    );
    holds
}

/// The system cannot sandbox a process the zone needs: the refusal is reported and nothing runs unsandboxed.
pub fn refused(r: &Refused) -> ! {
    apiclient_check::emit(&apiclient_check::record(
        "@E",
        "sandbox",
        "Refused",
        file!(),
        line!(),
        &r.0,
    ));
    std::process::exit(1);
}

/// Shows a picture of the toolbar, drawn for that state.
type ShowChrome =
    Box<dyn FnMut(apiclient_engine::protocol::Picture, &chrome_document::ChromeState) + Send>;

/// The zone's end of the host's window.
struct Window {
    /// The window's sinks for pictures of the person's world (None while it has none) and of the chrome.
    show: Box<dyn FnMut(Option<apiclient_engine::protocol::Picture>)>,
    show_chrome: ShowChrome,
    /// What closes the window, as the session begins to stop or where it is held.
    quit: std::sync::Arc<quit_watch::QuitWatch>,
    /// Brings it to the person's front.
    raise: Box<dyn Fn()>,
    /// What the pointer looks like over the page, the chrome and the panel.
    dress: Box<dyn Fn(Cursor)>,
    dress_chrome: Box<dyn Fn(Cursor) + Send>,
    dress_panel: Box<dyn Fn(Cursor) + Send>,
    /// What the window says until its toolbar is drawn.
    starting: Box<dyn Fn(&'static str)>,
    /// The chrome thread's inputs: the zone's end, which hands it states, and the thread's.
    chrome: (
        std::sync::mpsc::Sender<chrome::ChromeInput<chrome_document::ChromeState>>,
        std::sync::mpsc::Receiver<chrome::ChromeInput<chrome_document::ChromeState>>,
    ),
    /// The same for the solver panel, and the window's sink for whether it is docked.
    show_panel: Box<dyn FnMut(apiclient_engine::protocol::Picture) + Send>,
    panel: (
        std::sync::mpsc::Sender<chrome::ChromeInput<panel_document::Panel>>,
        std::sync::mpsc::Receiver<chrome::ChromeInput<panel_document::Panel>>,
    ),
    layout: Box<dyn FnMut(bool)>,
    /// The window's sink for the confirmation it draws, and the person's answers.
    confirm: Box<dyn FnMut(Option<confirmation::Confirmation>)>,
    answers: std::sync::mpsc::Receiver<confirmation::Answer>,
    /// The person's environment lines (environment.rs).
    environment: ui::Environments,
    /// The person's acts in the page's area, and where the zone hands back its pump's waker for them.
    acts: std::sync::mpsc::Receiver<ui::PersonAct>,
    waker: std::sync::mpsc::Sender<apiclient_sandbox::pump::Waker>,
}

/// The visit's font table, stated in the run's record; None, with why, where the engine's own fonts are used instead. What is in the
/// font files is kept at `kept`.
fn the_machines_fonts(kept: &Path) -> Option<Arc<FontTable>> {
    let (name, fonts) = match FontTable::of_the_machine(Some(kept)) {
        #[cfg(target_os = "linux")]
        Ok(f) => {
            let of = &f.made;
            let record = serde_json::json!({"name": f.name(), "files": of.files, "read": of.read,
                "skipped": of.skipped, "colored": of.colored, "fonts": of.fonts, "unread": of.unread, "refused": of.refused});
            (record, Some(Arc::new(f)))
        }
        #[cfg(not(target_os = "linux"))]
        Ok(f) => match f {},
        Err(why) => (serde_json::json!({"name": "built-in", "why": why}), None),
    };
    apiclient_check::emit(&format!("@FONTTABLE {name}\n"));
    fonts
}

const USAGE: &str = "usage: apiclient-host (--engine <qjs.cwasm | qjs.wasm --store <object store>> | --engine-native <qjs-native program>) --user-data-dir <dir> --net-process <apiclient-net-process> [--additional-trust-anchors <pem>] [--room-cap <bytes>] [--disk-tier-size <bytes>] [--host-resolver-rules <rules>] [--window | --scripted-window <script | -> | --run-web-tests] --seed <url> | --sandbox-selftest [--net-process <apiclient-net-process>] | --version";

/// What the window says until the person closes it where the engine's file is no engine this host runs.
const NO_ENGINE: &str = "The browser cannot start: its engine file (qjs.cwasm) is missing or damaged.\n\
Download the package again, or restore the file if a virus scanner took it away.";

/// `window`: the zone's end of the host's window; None headless. `held`: this process's hold on the profile, where
/// it has it already.
fn host_main(window: Option<Window>, held: Option<ProcessSingleton>) -> Result<(), EngineFailure> {
    let args: Vec<String> = std::env::args().collect();
    let opt = |name: &str| args.windows(2).find(|w| w[0] == name).map(|w| w[1].clone());
    let arg = |name: &str| opt(name).expect(USAGE);
    // Nothing starts where no sandbox can: the refusal names what the system withholds.
    apiclient_sandbox::available().unwrap_or_else(|r| refused(&r));
    // What the host keeps across sessions is the profile's (profile.rs).
    if let (None, Some(w)) = (&held, &window) {
        (w.starting)("Waiting for the last window to save its session...");
    }
    let Some(singleton) = held.or_else(|| profile_once_free(window.is_some())) else {
        return Ok(());
    };
    if let Some(w) = &window {
        (w.starting)("Starting...");
    }
    let profile = profile::Profile::open(Path::new(&arg("--user-data-dir")));
    let store = RecordStore::open(&profile.record_store());
    // The zone's one event loop over its sandboxed processes.
    let pump = Pump::new();
    // The network process, the zone's only route to the network, runs for the host's lifetime.
    // Two test switches carry Chromium's names: `--host-resolver-rules` maps hosts in the zone's resolver, so a
    // test server's names reach its listener, and `--run-web-tests` runs the seed as a testharness.js document.
    // `--additional-trust-anchors` names a PEM file of roots the verifier trusts beside the Chrome Root Store, as
    // Chrome's enterprise policy adds them: a test server's, or a TLS-intercepting proxy's.
    let net_binary = arg("--net-process");
    let anchors = opt("--additional-trust-anchors").map_or_else(Vec::new, |pem| {
        apiclient_net::read_trust_anchors(Path::new(&pem))
            .unwrap_or_else(|why| panic!("--additional-trust-anchors: {why}"))
    });
    let net = match opt("--host-resolver-rules") {
        None => NetProcess::spawn(&pump, Path::new(&net_binary), &anchors),
        Some(rules) => NetProcess::spawn_with_host_resolver_rules(
            &pump,
            Path::new(&net_binary),
            &anchors,
            &rules,
        ),
    }
    .unwrap_or_else(|r| refused(&r));
    // A test input, stated in the run's output: a ceiling on the instance's memory below what the zone computes,
    // so pressure can be observed on a machine with more. And the person's setting, `--disk-tier-size`, as
    // Chromium's `--disk-cache-size` sets its cache: the budget of the zone's disk tier, else its default.
    let number = |name: &str| {
        args.windows(2).find(|w| w[0] == name).map(|w| {
            w[1].parse::<u64>()
                .unwrap_or_else(|e| panic!("{name} takes a byte count: {e}"))
        })
    };
    let limits = Limits {
        ram_ceiling: number("--room-cap"),
        tier: DiskTier::new(number("--disk-tier-size"), std::env::temp_dir()),
        // The person's pages are laid out in the person's fonts. A run no window shows, and a corpus's, is laid out in the
        // engine's own, the same on every machine.
        fonts: if window.is_some() && !args.iter().any(|a| a == "--run-web-tests") {
            the_machines_fonts(&profile.font_list())
        } else {
            None
        },
    };
    if let Some(cap) = limits.ram_ceiling {
        apiclient_check::emit(&format!("@ROOMCAP {{\"bytes\":{cap}}}\n"));
    }
    apiclient_check::emit(&format!(
        "@DISKTIER {{\"bytes\":{},\"source\":\"{}\"}}\n",
        limits.tier.budget(),
        if limits.tier.from_setting() {
            "setting"
        } else {
            "default"
        }
    ));
    // The engine every instance runs, and the zone's statement of which engine that is.
    let (engine, digest) = match (opt("--engine"), opt("--engine-native")) {
        (Some(path), None) => {
            let compiling = || {
                if let Some(w) = &window {
                    (w.starting)(
                        "Preparing the engine for its first run, which takes about a minute...",
                    );
                }
            };
            match shipped_engine::read(&path, || arg("--store"), compiling) {
                Ok(e) => (
                    EngineBinary::Wasm(std::sync::Arc::new(e.compiled)),
                    e.digest,
                ),
                Err(why) => {
                    // Another start need not wait for this one, which does nothing any more.
                    drop(singleton);
                    if let Some(w) = &window {
                        (w.starting)(NO_ENGINE);
                        while !apiclient_sandbox::platform::stop_requested() {
                            pump.next_wake();
                        }
                    }
                    return Err(EngineFailure(why));
                }
            }
        }
        (None, Some(program)) => native_engine(&program),
        _ => panic!("{USAGE}"),
    };
    // The person's egress grants, which the zone states before any request is judged.
    let zone = fetch::ZoneFetch::new(grant_store::GrantStore::open(&profile.egress_grants()));
    let seed = arg("--seed");
    // The person's top-level traversable opens the registry's one browsing context group, and the instance
    // holds the agent cluster its first document is given: the seed's, once the zone's navigation to it ends.
    let waker = pump.waker();
    let chrome_waker = pump.waker();
    let panel_waker = pump.waker();
    // The chrome and panel threads run the session's engine (chrome.rs).
    let chrome_engine = window.as_ref().map(|_| (engine.clone(), limits.clone()));
    let mut session = Session::new(pump, engine, limits, digest.clone(), net, zone, store);
    // The chrome and panel threads and the zone's ends of their inputs, joined once the session has ended.
    let mut chrome_thread = None;
    let mut panel_thread = None;
    session.stand_on(singleton);
    if let (Some(w), Some((engine, limits))) = (window, chrome_engine) {
        // The window's thread wakes this loop with each act; a window that has closed takes no waker.
        let _ = w.waker.send(waker);
        let (to_chrome, inputs) = w.chrome;
        let (to_zone, intents) = std::sync::mpsc::channel();
        // Each surface's own world reads its own clock, drawn as the session's is, and the platform the host
        // presents.
        let now = environment::wall_clock(std::time::SystemTime::now()) + &environment::platform();
        let slots = w.environment.panel_slots;
        let panel = chrome::ChromeEngine {
            engine: engine.clone(),
            digest: digest.clone(),
            environment: now.clone() + &w.environment.panel,
            limits: limits.clone(),
            document: panel_document::document(slots),
        };
        let e = chrome::ChromeEngine {
            engine,
            digest: digest.clone(),
            environment: now + &w.environment.chrome,
            limits,
            document: chrome_document::document(),
        };
        let (show_chrome, dress) = (w.show_chrome, w.dress_chrome);
        let zone_waker = chrome_waker;
        // The chrome thread ends at the zone's `End`, after the session; a failure of its instance ends that
        // instance only (chrome.rs).
        let thread = std::thread::Builder::new()
            .name("chrome".to_owned())
            .spawn(move || chrome::run(e, inputs, to_zone, zone_waker, show_chrome, dress))
            .expect("the OS refused the chrome's thread");
        chrome_thread = Some((to_chrome.clone(), thread));
        let (to_panel, panel_inputs) = w.panel;
        let (panel_to_zone, panel_intents) = std::sync::mpsc::channel();
        let (mut show_panel, dress) = (w.show_panel, w.dress_panel);
        let thread = std::thread::Builder::new()
            .name("panel".to_owned())
            .spawn(move || {
                chrome::run(
                    panel,
                    panel_inputs,
                    panel_to_zone,
                    panel_waker,
                    move |p, _| show_panel(p),
                    dress,
                )
            })
            .expect("the OS refused the panel's thread");
        panel_thread = Some((to_panel.clone(), thread));
        session.show_pages(
            session::WindowSinks {
                show: w.show,
                quit: w.quit,
                raise: w.raise,
                dress: w.dress,
            },
            session::PageDisplay {
                environment: w.environment.page,
                ratio: w.environment.ratio,
            },
            w.acts,
            to_chrome,
            intents,
            session::PanelLink {
                to: to_panel,
                intents: panel_intents,
                layout: w.layout,
                slots,
                room: w.environment.panel_room,
                width: panel_width::PanelWidth::at(&profile.panel_width()),
                confirm: w.confirm,
                answers: w.answers,
            },
        );
    }
    if args.iter().any(|a| a == "--run-web-tests") {
        session.run_web_tests();
    }
    let ended = (|| {
        session.navigate_seed(&seed);
        session.run()?;
        session.finish()
    })();
    // The panel's and the chrome's instances are torn down before the host ends, whatever ended the session.
    if let Some((to_panel, thread)) = panel_thread {
        // A panel thread that has ended takes nothing.
        let _ = to_panel.send(chrome::ChromeInput::End);
        thread
            .join()
            .expect("a panic in the panel's thread is fatal before it unwinds");
    }
    if let Some((to_chrome, thread)) = chrome_thread {
        // A chrome thread that has ended takes nothing.
        let _ = to_chrome.send(chrome::ChromeInput::End);
        thread
            .join()
            .expect("a panic in the chrome's thread is fatal before it unwinds");
    }
    ended
}
