//! Another program that has things dragged over a window: the source's side of XDND, version 5.

use std::path::PathBuf;

use apiclient_window::clipboard::{Contents, Markup};
use apiclient_window::{Carried, Input, effect};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ChangeWindowAttributesAux, ClientMessageEvent, ConnectionExt, CreateWindowAux,
    EventMask, PropMode, Property, SELECTION_NOTIFY_EVENT, SelectionNotifyEvent,
    SelectionRequestEvent, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::{Heard, Said};

struct Source {
    server: RustConnection,
    root: Window,
    own: Window,
    /// The window that it drags over, and who hears the messages for that.
    to: Window,
    proxy: Window,
    /// Which window its messages name: Chromium's browsers name the proxy.
    named: Window,
}

/// The form that is sent in parts, a byte each.
const PARTED: &str = "text/html";

/// The window of this title.
pub fn window(server: &RustConnection, root: Window, title: &str) -> Window {
    let all = server.query_tree(root).expect("sent").reply();
    let name = |of| {
        let asked = server.get_property(false, of, AtomEnum::WM_NAME, AtomEnum::ANY, 0, 64);
        let named = asked.expect("sent").reply();
        named.is_ok_and(|of| of.value == title.as_bytes())
    };
    let mut all = all.expect("the windows").children.into_iter();
    all.find(|of| name(*of)).expect("a window of the title")
}

impl Source {
    fn atom(&self, name: &str) -> Atom {
        let atom = self.server.intern_atom(false, name.as_bytes());
        atom.expect("sent").reply().expect("an atom").atom
    }

    fn over(title: &str) -> Source {
        let (server, screen) = x11rb::connect(None).expect("an X server");
        let root = server.setup().roots[screen].root;
        let to = window(&server, root, title);
        let own = server.generate_id().expect("a number");
        let (class, aux) = (WindowClass::INPUT_OUTPUT, CreateWindowAux::new());
        let made = server.create_window(0, own, root, 0, 0, 1, 1, 0, class, 0, &aux);
        made.expect("sent").check().expect("a window");
        let mut source = Source {
            server,
            root,
            own,
            to,
            proxy: to,
            named: to,
        };
        let proxy = source.words(to, "XdndProxy");
        source.proxy = *proxy.first().expect("the window has a proxy");
        assert_eq!(source.words(source.proxy, "XdndProxy"), proxy);
        assert_eq!(source.words(source.proxy, "XdndAware"), [5]);
        source
    }

    fn words(&self, of: Window, name: &str) -> Vec<u32> {
        let name = self.atom(name);
        let asked = self
            .server
            .get_property(false, of, name, AtomEnum::ANY, 0, 64);
        let said = asked.expect("sent").reply().expect("it is there");
        said.value32().into_iter().flatten().collect()
    }

    fn says(&self, name: &str, data: [u32; 5]) {
        let of = ClientMessageEvent::new(32, self.named, self.atom(name), data);
        let sent = self
            .server
            .send_event(false, self.proxy, EventMask::NO_EVENT, of);
        sent.expect("sent").check().expect("it is there");
    }

    /// The pointer is there in the window.
    fn moves(&self, x: i16, y: i16) {
        let at = self.server.translate_coordinates(self.to, self.root, x, y);
        let at = at.expect("sent").reply().expect("where it stands");
        let (x, y) = (at.dst_x, at.dst_y);
        let place = ((x as u32) << 16) | y as u32;
        let action = self.atom("XdndActionCopy");
        self.says("XdndPosition", [self.own, 0, place, 7, action]);
    }

    /// Gives a form that is asked for.
    fn gives(&self, asked: &SelectionRequestEvent, forms: &[(&str, Vec<u8>)]) {
        let its = forms.iter().find(|of| self.atom(of.0) == asked.target);
        let (name, bytes) = its.expect("no other form is asked for than one that is there");
        assert_eq!((asked.owner, asked.time), (self.own, 7));
        let (to, property, form) = (asked.requestor, asked.property, asked.target);
        let puts = |kind, bytes: &[u8]| {
            let put = self
                .server
                .change_property8(PropMode::REPLACE, to, property, kind, bytes);
            put.expect("sent").check().expect("it is there");
        };
        let is_parted = *name == PARTED;
        if is_parted {
            let hears = ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE);
            let heard = self.server.change_window_attributes(to, &hears);
            heard.expect("sent").check().expect("it is there");
            puts(self.atom("INCR"), &[]);
        } else {
            puts(form, bytes);
        }
        let told = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: asked.time,
            requestor: to,
            selection: asked.selection,
            target: form,
            property,
        };
        let sent = self.server.send_event(false, to, EventMask::NO_EVENT, told);
        sent.expect("sent").check().expect("it is there");
        if !is_parted {
            return;
        }
        for part in bytes.chunks(1).chain([&[][..]]) {
            self.until(|event| match event {
                Event::PropertyNotify(of) => {
                    (of.atom == property && of.state == Property::DELETE).then_some(())
                }
                _ => None,
            });
            puts(form, part);
        }
    }

    fn until<T>(&self, is: impl Fn(&Event) -> Option<T>) -> T {
        loop {
            let event = self.server.wait_for_event().expect("the server");
            if let Some(found) = is(&event) {
                return found;
            }
        }
    }

    /// The next message of this name for it.
    fn hears(&self, name: &str) -> [u32; 5] {
        let name = self.atom(name);
        self.until(|event| match event {
            Event::ClientMessage(of) => (of.type_ == name).then(|| of.data.as_data32()),
            _ => None,
        })
    }

    /// Goes over the window with these forms, until that has them all.
    fn enters(&self, forms: &[(&str, Vec<u8>)], actions: &[&str]) {
        let own = self.own;
        let selection = self.atom("XdndSelection");
        let set = self
            .server
            .set_selection_owner(own, selection, x11rb::CURRENT_TIME);
        set.expect("sent").check().expect("the selection");
        let put = |name: &str, all: Vec<u32>| {
            let (name, kind) = (self.atom(name), AtomEnum::ATOM);
            let put = self
                .server
                .change_property32(PropMode::REPLACE, own, name, kind, &all);
            put.expect("sent").check().expect("it is its own");
        };
        let names = forms.iter().map(|of| self.atom(of.0));
        put("XdndTypeList", names.collect());
        let actions = actions.iter().map(|of| self.atom(of));
        put("XdndActionList", actions.collect());
        self.says("XdndEnter", [own, (5 << 24) | 1, 0, 0, 0]);
        self.moves(40, 50);
        for _ in forms {
            let asked = self.until(|event| match event {
                Event::SelectionRequest(asked) => Some(*asked),
                _ => None,
            });
            self.gives(&asked, forms);
        }
    }
}

fn carries(heard: &mut Heard, what: &str, wanted: &Option<Carried>) {
    heard.until(what, |said| match said {
        Said::Hears(_, Input::Carries(of)) => (of.as_deref() == wanted.as_ref()).then_some(()),
        _ => None,
    });
}

/// Files go over the window of this title and away, and a link falls on it.
pub fn falls(title: &str, heard: &mut Heard) {
    let mut source = Source::over(title);
    source.named = source.proxy;
    let files = [(
        "text/uri-list",
        b"file:///tmp/a%20b\r\nfile:///c\r\n".to_vec(),
    )];
    source.enters(&files, &["XdndActionMove"]);
    let of = Carried {
        files: ["/tmp/a b", "/c"].map(PathBuf::from).to_vec(),
        allowed: effect::COPY | effect::MOVE,
        ..Carried::default()
    };
    carries(heard, "files are over it", &Some(of));
    let moved = |to: (f64, f64)| {
        move |said: &Said| match said {
            Said::Hears(_, Input::PointerMoved { x, y, .. }) => ((*x, *y) == to).then_some(()),
            _ => None,
        }
    };
    heard.until("at the pointer's place", moved((40.0, 50.0)));
    source.moves(60, 70);
    heard.until("and go with it", moved((60.0, 70.0)));
    let answer = source.hears("XdndStatus");
    assert_eq!(
        answer[0], source.proxy,
        "who asked is answered by the name that it gave"
    );
    source.says("XdndLeave", [source.own, 0, 0, 0, 0]);
    carries(heard, "until they are elsewhere", &None);
    source.named = source.to;
    let link = "https://a.test/\nA page"
        .encode_utf16()
        .flat_map(u16::to_ne_bytes);
    let link = [
        ("text/x-moz-url", link.collect()),
        ("UTF8_STRING", "\u{e9}".into()),
        (PARTED, "<b>\u{e9}".into()),
    ];
    source.enters(&link, &[]);
    let contents = Contents {
        html: Some(Markup {
            text: "<b>\u{e9}".to_owned(),
            part: None,
        }),
        ..Contents::of_text("\u{e9}")
    };
    let of = Carried {
        contents,
        address: Some("https://a.test/".to_owned()),
        files: Vec::new(),
        allowed: effect::COPY,
    };
    carries(heard, "a link is over it", &Some(of));
    // What the shell says of it is said by itself, though the pointer stands.
    let taken = source.atom("XdndActionLink");
    while source.hears("XdndStatus") != [source.to, 3, 0, 0, taken] {}
    println!("and its program hears what that does");
    source.says("XdndDrop", [source.own, 0, 7, 0, 0]);
    heard.until("until it is let go", |said| {
        matches!(said, Said::Hears(_, Input::Falls)).then_some(())
    });
    assert_eq!(source.hears("XdndFinished"), [source.to, 1, taken, 0, 0]);
}
