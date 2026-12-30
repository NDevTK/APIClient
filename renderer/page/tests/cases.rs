//! Loads each page of `cases/` and expects what Chrome printed: `chrome.mjs` asked it.

#[path = "../../layout/tests/common/ahem.rs"]
mod ahem;

/// What a file of sound or video says of itself.
fn media(body: &[u8]) -> Answer {
    let facts = media::facts(body);
    Answer::Media(facts)
}

use ahem::Ahem;
use apiclient_images::{Decode, End, Goal, Step};
use raster::image::Pixels;
use renderer_base::Work;
use renderer_faces::Shared;
use renderer_heap::{Value, World};
use renderer_html::encoding::{self, Kind};
use renderer_js::interpret;
use renderer_page::drawing::Drawings;
use renderer_page::{
    Act, Answer, Asked, Changed, Clip, Comes, Composes, Copied, Destination, Ends, File, Filter,
    Happened, Heard, ImageFile, Images, Key, Keys, Leaves, Load, Navigated, Pages, Permits,
    Permitted, Pointer, Reply, Rest, Says, Sent, Sizes, TextPiece, Timing, Use, Visit, Wants,
    Window, picker,
};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

fn file(name: &str) -> PathBuf {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases");
    cases.join(name.split('?').next().expect("a name"))
}

/// The type that `chrome.mjs` gives a file.
fn kind_of(name: &str) -> String {
    let path = name.split('?').next().expect("a first part");
    let kind = match path.rsplit('.').next().expect("a last part") {
        "css" => "text/css",
        // The tools that read each script of the tree leave out what is none by its name.
        "js" | "wrong" => "text/javascript",
        "json" => "application/json",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "txt" => "text/plain",
        "xhtml" => "application/xhtml+xml",
        "xml" => "text/xml",
        _ => "text/html",
    };
    kind.to_owned()
}

/// What the server says to `echo`: what it was asked, with header names in small letters, as the server Chrome was measured on reads
/// them.
fn echo(sent: Sent) -> Reply {
    let text = |text: &str| {
        let text = text.replace('\\', "\\\\").replace('"', "\\\"");
        let text = text.replace('\r', "\\r").replace('\n', "\\n");
        let text = text.replace('\x1B', "\\u001b");
        format!("\"{text}\"")
    };
    let headers = sent.headers.into_iter();
    let mut headers: Vec<_> = headers
        .map(|(name, value)| (name.to_ascii_lowercase(), value))
        .collect();
    headers.sort();
    let headers = headers
        .iter()
        .map(|(name, value)| format!("{}:{}", text(name), text(value)));
    let headers: Vec<String> = headers.collect();
    let address = sent
        .address
        .split_once("127.0.0.1")
        .expect("of this server")
        .1;
    let address = address.split('#').next().expect("a first part");
    let body = String::from_utf8(sent.body.unwrap_or_default()).expect("a text");
    let body = format!(
        "{{\"method\":{},\"url\":{},\"headers\":{{{}}},\"body\":{}}}",
        text(&sent.method),
        text(address),
        headers.join(","),
        text(&body)
    );
    good(sent.address, "application/json", body.into_bytes())
}

/// The line that the page of the case `submits` prints of what its frame was answered.
fn submitted(sent: Sent) -> String {
    let kind = sent.headers.iter().find(|(name, _)| name == "Content-Type");
    let kind = kind.map_or("", |(_, value)| value);
    let mark = kind
        .split_once("boundary=")
        .map(|(_, mark)| mark.to_owned());
    let address = sent
        .address
        .split_once("127.0.0.1")
        .expect("of this server");
    let address = address.1.split('#').next().expect("a first part");
    let body = String::from_utf8(sent.body.unwrap_or_default()).expect("a text");
    let mut body = body.replace('\\', "\\\\").replace('"', "\\\"");
    body = body.replace('\r', "\\r").replace('\n', "\\n");
    let line = format!("sent {} {address} {kind} \"{body}\"", sent.method);
    match mark {
        Some(mark) => line.replace(&mark, "MARK"),
        None => line,
    }
}

/// What the server of `chrome.mjs` says of a body.
fn good(url: String, kind: &str, body: Vec<u8>) -> Reply {
    Reply {
        url,
        status: 200,
        status_text: "OK".to_owned(),
        headers: vec![
            ("content-type".to_owned(), kind.to_owned()),
            ("content-length".to_owned(), body.len().to_string()),
        ],
        body: body.into(),
        ..Reply::default()
    }
}

/// The headers that the lines say which a file begins with.
fn headers_of(file: &[u8]) -> Vec<(String, String)> {
    let text = String::from_utf8_lossy(file);
    let lines = text.lines().map_while(|line| {
        let line = line
            .strip_prefix("<!-- header ")
            .or(line.strip_prefix("// header "))?;
        let (name, value) = line.split_once(": ")?;
        Some((name.to_owned(), value.trim_end_matches(" -->").to_owned()))
    });
    lines.collect()
}

/// What comes of a request whose answer is a redirect to the address: which of its guards that does not match, and whether one of these is
/// enforced.
fn redirected(sent: &Sent, to: &str) -> (Vec<u32>, bool) {
    let to = url::Url::parse(to, None).expect("an address");
    let (mut violates, mut is_forbidden) = (Vec::new(), false);
    for (place, of) in (0..).zip(&sent.guards) {
        if !csp::Guard::new(&of.words, &of.own).allows(&to, 1) {
            violates.push(place);
            is_forbidden |= of.is_enforced;
        }
    }
    (violates, is_forbidden)
}

/// The key of this name, as chrome.mjs presses it.
fn key<'a>(name: &'a str, is_down: bool, keys: &mut Keys) -> Changed<'a> {
    let one = name.chars().next().expect("a key");
    let (number, code) = match name {
        "Backspace" => (8, name),
        "Tab" => (9, name),
        "Enter" => (13, name),
        "Alt" => (18, "AltLeft"),
        "Escape" => (27, name),
        "PageUp" => (33, name),
        "PageDown" => (34, name),
        "F2" => (113, name),
        "F4" => (115, name),
        "F8" => (119, name),
        "Process" => (229, name),
        "F9" => (120, name),
        "-" => (189, "Minus"),
        "." => (190, "Period"),
        "@" => (50, "Digit2"),
        "," => (188, "Comma"),
        "+" => (187, "Equal"),
        "F10" => (121, name),
        "ContextMenu" => (93, name),
        "Shift" => (16, "ShiftLeft"),
        "Control" => (17, "ControlLeft"),
        "Space" => (32, name),
        "End" => (35, name),
        "Home" => (36, name),
        "ArrowLeft" => (37, name),
        "ArrowUp" => (38, name),
        "ArrowRight" => (39, name),
        "ArrowDown" => (40, name),
        "Delete" => (46, name),
        _ if one.is_ascii_digit() => (
            one as u32,
            &"Digit0Digit1Digit2Digit3Digit4Digit5Digit6Digit7Digit8Digit9"
                [(one as usize - 48) * 6..][..6],
        ),
        _ => {
            let code = "KeyA KeyB KeyC KeyD KeyE KeyF KeyG KeyH KeyI KeyJ KeyK KeyL KeyM KeyN KeyO KeyP KeyQ KeyR KeyS KeyT KeyU KeyV KeyW KeyX KeyY KeyZ";
            let place = one.to_ascii_uppercase() as usize - 65;
            (place as u32 + 65, &code[place * 5..place * 5 + 4])
        }
    };
    match name {
        "Shift" => keys.shift = is_down,
        "Control" => keys.control = is_down,
        "Alt" => keys.alt = is_down,
        _ => {}
    }
    let types = is_down && !keys.control && !keys.alt;
    Changed::Key(Key {
        act: 1,
        is_down,
        key: if name == "Space" { " " } else { name },
        code,
        number,
        location: 0,
        repeats: false,
        text: match name {
            _ if !types => "",
            "Enter" => "\r",
            "Space" => " ",
            _ if name.len() == 1 => name,
            _ => "",
        },
        keys: *keys,
    })
}

/// What the person does to the page one after the other, once it has nothing left to do, as `chrome.mjs` has it. What stands together is
/// done at once.
fn acts(markup: &str, window: Window) -> Vec<Vec<Changed<'_>>> {
    let named = markup.split_once("<!-- person ");
    let named = named.and_then(|(_, rest)| rest.split_once(" -->"));
    let number = |of: &str| of.parse::<f64>().expect("a number");
    // `button` and `buttons` of each: UI Events §3.4.3.
    let button = |name: Option<&&str>| match name {
        None | Some(&"left") => (0, 1),
        Some(&"middle") => (1, 4),
        Some(&"right") => (2, 2),
        name => panic!("no button is {name:?}"),
    };
    let mut pointer = Pointer {
        number: 0,
        act: Act::Move,
        at: [0.0; 2],
        screen: [0.0; 2],
        moved: [0.0; 2],
        buttons: 0,
        keys: Keys::default(),
    };
    let mut was = None;
    let mut act = |act| {
        let act: &str = act;
        let words: Vec<&str> = act.split_whitespace().collect();
        let clicks = words.get(2).and_then(|clicks| clicks.parse().ok());
        let clicks: u32 = clicks.unwrap_or(1);
        pointer.act = match words[0] {
            "size" => {
                let (width, height) = words[1].split_once('x').expect("two sides");
                let view = [width, height].map(|side| number(side) as u32);
                return Changed::Window(
                    0,
                    Window {
                        view,
                        ..Window::default()
                    },
                );
            }
            "move" | "drag" => {
                // As DevTools has it: a place of single floats, and a way in whole pixels.
                let place = [1, 2].map(|at| number(words[at]) as f32);
                pointer.at = place.map(|side| f64::from(side * window.zoom as f32));
                let by = (window.zoom / window.scale) as f32;
                let at = place.map(|side| f64::from((side * by).floor()));
                let from: [f64; 2] = was.replace(at).unwrap_or(at);
                pointer.moved = [at[0] - from[0], at[1] - from[1]];
                pointer.screen = at;
                Act::Move
            }
            "press" => {
                let (button, bit) = button(words.get(1));
                pointer.buttons |= bit;
                Act::Press(button, clicks)
            }
            "release" => {
                let (button, bit) = button(words.get(1));
                pointer.buttons &= !bit;
                Act::Release(button, clicks)
            }
            "wheel" => {
                let by = [1, 2].map(|at| number(words[at]) * window.zoom);
                Act::Wheel(by, by)
            }
            // Files that have their names in them.
            "choose" => {
                let files = words[1..].iter().map(|name| File {
                    name: (*name).to_owned(),
                    kind: match name.rsplit_once('.') {
                        Some((_, "txt")) => "text/plain",
                        Some((_, "png")) => "image/png",
                        _ => "",
                    }
                    .to_owned(),
                    modified: 1e12,
                    bytes: name.as_bytes().to_vec(),
                });
                let files: Box<[File]> = files.collect();
                let files: Option<&'static [File]> = Some(Box::leak(files));
                return Changed::Chosen(0, files.filter(|files| !files.is_empty()));
            }
            "compose" => {
                let said = words.get(1).copied().unwrap_or_default();
                let end = said.encode_utf16().count() as u32;
                let unit = |at: usize, or| words.get(at).map_or(or, |of| number(of) as u32);
                let from = unit(2, end);
                return Changed::Composes(Composes::Text(said, [from, unit(3, from)], [0; 2]));
            }
            "commit" => {
                let said = words.get(1).copied().unwrap_or_default();
                return Changed::Composes(Composes::Writes(said));
            }
            "permit" => {
                let said = match words[2] {
                    "granted" => Permitted::Allowed,
                    "denied" => Permitted::Blocked,
                    _ => Permitted::Asks,
                };
                let mut now = Permits::default();
                match words[1] {
                    "clipboard-read" => now.clipboard_read = said,
                    "local-network" => now.local_network = said,
                    "loopback-network" => now.loopback_network = said,
                    name => panic!("{name} is not asked for"),
                }
                return Changed::Permits { window: 0, now };
            }
            "down" | "up" => return key(words[1], words[0] == "down", &mut pointer.keys),
            name => panic!("nobody does {name}"),
        };
        Changed::Pointer(0, pointer)
    };
    let mut one = |of| match str::trim(of) {
        "click" => vec![act("press"), act("release")],
        of => vec![act(of)],
    };
    let mut all: Vec<Vec<Changed<'_>>> = named.map_or(Vec::new(), |(all, _)| {
        all.split(';').map(&mut one).collect()
    });
    // Behind this key comes what the page's copies put there.
    static NOTHING: Clip = Clip {
        text: None,
        html: None,
        part: None,
        picture: None,
        custom: Vec::new(),
    };
    let is_paste = |act: &Changed<'_>| matches!(act, Changed::Key(key) if key.is_down && key.keys.control && key.key == "v");
    for at in (0..all.len()).rev() {
        if all[at].iter().any(is_paste) {
            all.insert(at + 1, vec![Changed::Pastes(&NOTHING)]);
        }
    }
    all
}

/// Those that were read, of which the first is called 1.
#[derive(Default)]
struct Files(Mutex<Vec<Vec<u8>>>);

impl Images for Files {
    fn read(&self, file: Vec<u8>, drawn: Option<&str>) -> Option<ImageFile> {
        let Some(fragment) = drawn else {
            // A PNG of the size that it says, and any other as those that come over the network, but for what the pages have as none.
            if file.starts_with(b"\x89PNG") {
                let side = |at: usize| file.get(at..at + 4)?.try_into().ok();
                let side = |at| side(at).map(u32::from_be_bytes);
                return Some(ImageFile {
                    bytes: file.len() as u64,
                    ..ImageFile::of([side(16)?, side(20)?], 1)
                });
            }
            return (file != b"no").then(|| ImageFile::of([3, 4], 1));
        };
        let image = Drawings::new(Shared::default()).image(&file.as_slice().into(), fragment)?;
        let mut files = self.0.lock().expect("no one panicked");
        files.push(file);
        let name = files.len() as u32;
        Some(ImageFile { name, ..image })
    }

    fn part(&self, image: u32, fragment: &str) -> Option<ImageFile> {
        let file = self.0.lock().expect("no one panicked")[image as usize - 1].clone();
        self.read(file, Some(fragment))
    }

    fn glyph(&self, _: &fonts::Picture) -> Option<(u32, [u32; 2])> {
        None
    }

    fn pixels(&self, _: u32) -> Option<Pixels> {
        None
    }

    fn whole(&self, file: Vec<u8>) -> Option<Pixels> {
        let mut decode = Decode::new(file.into(), Goal::FirstFrame);
        let mut rgba = Vec::new();
        loop {
            match decode.step(&mut { usize::MAX }, &mut rgba) {
                Step::Rest => {}
                Step::Sized => {
                    let image = decode.image().expect("it has a size");
                    rgba.resize(image.width as usize * image.height as usize * 4, 0);
                }
                Step::Ended(End::Done) => break,
                Step::Ended(_) => return None,
            }
        }
        let image = decode.image()?;
        let size = [image.width as i32, image.height as i32];
        Some(Pixels::of(size, rgba.as_chunks().0.to_vec()))
    }

    fn played(&self, file: &[u8]) -> Option<media::Facts> {
        media::facts(file)
    }
}

/// What the clipboard has of what was copied, as the host makes it.
fn held(of: Copied) -> Clip {
    let picture = of.picture.map(|of| {
        let is_opaque = of.pixels.iter().all(|pixel| pixel[3] == 255);
        raster::png::encoded(of.size, &of.pixels, is_opaque)
    });
    Clip {
        text: of.text,
        html: of.html,
        part: None,
        picture,
        custom: of.custom,
    }
}

/// Does what who runs the page does for it: shows the last picker that it asked for, has the clipboard have what it copies, gives it the screen, and keeps in `asked` the
/// number under which it asks for files. A read of the clipboard is answered by what the person `allows`. Whether there was one, or a picker.
fn serves(
    pages: &mut Pages<'_>,
    world: &mut World,
    (clipboard, asked): (&mut Clip, &mut u32),
    allows: Permitted,
) -> bool {
    let mut last = None;
    let mut read = None;
    let mut fills = Vec::new();
    for noted in pages.happened(world) {
        match noted.what {
            Happened::Picks { number, size, .. } => last = Some((number, size)),
            Happened::Copies(clip) => *clipboard = held(clip),
            Happened::Chooses { number, .. } => *asked = number,
            Happened::ReadsClipboard(number) => read = Some(number),
            Happened::Fills(is_on, number) => fills.push((is_on, number)),
            _ => {}
        }
    }
    if let Some(number) = read {
        let clip = (allows == Permitted::Allowed).then_some(&*clipboard);
        let answer = Changed::Reads {
            window: 0,
            number,
            clip,
        };
        pages.changed(world, &answer);
    }
    for (is_on, number) in &fills {
        if *number == 1 {
            // It is taken from the document, which has none, before the answer to what that asked for since.
            let taken = Changed::Fills {
                window: 0,
                is_on: false,
                number: 0,
            };
            pages.changed(world, &taken);
        }
        let answer = Changed::Fills {
            window: 0,
            is_on: *is_on,
            number: *number,
        };
        pages.changed(world, &answer);
    }
    let Some((number, size)) = last else {
        return read.is_some() || !fills.is_empty();
    };
    let shown = Changed::Picker {
        number,
        window: picker::WINDOWS + number,
        document: 1000 + number,
        size,
    };
    pages.changed(world, &shown);
    true
}

/// The window that `chrome.mjs` had for the zoom and the scale that a case names behind an `@`.
fn window_at(name: &str) -> Window {
    let (view, zoom, scale) = match name {
        "" => ([1280, 720], 1.0, 1.0),
        "1.1x1" => ([1280, 720], 1.1, 1.0),
        "1.25x1" => ([1280, 720], 1.25, 1.0),
        "1.5x1" => ([1280, 720], 1.5, 1.0),
        "0.5x1" => ([1280, 720], 0.5, 1.0),
        "0.75x1" => ([1280, 720], 0.75, 1.0),
        "0.9x1" => ([1280, 720], 0.9, 1.0),
        "1x1.25" => ([1603, 903], 1.0, 1.25),
        "1.1x1.25" => ([1603, 903], 1.1, 1.25),
        name => panic!("no window was measured for {name}"),
    };
    Window {
        view,
        // `devicePixelRatio` is a product of single floats.
        zoom: f64::from(zoom as f32 * scale as f32),
        scale,
        ..Window::default()
    }
}

/// What the page prints, given `quantum` units of work at a time, with a trace and a fork that is dropped at every rest, and with
/// `parks` it is parked there and goes on from its bytes. A request
/// is answered after as many milliseconds of the page's clock as the number behind its `?` says.
fn run(name: &str, quantum: u32, parks: bool) -> Vec<String> {
    let (name, at) = name.split_once('@').unwrap_or((name, ""));
    let window = window_at(at);
    let bytes = std::fs::read(file(&format!("{name}.html"))).expect("a page");
    let (units, encoding) = encoding::text(&bytes, Kind::Html, None, None);
    let markup = String::from_utf16(&units).expect("whole characters");
    let mut acts = acts(&markup, window).into_iter();
    let mut asked = 0;
    let store = renderer_page::asked_store();
    let mut pages = Pages::new(&store);
    pages.measures_with(Box::new(Ahem::read()));
    pages.reads_images_with(Box::<Files>::default());
    if name != "media-none" {
        pages.decodes = renderer_page::media_types::ALL;
    }
    let is_served = name.starts_with("picker") || name.starts_with("file");
    pages.notes = is_served
        || [
            "clipboard",
            "clipboard-items",
            "clipboard-pictures",
            "clipboard-types",
            "clipboard-reads",
            "text-input",
            "typed-numbers",
            "clipboard-commands",
            "commands-clipboard",
            "copy-markup",
            "copy-rules",
            "paste-markup",
            "paste-bypass",
            "editing-cuts",
            "editing-paste",
        ]
        .contains(&name);
    pages.has_person = [
        "clipboard-items",
        "clipboard-pictures",
        "clipboard-reads",
        "clipboard-types",
    ]
    .contains(&name);
    let mut clipboard = Clip::default();
    let mut allows = Permitted::Asks;
    let mut world = World::new(&renderer_page::heap(1 << 32));
    let origin = "http://127.0.0.1";
    let address = format!("{origin}/{name}.html");
    let sources = [("location.href", &address[..]), ("location.origin", origin)];
    let headers = headers_of(&bytes);
    let (permissions, headers): (Vec<_>, Vec<_>) = headers
        .into_iter()
        .partition(|(name, _)| name == "Permissions-Policy");
    let permissions: Vec<String> = permissions.into_iter().map(|(_, value)| value).collect();
    let permissions = permissions.join(", ");
    let policies: Vec<(bool, &str)> = headers
        .iter()
        .map(|(name, value)| (!name.ends_with("-Only"), &value[..]))
        .collect();
    let timing = Timing::default();
    let visit = Visit {
        encoding,
        status: 200,
        policies: &policies,
        is_isolated: ["Cross-Origin-Opener-Policy", "Cross-Origin-Embedder-Policy"]
            .iter()
            .all(|name| headers.iter().any(|(of, _)| of == name)),
        by: Navigated {
            // The clock stands still while a page loads here, and no load takes no time.
            lead: if name == "load-timing" { 5.0 } else { 0.0 },
            timing: Some(&timing),
            ..Navigated::default()
        },
        window,
        permissions: &permissions,
        ..Visit::of(&sources)
    };
    pages.open(&mut world, &visit);
    let next = world.fork();
    let mut opened = world.switch(next);
    // In short turns without a park the page gets its text in pieces, each as it has read the one before. A task may run between two of
    // them, which these say.
    let is_whole = ["load", "observe", "iframes"].contains(&name) || quantum != 100 || parks;
    let size = if is_whole { usize::MAX } else { 97 };
    let units: Vec<char> = markup.chars().collect();
    let mut parts = units.chunks(size.min(units.len().max(1)));
    let mut is_closed = false;
    let mut open: Vec<(f64, Asked, Sent)> = Vec::new();
    let mut sockets = Sockets::default();
    let mut pieces: Vec<(f64, u32, Comes)> = Vec::new();
    let mut coming: HashSet<u32> = HashSet::new();
    loop {
        match pages.run(&mut world, &mut Work::new(quantum)) {
            Rest::Quantum | Rest::Script(interpret::Rest::Quantum) => {}
            Rest::Waits { .. } if !is_closed => {
                let part = parts.next().map(String::from_iter);
                is_closed = part.is_none();
                let part = part.map(|part| Value::name(store.name(&part).0));
                let part = part.map_or(TextPiece::End(Sizes::default()), TextPiece::Text);
                pages.feed(&mut world, 0, part);
            }
            Rest::Full | Rest::Script(interpret::Rest::Full) => world.collect(),
            Rest::Script(interpret::Rest::Missing(code)) => {
                renderer_js::make(&store, code, u32::MAX).expect("built")
            }
            // What the page asks of its address is answered as the address answers it.
            Rest::Script(interpret::Rest::Fork { likely, .. }) => {
                let path = Pages::path(&world);
                let yes = likely.expect("a text answers every question about it");
                world.mem.edit(path).answer(yes);
            }
            Rest::Script(interpret::Rest::Pattern(id)) => {
                renderer_js::pattern::make(&store, id, u32::MAX >> 1)
            }
            Rest::Script(interpret::Rest::Read { text, entry, .. }) => {
                renderer_js::read(&store, &mut world, text, entry, u32::MAX).expect("built")
            }
            Rest::Ask(asked) => {
                let sent = pages.sent(&world, asked);
                if let Some((id, Says::Drops)) = sent.says {
                    open.retain(|open| open.1.id != id);
                    pieces.retain(|(_, of, _)| *of != id);
                    coming.remove(&id);
                }
                if matches!(sent.destination, Destination::Socket | Destination::Events) {
                    sockets.asks(asked.id, &sent);
                    continue;
                }
                if sent.wants != Wants::Whole
                    && let Some((_, query)) = sent.address.split_once("/pieces?")
                {
                    coming.insert(asked.id);
                    let all = in_pieces(&sent.address, query).into_iter();
                    let now = pages.time_of(&world, asked.id);
                    pieces.extend(all.map(|(delay, comes)| (now + delay, asked.id, comes)));
                    continue;
                }
                let query = sent.address.split(['?', '#']).nth(1).unwrap_or("");
                let digits = query.split('&').next().expect("a first part");
                let delay: f64 = digits.parse().unwrap_or(0.0);
                open.push((pages.time_of(&world, asked.id) + delay, asked, sent));
            }
            Rest::Leaves(Leaves::To(asked)) => {
                assert_eq!(pages.aim(&world, asked).window, "f");
                pages
                    .interpreter
                    .printed
                    .push(submitted(pages.sent(&world, asked)));
            }
            Rest::Turn(until) if !comes_until(&open, &pieces, until) => {}
            rest @ (Rest::Waits { .. } | Rest::Turn(_)) => {
                let (requests, time) = match rest {
                    Rest::Waits { requests, time } => (requests, time),
                    _ => (0, None),
                };
                // An image that asked anew does not wait for what it asked before.
                assert!(
                    requests as usize <= open.len() + sockets.open.len() + coming.len(),
                    "requests nobody was told of"
                );
                if !sockets.comes.is_empty() {
                    let (id, comes) = sockets.comes.remove(0);
                    if comes.is_last() {
                        sockets.open.retain(|open| *open != id);
                    }
                    pages.hears_with(&mut world, (id, id), &comes, Some(&Load::default()));
                    continue;
                }
                let now = world.mem.get(Pages::path(&world)).time;
                let until = time.map_or(f64::INFINITY, |time| now + time);
                pieces.sort_by(|a, b| a.0.total_cmp(&b.0));
                open.sort_by(|a, b| a.0.total_cmp(&b.0));
                let first = open.first().map_or(f64::INFINITY, |open| open.0);
                if let Some(next) = pieces.first().map(|of| of.0)
                    && next < first
                    && next <= until
                {
                    let (at, id, comes) = pieces.remove(0);
                    if comes.is_last() {
                        coming.remove(&id);
                    }
                    pages.passes_to(&mut world, id, at);
                    pages.hears_with(&mut world, (id, id), &comes, Some(&Load::default()));
                    continue;
                }
                if open.is_empty() && time.is_none() {
                    // Nothing comes over a socket that is open.
                    return pages.interpreter.printed;
                }
                if first <= until {
                    let (at, asked, sent) = open.remove(0);
                    // No other server answers but far.test a classic script: the addresses of the others are the names of no file.
                    // The server asks nobody for a name and a password.
                    let asks = sent.address.replace("//user:word@", "//");
                    let is_opaque =
                        asked.purpose == Use::Async && asks.starts_with("http://far.test/");
                    let address = asks
                        .strip_prefix(origin)
                        .or(asks.strip_prefix("http://far.test").filter(|_| is_opaque));
                    let address = address.filter(|address| address.starts_with('/'));
                    let is_own = address.is_some();
                    let address = address.unwrap_or("/of another server")[1..]
                        .split('#')
                        .next()
                        .expect("a first part")
                        .to_owned();
                    let led = address.strip_prefix("to?").map(|to| {
                        let to = url::percent::decode(to.as_bytes(), false);
                        let to = String::from_utf8(to).expect("a text");
                        match to.contains("://") {
                            true => to,
                            false => format!("{origin}/{to}"),
                        }
                    });
                    let (violates, is_forbidden) = led
                        .as_ref()
                        .map_or((Vec::new(), false), |to| redirected(&sent, to));
                    let address = led.as_deref().map_or(address, |to| {
                        let path = to.strip_prefix(origin);
                        path.map_or("of another server", |path| &path[1..])
                            .to_owned()
                    });
                    let is_image = sent.destination.is_image();
                    let answer = match std::fs::read(file(&address)) {
                        // Who runs the page compares, and no case names the right one.
                        _ if !sent.integrity.is_empty() => Answer::Failed,
                        _ if is_forbidden => Answer::Forbidden(violates),
                        _ if sent.loads != 0 => Answer::Elsewhere,
                        _ if sent.frame.is_some() && sent.is_far(origin) => Answer::Elsewhere,
                        _ if address.starts_with("echo") => Answer::Reply(echo(sent)),
                        _ if address.starts_with("pieces?") => {
                            Answer::Reply(at_once(&sent.address, &address["pieces?".len()..]))
                        }
                        Err(_)
                            if asked.purpose == Use::Fetch
                                || is_own
                                    && matches!(
                                        asked.purpose,
                                        Use::Exchange | Use::Pauses | Use::Frame
                                    ) =>
                        {
                            Answer::Reply(Reply {
                                url: sent.address,
                                status: 404,
                                status_text: "Not Found".to_owned(),
                                ..Reply::default()
                            })
                        }
                        Err(_) => Answer::Failed,
                        Ok(body) if is_image => Answer::Image(ImageFile {
                            bytes: body.len() as u64,
                            ..ImageFile::of(
                                match address.starts_with("wide") {
                                    true => [120, 60],
                                    false => [3, 4],
                                },
                                1,
                            )
                        }),
                        Ok(body) if asked.purpose == Use::Media => media(&body),
                        Ok(source) => {
                            let url = format!("{origin}/{address}");
                            let headers = headers_of(&source);
                            let mut reply = good(url, &kind_of(&address), source);
                            reply.headers.extend(headers);
                            (reply.violates, reply.redirected) = (violates, led.is_some());
                            if is_opaque {
                                reply.kind = Filter::Opaque;
                            }
                            Answer::Reply(reply)
                        }
                    };
                    pages.passes_to(&mut world, asked.id, at);
                    let id = (asked.id, asked.id);
                    pages.answer_with(&mut world, id, answer, Some(&Load::default()));
                }
            }
            Rest::Done => {
                for threw in pages.threw() {
                    eprintln!("{name}: not caught: {threw}");
                }
                if serves(&mut pages, &mut world, (&mut clipboard, &mut asked), allows) {
                    continue;
                }
                if let Some(act) = acts.next() {
                    for act in &act {
                        match act {
                            Changed::Pastes(_) => {
                                pages.changed(&mut world, &Changed::Pastes(&clipboard));
                            }
                            Changed::Chosen(_, files) => {
                                pages.changed(&mut world, &Changed::Chosen(asked, *files));
                            }
                            act => {
                                if let Changed::Permits { now, .. } = act {
                                    allows = now.clipboard_read;
                                }
                                pages.changed(&mut world, act);
                            }
                        }
                    }
                    continue;
                }
                return pages.interpreter.printed;
            }
            // Nobody looks at it.
            Rest::Frame if pages.has_person => {}
            // These print no place of what layout does not build.
            Rest::Missed(_) if ["focus", "keys", "pointer", "submits"].contains(&name) => {}
            rest => panic!("{rest:?} behind {:?}", pages.interpreter.printed.last()),
        }
        let beside = (parks && Pages::may_park(&world)).then(|| pages.beside(&mut world));
        let other = world.fork();
        let stands = world.switch(other);
        if let Some(beside) = beside {
            let parked = stands.park(&opened);
            drop((stands, world.switch(opened)));
            let resumed = world.resume(&parked);
            opened = world.switch(resumed);
            pages.back(&mut world, &beside);
        }
        world.collect_all();
    }
}

/// Whether an answer or a piece of one is there by this moment.
fn comes_until(open: &[(f64, Asked, Sent)], pieces: &[(f64, u32, Comes)], until: f64) -> bool {
    let all = open.iter().map(|of| of.0);
    all.chain(pieces.iter().map(|of| of.0))
        .any(|at| at <= until)
}

/// What `comes` in chrome.mjs sends for this query, each with its moment behind the asking.
fn in_pieces(address: &str, query: &str) -> Vec<(f64, Comes)> {
    let given = |name: &str| query.split('&').find_map(|of| of.strip_prefix(name));
    let header = |name: &str, value: &str| (name.to_owned(), value.to_owned());
    let mut headers = vec![header(
        "content-type",
        given("type=").unwrap_or("application/x-a"),
    )];
    headers.extend(given("store=").map(|store| header("cache-control", store)));
    headers.extend(given("length=").map(|length| header("content-length", length)));
    let status = given("status=").map_or(200, |of| of.parse().expect("a status"));
    let head = Reply {
        url: address.to_owned(),
        status,
        headers,
        ..Reply::default()
    };
    let gap: f64 = given("gap=").map_or(100.0, |of| of.parse().expect("a time"));
    let (mut all, mut at) = (vec![(0.0, Comes::Head(head))], 0.0);
    for part in given("parts=").into_iter().flat_map(|of| of.split('|')) {
        at += gap;
        let bytes = url::percent::decode(part.as_bytes(), false);
        all.push((at, Comes::Bytes(bytes)));
    }
    match given("ends=") {
        None => all.push((at, Comes::Ends(Ends::Whole))),
        Some("cut") => all.push((at + 20.0, Comes::Ends(Ends::Failed))),
        Some(_) => {}
    }
    all
}

/// The same for a request that wants all of it.
fn at_once(address: &str, query: &str) -> Reply {
    let (mut whole, mut body) = (Reply::default(), Vec::new());
    for (_, comes) in in_pieces(address, query) {
        match comes {
            Comes::Head(head) => whole = head,
            Comes::Bytes(bytes) => body.extend(bytes),
            Comes::Ends(_)
            | Comes::Socket(_)
            | Comes::Markup(_)
            | Comes::Told(_)
            | Comes::Forbidden(_) => {}
        }
    }
    Reply {
        body: body.into(),
        ..whole
    }
}

/// The server of `speak` and `streams` in chrome.mjs, as the one that says what comes of the page's sockets and event streams.
#[derive(Default)]
struct Sockets {
    open: Vec<u32>,
    comes: Vec<(u32, Comes)>,
}

impl Sockets {
    fn asks(&mut self, id: u32, sent: &Sent) {
        let Some((socket, says)) = sent.says else {
            self.open.push(id);
            if sent.destination == Destination::Events {
                return self.streams(id, sent);
            }
            let protocol = sent.headers.first();
            let protocol = protocol.map_or("", |of| of.1.split(", ").last().expect("a last one"));
            let heard = match sent.address.ends_with("?refuse") {
                true => Heard::Failed,
                false => Heard::Open {
                    protocol: protocol.to_owned(),
                    extensions: String::new(),
                },
            };
            return self.comes(id, heard);
        };
        let bytes = sent.body.clone().unwrap_or_default();
        let text = || String::from_utf8(bytes.clone()).expect("a text");
        let closed = |is_clean, code, reason: &str| Heard::Closed {
            is_clean,
            code,
            reason: reason.to_owned(),
        };
        match says {
            Says::Drops => {
                self.open.retain(|open| *open != socket);
                self.comes.retain(|comes| comes.0 != socket);
            }
            Says::Closes(code) => {
                self.comes(socket, closed(true, code.unwrap_or(1005), &text()));
            }
            Says::Bytes => {
                self.comes(socket, Heard::Left(bytes.len() as u32));
                self.comes(socket, Heard::Bytes(bytes));
            }
            Says::Text => {
                self.comes(socket, Heard::Left(bytes.len() as u32));
                let text = text();
                let (does, given) = text.split_once(' ').unwrap_or((&text, ""));
                match does {
                    "bytes" => {
                        let count: u8 = given.parse().expect("a count");
                        self.comes(socket, Heard::Bytes((0..count).collect()));
                    }
                    "close" => {
                        let (code, reason) = given.split_once(' ').unwrap_or((given, ""));
                        let code = match code.parse().expect("a code") {
                            0 => 1005,
                            code => code,
                        };
                        self.comes(socket, Heard::Closing);
                        self.comes(socket, closed(true, code, reason));
                    }
                    "drop" => self.comes(socket, closed(false, 1006, "")),
                    _ => self.comes(socket, Heard::Text(text)),
                }
            }
        }
    }

    fn comes(&mut self, id: u32, heard: Heard) {
        self.comes.push((id, Comes::Socket(heard)));
    }

    fn streams(&mut self, id: u32, sent: &Sent) {
        assert_eq!((sent.cache, sent.mode), ("no-store", "cors"));
        let query = sent.address.split_once("/events?");
        let Some((_, query)) = query else {
            let head = Reply {
                url: sent.address.clone(),
                status: 404,
                ..Reply::default()
            };
            let all = [Comes::Head(head), Comes::Ends(Ends::Whole)];
            return self.comes.extend(all.map(|comes| (id, comes)));
        };
        let query = query.split('#').next().expect("a first part");
        let given = |name: &str| query.split('&').find_map(|of| of.strip_prefix(name));
        let decoded = |of: &str| url::percent::decode(of.as_bytes(), false);
        let kind = given("type=").map_or("text/event-stream".to_owned(), |kind| {
            String::from_utf8(decoded(kind)).expect("a type")
        });
        let status = given("status=").map_or(200, |of| of.parse().expect("a status"));
        let head = Reply {
            status,
            ..good(sent.address.clone(), &kind, Vec::new())
        };
        self.comes.push((id, Comes::Head(head)));
        let last = sent.headers.first();
        let last = last.map_or("none", |(name, value)| {
            assert_eq!(name, "Last-Event-ID");
            value
        });
        let last: Vec<u8> = last.chars().map(|unit| unit as u8).collect();
        for part in given("parts=").expect("the pieces").split('|') {
            let mut bytes = decoded(part);
            if let Some(at) = bytes.windows(5).position(|of| of == b"$last") {
                bytes.splice(at..at + 5, last.iter().copied());
            }
            self.comes.push((id, Comes::Bytes(bytes)));
        }
        if given("stays").is_none() {
            self.comes.push((id, Comes::Ends(Ends::Whole)));
        }
    }
}

const MODES: [(u32, bool); 4] = [(1 << 20, false), (1 << 20, true), (100, false), (100, true)];

fn check(name: &str) {
    check_in(name, &MODES);
}

/// `check` of a page with many documents, whose world is large at each of its rests: whole, and in pieces that are parked.
fn check_large(name: &str) {
    check_in(name, &[MODES[0], MODES[3]]);
}

/// Lines of Chrome's that this crate does not give, each with why. One that comes right is an error too, so that the list grows no older than
/// what it is about.
type Apart = &'static [(&'static str, &'static str)];

fn check_in(name: &str, modes: &[(u32, bool)]) {
    check_apart(name, modes, &[]);
}

/// `check` of a page of which these lines differ. It says how many of how many they are.
fn check_apart(name: &str, modes: &[(u32, bool)], apart: Apart) {
    let expected = std::fs::read_to_string(file(&format!("{name}.txt"))).expect("a case");
    let expected: Vec<&str> = expected.lines().skip(1).collect();
    for &(quantum, parks) in modes {
        // What is made of the page's address prints as one from outside.
        let found = run(name, quantum, parks).into_iter();
        let found: Vec<_> = found.map(|line| line.replace("unknown() ", "")).collect();
        let is_apart = |line: &str| apart.iter().any(|of| of.0 == line);
        let given = |i: usize| found.get(i).map_or("nothing", |line| line);
        let right: Vec<&str> = (expected.iter().enumerate())
            .filter(|(i, line)| is_apart(line) && given(*i) == **line)
            .map(|(_, line)| *line)
            .collect();
        assert!(
            right.is_empty(),
            "lines of {name} come right, so they leave the list: {right:#?}"
        );
        let count = expected.iter().filter(|line| is_apart(line)).count();
        assert!(
            count >= apart.len(),
            "the list for {name} has a line that is not in it"
        );
        if !apart.is_empty() {
            println!(
                "{name}: {count} of {} lines differ from Chrome's, each named",
                expected.len()
            );
        }
        let wrong = expected.iter().enumerate().filter_map(|(i, line)| {
            let found = given(i);
            let is_wrong = found != *line && !is_apart(line);
            is_wrong.then(|| format!("{}: {found}\n  not {line}\n", i + 1))
        });
        let wrong: String = wrong.take(100).collect();
        assert!(
            wrong.is_empty(),
            "lines of {name}, {quantum} units a turn, parked: {parks}\n{wrong}"
        );
        assert_eq!(found.len(), expected.len(), "lines of {name}");
    }
}

#[test]
fn the_pointer_does_to_a_page_what_it_does_in_chrome() {
    check("pointer");
    check("frame_acts");
}

#[test]
fn the_keys_do_to_a_page_what_they_do_in_chrome() {
    check("keys");
}

#[test]
fn replies_are_read_as_they_come_as_in_chrome() {
    check("pieces");
    check("xhr_pieces");
}

#[test]
fn webassembly_is_as_in_chrome() {
    check("wasm");
}

#[test]
fn each_instruction_on_vectors_does_what_it_does_in_chrome() {
    check_in("wasm-vectors", &[MODES[0]]);
}

#[test]
fn an_exception_goes_through_webassembly_as_in_chrome() {
    check("wasm-exceptions");
}

#[test]
fn no_instruction_catches_a_stack_that_is_too_deep_as_in_chrome() {
    check_in("wasm-too-deep", &[MODES[0]]);
}

#[test]
fn a_tag_and_an_exception_are_as_a_script_makes_them_in_chrome() {
    check("wasm-tag");
}

#[test]
fn a_module_is_compiled_with_options() {
    check("wasm-strings");
}

#[test]
fn texts_are_read_and_written_in_their_encoding_as_in_chrome() {
    check("encodings");
}

#[test]
fn a_pipe_ends_ahead_of_its_last_chunk_as_in_chrome() {
    check("pipe_ends");
}

#[test]
fn a_request_says_its_referrer_as_in_chrome() {
    check("request_referrer");
}

#[test]
fn a_worker_runs_beside_the_page_as_in_chrome() {
    check("worker");
    check("worker_module");
    check("worker-more");
    check("shared_worker");
}

#[test]
fn an_event_stream_is_read_as_in_chrome() {
    check("event_source");
}

#[test]
fn a_socket_is_spoken_on_as_in_chrome() {
    check("socket");
}

#[test]
fn xml_is_read_as_in_chrome() {
    check("xml");
}

#[test]
fn a_sheet_in_the_body_holds_the_parser_as_in_chrome() {
    check("body_sheets");
}

#[test]
fn lists_are_numbered_and_change_as_in_chrome() {
    check("lists");
}

#[test]
fn svg_files_have_the_sizes_that_chrome_has() {
    check("drawings");
}

#[test]
fn sheets_import_others_as_in_chrome() {
    check("imports");
}

#[test]
fn a_page_hears_of_its_windows_size_as_in_chrome() {
    check("resized");
}

/// A document at the zooms that a person gives it, and on screens of many pixels, with elements that have a `zoom` of their own.
#[test]
fn a_zoomed_page_measures_as_in_chrome() {
    check("zoom");
    for size in [
        "1.1x1", "1.25x1", "1.5x1", "0.5x1", "0.75x1", "0.9x1", "1x1.25", "1.1x1.25",
    ] {
        check_in(&format!("zoom@{size}"), &[MODES[0], MODES[3]]);
    }
}

#[test]
fn a_fragment_is_scrolled_to_and_a_place_given_back() {
    check("fragment");
}

#[test]
fn a_document_that_loads_with_a_fragment_stays_at_its_target() {
    check("fragment-loads");
}

#[test]
fn errors_and_pictures_are_cloned_as_in_chrome() {
    check("clone-more");
}

#[test]
fn no_script_runs_in_a_sandbox_that_allows_none() {
    check("sandbox-scripts");
}

#[test]
fn a_document_is_stopped_as_in_chrome() {
    check("stop");
}

#[test]
fn a_policy_puts_the_page_in_a_sandbox() {
    check("sandbox-alone");
    check("sandbox-allows");
    check("sandbox-by-itself");
}

#[test]
fn what_is_transferred_goes_once_the_value_is_copied() {
    check("transfer-order");
}

#[test]
fn a_fragment_scrolls_no_picture_in_a_frame() {
    check("fragment-svg");
}

#[test]
fn a_frame_whose_container_has_no_box_has_none() {
    check("frame-unseen");
}

#[test]
fn a_frame_hears_that_its_container_is_another() {
    check("frame-heeds");
}

#[test]
fn a_frame_has_the_size_of_its_container_as_that_is_now() {
    check("resized-frame");
}

#[test]
fn links_have_the_parts_of_their_addresses_as_in_chrome() {
    check("hyperlinks");
}

#[test]
fn what_a_link_names_is_fetched_as_in_chrome() {
    check("links");
}

#[test]
fn a_rejection_that_nobody_handles_is_told_as_in_chrome() {
    check("rejections");
    check("rejections-in-frames");
}

#[test]
fn custom_elements_react_as_in_chrome() {
    check("custom-elements");
}

#[test]
fn a_node_moves_as_in_chrome() {
    check("move-before");
}

#[test]
fn shadow_trees_are_as_in_chrome() {
    check("shadow");
}

#[test]
fn attributes_are_nodes_as_in_chrome() {
    check("attributes");
}

#[test]
fn svg_reflects_as_in_chrome() {
    check("svg");
}

#[test]
fn a_page_finds_of_its_browser_what_it_does_in_chrome() {
    check("browser");
}

#[test]
fn events_have_the_members_of_chrome() {
    check("events");
}

#[test]
fn tables_and_gauges_are_those_of_chrome() {
    check("tables");
}

#[test]
fn an_element_says_its_text_as_in_chrome() {
    check("inner-text");
}

#[test]
fn global_attributes_are_read_as_in_chrome() {
    check("html-element");
}

#[test]
fn an_image_keeps_its_promises() {
    check("decode");
}

#[test]
fn a_digest_is_that_of_chrome() {
    check("digest");
}

#[test]
fn what_is_in_a_block_goes_down_in_it_as_in_chrome() {
    check("align-blocks");
}

#[test]
fn a_box_out_of_the_flow_is_aligned_as_in_chrome() {
    check("align-away");
}

#[test]
fn cycles_and_cut_shorthands_are_those_of_chrome() {
    check("cut-shorthands");
}

#[test]
fn sheets_are_disabled_and_titled_as_in_chrome() {
    check("disabled-sheets");
}

#[test]
fn the_sheet_of_a_link_holds_until_the_next_one_came() {
    check("sheets-again");
}

#[test]
fn a_field_of_files_has_the_parts_that_it_has_in_chrome() {
    check("file-fields");
}

#[test]
fn a_list_box_has_the_rows_that_it_has_in_chrome() {
    check("list-boxes");
}

#[test]
fn a_month_that_is_left_is_a_value_of_which_the_page_hears() {
    check("date-leaves");
}

#[test]
fn what_a_script_selects_in_a_list_box_comes_into_view() {
    check("list-setters");
}

#[test]
fn scroll_bars_are_pressed_and_dragged_as_in_chrome() {
    check("scroll-bar-acts");
}

#[test]
fn those_that_the_page_has_something_for_are_as_well() {
    check("acts-on-own-bars");
}

#[test]
fn a_query_that_is_asked_again_finds_what_chrome_finds() {
    check("queries-again");
}

#[test]
fn a_select_is_chosen_in_as_in_chrome() {
    check("select-keys");
    check("list-acts");
    check("disabled-press");
}

#[test]
fn the_fields_of_dates_have_the_keys_as_in_chrome() {
    check("date-keys");
}

#[test]
fn a_calendar_has_the_keys_as_in_chrome() {
    check("picker-dates");
}

#[test]
fn a_colour_has_the_keys_as_in_chrome() {
    check("picker-colours");
}

#[test]
fn files_that_are_chosen_are_there_as_in_chrome() {
    check("files-chosen");
}

#[test]
fn a_picker_has_the_keys_as_in_chrome() {
    check("picker-keys");
}

#[test]
fn grid_columns_have_their_shares_as_in_chrome() {
    check("grid-shares");
}

#[test]
fn a_button_stands_on_its_last_line_as_in_chrome() {
    check("button-lines");
}

#[test]
fn lines_are_justified_as_in_chrome() {
    check("justified");
}

#[test]
fn lines_have_hyphens_as_in_chrome() {
    check("hyphens");
}

#[test]
fn lines_have_tabs_as_in_chrome() {
    check("tabs");
    check("tabs-more");
}

#[test]
fn lines_are_cut_as_in_chrome() {
    check("cut-lines");
}

#[test]
fn any_value_is_told_from_none_as_in_chrome() {
    check("any-values");
}

#[test]
fn custom_properties_move_as_in_chrome() {
    check("moving-variables");
}

#[test]
fn a_value_moves_through_those_of_chrome() {
    check("animated-values");
}

#[test]
fn transitions_and_animations_go_and_are_told_of_as_in_chrome() {
    check("animations");
}

#[test]
fn what_moves_leaves_a_control_the_look_that_the_page_gave_it() {
    check("animated-look");
}

#[test]
fn a_script_animates_as_in_chrome() {
    check("web-animations");
}

#[test]
fn no_frame_comes_before_the_sheets_of_the_head() {
    check("transitions-load");
}

#[test]
fn shadow_trees_and_frames_animate_as_in_chrome() {
    check("animations-in-trees");
}

#[test]
fn a_shadow_tree_asks_what_is_around_its_host_as_in_chrome() {
    check("host-context");
}

#[test]
fn a_wheel_scrolls_the_box_that_chrome_does() {
    check("wheels");
    check("wheels-body");
}

#[test]
fn animations_are_listed_by_their_elements_in_all_trees() {
    check("animations-in-order");
}

#[test]
fn what_is_in_a_drawing_animates_as_in_chrome() {
    check("animations-in-drawings");
}

#[test]
fn keys_are_those_of_chrome() {
    check("idb-keys");
}

#[test]
fn stores_have_what_they_have_in_chrome() {
    check("idb-stores");
}

#[test]
fn transactions_go_as_in_chrome() {
    check("idb-transactions");
}

#[test]
fn faces_are_those_of_chrome() {
    check("fonts");
}

#[test]
fn fonts_are_ready_when_they_are_in_chrome() {
    check("fonts-ready");
}

#[test]
fn caches_keep_what_they_do_in_chrome() {
    check("caches");
}

#[test]
fn keys_do_what_they_do_in_chrome() {
    check("ciphers");
}

#[test]
fn keys_of_two_parts_do_what_they_do_in_chrome() {
    check("curves");
}

#[test]
fn rsa_and_ed25519_do_what_they_do_in_chrome() {
    check("signatures");
}

#[test]
fn media_say_what_they_do_in_chrome() {
    check("media");
}

#[test]
fn types_of_media_are_what_chrome_takes_them_for() {
    check("media-types");
}

/// What a page puts together from pieces has its frames, its ranges and its events as in Chrome.
#[test]
fn a_media_source_goes_as_in_chrome() {
    check("mediasource");
}

/// The same of WebM, whose clusters come cut anywhere.
#[test]
fn a_media_source_takes_webm_as_in_chrome() {
    check("mediasource-webm");
}

/// Chrome has none for the pictures of one file, and this browser for those of any.
#[test]
fn a_video_that_nobody_decodes_fails_as_in_chrome() {
    check("media-none");
}

/// Nothing is loud on a page that nobody did anything with: not by play(), and not as what plays without a sound gets one.
#[test]
fn a_page_is_not_loud_by_itself() {
    check("media-unmuted");
}

/// Files that the page has itself, by a `data:` and a `blob:` address.
#[test]
fn media_of_the_page_itself_are_read() {
    check("media-here");
}

#[test]
fn expressions_find_what_they_do_in_chrome() {
    check("xpath");
}

#[test]
fn events_say_where_they_are_in_a_layer_as_in_chrome() {
    check("layer");
}

#[test]
fn a_part_of_a_text_has_the_place_that_it_has_in_chrome() {
    check("places");
}

#[test]
fn texts_have_the_direction_that_they_have_in_chrome() {
    check("directions");
}

#[test]
fn details_fold_as_in_chrome() {
    check("folds");
}

#[test]
fn the_frames_of_a_frameset_load_as_in_chrome() {
    check("frameset");
}

#[test]
fn web_audio_has_and_refuses_what_it_does_in_chrome() {
    check("sounds");
}

#[test]
fn navigations_tell_and_keep_what_they_do_in_chrome() {
    check("navigation");
}

#[test]
fn a_script_intercepts_a_navigation_as_in_chrome() {
    check("intercepts");
}

#[test]
fn a_policy_forbids_what_is_inline_as_in_chrome() {
    check_large("policies-inline");
}

#[test]
fn a_policy_forbids_requests_as_in_chrome() {
    check_large("policies-requests");
}

#[test]
fn an_isolated_page_shares_memory_as_in_chrome() {
    check("shared-memory");
}

#[test]
fn a_page_that_is_not_isolated_shares_none_as_in_chrome() {
    check("shared-memory-alone");
}

#[test]
fn reports_are_observed_as_in_chrome() {
    check("reports-observed");
}

#[test]
fn the_policies_of_headers_hold_as_in_chrome() {
    check("policies-headers");
}

#[test]
fn an_inline_script_stands_in_its_document_as_in_chrome() {
    check("inline-places");
}

#[test]
fn errors_of_a_script_from_elsewhere_are_muted() {
    check("muted");
}

#[test]
fn an_inline_module_has_its_events() {
    check("inline-modules");
}

#[test]
fn a_sheet_is_a_module() {
    check("css-modules");
}

#[test]
fn an_error_is_copied_with_its_cause() {
    check("clones-of-errors");
}

#[test]
fn a_text_is_wrong_where_it_is_in_chrome() {
    check("syntax-errors");
}

#[test]
fn what_takes_a_trusted_value_is_as_in_chrome() {
    check("trusted-types");
}

#[test]
fn a_script_counts_as_trusted_as_in_chrome() {
    check("trusted-scripts");
}

#[test]
fn a_media_session_is_what_chrome_gives_a_page() {
    check("mediasession");
}

#[test]
fn an_audio_graph_renders_what_it_does_in_chrome() {
    check("audio");
}

#[test]
fn dialogs_open_and_close_as_in_chrome() {
    check("dialogs");
}

#[test]
fn popovers_show_and_hide_as_in_chrome() {
    check("popovers");
}

#[test]
fn a_close_request_closes_what_it_does_in_chrome() {
    check("closes");
}

#[test]
fn buttons_open_dialogs_and_popovers_as_in_chrome() {
    check("invokers");
}

#[test]
fn the_top_layer_stands_where_it_does_in_chrome() {
    check("layers");
}

#[test]
fn a_point_is_beside_the_letter_that_it_is_in_chrome() {
    check("caret");
}

#[test]
fn ranges_live_as_in_chrome() {
    check("ranges");
}

#[test]
fn a_selection_is_that_of_chrome() {
    check("selection");
}

#[test]
fn a_caret_goes_by_steps_as_in_chrome() {
    check("selection-steps");
}

#[test]
fn the_pointer_and_the_keys_select_as_in_chrome() {
    check("selection-acts");
}

#[test]
fn a_press_of_any_button_selects_as_in_chrome() {
    check("selection-presses");
}

#[test]
fn a_key_asks_for_the_menu_as_in_chrome() {
    check("context-menu");
}

#[test]
fn a_document_may_do_what_is_handed_down_to_it_as_in_chrome() {
    check("feature-policy");
}

#[test]
fn a_scroller_moves_animations_as_in_chrome() {
    check("scroll-timelines");
}

#[test]
fn a_selection_beyond_the_edge() {
    check("selection-scrolls");
}

#[test]
fn a_text_is_copied_and_pasted_as_in_chrome() {
    check("clipboard");
}

#[test]
fn a_script_reads_what_the_person_allows_it_as_in_chrome() {
    check("clipboard-reads");
}

#[test]
fn a_text_is_told_of_before_it_is_written_as_in_chrome() {
    check("text-input");
}

#[test]
fn what_is_no_number_yet_stands_in_its_field_as_in_chrome() {
    check("typed-numbers");
}

#[test]
fn what_a_site_has_types_of_its_own_for_is_pasted_as_in_chrome() {
    check("clipboard-types");
}

#[test]
fn a_picture_is_copied_and_pasted_as_in_chrome() {
    check("clipboard-pictures");
}

#[test]
fn an_input_method_composes_a_text_as_in_chrome() {
    check("composition");
}

#[test]
fn a_script_writes_and_reads_items_as_in_chrome() {
    const APART: Apart = &[(
        "supports text/plain true,text/html true,image/png true,image/svg+xml true,image/jpeg false,text/uri-list false,TEXT/PLAIN false, false,web text/plain true,web a/b true,web a false,Web a/b false",
        "drawings, and the formats of a site's own, are not there",
    )];
    check_apart("clipboard-items", &MODES, APART);
}

#[test]
fn a_policy_keeps_a_page_from_the_clipboard_as_in_chrome() {
    check("clipboard-policy");
}

#[test]
fn a_field_is_selected_in_as_in_chrome() {
    check("selection-fields");
}

#[test]
fn the_focus_moves_as_in_chrome() {
    check("focus");
}

#[test]
fn microtasks_run_before_a_script_of_the_parser_as_in_chrome() {
    check("script-checkpoint");
}

#[test]
fn streams_carry_bodies_as_in_chrome() {
    check("streams");
}

#[test]
fn a_document_is_opened_again_as_in_chrome() {
    check("reopened");
}

#[test]
fn a_script_that_was_prepared_in_a_document_without_a_window_runs_nowhere() {
    check("scripts-apart");
}

#[test]
fn a_document_that_no_window_shows_is_written_as_in_chrome() {
    check("write-apart");
}

#[test]
fn a_page_loads_in_the_order_of_chrome() {
    check("load");
}

#[test]
fn sheets_and_rules_are_changed_as_in_chrome() {
    check("sheets");
    check("adopted-array");
}

#[test]
fn declarations_are_set_as_in_chrome() {
    check("declarations");
}

#[test]
fn style_sheets_hold_and_block_as_in_chrome() {
    check("styles");
}

#[test]
fn a_data_transfer_that_a_script_makes_is_what_chrome_makes() {
    check("transfer");
}

#[test]
fn touches_and_sensors_have_the_events_that_chrome_gives_them() {
    check("sensors");
}

#[test]
fn a_request_has_the_signal_that_chrome_gives_it() {
    check("signals");
}

#[test]
fn what_a_page_fetches_is_what_chrome_gives_it() {
    check("fetch");
}

#[test]
fn a_request_names_the_address_space_of_its_target_as_in_chrome() {
    check("address-space");
}

#[test]
fn inserted_scripts_run_in_the_order_of_chrome() {
    check("inserted");
}

#[test]
fn addresses_are_resolved_as_in_chrome() {
    check("addresses");
}

#[test]
fn entries_are_told_as_in_chrome() {
    check("timeline");
}

#[test]
fn what_a_page_loaded_is_kept_as_far_as_there_is_room() {
    check("resource-buffer");
}

/// What Chrome calls the vitals of a page: the largest thing that it painted, and what moved.
#[test]
fn a_page_hears_of_what_was_painted_and_what_moved() {
    check("vitals");
}

#[test]
fn a_page_hears_which_picture_is_the_largest() {
    check("vitals-pictures");
}

#[test]
fn a_page_hears_which_boxes_moved() {
    check("layout-shifts");
}

#[test]
fn a_page_hears_which_boxes_moved_in_one_that_stands_as_it_did() {
    check("layout-shifts-lines");
}

#[test]
fn a_page_hears_which_boxes_moved_while_they_were_transparent() {
    const APART: Apart = &[(
        "it moves as it comes, one in it: 0.00061 l [0 0 300 20 > 0 60 300 20]",
        "Chrome 159 has a box with a layer of its own be known on where one around it is wholly transparent",
    )];
    check_apart("layout-shifts-clear", &MODES, APART);
}

#[test]
fn a_page_hears_which_boxes_moved_in_one_that_carries_them() {
    check("layout-shifts-carried");
}

#[test]
fn a_page_hears_how_long_the_person_waited() {
    check("event-timing");
}

#[test]
fn a_document_has_the_times_of_its_load() {
    check("load-timing");
}

#[test]
fn an_import_map_says_what_a_specifier_names() {
    check("import-map");
}

#[test]
fn a_javascript_address_runs_as_in_chrome() {
    check("javascript");
}

#[test]
fn a_page_that_loads_keeps_no_entry_as_in_chrome() {
    check("loading");
}

#[test]
fn windows_share_an_agent_as_in_chrome() {
    check("windows-share");
}

#[test]
fn a_beacon_is_sent_as_in_chrome() {
    check("beacon");
}

/// A form goes to the frame `f`, which there is none of here: the page is told by the harness what the server was asked.
#[test]
fn a_form_is_submitted_as_in_chrome() {
    check("submits");
}

#[test]
fn blobs_and_forms_are_read_and_sent_as_in_chrome() {
    check("blobs");
}

#[test]
fn a_click_on_a_control_acts_as_in_chrome() {
    check("acts");
}

/// HTML §8.1.8.1 "getting the current value of the event handler": the names that the function of an attribute's text finds.
#[test]
fn an_inline_handler_stands_in_its_element_as_in_chrome() {
    check("handlers");
}

#[test]
fn document_all_is_undefined_as_in_chrome() {
    check("all");
}

#[test]
fn an_error_says_its_calls_as_in_chrome() {
    check("stack");
}

#[test]
fn a_click_follows_a_link_as_in_chrome() {
    check("click");
}

#[test]
fn an_exchange_goes_as_in_chrome() {
    check("xhr");
}

#[test]
fn modules_run_in_the_order_of_chrome() {
    check("modules");
}

#[test]
fn the_history_of_a_document_is_that_of_chrome() {
    check("history");
}

#[test]
fn observers_hear_scripts_and_the_parser_as_in_chrome() {
    check("observe");
}

#[test]
fn a_noscript_has_no_box_where_scripts_run() {
    check("noscript");
}

#[test]
fn boxes_are_where_chrome_has_them() {
    check("boxes");
}

#[test]
fn a_second_has_sixty_frames() {
    check("frames");
}

#[test]
fn positioned_boxes_are_where_chrome_has_them() {
    check("placed");
}

#[test]
fn transforms_move_boxes_as_in_chrome() {
    check("transforms");
}

#[test]
fn grids_are_laid_out_as_in_chrome() {
    check("grid");
    check("grid-items");
    check("subgrid");
}

/// Fullscreen §3 API, with the act of a person that it needs, and what styles, frames and shadow trees have of it.
#[test]
fn an_element_has_the_screen_as_in_chrome() {
    check("full-screen");
}

/// CSS Properties and Values API 1 §4.1 The registerProperty() Function, what it refuses, and what its values are and become.
#[test]
fn a_script_registers_properties() {
    check("register-property");
}

#[test]
fn tables_are_laid_out_as_in_chrome() {
    check("table_layout");
}

#[test]
fn registered_properties_go_by_their_own_font() {
    check("registered");
}

#[test]
fn inline_boxes_are_painted_in_the_order_of_chrome() {
    check("inline_contexts");
}

#[test]
fn planes_in_space_are_where_chrome_has_them() {
    check("planes");
}

#[test]
fn planes_in_planes_are_where_chrome_has_them() {
    check("planes-in-planes");
}

#[test]
fn a_point_finds_what_a_clip_path_leaves_as_in_chrome() {
    check("clip-paths");
}

#[test]
fn markup_of_xml_is_read_and_written_as_in_chrome() {
    check("xml-markup");
}

#[test]
fn svg_elements_hear_that_they_are_loaded_as_in_chrome() {
    check("svg-load");
}

#[test]
fn drawings_say_where_their_elements_are_as_in_chrome() {
    check("svg-geometry");
}

#[test]
fn a_pointer_finds_the_elements_of_a_drawing_as_in_chrome() {
    check("svg-pointer");
}

#[test]
fn a_document_that_is_a_drawing_has_boxes_in_it() {
    check("svg-root");
}

#[test]
fn an_image_that_a_policy_blocks_in_one_document_loads_in_another() {
    check("images-beside-policies");
}

#[test]
fn a_box_around_a_picture_that_is_a_share_of_it_is_as_wide_as_in_chrome() {
    check("shares-of-pictures");
}

#[test]
fn images_of_drawings_load_as_in_chrome() {
    check("svg-image");
}

#[test]
fn a_use_shows_what_another_file_has_as_in_chrome() {
    check("svg-use");
}

#[test]
fn a_document_that_one_in_it_opens_keeps_its_origin() {
    check("opened-from-within");
}

#[test]
fn a_pointer_that_stands_still_is_on_what_comes_there() {
    check("pointer-still");
}

#[test]
fn an_element_has_the_pointer_as_a_script_says() {
    check("pointer-capture");
}

#[test]
fn a_text_in_a_copy_has_its_faces() {
    check("svg-use-text");
}

#[test]
fn a_reference_of_svg_to_the_page_by_its_address_is_its_own_as_in_chrome() {
    check("svg-own-address");
}

#[test]
fn animations_of_svg_are_as_in_chrome() {
    check("svg-smil");
}

#[test]
fn animations_of_svg_begin_by_each_other_as_in_chrome() {
    check("svg-smil-events");
}

#[test]
fn a_relative_length_of_svg_is_in_user_units_as_in_chrome() {
    check("svg-length-units");
}

#[test]
fn documents_without_a_window_are_as_in_chrome() {
    check("unshown-documents");
}

#[test]
fn a_form_has_its_controls_by_name_as_in_chrome() {
    check("form-names");
}

#[test]
fn a_document_opened_while_it_fires_its_load_event_fires_none_as_in_chrome() {
    check("reopened-in-load");
}

#[test]
fn live_collections_follow_the_changes_as_in_chrome() {
    check("collection-changes");
}

#[test]
fn an_element_is_what_it_is_whatever_its_prefix_as_in_chrome() {
    check("prefixed");
}

#[test]
fn a_window_has_bars_as_wide_as_its_root_says() {
    check("window-bar-width");
}

#[test]
fn what_is_seen_keeps_its_place_as_something_above_it_changes() {
    check("scroll-anchors");
}

#[test]
fn a_box_has_room_for_a_scroll_bar_that_is_not_there() {
    check("scroll-gutters");
}

#[test]
fn a_page_says_how_wide_the_scroll_bars_of_its_boxes_are() {
    check("scroll-bars-of-own");
}

#[test]
fn the_body_or_the_root_says_how_wide_those_of_the_window_are() {
    check("window-bars-of-own");
}

#[test]
fn a_frame_that_is_turned_hears_of_the_pointer_in_its_own_space() {
    check("frame-in-a-turn");
}

#[test]
fn boxes_whose_text_goes_from_the_right_scroll_as_in_chrome() {
    check("rtl-scroll");
}

#[test]
fn documents_that_are_no_html_are_as_in_chrome() {
    check("documents");
}

#[test]
fn spaces_hang_behind_lines_as_in_chrome() {
    check("hanging");
}

#[test]
fn texts_that_go_both_ways_stand_as_in_chrome() {
    check("bidi");
}

#[test]
fn columns_break_where_they_do_in_chrome() {
    check("columns");
}

#[test]
fn containers_are_asked_for_their_size_as_in_chrome() {
    check("containers");
}

#[test]
fn floats_stand_where_they_do_in_chrome() {
    check("floats");
}

#[test]
fn boxes_are_aligned_by_their_baselines_as_in_chrome() {
    check("baselines");
}

#[test]
fn a_ratio_gives_a_box_its_other_side_as_in_chrome() {
    check("ratio");
}

#[test]
fn quirks_and_overflow_are_those_of_chrome() {
    check("overflow");
}

#[test]
fn a_missing_image_is_its_text_or_a_frame() {
    check("broken-images");
    check("broken-images-quirks");
}

#[test]
fn a_block_without_a_line_has_a_baseline_in_what_holds_it() {
    check("inner-baselines");
}

#[test]
fn a_style_attribute_asks_for_its_images() {
    check("style-asks");
}

#[test]
fn a_transform_changes_how_far_there_is_to_scroll() {
    check("moved-overflow");
}

#[test]
fn observers_see_boxes_as_in_chrome() {
    check("observers");
    check("observed-again");
}

#[test]
fn a_written_script_from_outside_holds_the_parser_up() {
    check("write");
}

#[test]
fn messages_and_timers_come_in_the_order_of_chrome() {
    check("messages");
}

#[test]
fn tasks_have_their_turn_by_their_priority() {
    check("scheduler");
}

#[test]
fn locks_are_held_in_turn() {
    check("locks");
}

#[test]
fn a_channel_reaches_those_of_its_name() {
    check("broadcast");
}

#[test]
fn the_documents_of_iframes_are_what_chrome_has() {
    check("iframes");
    check("frames-far");
    check("frame-replaced");
    check("frame-margins");
    check("storage-frames");
}

#[test]
fn what_is_lazy_is_asked_for_where_chrome_does() {
    check("lazy");
}

#[test]
fn what_a_machine_at_rest_answers_is_what_chrome_says() {
    check("small");
}

#[test]
fn the_cookie_store_has_the_cookies_of_the_document() {
    check("cookie-store");
}

#[test]
fn a_picture_shows_the_source_that_chrome_chooses() {
    check("pictures");
}

#[test]
fn an_image_is_asked_for_once_a_script_is_done_with_it() {
    check("sources");
}

#[test]
fn a_point_finds_what_is_on_top_as_in_chrome() {
    check("points");
}

#[test]
fn a_shadow_tree_is_styled_as_in_chrome() {
    check("shadow-styles");
}

#[test]
fn a_canvas_shows_what_it_does_in_chrome() {
    check("canvas");
}

#[test]
fn a_canvas_has_the_state_that_it_has_in_chrome() {
    check("canvas-state");
}

#[test]
fn matrices_are_those_of_chrome() {
    check("matrix");
}

#[test]
fn what_takes_no_part_in_a_table_is_a_box_as_in_chrome() {
    check("odd-boxes");
}

#[test]
fn a_value_at_the_edge_of_what_is_read_is_that_of_chrome() {
    check("odd-values");
}

#[test]
fn a_box_before_the_content_is_laid_out_as_in_chrome() {
    check("pseudo-boxes");
}

#[test]
fn a_canvas_that_is_no_element_does_what_it_does_in_chrome() {
    check("offscreen");
}

#[test]
fn a_canvas_shows_what_is_drawn_elsewhere_as_in_chrome() {
    check("offscreen-control");
}

#[test]
fn the_first_letter_of_a_text_is_that_of_chrome() {
    check("first-letter");
}

#[test]
fn columns_in_columns_break_where_they_do_in_chrome() {
    check("columns-nested");
}

#[test]
fn an_item_fits_in_its_line_as_in_chrome() {
    check("flex-lines");
}

#[test]
fn a_table_between_insets_is_as_large_as_in_chrome() {
    check("tables-away");
}

#[test]
fn a_clip_leaves_what_it_does_in_chrome() {
    check("clip");
}

#[test]
fn a_text_has_the_case_that_it_has_in_chrome() {
    check("text-transform");
}

#[test]
fn a_fixed_table_has_the_columns_that_it_has_in_chrome() {
    check("table-fixed");
}

#[test]
fn the_units_of_a_font_come_to_what_they_do_in_chrome() {
    check("font-units");
}

#[test]
fn an_outline_changes_no_layout() {
    check("outlines");
}

#[test]
fn colours_are_those_of_the_scheme_as_in_chrome() {
    check("color-schemes");
}

/// The boxes of fieldsets with and without a legend, and how they scroll.
#[test]
fn a_fieldset_has_its_legend_in_its_border_as_in_chrome() {
    check("fieldsets");
}

#[test]
fn a_part_of_a_pixel_asks_for_a_bar_where_it_does_in_chrome() {
    check("scroll-bars-by-a-part");
}

/// `-webkit-center` and `justify-self` of blocks.
#[test]
fn blocks_go_where_a_line_of_text_would_as_in_chrome() {
    check("block-alignment");
}

#[test]
fn a_text_goes_into_what_is_edited_as_in_chrome() {
    check("editing-text");
}

#[test]
fn what_is_edited_is_deleted_as_in_chrome() {
    // Residual: see editing/commands.rs. Chrome selects a table before it deletes it, and joins what stands behind one with nothing.
    const APART: Apart = &[
        (
            r#"  delete  true "<p>a</p><table><tbody><tr><td>b</td></tr></tbody></table>c" 2:0 input deleteContentBackward null  false"#,
            "a deletion behind a table",
        ),
        (
            r#"  forwardDelete  true "<p>a</p><table><tbody><tr><td>b</td></tr></tbody></table>" 0.0:1 :2 input deleteContentForward ""  false"#,
            "a deletion before a table",
        ),
    ];
    check_apart("editing-deletes", &MODES, APART);
}

#[test]
fn a_paragraph_that_is_edited_is_broken_as_in_chrome() {
    const APART: Apart = &[(
        r#"  insertLineBreak  true "<br><br>" :2 input insertLineBreak null  false"#,
        "a caret behind the only `br`, which Chrome tells from the one before it here and nowhere else",
    )];
    check_apart("editing-breaks", &MODES, APART);
}

#[test]
fn the_keys_write_in_what_is_edited_as_in_chrome() {
    check("editing-keys");
}

#[test]
fn what_was_edited_is_undone_as_in_chrome() {
    check("editing-undo");
}

#[test]
fn the_keys_undo_what_was_edited_as_in_chrome() {
    check("editing-undo-keys");
}

#[test]
fn what_is_edited_has_the_looks_that_it_is_given_in_chrome() {
    const APART: Apart = &[(
        r#"  bold  true "<p style=\"\"><span style=\"font-weight: bold;\">a</span>b<b>c</b></p>" 0.1:0 0.1:1 input formatBold null  false"#,
        "two texts that were bold by their paragraph: Chrome gives one a `span` and the other a `b`, and why is not found",
    )];
    check_apart("editing-styles", &MODES, APART);
}

/// A text node with nothing but kept line feeds has places too.
#[test]
fn a_text_of_line_feeds_has_its_places() {
    check("kept-feeds");
}

/// Presses and arrows beside what is not edited in a host, and in a host with nothing in it.
#[test]
fn a_press_puts_the_caret_in_the_host_as_in_chrome() {
    check("editing-presses");
}

#[test]
fn empty_lines_are_edited_as_in_chrome() {
    const WHY: &str =
        "a caret behind the last of nothing but `br`s, which stands where ours before it does";
    const FEW: Apart = &[
        ("1 1 insertLineBreak true 2 h 2", WHY),
        ("4 1 insertLineBreak true 5 h 5", WHY),
    ];
    check_apart("editing-lines", &MODES, FEW);
}

#[test]
fn many_lines_are_edited_as_in_chrome() {
    const APART: Apart = &[(
        "3000 1 insertLineBreak true 3001 h 3001",
        "a caret behind the last of nothing but `br`s, which stands where ours before it does",
    )];
    check_apart("editing-many-lines", &MODES[..1], APART);
}

/// A layout of many pieces, which a page that is parked at each rest gets to the end of.
#[test]
fn many_boxes_are_laid_out_as_in_chrome() {
    check("many-boxes");
}

#[test]
fn a_host_without_a_line_is_as_high_as_one() {
    check("empty-hosts");
}

#[test]
fn a_text_is_pasted_into_what_is_edited_as_in_chrome() {
    const CARET: &str = "the caret in a `b`: Chrome counts it in texts that it has parted since, and shows it beside another letter than the one typed last";
    const PART: &str = "the same text, which stays two nodes in Chrome";
    const RED: &str = "two texts that were red by their paragraph: Chrome gives one a `span` and the other a `font`, and why is not found";
    const LINK: &str = "blocks that come into a link: Chrome shuts them in more links, one in another, which no parser of HTML gives back";
    const EMPTY: &str = "the caret in a `b`, and a `style` with nothing in it that Chrome leaves";
    const KEPT: &str = "the caret in a `b`, and a space that was kept before two texts were one";
    const TAB: &str = "the caret in a `b`, and a `style` that Chrome writes anew";
    const APART: Apart = &[
        (
            r#"host <b>a|b</b> "x" "<b>axb</b>" 0.2:1 beforeinput insertFromPaste null ["text/plain"]"x" 0.0:1 0.0:1 true; input insertFromPaste null ["text/plain"]"x"  false"#,
            CARET,
        ),
        (
            r#"host <p>a[b</p><p>c]d</p> "x" "<p>axd</p>" 0.1:1 beforeinput insertFromPaste null ["text/plain"]"x" 0.0:1 1.0:1 true; input insertFromPaste null ["text/plain"]"x"  false"#,
            PART,
        ),
        (
            r#"host <b>a|b</b> "x\ny" "<b>ax<br>yb</b>" 0.0:0 beforeinput insertFromPaste null ["text/plain"]"x\ny" 0.0:1 0.0:1 true; input insertFromPaste null ["text/plain"]"x\ny"  false"#,
            CARET,
        ),
        (
            r##"host <p style="color:red">a|b</p> "x\ny" "<p style=\"\"><span style=\"color: red;\">a</span><font color=\"#ff0000\">x</font></p><p style=\"\"><font color=\"#ff0000\">y</font><span style=\"color: red;\">b</span></p>" 1.0.0:0 beforeinput insertFromPaste null ["text/plain"]"x\ny" 0.0:1 0.0:1 true; input insertFromPaste null ["text/plain"]"x\ny"  false"##,
            RED,
        ),
        (
            r#"host <a href=x>a|b</a> "x\ny" "<a href=\"x\">a<a href=\"x\"><div style=\"display: inline !important;\">x<br></div></a><a href=\"x\"><div style=\"display: inline !important;\">y</div></a>b</a>" 0.2.0.0:1 beforeinput insertFromPaste null ["text/plain"]"x\ny" 0.0:1 0.0:1 true; input insertFromPaste null ["text/plain"]"x\ny"  false"#,
            LINK,
        ),
        (
            r#"host <b>a|b</b> "x y" "<b>ax yb</b>" 0.2:1 beforeinput insertFromPaste null ["text/plain"]"x y" 0.0:1 0.0:1 true; input insertFromPaste null ["text/plain"]"x y"  false"#,
            CARET,
        ),
        (
            r#"host <b>a|b</b> "\nx" "<b>a</b><div style=\"\"><b><br></b></div><b>xb</b>" 2.0:0 beforeinput insertFromPaste null ["text/plain"]"\nx" 0.0:1 0.0:1 true; input insertFromPaste null ["text/plain"]"\nx"  false"#,
            EMPTY,
        ),
        (
            r#"host <b>a|b</b> "x\n\ny" "<b>ax</b><div><b><br></b></div><b>yb</b>" 2.0:0 beforeinput insertFromPaste null ["text/plain"]"x\n\ny" 0.0:1 0.0:1 true; input insertFromPaste null ["text/plain"]"x\n\ny"  false"#,
            CARET,
        ),
        (
            r#"host <b>a|b</b> " x " "<b>a&nbsp;x b</b>" 0.2:1 beforeinput insertFromPaste null ["text/plain"]" x " 0.0:1 0.0:1 true; input insertFromPaste null ["text/plain"]" x "  false"#,
            KEPT,
        ),
        (
            r#"host <b>a|b</b> "x  y" "<b>ax&nbsp; yb</b>" 0.2:1 beforeinput insertFromPaste null ["text/plain"]"x  y" 0.0:1 0.0:1 true; input insertFromPaste null ["text/plain"]"x  y"  false"#,
            CARET,
        ),
        (
            r#"host <b>a|b</b> "x\ty" "<b>ax<span style=\"white-space: pre;\">\t</span>yb</b>" 0.4:1 beforeinput insertFromPaste null ["text/plain"]"x\ty" 0.0:1 0.0:1 true; input insertFromPaste null ["text/plain"]"x\ty"  false"#,
            TAB,
        ),
        (
            r#"host <b>a|b</b> "x\r\ny\r\nz" "<b>ax</b><div><b>y</b></div><b>zb</b>" 2.0:0 beforeinput insertFromPaste null ["text/plain"]"x\r\ny\r\nz" 0.0:1 0.0:1 true; input insertFromPaste null ["text/plain"]"x\r\ny\r\nz"  false"#,
            CARET,
        ),
        (
            r#"host <b>a|b</b> "<b>x</b>" "<b>a&lt;b&gt;x&lt;/b&gt;b</b>" 0.2:1 beforeinput insertFromPaste null ["text/plain"]"<b>x</b>" 0.0:1 0.0:1 true; input insertFromPaste null ["text/plain"]"<b>x</b>"  false"#,
            CARET,
        ),
    ];
    check_apart("editing-paste", &MODES, APART);
}

#[test]
fn markup_goes_into_what_is_edited_as_in_chrome() {
    const LINK: &str = "blocks that come into a link: Chrome shuts them in more links, one in another, which no parser of HTML gives back";
    const CELL: &str =
        "an empty `p` behind the last text of all: the caret of Chrome leaves the table";
    const APART: Apart = &[
        (
            r#"  insertHTML <p>x</p> true "<a href=\"x\">a<a href=\"x\"><p style=\"display: inline !important;\">x</p></a><a href=\"x\">b</a><br></a>" 0.1.0.0:1 input  null  false"#,
            LINK,
        ),
        (
            r#"  insertHTML <p>x</p><p>y</p> true "<a href=\"x\">a<a href=\"x\"><p style=\"display: inline !important;\">x<br></p></a><a href=\"x\"><p style=\"display: inline !important;\">y</p></a>b</a>" 0.2.0.0:1 input  null  false"#,
            LINK,
        ),
        (
            r#"  insertHTML <div>x</div> true "<a href=\"x\">a<a href=\"x\"><div style=\"display: inline !important;\">x</div></a><a href=\"x\">b</a><br></a>" 0.1.0.0:1 input  null  false"#,
            LINK,
        ),
        (
            r#"  insertHTML <p></p> true "<table><tbody><tr><td>a<p></p></td></tr></tbody></table>" :1 input  null  false"#,
            CELL,
        ),
        (
            r#"  insertHTML <p></p> true "<a href=\"x\">a<a href=\"x\">b</a><p></p><br></a>" 0:3 input  null  false"#,
            LINK,
        ),
    ];
    check_apart("editing-markup", &MODES, APART);
}

#[test]
fn a_person_cuts_what_is_edited_as_in_chrome() {
    check("editing-cuts");
}

/// Controls that stand in a host, and all that is in one.
#[test]
fn a_person_edits_around_controls_as_in_chrome() {
    check("editing-within");
    check("editing-buttons");
    check("editing-beside");
    check("editing-outside");
    const APART: Apart = &[(
        "the range moves field DIV0 ",
        "a range that a script had of the selection moves it while a field has the focus: Chrome goes by that range still",
    )];
    check_apart("editing-focus", &MODES, APART);
    check("editing-order");
}

#[test]
fn each_kind_of_edit_is_as_in_chrome() {
    check("editing-kinds");
}

#[test]
fn blocks_of_other_white_space_are_joined_as_in_chrome() {
    check_large("editing-joins");
    // A document of a frame, which each park has beside the page's.
    const APART: Apart = &[
        (
            "d insertText ab[c / <div>d]ef</div> => true <head></head><body>abc</body><div>def</div> #text 2 in BODY BODY",
            "a text over a selection that goes on behind the body: Chrome puts none, and has the caret where that began",
        ),
        (
            "h insertText ab[c / <div>d]ef</div> => true <head></head><body>abc</body><div>def</div> #text 2 in BODY BODY",
            "the same",
        ),
        (
            "b insertText ab[c / <div>d]ef</div> => true <head></head><body contenteditable=\"\">abc</body><div>def</div> #text 2 in BODY BODY",
            "the same",
        ),
        (
            "d selectAll  / <div>|def</div> => true <head></head><body></body><div>def</div> BODY 0 in HTML BODY",
            "a body with nothing in it has no first place here",
        ),
        (
            "h selectAll  / <div>|def</div> => true <head></head><body></body><div>def</div> BODY 0 in HTML BODY",
            "the same",
        ),
        (
            "b selectAll  / <div>|def</div> => true <head></head><body contenteditable=\"\"></body><div>def</div> BODY 0 in HTML BODY",
            "the same",
        ),
    ];
    check_apart("editing-beyond-body", &[MODES[0], MODES[3]], APART);
}

#[test]
fn markup_for_what_is_edited_is_trusted_as_in_chrome() {
    check("trusted-editing");
}

#[test]
fn what_is_selected_has_the_lines_that_chrome_gives_it() {
    check("range-lines");
    check("range-edges");
}

#[test]
fn markup_is_pasted_as_in_chrome_and_none_of_it_runs() {
    const APART: Apart = &[
        (
            r#"<p>a|b</p> <= <span></span> == "<p>ab</p>" 0.0:2 had the same beforeinput insertFromPaste null ["text/plain","text/html"]THE SAME; input insertFromPaste null ["text/plain","text/html"]THE SAME"#,
            "an element without a text in it: the paragraph that was parted for it stays apart",
        ),
        (
            r#"<p>a|b</p> <= <svg><a xlink:href='javascript:x()'><text>b</text></a></svg>a == "<p>ab</p><svg><a><text><br></text></a></svg><p>ab</p>" 2.0:1 had the same beforeinput insertFromPaste null ["text/plain","text/html"]THE SAME; input insertFromPaste null ["text/plain","text/html"]THE SAME"#,
            "Chrome moves the paragraph of an svg, a math or a video without the element, and loses the text in it or repeats that of the page",
        ),
        (
            r#"<p>a|b</p> <= <svg><foreignObject><b onclick=x()>b</b></foreignObject></svg>a == "<p>a<b>b</b></p><p>ab</p>" 1.0:1 had the same beforeinput insertFromPaste null ["text/plain","text/html"]THE SAME; input insertFromPaste null ["text/plain","text/html"]THE SAME"#,
            "Chrome moves the paragraph of an svg, a math or a video without the element, and loses the text in it or repeats that of the page",
        ),
        (
            r#"<p>a|b</p> <= <math><mtext>b</mtext></math>a == "<p>ab</p><p>ab</p>" 1.0:1 had the same beforeinput insertFromPaste null ["text/plain","text/html"]THE SAME; input insertFromPaste null ["text/plain","text/html"]THE SAME"#,
            "Chrome moves the paragraph of an svg, a math or a video without the element, and loses the text in it or repeats that of the page",
        ),
        (
            r#"<p>a|b</p> <= <math href='javascript:x()'>b</math>a == "<p>aab</p>" 0.0:2 had the same beforeinput insertFromPaste null ["text/plain","text/html"]THE SAME; input insertFromPaste null ["text/plain","text/html"]THE SAME"#,
            "Chrome moves the paragraph of an svg, a math or a video without the element, and loses the text in it or repeats that of the page",
        ),
        (
            r#"<p>a|b</p> <= <math><mtext><table><mglyph><style><!--</style><img title='--&gt;&lt;img src=1 onerror=x()&gt;'> == "<p>a</p><math><mtext><mglyph></mglyph><img title=\"--&gt;&lt;img src=1 onerror=x()&gt;\"></mtext></math><p>b</p>" 1.0:2 had the same beforeinput insertFromPaste null ["text/plain","text/html"]THE SAME; input insertFromPaste null ["text/plain","text/html"]THE SAME"#,
            "Chrome moves the paragraph of an svg, a math or a video without the element, and loses the text in it or repeats that of the page",
        ),
        (
            r#"<p>a|b</p> <= <video src='https://a.test/x' autoplay></video>a == "<p>aab</p><video src=\"https://a.test/x\" autoplay=\"\"></video>" 0.0:2 had the same beforeinput insertFromPaste null ["text/plain","text/html"]THE SAME; input insertFromPaste null ["text/plain","text/html"]THE SAME"#,
            "Chrome moves the paragraph of an svg, a math or a video without the element, and loses the text in it or repeats that of the page",
        ),
        (
            r#"<p>a|b</p> <= <div id=host name=b class=c data-d=e contenteditable=false>a</div> == "<p>a</p><div id=\"host\" name=\"b\" class=\"c\" data-d=\"e\" contenteditable=\"false\">a</div><p>b</p>" 1.0:0 had the same beforeinput insertFromPaste null ["text/plain","text/html"]THE SAME; input insertFromPaste null ["text/plain","text/html"]THE SAME"#,
            "Chrome has the caret in the element that is not edited",
        ),
    ];
    check_apart("paste-markup", &MODES, APART);
}

/// Known ways past a sanitizer: text of one reading that is an element in the next, handlers and addresses of scripts in every spelling, marks of
/// the clipboard's own in the markup, and trees deeper than a parser builds.
#[test]
fn no_known_way_past_the_sanitizer_leaves_a_script() {
    const APART: Apart = &[
        (
            r#""<math><mi><table><mglyph><svg><mtext><textarea><path id=\"</textarea><img onerror=x() src=1>\">" == "<math><mi><mglyph><svg><mtext><textarea></textarea></mtext></svg></mglyph></mi></math>" left: none ran: 0"#,
            "Chrome takes the last text away where it is in what draws none",
        ),
        (
            r#""<svg><![CDATA[<img src=1 onerror=x()>]]></svg>" == "<svg></svg>" left: none ran: 0"#,
            "Chrome takes the last text away where it is in what draws none",
        ),
        (
            r#"2609 units == 5649 units left: none ran: 0"#,
            "SimplifyMarkupCommand of nested elements that look the same",
        ),
        (
            r#"1584 units == "<b><b><b></b><b></b><b></b><b></b><b></b><b></b><b></b><b></b><b>a</b><img src=\"1\"></b></b>" left: none ran: 0"#,
            "SimplifyMarkupCommand of nested elements that look the same",
        ),
    ];
    check_apart("paste-bypass", &MODES, APART);
}

#[test]
fn a_copy_has_the_markup_that_chrome_gives_it() {
    check("copy-markup");
    check("copy-rules");
}

#[test]
fn a_script_copies_and_cuts_by_commands_as_in_chrome() {
    check("clipboard-commands");
    check("commands-clipboard");
    const APART: Apart = &[(
        "copy true, cut true, paste false, selectAll true, unselect true, insertText true, delete true, forwardDelete true, print true, findString true, indent true, justifyLeft true, transpose true, nothing false",
        "the commands that are not built: see editing/exec.rs",
    )];
    check_apart("commands-nested", &MODES, APART);
}

#[test]
fn commands_write_in_a_field_as_in_chrome() {
    const GONE: &str = "steps in a field that is gone, of which Chrome counts two";
    const ALL: &str =
        "a selection of the whole document, which Chrome keeps when all in it is another";
    const APART: Apart = &[
        (
            r#"<textarea>abcd</textarea> 1,1 undo undefined true false "" true "abcd" 1,1,forward textarea "#,
            GONE,
        ),
        (
            r#"<textarea>abcd</textarea> 1,3 undo undefined true false "" true "abcd" 1,3,forward textarea "#,
            GONE,
        ),
        (
            r#"<input disabled value=abcd> 1,3 unselect undefined true false "" true "abcd" 1,3,forward body "#,
            ALL,
        ),
        (
            r#"<input type=checkbox> 1,3 unselect undefined true false "" true "on" ,, input "#,
            ALL,
        ),
    ];
    check_apart("commands-fields", &MODES, APART);
}

#[test]
fn a_line_of_a_field_is_deleted_as_in_chrome() {
    check("field-lines");
}

#[test]
fn patterns_of_addresses_are_those_of_chrome() {
    check("url-patterns");
}
