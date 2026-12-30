//! Another program that takes what the shell has dragged: the target's side of XDND, version 5, in a window beside ours.

use apiclient_window::clipboard::{Contents, Markup};
use apiclient_window::{Button, Carried, Input, Waker, effect};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, ClientMessageEvent, ConnectionExt,
    CreateWindowAux, EventMask, MOTION_NOTIFY_EVENT, PropMode, Window, WindowClass,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::x11_drops::window;
use crate::{Heard, Said};

struct Other {
    server: RustConnection,
    root: Window,
    own: Window,
}

impl Other {
    fn atom(&self, name: &str) -> Atom {
        let atom = self.server.intern_atom(false, name.as_bytes());
        atom.expect("sent").reply().expect("an atom").atom
    }

    fn does(&self, kind: u8, detail: u8, [x, y]: [i16; 2]) {
        let sent = self
            .server
            .xtest_fake_input(kind, detail, 0, self.root, x, y, 0);
        sent.expect("sent").check().expect("the server has XTEST");
    }

    /// The next message of this name for it.
    fn hears(&self, name: &str) -> [u32; 5] {
        let name = self.atom(name);
        loop {
            if let Event::ClientMessage(of) = self.server.wait_for_event().expect("the server")
                && of.type_ == name
            {
                return of.data.as_data32();
            }
        }
    }

    fn says(&self, to: Window, name: &str, data: [u32; 5]) {
        let of = ClientMessageEvent::new(32, to, self.atom(name), data);
        let sent = self.server.send_event(false, to, EventMask::NO_EVENT, of);
        sent.expect("sent").check().expect("it is there");
    }

    /// What the source has in this form.
    fn has(&self, form: &str, time: u32) -> Vec<u8> {
        let [form, selection] = [form, "XdndSelection"].map(|name| self.atom(name));
        let asked = self
            .server
            .convert_selection(self.own, selection, form, form, time);
        asked.expect("sent").check().expect("it is its own");
        loop {
            if let Event::SelectionNotify(of) = self.server.wait_for_event().expect("the server") {
                assert_eq!((of.target, of.property), (form, form), "it was offered");
                break;
            }
        }
        let (own, any) = (self.own, AtomEnum::ANY);
        let got = self.server.get_property(true, own, form, any, 0, 1 << 20);
        got.expect("sent").reply().expect("it came").value
    }
}

/// A link goes out of the window of this title and falls on the other program's.
pub fn goes(title: &str, waker: &Waker, heard: &mut Heard) {
    let (server, screen) = x11rb::connect(None).expect("an X server");
    let root = server.setup().roots[screen].root;
    let own = server.generate_id().expect("a number");
    let aux = CreateWindowAux::new().override_redirect(1);
    let class = WindowClass::INPUT_OUTPUT;
    let made = server.create_window(0, own, root, 700, 40, 200, 200, 0, class, 0, &aux);
    made.expect("sent").check().expect("a window");
    let other = Other { server, root, own };
    let (aware, atom) = (other.atom("XdndAware"), AtomEnum::ATOM);
    let set = other
        .server
        .change_property32(PropMode::REPLACE, own, aware, atom, &[5]);
    set.expect("sent").check().expect("it is its own");
    let shown = other.server.map_window(own).expect("sent").check();
    shown.expect("it is its own");

    let from = window(&other.server, root, title);
    let at = other.server.translate_coordinates(from, root, 50, 50);
    let at = at.expect("sent").reply().expect("where it stands");
    other.does(MOTION_NOTIFY_EVENT, 0, [at.dst_x, at.dst_y]);
    other.does(BUTTON_PRESS_EVENT, 1, [0; 2]);
    let button = |wanted: bool| {
        move |said: &Said| match said {
            Said::Hears(
                _,
                Input::PointerButton {
                    button, pressed, ..
                },
            ) => {
                assert_eq!((*button, *pressed), (Button::Primary, wanted));
                Some(())
            }
            _ => None,
        }
    };
    heard.until("the button is down", button(true));
    let html = Markup {
        text: "<b>\u{e9}".to_owned(),
        part: None,
    };
    waker.drags(Some(Carried {
        contents: Contents {
            html: Some(html),
            ..Contents::of_text("\u{e9}")
        },
        address: Some("https://a.test/".to_owned()),
        files: Vec::new(),
        allowed: effect::COPY | effect::LINK,
    }));
    let outside = |wanted: Option<u32>| {
        move |said: &Said| match said {
            Said::Hears(_, Input::Outside(of)) => (*of == wanted).then_some(()),
            _ => None,
        }
    };
    // The way into the other window, which hears where on the screen the pointer is.
    other.does(MOTION_NOTIFY_EVENT, 0, [750, 90]);
    let [source, flags, ..] = other.hears("XdndEnter");
    assert_eq!(flags, (5 << 24) | 1, "it has more than three forms");
    heard.until("the link is over another program", outside(Some(0)));
    let [_, _, place, time, action] = other.hears("XdndPosition");
    let [copy, link] = ["XdndActionCopy", "XdndActionLink"].map(|name| other.atom(name));
    assert_eq!((place, action), ((750 << 16) | 90, copy));
    other.says(source, "XdndStatus", [own, 1, 0, 0, link]);
    heard.until("which would link to it", outside(Some(effect::LINK)));
    other.does(MOTION_NOTIFY_EVENT, 0, [400, 700]);
    assert_eq!(other.hears("XdndLeave")[0], source);
    heard.until("it is over nothing", outside(None));
    other.does(MOTION_NOTIFY_EVENT, 0, [760, 100]);
    other.hears("XdndPosition");
    other.says(source, "XdndStatus", [own, 1, 0, 0, link]);
    heard.until("and there again", outside(Some(effect::LINK)));
    other.does(BUTTON_RELEASE_EVENT, 1, [0; 2]);
    // A place may be told again before.
    other.hears("XdndDrop");
    assert_eq!(other.has("text/uri-list", time), b"https://a.test/\r\n");
    assert_eq!(other.has("UTF8_STRING", time), "\u{e9}".as_bytes());
    assert_eq!(other.has("text/html", time), "<b>\u{e9}".as_bytes());
    other.says(source, "XdndFinished", [own, 1, copy, 0, 0]);
    heard.until("the shell hears what it did", outside(Some(effect::COPY)));
    heard.until("and then that the button is up", button(false));
    waker.drags(None);
}
