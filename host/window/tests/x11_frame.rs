//! The frame that the shell draws on X11, beside a window manager that says what Mutter does and keeps what it is told: how much larger the window
//! is than the shell, its shadow and its round corners, whose the pointer is, and what the manager is asked for. The X server is an Xvfb that this
//! starts. Where there is none it says so, and fails on GitHub's runners. Linux alone.

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    linux::main()
}

#[cfg(target_os = "linux")]
mod linux {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, ExitCode, Stdio};
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::{Duration, Instant};

    use apiclient_window::{
        Buttons, Cursor, CursorIcon, Display, Frame, Frames, Input, Part, Shell, Spec, Windows, run,
    };
    use x11rb::connection::Connection;
    use x11rb::protocol::Event;
    use x11rb::protocol::shape::{ConnectionExt as _, SK};
    use x11rb::protocol::xproto::{
        AtomEnum, BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, ChangeWindowAttributesAux,
        ConfigureWindowAux, ConnectionExt as _, CreateWindowAux, EventMask, ImageFormat,
        MOTION_NOTIFY_EVENT, PropMode, WindowClass,
    };
    use x11rb::protocol::xtest::ConnectionExt as _;
    use x11rb::rust_connection::RustConnection;
    use x11rb::wrapper::ConnectionExt as _;

    const INSIDE: &str = "APICLIENT_TEST_SERVER";

    /// Starts the X server and this program once more with it.
    pub fn main() -> ExitCode {
        if std::env::var_os(INSIDE).is_some() {
            return inside();
        }
        let mut server = Command::new("Xvfb");
        server.args(["-displayfd", "1", "-screen", "0", "1280x1024x24"]);
        let Ok(mut server) = server.stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else {
            println!("there is no Xvfb here: nothing was tried");
            return ExitCode::from(u8::from(std::env::var_os("CI").is_some()));
        };
        let mut number = String::new();
        let said = server.stdout.take().expect("it is a pipe");
        let read = BufReader::new(said).read_line(&mut number);
        read.expect("the server says its number");
        let own = std::env::current_exe().expect("this program");
        let status = Command::new(own)
            .env(INSIDE, "1")
            .env("DISPLAY", format!(":{}", number.trim()))
            .env_remove("WAYLAND_DISPLAY")
            .status();
        server.kill().expect("it is ours");
        server.wait().expect("it ended");
        match status.expect("it ran").success() {
            true => ExitCode::SUCCESS,
            false => ExitCode::FAILURE,
        }
    }

    x11rb::atom_manager! {
        Atoms: AtomsCookie {
            UTF8_STRING,
            _GTK_FRAME_EXTENTS,
            _GTK_SHOW_WINDOW_MENU,
            _NET_SUPPORTED,
            _NET_SUPPORTING_WM_CHECK,
            _NET_WM_CM_S0,
            _NET_WM_MOVERESIZE,
            _NET_WM_NAME,
            _NET_WM_OPAQUE_REGION,
            _NET_WM_STATE,
            _NET_WM_STATE_MAXIMIZED_HORZ,
            _NET_WM_STATE_MAXIMIZED_VERT,
        }
    }

    /// The manager, which has no wishes of its own.
    struct Manager {
        c: RustConnection,
        root: u32,
        atoms: Atoms,
    }

    impl Manager {
        fn new() -> Manager {
            let (c, screen) = x11rb::connect(None).expect("the server");
            let root = c.setup().roots[screen].root;
            let atoms = Atoms::new(&c).expect("sent").reply().expect("atoms");
            let own = c.generate_id().expect("an id");
            let (depth, kind) = (x11rb::COPY_DEPTH_FROM_PARENT, WindowClass::INPUT_ONLY);
            let aux = CreateWindowAux::new();
            c.create_window(depth, own, root, 0, 0, 1, 1, 0, kind, 0, &aux)
                .expect("sent");
            let (all, is) = (PropMode::REPLACE, atoms._NET_SUPPORTING_WM_CHECK);
            for of in [root, own] {
                c.change_property32(all, of, is, AtomEnum::WINDOW, &[own])
                    .expect("sent");
            }
            let (name, text) = (atoms._NET_WM_NAME, atoms.UTF8_STRING);
            c.change_property8(all, own, name, text, b"Mutter")
                .expect("sent");
            let knows = [
                atoms._GTK_FRAME_EXTENTS,
                atoms._NET_WM_MOVERESIZE,
                atoms._NET_WM_STATE,
                atoms._NET_WM_STATE_MAXIMIZED_HORZ,
                atoms._NET_WM_STATE_MAXIMIZED_VERT,
            ];
            c.change_property32(all, root, atoms._NET_SUPPORTED, AtomEnum::ATOM, &knows)
                .expect("sent");
            c.set_selection_owner(own, atoms._NET_WM_CM_S0, x11rb::CURRENT_TIME)
                .expect("sent");
            let hears = ChangeWindowAttributesAux::new().event_mask(EventMask::SUBSTRUCTURE_NOTIFY);
            c.change_window_attributes(root, &hears).expect("sent");
            c.sync().expect("the server");
            Manager { c, root, atoms }
        }

        /// The person's hand: the pointer goes to a place of the screen, or a button down or up.
        fn hand(&self, kind: u8, button: u8, [x, y]: [i16; 2]) {
            self.c
                .xtest_fake_input(kind, button, 0, self.root, x, y, 0)
                .expect("sent");
            self.c.sync().expect("the server");
        }

        /// What a program asks for next by this name, and for which window.
        fn asked(&self, name: u32) -> (u32, [u32; 5]) {
            let by = Instant::now() + SOON;
            while Instant::now() < by {
                match self.c.poll_for_event().expect("the server") {
                    Some(Event::ClientMessage(of)) if of.type_ == name => {
                        return (of.window, of.data.as_data32());
                    }
                    Some(_) => {}
                    None => std::thread::sleep(Duration::from_millis(10)),
                }
            }
            panic!("nobody asked for it");
        }

        fn numbers(&self, window: u32, name: u32) -> Vec<u32> {
            let of = self
                .c
                .get_property(false, window, name, AtomEnum::ANY, 0, 64);
            let of = of.expect("sent").reply().expect("a window");
            of.value32().into_iter().flatten().collect()
        }

        /// The pixels of the window from there on.
        fn pixels(&self, window: u32, [x, y]: [i16; 2], count: u16) -> Vec<u32> {
            let (all, kind) = (!0, ImageFormat::Z_PIXMAP);
            let of = self
                .c
                .get_image(kind, window, x, y, count, 1, all)
                .expect("sent");
            let bytes = of.reply().expect("a window that is seen").data;
            let all = bytes.as_chunks::<4>().0.iter();
            all.map(|of| u32::from_le_bytes(*of)).collect()
        }
    }

    #[derive(Debug)]
    enum Said {
        Stands(Display),
        Painted([u32; 2]),
        Hears(Input),
    }

    struct Blue(Sender<Said>);

    impl Shell for Blue {
        fn input(&mut self, input: Input) -> bool {
            let _ = self.0.send(Said::Hears(input));
            false
        }

        fn woken(&mut self) -> bool {
            false
        }

        fn opened(&mut self, display: Display) {
            let _ = self.0.send(Said::Stands(display));
        }

        fn resized(&mut self, display: Display) {
            let _ = self.0.send(Said::Stands(display));
        }

        fn paint(&mut self, target: &mut [u32], width: u32, height: u32, _: bool) -> Vec<Part> {
            target.fill(BLUE);
            let _ = self.0.send(Said::Painted([width, height]));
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

    const BLUE: u32 = 0x0000_00ff;
    const SOON: Duration = Duration::from_secs(20);

    fn until<T>(said: &Receiver<Said>, what: &str, is: impl Fn(&Said) -> Option<T>) -> T {
        let (by, mut all) = (Instant::now() + SOON, Vec::new());
        loop {
            let left = by.saturating_duration_since(Instant::now());
            let of = said.recv_timeout(left);
            let of = of.unwrap_or_else(|_| panic!("no {what}; the window said: {all:#?}"));
            if let Some(found) = is(&of) {
                println!("{what}");
                return found;
            }
            all.push(of);
        }
    }

    fn drives(windows: &Windows<Blue>, manager: &Manager) {
        let (to, said) = channel();
        let mut own = None;
        let spec = Spec {
            title: "blue".to_owned(),
            at: Some((100.0, 80.0)),
            size: Some([300, 200]),
        };
        windows.open(spec, |waker| {
            own = Some(waker);
            Blue(to)
        });
        let waker = own.expect("it was made");
        let stands = |of: &Said| match of {
            Said::Stands(display) => Some(*display),
            _ => None,
        };
        let first = until(&said, "it stands", stands);
        let four = |of: apiclient_window::Rect| [of.x, of.y, of.width, of.height];
        assert_eq!(four(first.outer), [100.0, 80.0, 332.0, 242.0]);
        assert_eq!(four(first.inner), [116.0, 90.0, 300.0, 200.0]);
        let is_shells = |of: &Display, is: bool| matches!(of.frame, Frame::Shell { is_large, buttons: Buttons::Own } if is_large == is);
        assert!(is_shells(&first, false));
        let is_painted =
            |size| move |of: &Said| matches!(of, Said::Painted(own) if *own == size).then_some(());
        until(&said, "it is drawn", is_painted([300, 200]));

        // The pointer is the shell's within, at the shell's own places, and before that the manager's.
        manager.hand(MOTION_NOTIFY_EVENT, 0, [116 + 20, 90 + 30]);
        until(&said, "the pointer is over the shell", |of| match of {
            Said::Hears(Input::PointerMoved { x, y, .. }) => {
                (*x, *y).eq(&(20.0, 30.0)).then_some(())
            }
            _ => None,
        });
        manager.hand(MOTION_NOTIFY_EVENT, 0, [116 + 300 + 4, 90 + 100]);
        until(&said, "and has left it at its edge", |of| {
            matches!(of, Said::Hears(Input::PointerLeft { .. })).then_some(())
        });
        manager.hand(BUTTON_PRESS_EVENT, 1, [0, 0]);
        const RIGHT: u32 = 3;
        const MOVES: u32 = 8;
        let atoms = &manager.atoms;
        let (window, asked) = manager.asked(atoms._NET_WM_MOVERESIZE);
        assert_eq!(asked[2], RIGHT, "the manager sizes it");
        manager.hand(BUTTON_RELEASE_EVENT, 1, [0, 0]);

        assert_eq!(
            manager.numbers(window, atoms._GTK_FRAME_EXTENTS),
            [16, 16, 10, 32]
        );
        let hold = manager.c.shape_get_rectangles(window, SK::INPUT);
        let hold = hold.expect("sent").reply().expect("a shape").rectangles;
        let hold: Vec<_> = hold
            .iter()
            .map(|of| (of.x, of.y, of.width, of.height))
            .collect();
        assert_eq!(hold, [(6, 0, 320, 220)]);

        let solid = manager.numbers(window, atoms._NET_WM_OPAQUE_REGION);
        assert_eq!(solid, [24, 10, 284, 8, 16, 18, 300, 192]);

        // A row through the middle: the shadow, darker towards the window, the line, and the shell.
        let row = manager.pixels(window, [0, 110], 20);
        let dark: Vec<u32> = row[..16].iter().map(|of| of >> 24).collect();
        assert!(row[..16].iter().all(|of| of & 0x00ff_ffff == 0), "{row:x?}");
        assert!(dark.is_sorted() && dark[0] < dark[14], "{dark:?}");
        assert!(dark[15] > dark[14] + 20, "{dark:?}");
        assert_eq!(row[16..], [0xff00_00ff; 4]);
        // The upper corners let through what is below, and the lower ones do not.
        for x in [16, 16 + 299] {
            let upper = manager.pixels(window, [x, 10], 1)[0];
            assert!(upper >> 24 < 0x80 && upper & 0xff == 0, "{upper:x}");
            assert_eq!(manager.pixels(window, [x, 10 + 199], 1), [0xff00_00ff]);
        }
        let round = manager.pixels(window, [16 + 5, 10], 1)[0];
        assert!((1..0xff).contains(&(round & 0xff)), "{round:x}");
        assert!(round >> 24 >= round & 0xff, "it is multiplied: {round:x}");

        // What the shell has the manager do.
        manager.hand(MOTION_NOTIFY_EVENT, 0, [116 + 50, 90 + 10]);
        manager.hand(BUTTON_PRESS_EVENT, 1, [0, 0]);
        until(&said, "it is pressed", |of| {
            matches!(of, Said::Hears(Input::PointerButton { pressed: true, .. })).then_some(())
        });
        waker.frames(Frames::Moves);
        assert_eq!(manager.asked(atoms._NET_WM_MOVERESIZE).1[2], MOVES);
        manager.hand(BUTTON_RELEASE_EVENT, 1, [0, 0]);
        manager.hand(BUTTON_PRESS_EVENT, 3, [0, 0]);
        until(&said, "it is pressed for its menu", |of| {
            matches!(of, Said::Hears(Input::PointerButton { pressed: true, .. })).then_some(())
        });
        waker.frames(Frames::Menu(50.0, 10.0));
        std::thread::sleep(Duration::from_millis(200));
        manager.hand(BUTTON_RELEASE_EVENT, 3, [0, 0]);
        let (_, menu) = manager.asked(atoms._GTK_SHOW_WINDOW_MENU);
        assert_eq!(menu[1..3], [166, 100]);

        waker.frames(Frames::Enlarges);
        manager.asked(atoms._NET_WM_STATE);
        let large = [
            atoms._NET_WM_STATE_MAXIMIZED_HORZ,
            atoms._NET_WM_STATE_MAXIMIZED_VERT,
        ];
        let (all, state) = (PropMode::REPLACE, atoms._NET_WM_STATE);
        let c = &manager.c;
        c.change_property32(all, window, state, AtomEnum::ATOM, &large)
            .expect("sent");
        let fills = ConfigureWindowAux::new().x(0).y(0).width(1280).height(1000);
        c.configure_window(window, &fills).expect("sent");
        c.flush().expect("the server");
        until(&said, "it is large, without a rim", |of| match of {
            Said::Stands(of) => (is_shells(of, true) && of.outer.width == 1280.0)
                .then(|| assert_eq!(four(of.inner), four(of.outer))),
            _ => None,
        });
        until(&said, "and is drawn so", is_painted([1280, 1000]));
        assert!(manager.numbers(window, atoms._GTK_FRAME_EXTENTS).is_empty());
        waker.close();
    }

    fn inside() -> ExitCode {
        let manager = Manager::new();
        let mut driver = None;
        run(|windows| {
            driver = Some(std::thread::spawn(move || {
                // The loop has the first thread and would go on.
                let ends = std::panic::AssertUnwindSafe(|| drives(&windows, &manager));
                if std::panic::catch_unwind(ends).is_err() {
                    std::process::exit(1);
                }
            }));
        });
        let driver = driver.expect("the loop began").join();
        driver.expect("a failure ends the program");
        println!("a frame of the shell's on X11: ok");
        ExitCode::SUCCESS
    }
}
