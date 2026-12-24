//! The font process and its zone. The process: sealed, it opens no file, a font of the machine's as little as /etc/passwd, and it reads
//! the one it is handed. The table: one set of fonts is one table, twice alike; what is in a file is kept, so a second visit reads
//! none, and a new or changed file alone is read again; a file that is no font is counted; once a font it answers with has changed, the
//! table is gone, and says so. The zone against a process that breaks on one file, by garbage, a record too long, one of another form, a
//! part of one, an end, a kill or silence: that file is lost and no other. The stand-ins are this binary, started in the font role.
//!
//!   cargo test --profile host-dev -p apiclient-fonts --test font_process

#[cfg(not(target_os = "linux"))]
fn main() {
    println!("font_process: this OS has no font process yet, and nothing ran");
}

#[cfg(target_os = "linux")]
fn main() {
    linux::main();
}

#[cfg(target_os = "linux")]
mod linux {
    use std::ffi::OsString;
    use std::fs::{self, File};
    use std::io::Write;
    use std::os::unix::fs::FileExt;
    use std::path::{Path, PathBuf};

    use apiclient_fonts::FontTable;
    use apiclient_fonts::font_process::{self, EXIT_REFUSED, OPEN_CONTROL, SWITCH};
    use apiclient_fonts::languages::Orthographies;
    use apiclient_fonts::scanner::Scanner;
    use apiclient_fonts::settings::Surroundings;
    use apiclient_sandbox::socket::FileInbox;
    use apiclient_sandbox::{Role, lockdown};

    const MODE: &str = "--stand-in";
    /// The first bytes of the file a stand-in breaks on.
    const BREAK: &[u8] = b"BREAK";
    const NONE: u8 = 0;
    const FACE: u8 = 1;
    const GONE: u8 = 2;
    /// The reply's key and length (font_table.rs).
    const KEY: std::ops::Range<usize> = 1..65;
    const LEN: std::ops::Range<usize> = 65..73;

    /// A process of the font role that breaks on BREAK's file as `mode` says, and answers as the real one to every other.
    fn stand_in(mode: &str) -> ! {
        let mut locked = lockdown(Role::Fonts, &[]);
        let chan = locked.channel();
        let orthographies = Orthographies::read();
        let mut files = FileInbox::default();
        while let Some(file) = font_process::next(&chan, &mut files) {
            let mut head = [0; BREAK.len()];
            let breaks = file.read_exact_at(&mut head, 0).is_ok() && head == *BREAK;
            let honest = font_process::answer(&file, &orthographies);
            let put = |b: &[u8]| (&chan).write_all(b).expect("the zone reads");
            if !breaks {
                put(&honest);
                continue;
            }
            match mode {
                "garbage" => put(&[0xff; 64]),
                "too-long" => put(&(65u32 << 20).to_le_bytes()),
                "another-form" => put(&[9, 0, 0, 0, 1, 0, 0, 0, 7, 7, 7, 7, 7]),
                "a-part" => {
                    put(&[200, 0, 0, 0, 1]);
                    std::process::exit(0);
                }
                "ends" => std::process::exit(3),
                // SAFETY: the process is this one.
                "killed" => assert_eq!(unsafe { libc::kill(libc::getpid(), libc::SIGKILL) }, 0),
                "silent" => loop {
                    std::thread::park();
                },
                _ => panic!("no stand-in {mode}"),
            }
        }
        std::process::exit(0)
    }

    fn scanner(args: &[&str]) -> Scanner {
        let me = std::env::current_exe().expect("this binary's path");
        let args = ["font-process"].iter().chain(args).map(OsString::from);
        Scanner::of_program(me, args.collect())
    }

    fn question(kind: u32, name: &str) -> Vec<u8> {
        let mut q = Vec::new();
        for v in [kind, 400, 5, 0, 0] {
            q.extend_from_slice(&v.to_le_bytes());
        }
        q.extend_from_slice(name.as_bytes());
        q
    }

    fn ask(t: &FontTable, name: &str) -> Vec<u8> {
        t.ask(&question(0, name)).expect("a question")
    }

    /// Two fonts of the machine's of two families, whose names the second's path and the first's are not.
    fn two_fonts() -> Option<(PathBuf, PathBuf)> {
        let find = |name: &str| {
            let mut dirs = vec![PathBuf::from("/usr/share/fonts")];
            while let Some(d) = dirs.pop() {
                for e in fs::read_dir(d).ok()?.flatten() {
                    if e.path().is_dir() {
                        dirs.push(e.path());
                    } else if e.file_name() == name {
                        return Some(e.path());
                    }
                }
            }
            None
        };
        Some((find("DejaVuSans.ttf")?, find("DejaVuSansMono.ttf")?))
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
            let settings = format!(
                "<fontconfig><dir>{}/fonts</dir></fontconfig>",
                dir.display()
            );
            fs::write(dir.join("fonts.conf"), settings).expect("a settings file");
            let around = Surroundings {
                file: Some(dir.join("fonts.conf")),
                languages: vec!["en".to_owned()],
                ..Surroundings::default()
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
        match s.read(File::open(font).expect("a font opens")) {
            Ok(_) => true,
            Err(why) => {
                assert!(why.contains(&format!("Code({EXIT_REFUSED})")), "{why}");
                false
            }
        }
    }

    fn the_process(font: &Path) {
        let (fonts, _) = scanner(&[SWITCH])
            .read(File::open(font).expect("a font opens"))
            .expect("an answer");
        assert_eq!(fonts.len(), 1, "the control: a font it is handed is read");
        for path in [font, Path::new("/etc/passwd"), Path::new("/proc/self/maps")] {
            assert!(!opens(font, path), "{} was opened", path.display());
        }
        println!("ok    the font process reads what it is handed and opens nothing");
    }

    fn the_table(sans: &[u8], mono: &[u8]) {
        let m = Machine::new("table");
        let why = m
            .table(scanner(&[SWITCH]))
            .expect_err("a machine with no fonts");
        assert!(why.starts_with(apiclient_fonts::NO_FONTS), "{why}");
        m.put("a.ttf", sans);
        m.put("b.txt", b"no font");
        let t = m.table(scanner(&[SWITCH])).expect("a table");
        assert_eq!(
            (t.made.files, t.made.read, t.made.skipped, t.made.fonts),
            (2, 2, 1, 1)
        );
        let r = ask(&t, "DejaVu Sans");
        assert_eq!(r[0], FACE);
        assert_eq!(t.file(&r[KEY]).expect("the file it named"), sans);
        assert_eq!(r[LEN], (sans.len() as u64).to_le_bytes());
        assert_eq!(ask(&t, "DejaVu Sans"), r, "one question has one answer");
        assert_eq!(ask(&t, "No Such Family At All")[0], NONE);
        assert_eq!(
            t.ask(&question(2, "DejaVuSans")).expect("a question"),
            r,
            "by its own name"
        );
        assert!(t.file(&[b'0'; 64]).is_err(), "a key no answer named");
        println!("ok    a table answers, and counts the file that is no font");

        // No process can be started from here on where none is needed.
        let none = || Scanner::of_program("/nonexistent".into(), Vec::new());
        let again = m.table(none()).expect("a table");
        assert_eq!(again.name(), t.name(), "one machine is one table");
        assert_eq!(
            (again.made.read, again.made.skipped, again.made.fonts),
            (0, 1, 1)
        );
        assert_eq!(ask(&again, "DejaVu Sans"), r);
        m.put("c.ttf", mono);
        let more = m.table(scanner(&[SWITCH])).expect("a table");
        assert_eq!(
            (more.made.read, more.made.fonts),
            (1, 2),
            "the new file alone is read"
        );
        assert_ne!(more.name(), t.name());
        assert_eq!(ask(&more, "DejaVu Sans Mono")[0], FACE);
        fs::write(m.dir.join("list"), b"apiclient font list\ndamaged").expect("the list");
        let damaged = m.table(scanner(&[SWITCH])).expect("a table");
        assert_eq!((damaged.made.read, damaged.name()), (3, more.name()));
        println!("ok    what is in a file is kept, and a damaged list is made anew");

        // A font already named is read as it was; one that is not is another than was listed.
        assert_eq!(ask(&damaged, "DejaVu Sans"), r);
        fs::remove_file(m.dir.join("fonts/a.ttf")).expect("the file");
        m.put("c.ttf", sans);
        assert_eq!(ask(&damaged, "DejaVu Sans"), r);
        assert_eq!(ask(&damaged, "DejaVu Sans Mono")[0], GONE);
        assert_eq!(
            ask(&damaged, "DejaVu Sans")[0],
            GONE,
            "a table that is gone stays so"
        );
        assert_eq!(damaged.file(&r[KEY]).expect("the file it named"), sans);
        println!("ok    a table is gone once a font of it has changed");
    }

    fn the_zone(sans: &[u8], mono: &[u8]) {
        for mode in [
            "garbage",
            "too-long",
            "another-form",
            "a-part",
            "ends",
            "killed",
            "silent",
        ] {
            let m = Machine::new(mode);
            m.put("a.ttf", sans);
            m.put("b.ttf", BREAK);
            m.put("c.ttf", mono);
            let mut s = scanner(&[MODE, mode]);
            let kept = m.dir.join("list");
            let t = FontTable::of(&m.around, Some(&kept), &mut s).expect("a table");
            assert_eq!(
                s.started, 2,
                "{mode}: another process reads the file after it"
            );
            assert_eq!((t.made.fonts, t.made.refused.len()), (2, 1), "{mode}");
            assert_eq!(ask(&t, "DejaVu Sans Mono")[0], FACE, "{mode}");
            // What could not be told is asked again at the next visit.
            assert_eq!(
                m.table(scanner(&[SWITCH])).expect("a table").made.read,
                1,
                "{mode}"
            );
            println!("ok    {mode}: {}", t.made.refused[0]);
        }
    }

    pub fn main() {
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
            println!("font_process: nothing ran: this machine has no DejaVu Sans to read");
            return;
        };
        the_process(&sans);
        let [sans, mono] = [sans, mono].map(|p| fs::read(p).expect("a font is read"));
        the_table(&sans, &mono);
        the_zone(&sans, &mono);
        println!("font_process: every row holds");
    }
}
