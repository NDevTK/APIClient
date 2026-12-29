//! A window and its clipboard in a session of Wayland beside another program, which is a second connection here: what each puts there the other
//! has, form by form, and one that stops half way brings nothing. The compositor is a sway without a screen that this starts. Where there is
//! none it says so, and fails on GitHub's runners. Linux alone.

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
    use std::path::Path;
    use std::process::{Command, ExitCode, Stdio};
    use std::sync::mpsc::channel;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use apiclient_window::clipboard::{self, Contents, Markup, Picture, Selection};
    use apiclient_window::{Cursor, CursorIcon, Display, Input, Part, Shell, Spec, run};
    use wayland_client::globals::{GlobalListContents, registry_queue_init};
    use wayland_client::protocol::{wl_pointer, wl_registry, wl_seat};
    use wayland_client::{
        Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop, event_created_child,
    };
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

    /// A white window, which says that it was pressed.
    struct White(std::sync::mpsc::Sender<bool>);

    impl Shell for White {
        fn input(&mut self, input: Input) -> bool {
            if matches!(input, Input::PointerButton { pressed: true, .. }) {
                self.0.send(true).expect("the test waits");
            }
            false
        }

        fn woken(&mut self) -> bool {
            false
        }

        fn opened(&mut self, _: Display) {}

        fn resized(&mut self, _: Display) {}

        fn paint(&mut self, target: &mut [u32], _: u32, _: u32, _: bool) -> Vec<Part> {
            target.fill(0x00FF_FFFF);
            self.0.send(false).expect("the test waits");
            Vec::new()
        }

        fn cursor(&self) -> Cursor {
            Cursor::Named(CursorIcon::Default)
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
            windows.open(spec, |_| White(says));
            std::thread::spawn(move || {
                let tried = std::panic::catch_unwind(|| tries(&said));
                // The loop has the first thread and would go on.
                std::process::exit(i32::from(tried.is_err()));
            });
        });
    }

    fn tries(said: &std::sync::mpsc::Receiver<bool>) {
        let on = Selection::Clipboard;
        let mut other = Program::new();
        assert!(!said.recv().expect("it is painted"));
        while !said.try_iter().any(|is_press| is_press) {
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

    delegate_noop!(Other: ignore wl_seat::WlSeat);
    delegate_noop!(Other: ignore manager::ZwlrDataControlManagerV1);
    delegate_noop!(Other: ignore pointers::ZwlrVirtualPointerManagerV1);
    delegate_noop!(Other: ignore pointer::ZwlrVirtualPointerV1);
}
