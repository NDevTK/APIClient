//! The native host: the trusted zone and the browser's window. A page is solved in a renderer process of its own (solving/), and
//! every request leaves from the network process, once the zone allows it. The same binary is the font process, that of the cookies or that of a
//! page's films when started with `--type=`.
//!
//! The network process and the renderer are the programs beside this one.

#![cfg_attr(not(test), windows_subsystem = "windows")]

mod accelerators;
mod answer_record;
mod backdrop;
mod browser_list;
mod clipboard_reads;
mod command_line;
mod compose;
mod confirmation;
mod context_menu;
mod copied_picture;
mod data_url;
mod databases;
mod document_place;
mod download_box;
mod download_name;
mod downloads;
mod drag_picture;
mod edit_line;
mod elide_url;
mod embedder_policy;
mod embeds;
mod fetch;
mod fetch_timing;
mod field_values;
mod file_chooser;
mod find_bar;
mod font_service;
mod full_screen;
mod gap_list;
mod history_page;
mod history_store;
mod isolation;
mod lettering;
mod local_storage;
mod locks;
mod marker;
mod navigation_controller;
mod opener_policy;
mod own_list;
mod own_page;
mod own_text;
mod page_bars;
mod page_dialog;
mod page_leave;
mod page_view;
mod panel;
mod panel_page;
mod panel_state;
mod panel_width;
mod permission_store;
mod person_send;
mod picker;
mod plain_words;
mod poc_page;
mod poc_steps;
mod pointer;
mod process_singleton;
mod profile;
mod protected_sites;
mod question_words;
mod quit_watch;
mod record_detail;
mod record_list;
mod record_row;
mod removal;
mod request_text;
mod row_parts;
mod screen;
mod search_engine;
mod send_form;
mod service_workers;
mod session;
mod session_store;
mod signs;
mod site;
mod site_box;
mod site_data_page;
mod site_settings_page;
mod site_store;
mod solver_switch;
mod solving;
mod status_bubble;
mod suggestions;
mod tab_icon;
mod tab_strip_model;
#[cfg(test)]
mod test_sessions;
mod text_edit;
mod text_filter;
mod toolbar;
mod tooltip;
mod ui;
mod visit;
mod web_storage;
mod window_frame;
mod wire_body;
mod zoom_levels;

use apiclient_window::Behind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use apiclient_cookies::{CookieStore, cookie_process, password};
use apiclient_films::film_process;
use apiclient_fonts::{FontTable, font_process};
use apiclient_net::NetProcess;
use apiclient_sandbox::os_crypt::{self, Keys, NoKey};
use apiclient_sandbox::pump::Pump;
use apiclient_sandbox::{Refused, platform};
use apiclient_seal::profile_files::{ProfileFiles, StoreFile};
use apiclient_zone::record_store::RecordStore;
use apiclient_zone::splits::Splits;
use apiclient_zone::strict_transport::StrictTransport;

use command_line::{has, option};
use history_store::HistoryStore;
use process_singleton::{Asked, ProcessSingleton};
use search_engine::SearchEngine;
use session::Session;
use session_store::SessionStore;
use solver_switch::SolverSwitch;

/// `--window-size=<width>,<height>`, as Chromium has it: the window's inner area in its own pixels, the toolbar in it.
fn window_size() -> Option<[u32; 2]> {
    let given =
        std::env::args().find_map(|arg| Some(arg.strip_prefix("--window-size=")?.to_owned()))?;
    let sides = given.split_once(',').and_then(|(width, height)| {
        let sides = [width.parse().ok()?, height.parse().ok()?];
        (!sides.contains(&0)).then_some(sides)
    });
    Some(sides.unwrap_or_else(|| panic!("--window-size={given} is no width and height")))
}

/// Whether the solver panel stands beside the first page: as the person left it, and not where nothing solves.
fn panel_opens(kept: &panel_width::PanelWidth) -> bool {
    !has("--disable-solver") && !kept.is_shut()
}

/// A program of the browser, which stands beside this one.
pub fn beside(name: &str) -> PathBuf {
    let host = std::env::current_exe().expect("a program has a path");
    host.with_file_name(format!("{name}{}", std::env::consts::EXE_SUFFIX))
}

/// The network process: the one that `--net-process` names, for a test, or the one beside this program.
fn net_process() -> PathBuf {
    option("--net-process").map_or_else(|| beside("apiclient-net-process"), PathBuf::from)
}

fn main() {
    // The source revision that tools/host_build.mjs built this program from, and reads back of it.
    if std::env::args().nth(1).as_deref() == Some("--version") {
        platform::meets_console();
        let revision = option_env!("APICLIENT_REVISION").unwrap_or("unknown");
        println!("apiclient-host {revision}");
        return;
    }
    apiclient_sandbox::enter_reaper_if_requested();
    if std::env::args().nth(1).as_deref() == Some(font_process::SWITCH) {
        font_process::main(&std::env::args().collect::<Vec<_>>());
    }
    if std::env::args().nth(1).as_deref() == Some(film_process::SWITCH) {
        film_process::main(&std::env::args().collect::<Vec<_>>());
    }
    if std::env::args().nth(1).as_deref() == Some(cookie_process::SWITCH) {
        cookie_process::main(&std::env::args().collect::<Vec<_>>());
    }
    if std::env::args().nth(1).as_deref() == Some(password::SWITCH) {
        password::main();
    }
    let has_console = platform::meets_console();
    apiclient_check::install();
    apiclient_check::route_person(|why| {
        if !platform::is_heard() {
            apiclient_window::tells("APIClient", &format!("APIClient cannot go on.\n\n{why}"));
        }
    });
    if has("--sandbox-selftest") {
        sandbox_selftest();
    }
    // The host presents the OS it runs on, as a person's Chrome there does, and only one the followed Chrome
    // was measured on.
    if let Err(why) = apiclient_zone::followed_chromium::identity() {
        panic!("{why}");
    }
    platform::arm_stop_request();
    if !command_line::has_window() {
        return host_main(None, None);
    }
    // Asked before a window opens, so a start another host takes shows none of its own.
    let held = match ask_for_profile(true) {
        Asked::Finishing => None,
        other => match taken(other) {
            None => return,
            held => held,
        },
    };
    // As Chrome's, the log is nobody's but where it is asked for: in the profile. A console that a person closes ends what has it.
    if has("--enable-logging") {
        let file = command_line::user_data_dir().join("apiclient_debug.log");
        platform::says_to(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    } else if has_console {
        platform::leaves_console();
    }
    window_main(held);
}

/// The user data directory the command line names asked for, by a start with a window (`window`) or none.
fn ask_for_profile(window: bool) -> Asked {
    let start = process_singleton::Start {
        window,
        seed: command_line::address(),
    };
    process_singleton::ask(&command_line::user_data_dir(), &start)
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
            apiclient_check::tells_person(&why);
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
            Asked::Finishing if platform::stop_requested() => return None,
            Asked::Finishing => std::thread::sleep(process_singleton::RETRY_EVERY),
            other => return taken(other),
        }
    }
}

/// The switch that opens a window with no screen.
const SCRIPT: &str = "--scripted-window";

/// The acts of a window without a screen, and what becomes of that behind them.
type Script = (Box<dyn std::io::BufRead + Send>, Behind);

/// The host's windows, a platform's or a `script`'s, until the last of them closed.
fn run_windows(script: Option<Script>, begin: impl FnOnce(apiclient_window::Windows<ui::Ui>)) {
    match script {
        Some(s) => apiclient_window::run_scripted(s, begin),
        None => apiclient_window::run(begin),
    }
}

/// `--window`: the session shown in the host's window. The window's event loop keeps this thread, as macOS requires of its first
/// thread; the session runs on the zone's thread. The session closes the window as it ends, and the host ends when both have.
/// `held` is this process's hold on the profile, None while the host of the last session is finishing: the window opens at once
/// and the zone waits for it.
fn window_main(held: Option<ProcessSingleton>) -> ! {
    // A test switch: the file, or `-` for the standard input, holds what a person does in a window, which stands in the
    // window's own place (host/window's scripted.rs), so a run with no screen shows what their acts lead to.
    let script = option(SCRIPT).map(|path| -> Script {
        if path == "-" {
            let acts = std::io::BufReader::new(std::io::stdin());
            return (Box::new(acts), Behind::Close);
        }
        let file = std::fs::File::open(&path);
        let file = file.unwrap_or_else(|e| panic!("the window's script {path} is unreadable: {e}"));
        (Box::new(std::io::BufReader::new(file)), Behind::Stand)
    });
    let width = profile::Profile::open(&command_line::user_data_dir()).panel_width();
    let kept = panel_width::PanelWidth::at(&width);
    let (width, is_panel_open) = (kept.read(), panel_opens(&kept));
    let mut zone = None;
    let spec = apiclient_window::Spec {
        title: "APIClient".to_owned(),
        at: None,
        size: window_size(),
    };
    let session = |waker: apiclient_window::Waker, system| {
        let closer = waker.clone();
        let rests = Arc::<quit_watch::Rests>::default();
        let (ui, link, confirm) = ui::ends(waker, rests.clone(), (width, is_panel_open, false));
        let session = move || {
            host_main(Some(((link, confirm), (system, rests))), held);
            // A session that never began has not closed it.
            closer.close();
        };
        let thread = std::thread::Builder::new().name("zone".to_owned());
        zone = Some(
            thread
                .spawn(session)
                .expect("the OS refused the zone's thread"),
        );
        ui
    };
    run_windows(script, |windows| {
        let system = windows.clone();
        windows.open(spec, |waker| session(waker, system));
    });
    let zone = zone.expect("the window's loop made the zone's thread");
    zone.join()
        .expect("a panic in the zone's thread is fatal before it unwinds");
    std::process::exit(0);
}

/// `apiclient-host --sandbox-selftest`: the network process refused its own socket and name lookup under its sealed sandbox
/// (`network_selftest`), the fonts role started as a visit starts it, and a renderer started, sealed and given an empty page
/// to solve, so what the real binaries load at startup meets each role's policy.
fn sandbox_selftest() -> ! {
    apiclient_sandbox::available().unwrap_or_else(|r| refused(&r));
    if !network_selftest(&net_process()) {
        std::process::exit(1);
    }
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
    match solving::selftest(&Pump::new()) {
        Ok(()) => {
            println!("sandbox selftest: the renderer started, sealed and solved an empty page");
            std::process::exit(0);
        }
        Err(why) => {
            println!("sandbox selftest: the renderer: {why}");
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
        channel: child,
        region: None,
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
    apiclient_check::tells_person(&r.0);
    std::process::exit(1);
}

/// What opens another window, and when the zone's thread rests.
type Windowed = (apiclient_window::Windows<ui::Ui>, Arc<quit_watch::Rests>);

/// The keys of the profile's stores, for which the system is asked once. `says` gives the window words to stand in place of a page.
fn profile_keys(profile: &profile::Profile, says: Option<&ui::Says>) -> Result<Keys, NoKey> {
    // The system asks nobody for a key where nobody sits before a window.
    let asks = says.is_some() && !has(SCRIPT);
    let keys = || os_crypt::keys(&profile.key(), asks);
    let Some(says) = says else {
        return keys();
    };
    let (ends, ended) = std::sync::mpsc::channel();
    std::thread::scope(|threads| {
        threads.spawn(move || {
            // Longer than a system needs that asks nobody.
            let waited = ended.recv_timeout(std::time::Duration::from_millis(500));
            if waited == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
                says(if cfg!(target_os = "macos") {
                    "macOS asks you whether this browser may have the key of what it saved. It asks again after each update, because the download has no signature."
                } else {
                    "Waiting for your system to give the key of what this browser saved..."
                });
            }
        });
        let keys = keys();
        // It ends the wait, where that is not over yet.
        let _ = ends.send(());
        keys
    })
}

/// `link`: the zone's end of the host's window; None headless. `held`: this process's hold on the profile, where it has it
/// already.
fn host_main(
    link: Option<((ui::Link, panel::ConfirmLink), Windowed)>,
    held: Option<ProcessSingleton>,
) {
    // Nothing starts where no sandbox can: the refusal names what the system withholds.
    apiclient_sandbox::available().unwrap_or_else(|r| refused(&r));
    // What the host keeps across sessions is the profile's (profile.rs).
    if let (None, Some(((link, _), _))) = (&held, &link) {
        (link.say)("Waiting for the last window to save its session...");
    }
    let Some(singleton) = held.or_else(|| profile_once_free(link.is_some())) else {
        return;
    };
    // In a window the person may write the address.
    let seed = command_line::address();
    assert!(seed.is_some() || link.is_some(), "{}", command_line::USAGE);
    let dir = command_line::user_data_dir();
    let profile = profile::Profile::open(&dir);
    // The zone's one event loop over its sandboxed processes.
    let pump = Pump::new();
    // `--host-resolver-rules`, a test switch of Chromium's name, maps hosts in the zone's resolver, so a test server's names
    // reach its listener.
    let anchors = command_line::trust_anchors().map_or_else(Vec::new, |pem| {
        apiclient_net::read_trust_anchors(&pem)
            .unwrap_or_else(|why| panic!("the roots of {}: {why}", pem.display()))
    });
    let program = net_process();
    let net = match option("--host-resolver-rules") {
        None => NetProcess::spawn(&pump, &program, &anchors),
        Some(rules) => {
            NetProcess::spawn_with_host_resolver_rules(&pump, &program, &anchors, &rules)
        }
    };
    let net = net.unwrap_or_else(|r| refused(&r));
    let says = link.as_ref().map(|((link, _), _)| &link.say);
    let keys = profile_keys(&profile, says);
    let files = ProfileFiles::start();
    let with = (&files, &keys);
    let (splits_file, splits) = StoreFile::open(profile.splits(), with, Splits::read);
    let store = RecordStore::with(splits.unwrap_or_default());
    let key = os_crypt::key_of(&keys, cookie_process::STORE);
    let cookies = CookieStore::start(profile.cookies(), key, has("--restore-last-session"));
    let mut zone = fetch::ZoneFetch::new(cookies);
    zone.isolation = isolation::Isolation::at(profile.isolated_sites(), with);
    zone.strict = StrictTransport::at(profile.strict_hosts(), with, history_store::now());
    zone.protected = protected_sites::ProtectedSites::at(profile.protected_sites(), with);
    let fonts = font_service::FontService::start(profile.font_list(), pump.waker());
    // `--download-dir`, a test switch, names where files go in place of the person's own directory for them.
    let downloads = option("--download-dir").map(PathBuf::from);
    let downloads = downloads.or_else(platform::downloads);
    let downloads = downloads.unwrap_or_else(|| dir.join("Downloads"));
    let zooms = zoom_levels::ZoomLevels::at(profile.zoom_levels(), with);
    let visited = HistoryStore::at(profile.history(), with, history_store::now());
    let windows = SessionStore::at(profile.session(), with);
    let engine = SearchEngine::at(&profile.search_engine());
    let permissions = permission_store::PermissionStore::at(profile.permissions(), with);
    let markers = marker::MarkerStore::at(profile.markers(), with);
    let solver = [profile.solver_off(), profile.unsolved_sites()];
    let solver = SolverSwitch::at([&solver[0], &solver[1]], with);
    let kept = (
        zooms,
        visited,
        windows,
        engine,
        permissions,
        markers,
        solver,
    );
    let key = os_crypt::key_of(&keys, site_store::STORE).ok();
    let sites = site_store::SiteStore::start(profile.site_storage(), key, pump.waker());
    let key = os_crypt::key_of(&keys, local_storage::STORE);
    let local = local_storage::LocalStorage::at(profile.local_storage(), key, pump.waker());
    // The key of all of them is overwritten.
    drop(keys);
    let own = (fonts, sites, local, (profile.key(), files, splits_file));
    let mut session = Session::new(pump, net, zone, store, own, downloads, kept);
    // The solver is off for this run, as testing/wpt has it, and the profile keeps what it has.
    if has("--disable-solver") {
        session.disable_solver();
    }
    // Of testing/findings/published.mjs, which says how much work a finding took.
    if let Some(millions) = option("--solver-work") {
        let millions: u64 = millions.parse().expect("millions of units");
        session.limits_solver(millions * 1_000_000);
    }
    // The same: a page opens windows without an act of the person, with a window of the host's or without (testing/wpt).
    if has("--disable-popup-blocking") {
        session.disable_popup_blocking();
    }
    session.stand_on(singleton);
    if let Some((link, own)) = link {
        let width = panel_width::PanelWidth::at(&profile.panel_width());
        let is_panel_open = panel_opens(&width);
        session.show(link, own, (width, is_panel_open));
    }
    if has("--restore-last-session") {
        session.restores();
    }
    session.starts(seed);
    session.run();
}
