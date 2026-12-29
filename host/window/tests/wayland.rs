//! A window and its clipboard in a session of Wayland beside another program, which is a second connection here: what each puts there the other
//! has, form by form, and one that stops half way brings nothing; and what a person drags from one of them to the other. The compositor is a sway
//! without a screen that this starts. Where there is none it says so, and fails on GitHub's runners. Linux alone.

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    linux::main()
}

#[cfg(target_os = "linux")]
mod linux {
    use std::fs::{self, File};
    use std::io::{Read, Write};
    use std::os::fd::{AsFd, OwnedFd};
    use std::path::{Path, PathBuf};
    use std::process::{Command, ExitCode, Stdio};
    use std::sync::mpsc::{Receiver, channel};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use apiclient_window::clipboard::{self, Contents, Markup, Picture, Selection};
    use apiclient_window::{
        Carried, Cursor, CursorIcon, Display, Input, Part, Shell, Spec, Waker, effect, run,
    };
    use wayland_client::globals::{GlobalListContents, registry_queue_init};
    use wayland_client::protocol::wl_data_device_manager::DndAction;
    use wayland_client::protocol::{
        wl_buffer, wl_compositor, wl_data_device, wl_data_device_manager, wl_data_offer,
        wl_data_source, wl_pointer, wl_registry, wl_seat, wl_shm, wl_shm_pool, wl_surface,
    };
    use wayland_client::{
        Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum, delegate_noop,
        event_created_child,
    };
    use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};
    use wayland_protocols_wlr::data_control::v1::client::{
        zwlr_data_control_device_v1 as device, zwlr_data_control_manager_v1 as manager,
        zwlr_data_control_offer_v1 as offer, zwlr_data_control_source_v1 as source,
    };
    use wayland_protocols_wlr::virtual_pointer::v1::client::{
        zwlr_virtual_pointer_manager_v1 as pointers, zwlr_virtual_pointer_v1 as pointer,
    };

    const INSIDE: &str = "APICLIENT_TEST_SESSION";

    /// Starts the compositor and this program once more within it.
    pub fn main() -> ExitCode {
        if std::env::var_os(INSIDE).is_some() {
            inside();
            return ExitCode::SUCCESS;
        }
        let dir = std::env::temp_dir().join(format!("wayland-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("a directory");
        let own = std::os::unix::fs::PermissionsExt::from_mode(0o700);
        fs::set_permissions(&dir, own).expect("it is ours");
        fs::write(dir.join("config"), "xwayland disable\n").expect("a file");
        let mut sway = Command::new("sway");
        sway.arg("-c")
            .arg(dir.join("config"))
            .env("XDG_RUNTIME_DIR", &dir)
            .env("WLR_BACKENDS", "headless")
            .env("WLR_LIBINPUT_NO_DEVICES", "1")
            .env("WLR_RENDERER", "pixman")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .stderr(Stdio::null());
        let Ok(mut sway) = sway.spawn() else {
            println!("there is no sway here: nothing was tried");
            remove(&dir);
            return ExitCode::from(u8::from(std::env::var_os("CI").is_some()));
        };
        let by = Instant::now() + Duration::from_secs(20);
        while !dir.join("wayland-1").exists() && Instant::now() < by {
            std::thread::sleep(Duration::from_millis(50));
        }
        let own = std::env::current_exe().expect("this program");
        let status = Command::new(own)
            .env(INSIDE, "1")
            .env("XDG_RUNTIME_DIR", &dir)
            .env("WAYLAND_DISPLAY", "wayland-1")
            .env_remove("DISPLAY")
            .status();
        sway.kill().expect("it is ours");
        sway.wait().expect("it ended");
        remove(&dir);
        match status.expect("it ran").success() {
            true => ExitCode::SUCCESS,
            false => ExitCode::FAILURE,
        }
    }

    fn remove(dir: &Path) {
        if let Err(why) = fs::remove_dir_all(dir) {
            println!("{} stays: {why}", dir.display());
        }
    }

    #[derive(Debug, PartialEq)]
    enum Said {
        Painted,
        Pressed,
        Carries(Option<Box<Carried>>),
        Moved(f64, f64),
        Falls,
        Outside(Option<u32>),
        Released,
    }

    /// A white window, which says what it hears.
    struct White(std::sync::mpsc::Sender<Said>);

    impl Shell for White {
        fn input(&mut self, input: Input) -> bool {
            let said = match input {
                Input::PointerButton { pressed: true, .. } => Said::Pressed,
                Input::PointerButton { pressed: false, .. } => Said::Released,
                Input::Outside(of) => Said::Outside(of),
                Input::Carries(of) => Said::Carries(of),
                Input::PointerMoved { x, y, .. } => Said::Moved(x, y),
                Input::Falls => Said::Falls,
                _ => return false,
            };
            self.0.send(said).expect("the test waits");
            false
        }

        fn woken(&mut self) -> bool {
            false
        }

        fn opened(&mut self, _: Display) {}

        fn resized(&mut self, _: Display) {}

        fn paint(&mut self, target: &mut [u32], _: u32, _: u32, _: bool) -> Vec<Part> {
            target.fill(0x00FF_FFFF);
            self.0.send(Said::Painted).expect("the test waits");
            Vec::new()
        }

        fn cursor(&self) -> Cursor {
            Cursor::Named(CursorIcon::Default)
        }

        fn drag_does(&self) -> u32 {
            effect::MOVE
        }

        fn is_whole(&mut self) -> bool {
            true
        }

        fn closed(&mut self) {}
    }

    /// What another program has of the clipboard and of the text selected last.
    #[derive(Default)]
    struct Other {
        offers: [Option<offer::ZwlrDataControlOfferV1>; 2],
        /// Of its window: that it may be drawn, the number of a press on it, that a window takes what is dragged from it
        /// for a move, and that it has it.
        is_configured: bool,
        pressed: Option<u32>,
        is_taken: bool,
        is_finished: bool,
        /// What another program drags over its window, with the number of its coming, and that it fell there.
        over: Option<(u32, wl_data_offer::WlDataOffer)>,
        has_fallen: bool,
    }

    /// The forms of one, and what they are in a source. One that stalls sends the half of each and keeps the pipe.
    #[derive(Default)]
    struct Forms(Mutex<Vec<String>>);
    struct Gives {
        all: Vec<(&'static str, Vec<u8>)>,
        stalls: Option<Mutex<Vec<OwnedFd>>>,
    }

    struct Program {
        connection: Connection,
        queue: EventQueue<Other>,
        other: Other,
        manager: manager::ZwlrDataControlManagerV1,
        device: device::ZwlrDataControlDeviceV1,
        pointer: pointer::ZwlrVirtualPointerV1,
    }

    impl Program {
        fn new() -> Program {
            let connection = Connection::connect_to_env().expect("the compositor");
            let (globals, queue) = registry_queue_init::<Other>(&connection).expect("its globals");
            let handle = queue.handle();
            let seat: wl_seat::WlSeat = globals.bind(&handle, 1..=1, ()).expect("a seat");
            let manager: manager::ZwlrDataControlManagerV1 =
                globals.bind(&handle, 2..=2, ()).expect("sway has it");
            let hands: pointers::ZwlrVirtualPointerManagerV1 =
                globals.bind(&handle, 1..=1, ()).expect("sway has it");
            Program {
                device: manager.get_data_device(&seat, &handle, ()),
                pointer: hands.create_virtual_pointer(Some(&seat), &handle, ()),
                connection,
                queue,
                other: Other::default(),
                manager,
            }
        }

        fn hears(&mut self) {
            self.queue
                .roundtrip(&mut self.other)
                .expect("the compositor");
        }

        /// A press in the middle of the screen.
        fn presses(&mut self) {
            self.pointer.motion_absolute(1, 1, 1, 2, 2);
            self.pointer.frame();
            for state in [
                wl_pointer::ButtonState::Pressed,
                wl_pointer::ButtonState::Released,
            ] {
                self.pointer.button(2, 0x110, state);
                self.pointer.frame();
                self.hears();
            }
        }

        /// The pointer goes to half the height of the screen, so many hundredths across.
        fn moves(&mut self, across: u32) {
            self.pointer.motion_absolute(1, across, 50, 100, 100);
            self.pointer.frame();
            self.hears();
        }

        fn button(&mut self, state: wl_pointer::ButtonState) {
            self.pointer.button(2, 0x110, state);
            self.pointer.frame();
            self.hears();
        }

        /// The first thing that the window says of which `is` holds, while this program answers.
        fn until(&mut self, said: &Receiver<Said>, is: impl Fn(&Said) -> bool) -> Said {
            loop {
                match said.recv_timeout(Duration::from_millis(5)) {
                    Ok(of) if is(&of) => return of,
                    _ => self.hears(),
                }
            }
        }

        fn forms(&mut self, on: Selection) -> Vec<String> {
            self.hears();
            let offer = self.other.offers[on as usize].as_ref();
            let forms = offer.map(|of| of.data::<Forms>().expect("it has them").0.lock());
            forms.map_or(Vec::new(), |all| all.expect("not poisoned").clone())
        }

        fn takes(&mut self, on: Selection, form: &str) -> Vec<u8> {
            let (mut ours, theirs) = std::io::pipe().expect("a pipe");
            let offer = self.other.offers[on as usize]
                .as_ref()
                .expect("there is one");
            offer.receive(form.to_owned(), theirs.as_fd());
            self.connection.flush().expect("the compositor");
            drop(theirs);
            let mut all = Vec::new();
            ours.read_to_end(&mut all).expect("it comes");
            all
        }

        /// Puts these forms there, and answers who asks for them on a thread of its own.
        fn gives(&mut self, on: Selection, all: Vec<(&'static str, Vec<u8>)>, stalls: bool) {
            let names: Vec<_> = all.iter().map(|(name, _)| *name).collect();
            let stalls = stalls.then(Mutex::default);
            let source = self
                .manager
                .create_data_source(&self.queue.handle(), Arc::new(Gives { all, stalls }));
            names
                .iter()
                .for_each(|name| source.offer((*name).to_owned()));
            match on {
                Selection::Clipboard => self.device.set_selection(Some(&source)),
                Selection::Primary => self.device.set_primary_selection(Some(&source)),
            }
            self.hears();
        }

        /// What the window's side reads, while this program answers.
        fn is_read(&mut self, on: Selection) -> Contents {
            let (to, read) = channel();
            clipboard::read(on, clipboard::stamp(on), move |contents| {
                to.send(contents).expect("the test waits");
            });
            loop {
                match read.recv_timeout(Duration::from_millis(5)) {
                    Ok(contents) => return contents,
                    Err(_) => self.hears(),
                }
            }
        }
    }

    fn inside() {
        let (says, said) = channel();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(60));
            println!("the test takes too long");
            std::process::exit(1);
        });
        run(move |windows| {
            let spec = Spec {
                title: "white".to_owned(),
                at: None,
                size: None,
            };
            let (hands, waker) = channel();
            windows.open(spec, move |waker| {
                hands.send(waker).expect("the test waits");
                White(says)
            });
            std::thread::spawn(move || {
                let tries = || {
                    let waker = waker.recv().expect("the window opens");
                    tries(&said, &waker);
                };
                let tried = std::panic::catch_unwind(std::panic::AssertUnwindSafe(tries));
                // The loop has the first thread and would go on.
                std::process::exit(i32::from(tried.is_err()));
            });
        });
    }

    fn tries(said: &Receiver<Said>, waker: &Waker) {
        let on = Selection::Clipboard;
        let mut other = Program::new();
        assert_eq!(said.recv(), Ok(Said::Painted));
        while !said.try_iter().any(|of| of == Said::Pressed) {
            other.presses();
            std::thread::sleep(Duration::from_millis(50));
        }
        println!("the window is pressed");

        let own = Contents {
            text: Some("one \u{6F22}".to_owned()),
            html: Some(Markup {
                text: "<b>one</b>".to_owned(),
                part: Some([3, 6]),
            }),
            picture: Some(Picture {
                file: vec![7; 3_000_000],
                bitmap: None,
            }),
            custom: Some(b"own".to_vec()),
        };
        clipboard::write(on, own.clone()).expect("it holds the clipboard");
        let forms = other.forms(on);
        assert_eq!(forms[0], "text/plain;charset=utf-8");
        for form in &forms {
            let had = other.takes(on, form);
            let is = match &form[..] {
                "text/html" => b"<b>one</b>".to_vec(),
                "image/png" => vec![7; 3_000_000],
                "chromium/x-web-custom-data" => b"own".to_vec(),
                _ => "one \u{6F22}".into(),
            };
            assert!(had == is, "{form} of {} bytes", had.len());
        }
        println!("another program has {forms:?}");
        assert_eq!(other.is_read(on), own, "what is ours is read as it was");

        let gives = vec![
            ("text/plain;charset=utf-8", "two \u{6F22}".into()),
            ("text/html", b"\xFF\xFE<\0i\0>\0".to_vec()),
            ("image/png", vec![9; 2_000_000]),
            ("chromium/x-web-custom-data", b"theirs".to_vec()),
        ];
        other.gives(on, gives, false);
        let read = other.is_read(on);
        assert_eq!(read.text.as_deref(), Some("two \u{6F22}"));
        assert_eq!(read.html.expect("markup").text, "<i>");
        assert!(read.picture.expect("a picture").file == vec![9; 2_000_000]);
        assert_eq!(read.custom.as_deref(), Some(&b"theirs"[..]));
        println!("the window has what another program copied");

        let stamp = clipboard::stamp(on);
        other.gives(on, vec![("text/plain", b"three".to_vec())], false);
        assert_eq!(
            other.is_read(on).text.as_deref(),
            Some("three"),
            "a text without a charset"
        );
        let (to, late) = channel();
        clipboard::read(on, stamp, move |of| to.send(of).expect("the test waits"));
        let late = late.recv_timeout(Duration::from_secs(5));
        assert_eq!(late, Ok(Contents::default()), "it was another's meanwhile");

        other.gives(on, vec![("STRING", b"caf\xE9".to_vec())], false);
        assert_eq!(other.is_read(on).text.as_deref(), Some("caf\u{e9}"));
        let long = vec![b'a'; clipboard::MOST + 1];
        other.gives(on, vec![("text/plain;charset=utf-8", long)], false);
        assert_eq!(
            other.is_read(on),
            Contents::default(),
            "more than may be read"
        );
        other.gives(on, vec![("text/plain", b"half of it".to_vec())], true);
        assert_eq!(other.is_read(on), Contents::default(), "half is nothing");
        println!("no more than there may be, and nothing by halves");

        let on = Selection::Primary;
        clipboard::write(on, Contents::of_text("selected")).expect("it holds it");
        assert!(other.forms(on).contains(&"UTF8_STRING".to_owned()));
        assert_eq!(other.takes(on, "UTF8_STRING"), b"selected");
        other.gives(on, vec![("UTF8_STRING", b"theirs".to_vec())], false);
        assert_eq!(other.is_read(on).text.as_deref(), Some("theirs"));
        println!("the text that is selected goes both ways");
        drags(&mut other, said, waker);
    }

    /// The other program has a window too, which the compositor puts beside the first, and the person drags files from there.
    fn drags(other: &mut Program, said: &Receiver<Said>, waker: &Waker) {
        let handle = other.queue.handle();
        let (globals, _) = registry_queue_init::<Other>(&other.connection).expect("its globals");
        let compositor: wl_compositor::WlCompositor =
            globals.bind(&handle, 4..=4, ()).expect("a compositor");
        let shell: xdg_wm_base::XdgWmBase = globals.bind(&handle, 1..=1, ()).expect("a shell");
        let shm: wl_shm::WlShm = globals.bind(&handle, 1..=1, ()).expect("memory");
        let seat: wl_seat::WlSeat = globals.bind(&handle, 1..=1, ()).expect("a seat");
        let _pointer = seat.get_pointer(&handle, ());
        let devices: wl_data_device_manager::WlDataDeviceManager =
            globals.bind(&handle, 3..=3, ()).expect("it has it");
        let device = devices.get_data_device(&seat, &handle, ());
        let surface = compositor.create_surface(&handle, ());
        let own = shell.get_xdg_surface(&surface, &handle, ());
        let _toplevel = own.get_toplevel(&handle, ());
        surface.commit();
        while !other.other.is_configured {
            other.hears();
        }
        // As large as the screen, of which its half shows a part.
        const SIZE: [i32; 2] = [1280, 720];
        const BYTES: i32 = SIZE[0] * SIZE[1] * 4;
        let path = std::env::temp_dir().join(format!("wayland-{}-pixels", std::process::id()));
        let pixels = vec![0xFF; BYTES as usize];
        fs::write(&path, pixels).expect("a file");
        let file = File::options().read(true).write(true).open(&path);
        let file = file.expect("it is there");
        fs::remove_file(&path).expect("it is ours");
        let pool = shm.create_pool(file.as_fd(), BYTES, &handle, ());
        let format = wl_shm::Format::Xrgb8888;
        let buffer = pool.create_buffer(0, SIZE[0], SIZE[1], SIZE[0] * 4, format, &handle, ());
        surface.attach(Some(&buffer), 0, 0);
        surface.commit();
        other.hears();

        let files = Carried {
            files: ["/tmp/a b", "/tmp/c"].map(PathBuf::from).to_vec(),
            allowed: effect::COPY | effect::MOVE,
            ..Carried::default()
        };
        let list = b"file:///tmp/a%20b\r\nfile:///tmp/c\r\n".to_vec();
        let text = b"/tmp/a b".to_vec();
        let link = Carried {
            files: Vec::new(),
            contents: Contents {
                html: Some(Markup {
                    text: "<a>\u{e9}</a>".to_owned(),
                    part: None,
                }),
                ..Contents::of_text("\u{e9}")
            },
            address: Some("https://a.test/".to_owned()),
            ..files.clone()
        };
        let all = [
            (vec![("text/uri-list", list), ("text/plain", text)], files),
            (
                vec![
                    ("text/plain", "\u{e9}".into()),
                    ("text/html", "<a>\u{e9}</a>".into()),
                    ("text/uri-list", b"https://a.test/\r\n".to_vec()),
                ],
                link,
            ),
        ];
        for (all, wanted) in all {
            let gives = Arc::new(Gives { all, stalls: None });
            let source = devices.create_data_source(&handle, Arc::clone(&gives));
            let names = gives.all.iter();
            names.for_each(|of| source.offer(of.0.to_owned()));
            source.set_actions(DndAction::Copy | DndAction::Move);
            (other.other.is_taken, other.other.is_finished) = (false, false);
            let by = Instant::now() + Duration::from_secs(10);
            while other.other.pressed.is_none() {
                assert!(Instant::now() < by, "its window is pressed");
                other.moves(75);
                other.button(wl_pointer::ButtonState::Pressed);
                if other.other.pressed.is_none() {
                    other.button(wl_pointer::ButtonState::Released);
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            let serial = other.other.pressed.take().expect("just seen");
            device.start_drag(Some(&source), &surface, None, serial);
            other.hears();
            let _ = said.try_iter().count();
            other.moves(20);
            let carries = Said::Carries(Some(Box::new(wanted)));
            other.until(said, |of| *of == carries);
            let place = other.until(said, |of| matches!(of, Said::Moved(..)));
            other.moves(25);
            let further = other.until(said, |of| matches!(of, Said::Moved(..)));
            let (Said::Moved(from, _), Said::Moved(to, _)) = (place, further) else {
                unreachable!("just seen");
            };
            assert!(from > 0.0 && to > from, "{from} {to}");
            while !other.other.is_taken {
                other.hears();
            }
            other.button(wl_pointer::ButtonState::Released);
            other.until(said, |of| *of == Said::Falls);
            while !other.other.is_finished {
                other.hears();
            }
        }
        println!("what is dragged out of another program comes over the window and falls there");
        goes_out(other, said, waker);
    }

    /// The shell of the first window has a link dragged, which falls on the other program's window, and then on its own.
    fn goes_out(other: &mut Program, said: &Receiver<Said>, waker: &Waker) {
        let carried = Carried {
            contents: Contents::of_text("\u{e9}"),
            address: Some("https://a.test/".to_owned()),
            files: Vec::new(),
            allowed: effect::COPY | effect::MOVE,
        };
        let begins = |other: &mut Program| {
            other.moves(20);
            let _ = said.try_iter().count();
            other.button(wl_pointer::ButtonState::Pressed);
            other.until(said, |of| *of == Said::Pressed);
            assert!(waker.drags(Some(carried.clone())), "the window is open");
            other.other.over = None;
            other.moves(75);
            other.until(said, |of| *of == Said::Outside(Some(0)));
            let (serial, offer) = loop {
                match other.other.over.take() {
                    Some(over) => break over,
                    None => other.hears(),
                }
            };
            offer.accept(serial, Some("text/uri-list".to_owned()));
            offer.set_actions(DndAction::Copy, DndAction::Copy);
            other.until(said, |of| *of == Said::Outside(Some(effect::COPY)));
            offer
        };
        let offer = begins(other);
        other.other.has_fallen = false;
        other.button(wl_pointer::ButtonState::Released);
        while !other.other.has_fallen {
            other.hears();
        }
        for (form, wanted) in [
            ("text/uri-list", "https://a.test/\r\n"),
            ("text/plain;charset=utf-8", "\u{e9}"),
        ] {
            let (mut ours, theirs) = std::io::pipe().expect("a pipe");
            offer.receive(form.to_owned(), theirs.as_fd());
            other.connection.flush().expect("the compositor");
            drop(theirs);
            let mut had = String::new();
            ours.read_to_string(&mut had).expect("it comes");
            assert_eq!(had, wanted);
        }
        offer.finish();
        other.until(said, |of| *of == Said::Outside(Some(effect::COPY)));
        other.until(said, |of| *of == Said::Released);
        println!("what the shell has dragged falls on another program");

        begins(other);
        let _ = said.try_iter().count();
        other.moves(25);
        let next = |other: &mut Program| {
            other.until(said, |of| {
                *of != Said::Painted && *of != Said::Outside(Some(0))
            })
        };
        assert_eq!(next(other), Said::Outside(None));
        assert!(matches!(next(other), Said::Moved(x, _) if x > 0.0));
        // The compositor hears meanwhile that the window takes it.
        for _ in 0..20 {
            other.hears();
            std::thread::sleep(Duration::from_millis(10));
        }
        other.button(wl_pointer::ButtonState::Released);
        let last = other.until(said, |of| !matches!(of, Said::Moved(..) | Said::Painted));
        assert_eq!(last, Said::Released, "the shell has the pointer there");
        println!("and comes back to its own window as if it had never left");
    }

    impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Other {
        fn event(
            _: &mut Other,
            _: &wl_registry::WlRegistry,
            _: wl_registry::Event,
            _: &GlobalListContents,
            _: &Connection,
            _: &QueueHandle<Other>,
        ) {
        }
    }

    impl Dispatch<device::ZwlrDataControlDeviceV1, ()> for Other {
        fn event(
            own: &mut Other,
            _: &device::ZwlrDataControlDeviceV1,
            event: device::Event,
            (): &(),
            _: &Connection,
            _: &QueueHandle<Other>,
        ) {
            match event {
                device::Event::Selection { id } => own.offers[0] = id,
                device::Event::PrimarySelection { id } => own.offers[1] = id,
                _ => {}
            }
        }

        event_created_child!(Other, device::ZwlrDataControlDeviceV1, [
            device::EVT_DATA_OFFER_OPCODE => (offer::ZwlrDataControlOfferV1, Forms::default()),
        ]);
    }

    impl Dispatch<offer::ZwlrDataControlOfferV1, Forms> for Other {
        fn event(
            _: &mut Other,
            _: &offer::ZwlrDataControlOfferV1,
            event: offer::Event,
            forms: &Forms,
            _: &Connection,
            _: &QueueHandle<Other>,
        ) {
            if let offer::Event::Offer { mime_type } = event {
                forms.0.lock().expect("not poisoned").push(mime_type);
            }
        }
    }

    impl Dispatch<source::ZwlrDataControlSourceV1, Arc<Gives>> for Other {
        fn event(
            _: &mut Other,
            _: &source::ZwlrDataControlSourceV1,
            event: source::Event,
            gives: &Arc<Gives>,
            _: &Connection,
            _: &QueueHandle<Other>,
        ) {
            let source::Event::Send { mime_type, fd } = event else {
                return;
            };
            let gives = gives.clone();
            // Who reads may be behind this thread.
            std::thread::spawn(move || {
                let (_, bytes) = gives
                    .all
                    .iter()
                    .find(|(name, _)| *name == mime_type)
                    .expect("offered");
                let mut to = File::from(fd);
                match &gives.stalls {
                    None => _ = to.write_all(bytes),
                    Some(kept) => {
                        to.write_all(&bytes[..bytes.len() / 2]).expect("it is read");
                        kept.lock().expect("not poisoned").push(to.into());
                    }
                }
            });
        }
    }

    impl Dispatch<wl_data_source::WlDataSource, Arc<Gives>> for Other {
        fn event(
            own: &mut Other,
            _: &wl_data_source::WlDataSource,
            event: wl_data_source::Event,
            gives: &Arc<Gives>,
            _: &Connection,
            _: &QueueHandle<Other>,
        ) {
            match event {
                wl_data_source::Event::Send { fd, mime_type } => {
                    let form = gives.all.iter().find(|of| of.0 == mime_type);
                    let bytes = &form.expect("it was offered").1;
                    File::from(fd).write_all(bytes).expect("it is read");
                }
                wl_data_source::Event::Action { dnd_action } => {
                    own.is_taken = dnd_action == WEnum::Value(DndAction::Move);
                }
                wl_data_source::Event::DndFinished => own.is_finished = true,
                _ => {}
            }
        }
    }

    impl Dispatch<wl_pointer::WlPointer, ()> for Other {
        fn event(
            own: &mut Other,
            _: &wl_pointer::WlPointer,
            event: wl_pointer::Event,
            (): &(),
            _: &Connection,
            _: &QueueHandle<Other>,
        ) {
            if let wl_pointer::Event::Button {
                serial,
                state: WEnum::Value(wl_pointer::ButtonState::Pressed),
                ..
            } = event
            {
                own.pressed = Some(serial);
            }
        }
    }

    impl Dispatch<xdg_surface::XdgSurface, ()> for Other {
        fn event(
            own: &mut Other,
            surface: &xdg_surface::XdgSurface,
            event: xdg_surface::Event,
            (): &(),
            _: &Connection,
            _: &QueueHandle<Other>,
        ) {
            if let xdg_surface::Event::Configure { serial } = event {
                surface.ack_configure(serial);
                own.is_configured = true;
            }
        }
    }

    impl Dispatch<xdg_wm_base::XdgWmBase, ()> for Other {
        fn event(
            _: &mut Other,
            shell: &xdg_wm_base::XdgWmBase,
            event: xdg_wm_base::Event,
            (): &(),
            _: &Connection,
            _: &QueueHandle<Other>,
        ) {
            if let xdg_wm_base::Event::Ping { serial } = event {
                shell.pong(serial);
            }
        }
    }

    impl Dispatch<wl_data_device::WlDataDevice, ()> for Other {
        fn event(
            own: &mut Other,
            _: &wl_data_device::WlDataDevice,
            event: wl_data_device::Event,
            (): &(),
            _: &Connection,
            _: &QueueHandle<Other>,
        ) {
            match event {
                wl_data_device::Event::Enter { serial, id, .. } => {
                    own.over = id.map(|id| (serial, id));
                }
                wl_data_device::Event::Drop => own.has_fallen = true,
                _ => {}
            }
        }

        event_created_child!(Other, wl_data_device::WlDataDevice, [
            wl_data_device::EVT_DATA_OFFER_OPCODE => (wl_data_offer::WlDataOffer, ()),
        ]);
    }

    delegate_noop!(Other: ignore wl_data_offer::WlDataOffer);
    delegate_noop!(Other: ignore wl_data_device_manager::WlDataDeviceManager);
    delegate_noop!(Other: ignore wl_compositor::WlCompositor);
    delegate_noop!(Other: ignore wl_surface::WlSurface);
    delegate_noop!(Other: ignore wl_shm::WlShm);
    delegate_noop!(Other: ignore wl_shm_pool::WlShmPool);
    delegate_noop!(Other: ignore wl_buffer::WlBuffer);
    delegate_noop!(Other: ignore xdg_toplevel::XdgToplevel);
    delegate_noop!(Other: ignore wl_seat::WlSeat);
    delegate_noop!(Other: ignore manager::ZwlrDataControlManagerV1);
    delegate_noop!(Other: ignore pointers::ZwlrVirtualPointerManagerV1);
    delegate_noop!(Other: ignore pointer::ZwlrVirtualPointerV1);
}
