//! Two windows in the system's own loop, as a person has them: each gets the keys as it comes to the front, one closes and the other goes on, and
//! it stands where it is told to. On Linux it runs where there is an X server (`xvfb-run`), and says so where there is none.

#[cfg(windows)]
#[path = "system/windows_frame.rs"]
mod windows_frame;

use std::process::ExitCode;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use apiclient_window::{
    Cursor, CursorIcon, Display, Input, Part, Rect, Shell, Spec, Waker, Windows, run,
};

/// What a window says of itself, by its name.
#[derive(Debug)]
enum Said {
    Opened(char, Display),
    Resized(char, Display),
    Painted(char),
    Hears(char, Input),
    #[cfg(windows)]
    Closes(char),
}

struct Says {
    name: char,
    to: Sender<Said>,
}

impl Says {
    fn says(&self, said: Said) {
        // The driver ends before the last window does.
        let _ = self.to.send(said);
    }
}

impl Shell for Says {
    fn input(&mut self, input: Input) -> bool {
        self.says(Said::Hears(self.name, input));
        false
    }

    fn woken(&mut self) -> bool {
        true
    }

    fn opened(&mut self, display: Display) {
        self.says(Said::Opened(self.name, display));
    }

    fn resized(&mut self, display: Display) {
        self.says(Said::Resized(self.name, display));
    }

    fn paint(&mut self, target: &mut [u32], _: u32, _: u32, _: bool) -> Vec<Part> {
        target.fill(0x00FF_FFFF);
        self.says(Said::Painted(self.name));
        Vec::new()
    }

    fn cursor(&self) -> Cursor {
        Cursor::Named(CursorIcon::Default)
    }

    fn is_whole(&mut self) -> bool {
        true
    }

    fn closed(&mut self) {
        #[cfg(windows)]
        self.says(Said::Closes(self.name));
    }

    #[cfg(windows)]
    fn frame_laid(&self) -> apiclient_window::FrameLaid {
        windows_frame::laid()
    }
}

/// How long each thing may take that the system does.
const SOON: Duration = Duration::from_secs(20);

/// What was said so far, and what is still to be.
struct Heard {
    said: Receiver<Said>,
    all: Vec<String>,
}

impl Heard {
    /// The first thing from now on that `is` answers for.
    fn until<T>(&mut self, what: &str, is: impl Fn(&Said) -> Option<T>) -> T {
        let by = Instant::now() + SOON;
        loop {
            let left = by.saturating_duration_since(Instant::now());
            let Ok(said) = self.said.recv_timeout(left) else {
                println!("no {what}; the windows said:\n{}", self.all.join("\n"));
                // The loop has the first thread and would go on.
                std::process::exit(1);
            };
            self.all.push(format!("{said:?}"));
            if let Some(found) = is(&said) {
                println!("{what}");
                return found;
            }
        }
    }

    /// The window comes to the front, and what the person types is for it.
    fn types_in(&mut self, name: char, waker: &Waker) {
        waker.raise();
        // A system may say nothing where it has the keys already.
        std::thread::sleep(Duration::from_millis(500));
        #[cfg(target_os = "linux")]
        manages(&titled(name));
        types();
        self.until(&format!("a key in {name}"), |said| match said {
            Said::Hears(of, Input::Key(key)) if key.pressed && key.key == "a" => {
                assert_eq!(*of, name, "the key is another window's");
                Some(())
            }
            _ => None,
        });
    }
}

fn titled(name: char) -> String {
    format!("window {name}")
}

/// Another program has files dragged over the middle of the window of this title, and lets them go a little beside that: XDND, version 5.
#[cfg(target_os = "linux")]
fn carries(title: &str, heard: &mut Heard) {
    use x11rb::connection::Connection;
    use x11rb::protocol::Event;
    use x11rb::protocol::xproto::{
        AtomEnum, ClientMessageEvent, ConnectionExt, CreateWindowAux, EventMask,
        MOTION_NOTIFY_EVENT, PropMode, SELECTION_NOTIFY_EVENT, SelectionNotifyEvent, WindowClass,
    };
    use x11rb::protocol::xtest::ConnectionExt as _;
    use x11rb::wrapper::ConnectionExt as _;

    // winit has those alone that are there.
    let dir = std::env::temp_dir().join(format!("moving-files-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory");
    let wanted = ["a b", "c"].map(|name| dir.join(name));
    wanted
        .iter()
        .for_each(|path| std::fs::write(path, "x").expect("a file"));
    let (server, screen) = x11rb::connect(None).expect("an X server");
    let root = server.setup().roots[screen].root;
    let atom = |name: &str| {
        let atom = server.intern_atom(false, name.as_bytes()).expect("sent");
        atom.reply().expect("an atom").atom
    };
    let all = server.query_tree(root).expect("sent").reply();
    let name = |of| {
        let asked = server.get_property(false, of, AtomEnum::WM_NAME, AtomEnum::ANY, 0, 64);
        asked
            .expect("sent")
            .reply()
            .is_ok_and(|of| of.value == title.as_bytes())
    };
    let to = all
        .expect("the windows")
        .children
        .into_iter()
        .find(|of| name(*of));
    let to = to.expect("a window of the title");
    let own = server.generate_id().expect("a number");
    let (class, aux) = (WindowClass::INPUT_OUTPUT, CreateWindowAux::new());
    let made = server.create_window(0, own, root, 0, 0, 1, 1, 0, class, 0, &aux);
    made.expect("sent").check().expect("a window");
    let list = atom("text/uri-list");
    let set = server.set_selection_owner(own, atom("XdndSelection"), x11rb::CURRENT_TIME);
    set.expect("sent").check().expect("the selection");
    let at = server
        .translate_coordinates(to, root, 0, 0)
        .expect("sent")
        .reply();
    let at = at.expect("where it stands");
    let moves = |x: i16, y: i16| {
        let (x, y) = (at.dst_x + x, at.dst_y + y);
        let sent = server.xtest_fake_input(MOTION_NOTIFY_EVENT, 0, 0, root, x, y, 0);
        sent.expect("sent").check().expect("the server has XTEST");
        ((x as u32) << 16) | y as u32
    };
    let says = |name: &str, data: [u32; 5]| {
        let of = ClientMessageEvent::new(32, to, atom(name), data);
        let sent = server.send_event(false, to, EventMask::NO_EVENT, of);
        sent.expect("sent").check().expect("it is there");
    };
    let place = moves(40, 50);
    says("XdndEnter", [own, 5 << 24, list, 0, 0]);
    says("XdndPosition", [own, 0, place, 0, atom("XdndActionCopy")]);
    loop {
        let Event::SelectionRequest(asked) = server.wait_for_event().expect("the server") else {
            continue;
        };
        let names = ["a%20b", "c"].map(|name| format!("file://{}/{name}\r\n", dir.display()));
        let bytes = names.concat();
        let (window, property) = (asked.requestor, asked.property);
        let put =
            server.change_property8(PropMode::REPLACE, window, property, list, bytes.as_bytes());
        put.expect("sent").check().expect("it is there");
        let told = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: asked.time,
            requestor: asked.requestor,
            selection: asked.selection,
            target: asked.target,
            property,
        };
        let sent = server.send_event(false, window, EventMask::NO_EVENT, told);
        sent.expect("sent").check().expect("it is there");
        break;
    }
    heard.until("the files are over it", |said| match said {
        Said::Hears(_, Input::Files(files)) => (*files == wanted).then_some(()),
        _ => None,
    });
    let moved = |to: (f64, f64)| {
        move |said: &Said| match said {
            Said::Hears(_, Input::PointerMoved { x, y, .. }) => ((*x, *y) == to).then_some(()),
            _ => None,
        }
    };
    heard.until("at the pointer's place", moved((40.0, 50.0)));
    moves(60, 70);
    heard.until("and go with it", moved((60.0, 70.0)));
    says("XdndDrop", [own, 0, 0, 0, 0]);
    heard.until("until they are let go", |said| {
        matches!(said, Said::Hears(_, Input::Falls)).then_some(())
    });
    std::fs::remove_dir_all(&dir).expect("it is ours");
}

/// What a window manager does as a program asks for its window of this title to be the active one, where the X server has none, as one that
/// was started for a test.
#[cfg(target_os = "linux")]
fn manages(title: &str) {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, InputFocus};
    let (server, screen) = x11rb::connect(None).expect("an X server");
    let root = server.setup().roots[screen].root;
    let atom = server.intern_atom(false, b"_NET_SUPPORTING_WM_CHECK");
    let atom = atom.expect("sent").reply().expect("an atom").atom;
    let text = |of, name, kind| {
        let asked = server.get_property(false, of, name, kind, 0, 64);
        asked
            .expect("sent")
            .reply()
            .map_or(Vec::new(), |of| of.value)
    };
    if !text(root, atom, AtomEnum::ANY).is_empty() {
        return;
    }
    let all = server.query_tree(root).expect("sent").reply();
    let own = all
        .expect("the windows")
        .children
        .into_iter()
        .find(|of| text(*of, AtomEnum::WM_NAME.into(), AtomEnum::ANY) == title.as_bytes());
    let own = own.expect("a window of the title");
    let set = server.set_input_focus(InputFocus::PARENT, own, x11rb::CURRENT_TIME);
    set.expect("sent").check().expect("the window is seen");
}

/// The person types an `a`.
#[cfg(target_os = "linux")]
fn types() {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{KEY_PRESS_EVENT, KEY_RELEASE_EVENT};
    use x11rb::protocol::xtest::ConnectionExt;
    let (server, screen) = x11rb::connect(None).expect("an X server");
    let root = server.setup().roots[screen].root;
    // The place of KeyA on the keyboards that Linux's servers have.
    for kind in [KEY_PRESS_EVENT, KEY_RELEASE_EVENT] {
        let sent = server.xtest_fake_input(kind, 38, 0, root, 0, 0, 0);
        sent.expect("sent").check().expect("the server has XTEST");
    }
}

#[cfg(windows)]
fn types() {
    let script = "(New-Object -ComObject WScript.Shell).SendKeys('a')";
    ran(std::process::Command::new("powershell").args(["-NoProfile", "-Command", script]));
}

#[cfg(target_os = "macos")]
fn types() {
    let script = "tell application \"System Events\" to keystroke \"a\"";
    ran(std::process::Command::new("osascript").args(["-e", script]));
}

#[cfg(not(target_os = "linux"))]
fn ran(command: &mut std::process::Command) {
    let output = command.output().expect("the system has it");
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{command:?}: {said}");
}

fn opens(
    windows: &Windows<Says>,
    name: char,
    (at, size): (Option<(f64, f64)>, Option<[u32; 2]>),
    to: &Sender<Said>,
) -> Waker {
    let mut own = None;
    let title = titled(name);
    windows.open(Spec { title, at, size }, |waker| {
        own = Some(waker);
        let to = to.clone();
        Says { name, to }
    });
    own.expect("it was made")
}

fn drives(windows: &Windows<Says>) {
    let (to, said) = channel();
    let mut heard = Heard {
        said,
        all: Vec::new(),
    };
    let painted =
        |name| move |said: &Said| matches!(said, Said::Painted(of) if *of == name).then_some(());
    let a = opens(windows, 'A', (None, None), &to);
    heard.until("A is drawn", painted('A'));
    let place = (Some((120.0, 90.0)), Some([300, 200]));
    let b = opens(windows, 'B', place, &to);
    let inner = heard.until("B is open", |said| match said {
        Said::Opened('B', display) => Some(display.inner),
        _ => None,
    });
    assert_eq!((inner.width, inner.height), (300.0, 200.0));
    heard.until("B is drawn", painted('B'));
    heard.types_in('B', &b);
    heard.types_in('A', &a);
    a.close();
    b.wake();
    heard.until("B is drawn after A closed", painted('B'));
    heard.types_in('B', &b);
    let to = Rect {
        x: 160.0,
        y: 130.0,
        width: 420.0,
        height: 310.0,
    };
    b.stands(to);
    heard.until("B stands where it is told to", |said| match said {
        Said::Resized('B', of) => {
            let near = |a: f64, b: f64| (a - b).abs() <= 2.0;
            let of = of.outer;
            let is_there = near(of.x, to.x) && near(of.y, to.y);
            (is_there && near(of.width, to.width) && near(of.height, to.height)).then_some(())
        }
        _ => None,
    });
    #[cfg(windows)]
    windows_frame::holds(&titled('B'), &b, &mut heard);
    #[cfg(target_os = "linux")]
    carries(&titled('B'), &mut heard);
    b.close();
}

fn main() -> ExitCode {
    if cfg!(target_os = "linux") && std::env::var_os("DISPLAY").is_none() {
        println!("NOT RUN: no X server is named by DISPLAY");
        return ExitCode::SUCCESS;
    }
    let mut driver = None;
    run(|windows| {
        driver = Some(std::thread::spawn(move || {
            // The loop has the first thread and would go on.
            let ends = std::panic::AssertUnwindSafe(|| drives(&windows));
            if std::panic::catch_unwind(ends).is_err() {
                std::process::exit(1);
            }
        }));
    });
    let driver = driver.expect("the loop began").join();
    driver.expect("a failure ends the program");
    println!("two windows in the system's loop: ok");
    ExitCode::SUCCESS
}
