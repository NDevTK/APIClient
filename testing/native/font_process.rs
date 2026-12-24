//! The font process and its zone. The process: sealed, it opens no file, a font of the machine's as little as one of the system's
//! settings, and it reads what the zone gives it ranges of. The table: what is in a file is kept, so a second session reads none, and a
//! new or changed file alone is read again; a file that is no font is counted; a font whose file has changed since is the answer to
//! nothing; and of a collection each font is handed over alone. The zone against a process that breaks on one file, by garbage, a
//! message too long, a record of another form, a part of one, a range of another file, asking without end, an end, a kill or silence:
//! that file is lost and no other. The stand-ins are this binary, started in the font role.
//!
//!   cargo test --profile host-dev -p apiclient-fonts --test font_process

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use apiclient_fonts::font_process::{self, EXIT_REFUSED, OPEN_CONTROL, SWITCH, Source, Zone};
use apiclient_fonts::languages::Orthographies;
use apiclient_fonts::scanner::Scanner;
use apiclient_fonts::settings::Surroundings;
use apiclient_fonts::{FontFile, FontTable};
use apiclient_messages::fonts::{self, Font, Look, Question, Slant, ToZone};
use apiclient_messages::{Bytes, Str, frame};
use apiclient_sandbox::{Role, lockdown};

/// Two fonts that the system has, each alone in its file, and a file of its settings.
#[cfg(target_os = "linux")]
mod system {
    pub const FONTS: &str = "/usr/share/fonts";
    pub const SANS: [&str; 3] = ["DejaVuSans.ttf", "DejaVu Sans", "DejaVuSans"];
    pub const MONO: [&str; 2] = ["DejaVuSansMono.ttf", "DejaVu Sans Mono"];
    pub const REFUSED: [&str; 2] = ["/etc/passwd", "/proc/self/maps"];
}
#[cfg(target_os = "macos")]
mod system {
    pub const FONTS: &str = "/System/Library/Fonts";
    pub const SANS: [&str; 3] = ["Arial.ttf", "Arial", "ArialMT"];
    pub const MONO: [&str; 2] = ["Courier New.ttf", "Courier New"];
    pub const REFUSED: [&str; 2] = ["/etc/passwd", "/etc/hosts"];
}
#[cfg(windows)]
mod system {
    pub const FONTS: &str = r"C:\Windows\Fonts";
    pub const SANS: [&str; 3] = ["arial.ttf", "Arial", "ArialMT"];
    pub const MONO: [&str; 2] = ["consola.ttf", "Consolas"];
    pub const REFUSED: [&str; 2] = [
        r"C:\Windows\win.ini",
        r"C:\Windows\System32\drivers\etc\hosts",
    ];
}
use system::{MONO, SANS};

const MODE: &str = "--stand-in";
/// The first bytes of the file a stand-in breaks on.
const BREAK: &[u8] = b"BREAK";

/// A process of the font role that breaks on BREAK's file as `mode` says, and answers as the real one to every other.
fn stand_in(mode: &str) -> ! {
    let mut locked = lockdown(Role::Fonts, &[]);
    let zone = RefCell::new(Zone::new(locked.channel()));
    let orthographies = Orthographies::read();
    loop {
        let of = font_process::next(&zone);
        let mut head = [0; BREAK.len()];
        if !(of.read_at(0, &mut head) && head == *BREAK) {
            font_process::answer(&of, &orthographies);
            continue;
        }
        let put = |b: &[u8]| zone.borrow_mut().chan.write_all(b).expect("the zone reads");
        let record = |bytes: &[u8]| ToZone::Record {
            file: of.file,
            bytes: Bytes::new(bytes).expect("a few bytes"),
            last: true,
        };
        match mode {
            "garbage" => put(&[0xff; 64]),
            "too-long" => put(&(65u32 << 20).to_le_bytes()),
            "another-form" => put(&frame(&record(&[1, 0, 0, 0, 7, 7, 7, 7, 7]))),
            "a-part" => {
                let whole = frame(&record(&[0; 4]));
                put(&whole[..whole.len() - 1]);
                std::process::exit(0);
            }
            "another-file" => put(&frame(&ToZone::Ask {
                file: fonts::File(of.file.0 - 1),
                at: 0,
                length: 4,
            })),
            "without-end" => while of.read_at(0, &mut head) {},
            "ends" => std::process::exit(3),
            // SAFETY: the process is this one.
            #[cfg(unix)]
            "killed" => assert_eq!(unsafe { libc::kill(libc::getpid(), libc::SIGKILL) }, 0),
            "silent" => loop {
                std::thread::park();
            },
            _ => panic!("no stand-in {mode}"),
        }
    }
}

fn scanner(args: &[&str]) -> Scanner {
    let me = std::env::current_exe().expect("this binary's path");
    let args = ["font-process"].iter().chain(args).map(OsString::from);
    Scanner::of_program(me, args.collect())
}

const REGULAR: Look = Look {
    weight: 400,
    width: 5,
    slant: Slant::Upright,
};

fn ask(t: &mut FontTable, name: &str) -> Option<Font> {
    let name = Str::new(name).expect("a short name");
    let look = REGULAR;
    t.ask(&Question::Family { name, look }).expect("a question")
}

fn two_fonts() -> Option<(PathBuf, PathBuf)> {
    let find = |name: &str| {
        let mut dirs = vec![PathBuf::from(system::FONTS)];
        while let Some(d) = dirs.pop() {
            for e in fs::read_dir(d).ok()?.flatten() {
                if e.path().is_dir() {
                    dirs.push(e.path());
                } else if e.file_name().eq_ignore_ascii_case(name) {
                    return Some(e.path());
                }
            }
        }
        None
    };
    Some((find(SANS[0])?, find(MONO[0])?))
}

/// The tables of the font whose directory is at `at`, by their tags.
fn tables(b: &[u8], at: usize) -> BTreeMap<&[u8], &[u8]> {
    let n = |at: usize| u32::from_be_bytes(b[at..at + 4].try_into().expect("four")) as usize;
    let count = usize::from(b[at + 4]) << 8 | usize::from(b[at + 5]);
    let rows = (0..count).map(|i| at + 12 + 16 * i);
    rows.map(|r| (&b[r..r + 4], &b[n(r + 8)..][..n(r + 12)]))
        .collect()
}

/// A collection of these fonts, each one's tables its own.
fn collection(fonts: [&[u8]; 2]) -> Vec<u8> {
    let mut b = b"ttcf\0\x01\0\0\0\0\0\x02".to_vec();
    let begin = 20;
    let places = [begin, begin + fonts[0].len()];
    b.extend(places.iter().flat_map(|at| (*at as u32).to_be_bytes()));
    for (font, place) in fonts.into_iter().zip(places) {
        let mut font = font.to_vec();
        for i in 0..tables(&font, 0).len() {
            let row = &mut font[12 + 16 * i + 8..][..4];
            let at = u32::from_be_bytes((&*row).try_into().expect("four")) + place as u32;
            row.copy_from_slice(&at.to_be_bytes());
        }
        b.extend(font);
    }
    b
}

/// A machine of its own: a settings file, a directory of fonts, and where its list is kept.
struct Machine {
    dir: PathBuf,
    around: Surroundings,
}

impl Machine {
    fn new(name: &str) -> Machine {
        let dir = std::env::temp_dir().join(format!("fonts-{name}-{}", std::process::id()));
        fs::create_dir_all(dir.join("fonts")).expect("a directory");
        #[cfg(target_os = "linux")]
        let around = {
            let settings = format!(
                "<fontconfig><dir>{}/fonts</dir></fontconfig>",
                dir.display()
            );
            fs::write(dir.join("fonts.conf"), settings).expect("a settings file");
            Surroundings {
                file: Some(dir.join("fonts.conf")),
                languages: vec!["en".to_owned()],
                ..Surroundings::default()
            }
        };
        #[cfg(not(target_os = "linux"))]
        let around = Surroundings {
            dirs: vec![dir.join("fonts")],
        };
        Machine { dir, around }
    }

    fn put(&self, name: &str, bytes: &[u8]) {
        fs::write(self.dir.join("fonts").join(name), bytes).expect("a file");
    }

    fn table(&self, mut scanner: Scanner) -> Result<FontTable, String> {
        FontTable::of(&self.around, Some(&self.dir.join("list")), &mut scanner)
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.dir).expect("the directory is this test's");
    }
}

/// What the sealed font process does where it is told to open `path` itself.
fn opens(font: &Path, path: &Path) -> bool {
    assert!(path.exists(), "{} is there to refuse", path.display());
    let path = path.to_str().expect("a path in UTF-8");
    let mut s = scanner(&[SWITCH, OPEN_CONTROL, path]);
    match s.read(&FontFile::open(font).expect("a font opens")) {
        Ok(_) => true,
        Err(why) => {
            assert!(why.contains(&format!("Code({EXIT_REFUSED})")), "{why}");
            false
        }
    }
}

fn the_process(font: &Path) {
    let (fonts, _) = scanner(&[SWITCH])
        .read(&FontFile::open(font).expect("a font opens"))
        .expect("an answer");
    assert_eq!(fonts.len(), 1, "the control: a font it is handed is read");
    for path in [font].into_iter().chain(system::REFUSED.map(Path::new)) {
        assert!(!opens(font, path), "{} was opened", path.display());
    }
    println!("ok    the font process reads what it is handed and opens nothing");
}

fn the_table(sans: &[u8], mono: &[u8]) {
    let m = Machine::new("table");
    let why = m
        .table(scanner(&[SWITCH]))
        .err()
        .expect("a machine with no fonts");
    assert!(why.starts_with(apiclient_fonts::NO_FONTS), "{why}");
    m.put("a.ttf", sans);
    m.put("b.txt", b"no font");
    let mut t = m.table(scanner(&[SWITCH])).expect("a table");
    assert_eq!(
        (t.made.files, t.made.read, t.made.skipped, t.made.fonts),
        (2, 2, 1, 1)
    );
    let own = ask(&mut t, SANS[1]).expect("a font");
    assert_eq!((own.instance, own.look), (0, REGULAR));
    let alone = t.file(own.file).expect("the font it named");
    assert_eq!(tables(&alone, 0), tables(sans, 0));
    let again = ask(&mut t, SANS[1]);
    assert_eq!(again, Some(own), "one question has one answer");
    assert_eq!(ask(&mut t, "No Such Family At All"), None);
    let name = Str::new(SANS[2]).expect("a short name");
    let by_its_name = t.ask(&Question::Face { name });
    assert_eq!(by_its_name, Ok(Some(own)), "by its own name");
    for (character, has) in [(0x41, true), (0x10_FFFD, false)] {
        let language = Str::new("en").expect("a short name");
        let of = t.ask(&Question::Character {
            character,
            language,
        });
        assert_eq!(of.expect("a question").is_some(), has, "{character:x}");
    }
    for look in [
        Look {
            weight: 0,
            ..REGULAR
        },
        Look {
            width: 10,
            ..REGULAR
        },
    ] {
        let name = Str::new(SANS[1]).expect("a short name");
        assert!(t.ask(&Question::Family { name, look }).is_err(), "{look:?}");
    }
    println!("ok    a table answers, and counts the file that is no font");

    // No process can be started from here on where none is needed.
    let none = || Scanner::of_program("/nonexistent".into(), Vec::new());
    let mut again = m.table(none()).expect("a table");
    assert_eq!(
        (again.made.read, again.made.skipped, again.made.fonts),
        (0, 1, 1)
    );
    assert!(ask(&mut again, SANS[1]).is_some());
    m.put("c.ttf", mono);
    let mut more = m.table(scanner(&[SWITCH])).expect("a table");
    assert_eq!(
        (more.made.read, more.made.fonts),
        (1, 2),
        "the new file alone is read"
    );
    assert!(ask(&mut more, MONO[1]).is_some());
    fs::write(m.dir.join("list"), b"apiclient font list\ndamaged").expect("the list");
    let mut damaged = m.table(scanner(&[SWITCH])).expect("a table");
    assert_eq!((damaged.made.read, damaged.made.fonts), (3, 2));
    println!("ok    what is in a file is kept, and a damaged list is made anew");

    // A font already named is read as it was; one that is not is another than was listed.
    let own = ask(&mut damaged, SANS[1]).expect("a font");
    fs::remove_file(m.dir.join("fonts/a.ttf")).expect("the file");
    m.put("c.ttf", sans);
    assert_eq!(ask(&mut damaged, SANS[1]), Some(own));
    assert_eq!(ask(&mut damaged, MONO[1]), None);
    let alone = damaged.file(own.file).expect("the font it named");
    assert_eq!(tables(&alone, 0), tables(sans, 0));
    println!("ok    a font whose file has changed answers nothing, and one that was named stays");
}

/// Of a collection a font comes alone, and a file that is changed in its place while it is open is none any more.
fn a_collection(sans: &[u8], mono: &[u8]) {
    let m = Machine::new("collection");
    let whole = collection([sans, mono]);
    m.put("a.ttc", &whole);
    let mut t = m.table(scanner(&[SWITCH])).expect("a table");
    assert_eq!((t.made.files, t.made.fonts), (1, 2));
    let [sans_is, mono_is] = [SANS[1], MONO[1]].map(|name| ask(&mut t, name).expect("a font").file);
    assert_ne!(sans_is, mono_is);
    let alone = t.file(mono_is).expect("the font it named");
    assert_eq!(tables(&alone, 0), tables(mono, 0));
    println!(
        "ok    of a collection of {} bytes a font comes with {}",
        whole.len(),
        alone.len()
    );
    m.put("a.ttc", &[&whole[..], b"more"].concat());
    assert_eq!(t.file(sans_is), None);
    println!("ok    a file that is written to while it is open is told apart");
}

fn the_zone(sans: &[u8], mono: &[u8]) {
    for mode in [
        "garbage",
        "too-long",
        "another-form",
        "a-part",
        "another-file",
        "without-end",
        "ends",
        #[cfg(unix)]
        "killed",
        "silent",
    ] {
        let m = Machine::new(mode);
        m.put("a.ttf", sans);
        m.put("b.ttf", BREAK);
        m.put("c.ttf", mono);
        let mut s = scanner(&[MODE, mode]);
        let kept = m.dir.join("list");
        let mut t = FontTable::of(&m.around, Some(&kept), &mut s).expect("a table");
        assert_eq!(
            s.started, 2,
            "{mode}: another process reads the file after it"
        );
        assert_eq!((t.made.fonts, t.made.refused.len()), (2, 1), "{mode}");
        assert!(ask(&mut t, MONO[1]).is_some(), "{mode}");
        // What could not be told is asked again at the next visit.
        assert_eq!(
            m.table(scanner(&[SWITCH])).expect("a table").made.read,
            1,
            "{mode}"
        );
        println!("ok    {mode}: {}", t.made.refused[0]);
    }
}

/// The machine's own fonts have each generic family that a page begins with.
fn the_machine() {
    let around = Surroundings::of_the_process();
    let mut t = FontTable::of(&around, None, &mut scanner(&[SWITCH])).expect("a table");
    println!("ok    the machine: {:?}", t.made);
    let say = |t: &mut FontTable, question| {
        let font = t.ask(&question).expect("a question");
        let bytes = font.map(|font| t.file(font.file).expect("its bytes").len());
        println!("      {question:?}: {font:?}, {bytes:?} bytes");
        font.is_some()
    };
    let look = REGULAR;
    use fonts::Generic::*;
    for kind in [Standard, Serif, SansSerif, Monospace, SystemUi] {
        assert!(say(&mut t, Question::Generic { kind, look }), "{kind:?}");
    }
    for (character, language) in [
        (0x416, "ru"),
        (0x628, "ar"),
        (0x5D0, "he"),
        (0xE01, "th"),
        (0x915, "hi"),
        (0x4E00, "ja"),
        (0x4E00, "zh-CN"),
        (0x4E00, "zh-TW"),
        (0xAC00, "ko"),
        (0x2200, "en"),
        (0x1F600, "en"),
        (0x1F600, Question::EMOJI),
    ] {
        let language = Str::new(language).expect("it is short");
        let question = Question::Character {
            character,
            language,
        };
        // Which of these a machine has is its own: they are for whoever reads this.
        say(&mut t, question);
    }
}

fn main() {
    apiclient_sandbox::enter_reaper_if_requested();
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == SWITCH) {
        font_process::main(&args);
    }
    if args.get(1).is_some_and(|a| a == MODE) {
        stand_in(&args[2]);
    }
    apiclient_check::install();
    if let Err(r) = apiclient_sandbox::available() {
        println!("font_process: nothing ran: {}", r.0);
        return;
    }
    let Some((sans, mono)) = two_fonts() else {
        println!("font_process: nothing ran: this machine has no {}", SANS[1]);
        return;
    };
    the_process(&sans);
    let [sans, mono] = [sans, mono].map(|p| fs::read(p).expect("a font is read"));
    the_table(&sans, &mono);
    a_collection(&sans, &mono);
    the_zone(&sans, &mono);
    the_machine();
    println!("font_process: every row holds");
}
