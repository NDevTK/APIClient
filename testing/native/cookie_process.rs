//! The cookie process and the zone's side of it. The process: sealed, it opens no file. The file: nothing of a cookie can be read in it; the next
//! session has those with an expiry, and those of the session where it is had again; one that does not open is put aside. The zone against a process
//! that breaks over one site's cookie, by an end, a kill, garbage, another answer, a header with a line end or silence: the other sites keep theirs, those
//! of the session too, no request leaves without them unsaid, and a site that does it again and again has none. The stand-ins are this binary, started
//! in the cookie role.
//!
//!   cargo test -p apiclient-cookies --test cookie_process

use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use apiclient_cookies::cookie_process::{self, EXIT_REFUSED, OPEN_CONTROL, STORE, SWITCH, Zone};
use apiclient_cookies::server::Server;
use apiclient_cookies::{Carried, CookieStore, Kept};
use apiclient_messages::cookies::{Partition, Place, Question, Sent, SiteName, Source};
use apiclient_messages::{Str, frame};
use apiclient_sandbox::secret::Secret;
use apiclient_sandbox::{Role, lockdown, os_crypt};

#[cfg(unix)]
const REFUSED: &str = "/etc/passwd";
#[cfg(windows)]
const REFUSED: &str = r"C:\Windows\win.ini";

const MODE: &str = "--stand-in";
/// The name of the cookie that a stand-in breaks over.
const BREAK: &[u8] = b"BREAK";
/// The path of a request for which they are asked, over which one breaks.
const BREAKS: &[u8] = b"/BREAK";
/// The site that none of them closes.
const BREAKING: &str = "break.test";

/// The real process, but that it breaks as `mode` says over a cookie of that name, a request for that path and the closing of that site.
fn stand_in(mode: &str) -> ! {
    let mut locked = lockdown(Role::Cookies, &[]);
    let mut zone = Zone::new(locked.channel());
    let mut server = Server::with(zone.keys());
    let mut is_broken = false;
    loop {
        let question = zone.hears();
        if mode == "begins"
            && matches!(
                &question,
                Question::Begins {
                    sealed: Some(_),
                    ..
                }
            )
        {
            std::process::exit(3);
        }
        is_broken |= match &question {
            Question::Sets { cookie, .. } => cookie.starts_with(BREAK),
            Question::Carries { place, .. } => place.path.as_bytes() == BREAKS,
            Question::Closes { site, .. } => &**site == BREAKING,
            _ => false,
        };
        if !is_broken {
            zone.answers(&mut server, question);
            continue;
        }
        let mut put = |b: &[u8]| zone.chan.write_all(b).expect("the zone reads");
        match mode {
            "ends" => std::process::exit(3),
            // SAFETY: the process is this one.
            #[cfg(unix)]
            "killed" => assert_eq!(unsafe { libc::kill(libc::getpid(), libc::SIGKILL) }, 0),
            "garbage" => put(&[0xff; 64]),
            "another-answer" => {
                // An answer to another question: that there are no sites.
                put(&frame(&apiclient_messages::cookies::Part::Of {
                    bytes: apiclient_messages::Bytes::new([4, 0, 0, 0, 0]).expect("it is short"),
                    is_last: true,
                }));
                is_broken = false;
            }
            "line-end" => {
                let header = b"\x02\x07\0\0\0a=1\r\nb:\x01\0\0\0\x01\0\0\0a\0";
                put(&frame(&apiclient_messages::cookies::Part::Of {
                    bytes: apiclient_messages::Bytes::new(&header[..]).expect("it is short"),
                    is_last: true,
                }));
                is_broken = false;
            }
            "silent" => loop {
                std::thread::park();
            },
            _ => panic!("no stand-in {mode}"),
        }
    }
}

/// A profile of its own, gone with this.
struct Profile(PathBuf);

impl Profile {
    fn new(name: &str) -> Profile {
        let dir = std::env::temp_dir().join(format!("cookies-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a directory of ours");
        Profile(dir)
    }

    fn file(&self) -> PathBuf {
        self.0.join("Cookies")
    }

    fn store(&self, args: &[&str], restores: bool) -> CookieStore {
        let me = std::env::current_exe().expect("this binary's path");
        let args = ["cookie-process"].iter().chain(args).map(OsString::from);
        let key = os_crypt::keys(&self.0.join("Key"), false).map(|keys| keys.of(STORE));
        CookieStore::of_program((me, args.collect()), self.file(), key, restores)
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn place(host: &str) -> Place {
    Place {
        is_secure: true,
        is_address: false,
        host: Str::new(host).expect("it is short"),
        path: Str::new("/a/b").expect("it is short"),
        partition: Partition {
            site: Str::new(format!("https://{host}")).expect("it is short"),
            is_within_another: false,
        },
    }
}

fn sets(store: &mut CookieStore, host: &str, cookie: &[u8]) {
    let source = Source::Http {
        is_same_site: true,
        is_top_level_navigation: true,
    };
    store.sets(place(host), source, cookie);
}

fn asks(store: &mut CookieStore, host: &str) -> Result<Carried, String> {
    asks_by(store, host, place(host))
}

/// A page of this site asks for that.
fn asks_by(store: &mut CookieStore, asker: &str, place: Place) -> Result<Carried, String> {
    let by = Sent {
        is_same_site: true,
        is_safe_method: true,
        is_top_level_navigation: true,
    };
    store.carries(place, (by, Some(asker)), true)
}

/// The value of `Cookie` that a request for this host has.
fn header(store: &mut CookieStore, host: &str) -> String {
    let carried = asks(store, host).expect("an answer");
    String::from_utf8(carried.header.unwrap_or_default()).expect("ours are ASCII")
}

/// What was set is sealed within the time that the store has for that.
fn is_sealed(store: &mut CookieStore) {
    let until = Instant::now() + Duration::from_secs(5);
    let mut next = store.settles().expect("something was set");
    while next < until {
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
        next = store.settles().expect("it is written later");
    }
}

fn the_sandbox() {
    let profile = Profile::new("sandbox");
    let mut store = profile.store(&[SWITCH, OPEN_CONTROL, REFUSED], false);
    let why = asks(&mut store, "a.test").expect_err("the process ends");
    assert!(why.contains(&format!("Code({EXIT_REFUSED})")), "{why}");
    println!("ok    the sealed process does not open {REFUSED}");
}

fn the_file() {
    let profile = Profile::new("file");
    let mut store = profile.store(&[SWITCH], false);
    sets(&mut store, "shop.test", b"login=kept-secret; Max-Age=9999");
    sets(&mut store, "shop.test", b"cart=of-the-session");
    sets(
        &mut store,
        "shop.test",
        b"own=part; Max-Age=9999; Secure; Partitioned",
    );
    let all = "login=kept-secret; cart=of-the-session; own=part";
    assert_eq!(header(&mut store, "shop.test"), all);
    assert!(
        matches!(store.kept(), Kept::By(_)),
        "{:?}",
        store.troubles()
    );
    store.ends();
    drop(store);
    let bytes = std::fs::read(profile.file()).expect("it is written");
    for word in ["login", "kept-secret", "of-the-session", "shop.test"] {
        let is_there = bytes.windows(word.len()).any(|of| of == word.as_bytes());
        assert!(!is_there, "{word} can be read in the file");
    }
    println!("ok    nothing of a cookie can be read in the file");

    let again = |restores| {
        let mut store = profile.store(&[SWITCH], restores);
        header(&mut store, "shop.test")
    };
    assert_eq!(again(false), "login=kept-secret; own=part");
    assert_eq!(again(true), all);
    println!(
        "ok    the next session has those with an expiry, and all where the last is had again"
    );

    let mut store = profile.store(&[SWITCH], false);
    let sites = store.lists().expect("an answer");
    let [of] = &sites[..] else {
        panic!("one site has some: {sites:?}");
    };
    assert_eq!((&*of.site, of.count, of.is_locked), ("shop.test", 2, false));
    store.removes(SiteName::new("other.test").expect("it is short"));
    assert_eq!(
        header(&mut store, "shop.test"),
        "login=kept-secret; own=part"
    );
    store.removes(SiteName::new("shop.test").expect("it is short"));
    drop(store);
    assert_eq!(again(true), "");
    println!("ok    what the person removes is not in the file any more");

    std::fs::write(profile.file(), b"another program's").expect("it is ours");
    let mut store = profile.store(&[SWITCH], false);
    assert_eq!(header(&mut store, "shop.test"), "");
    assert_eq!(store.troubles().len(), 1, "{:?}", store.troubles());
    sets(&mut store, "shop.test", b"login=new; Max-Age=9999");
    store.ends();
    drop(store);
    let aside = profile.0.join("Cookies (not opened 1)");
    assert_eq!(
        std::fs::read(aside).expect("it is kept"),
        b"another program's"
    );
    assert_eq!(again(false), "login=new");
    println!("ok    a file of another form is put aside");

    let mut bytes = std::fs::read(profile.file()).expect("it is written");
    *bytes.last_mut().expect("it has some") ^= 1;
    std::fs::write(profile.file(), bytes).expect("it is ours");
    let mut store = profile.store(&[SWITCH], false);
    assert_eq!(header(&mut store, "shop.test"), "");
    assert!(store.troubles()[0].contains("(not opened 2)"));
    println!("ok    so is one that was changed: {}", store.troubles()[0]);
}

/// A site behind the person's password: only its key opens what the file has of it, and nobody else's cookies wait for that.
fn the_password() {
    let key = |of: u8| Secret::of(&mut [of; 32]);
    let own = "login=kept-secret; cart=of-the-session";
    for mode in [&[SWITCH][..], &[MODE, "ends"]] {
        let profile = Profile::new("password");
        let mut store = profile.store(mode, false);
        sets(&mut store, "bank.test", b"login=kept-secret; Max-Age=9999");
        sets(&mut store, "other.test", b"o=1; Max-Age=9999");
        assert_eq!(store.opens("bank.test", key(1)), Ok(true));
        sets(&mut store, "bank.test", b"cart=of-the-session");
        if mode[0] == MODE {
            // The process that goes on has the site open as well.
            sets(&mut store, "evil.test", b"BREAK=1");
        }
        assert_eq!(header(&mut store, "bank.test"), own);
        assert_eq!(store.closes("bank.test", false), Ok(()));
        // What a late reply sets of a site that is locked is kept nowhere.
        sets(&mut store, "bank.test", b"late=1; Max-Age=9999");
        assert_eq!(header(&mut store, "bank.test"), "");
        let sites = store.lists().expect("an answer");
        let of = |site: &str| sites.iter().find(|of| &*of.site == site);
        assert!(of("bank.test").expect("it has a block").is_locked);
        assert_eq!(store.opens("bank.test", key(2)), Ok(false));
        assert_eq!(store.opens("bank.test", key(1)), Ok(true));
        assert_eq!(header(&mut store, "bank.test"), own);
        // The browser ends while it is open.
        store.ends();
        drop(store);
        let mut store = profile.store(&[SWITCH], false);
        assert_eq!(header(&mut store, "bank.test"), "");
        assert_eq!(header(&mut store, "other.test"), "o=1");
        assert_eq!(store.opens("bank.test", key(1)), Ok(true));
        assert_eq!(header(&mut store, "bank.test"), "login=kept-secret");
        assert_eq!(store.closes("bank.test", true), Ok(()));
        store.ends();
        drop(store);
        let mut store = profile.store(&[SWITCH], false);
        assert_eq!(header(&mut store, "bank.test"), "login=kept-secret");
    }
    println!("ok    a password's site is open by its key alone, in the file too");
    let profile = Profile::new("not-freed");
    let mut store = profile.store(&[MODE, "ends"], false);
    sets(&mut store, BREAKING, b"login=kept-secret; Max-Age=9999");
    assert_eq!(store.opens(BREAKING, key(1)), Ok(true));
    assert!(store.closes(BREAKING, true).is_err());
    assert_eq!(header(&mut store, BREAKING), "login=kept-secret");
    store.ends();
    drop(store);
    let mut store = profile.store(&[SWITCH], false);
    assert_eq!(header(&mut store, BREAKING), "");
    assert_eq!(store.opens(BREAKING, key(1)), Ok(true));
    assert_eq!(header(&mut store, BREAKING), "login=kept-secret");
    println!("ok    and stays behind it where the process ends as it is to be free");
}

fn the_zone() {
    for mode in [
        "ends",
        #[cfg(unix)]
        "killed",
        "garbage",
        "another-answer",
        "line-end",
        "silent",
    ] {
        let profile = Profile::new(mode);
        let mut store = profile.store(&[MODE, mode], false);
        sets(&mut store, "good.test", b"login=1; Max-Age=9999");
        sets(&mut store, "good.test", b"session=2");
        is_sealed(&mut store);
        let begun = Instant::now();
        sets(&mut store, "evil.test", b"BREAK=1");
        sets(&mut store, "late.test", b"late=3");
        // It broke, and another process had the question again.
        let answer = asks(&mut store, "evil.test");
        assert_eq!(answer, Ok(Carried::default()), "{mode}");
        let long = begun.elapsed();
        let both = "login=1; session=2";
        assert_eq!(header(&mut store, "good.test"), both, "{mode}");
        // Set behind the one that broke it, and in no sealed bytes.
        assert_eq!(header(&mut store, "late.test"), "late=3", "{mode}");
        assert!(store.started <= 3, "{mode}: {}", store.started);
        println!("ok    {mode}: the others keep theirs, after {long:?}");
    }
}

/// A site that ends the process again and again has no cookies, and the browser starts no process for it any more.
fn the_hostile_site() {
    let profile = Profile::new("hostile");
    let mut store = profile.store(&[MODE, "ends"], false);
    sets(&mut store, "good.test", b"login=1; Max-Age=9999");
    is_sealed(&mut store);
    // What it sets goes along with what others set, which are not to pay for it.
    let mut why = String::new();
    for at in 0..50 {
        sets(&mut store, "evil.test", b"BREAK=1");
        let other = format!("other={at}; Max-Age=9999");
        sets(&mut store, "good.test", other.as_bytes());
        if let Err(said) = asks(&mut store, "www.evil.test") {
            why = said;
        }
        assert_eq!(
            header(&mut store, "good.test"),
            format!("login=1; other={at}")
        );
    }
    // For each time that it counts, one ends, one tells by which cookie, and one goes on.
    assert!(store.started <= 1 + 2 * 3, "{}", store.started);
    assert!(!why.is_empty(), "nothing said that it has none");
    let [trouble] = store.troubles() else {
        panic!("{:?}", store.troubles());
    };
    assert!(trouble.starts_with("evil.test has no cookies"), "{trouble}");
    println!(
        "ok    a hostile site: {} processes, {trouble}",
        store.started
    );
}

/// A page that asks for another site's cookies in a way that ends the process pays for it, and that site keeps them.
fn the_hostile_page() {
    let profile = Profile::new("page");
    let mut store = profile.store(&[MODE, "ends"], false);
    sets(&mut store, "shop.test", b"login=1; Max-Age=9999");
    is_sealed(&mut store);
    for _ in 0..50 {
        let mut place = place("shop.test");
        place.path = Str::new("/BREAK").expect("it is short");
        assert!(asks_by(&mut store, "evil.test", place).is_err());
        assert_eq!(header(&mut store, "shop.test"), "login=1");
    }
    // Each time that is counted ends two.
    assert!(store.started <= 1 + 2 * 3, "{}", store.started);
    assert!(asks_by(&mut store, "evil.test", place("shop.test")).is_err());
    let [trouble] = store.troubles() else {
        panic!("{:?}", store.troubles());
    };
    assert!(trouble.starts_with("no request of evil.test"), "{trouble}");
    println!(
        "ok    a hostile page: {} processes, {trouble}",
        store.started
    );
}

/// A file whose key does not come stays as it is, until the person removes all.
fn the_file_without_its_key() {
    let profile = Profile::new("key");
    let has = |restores| {
        let mut store = profile.store(&[SWITCH], restores);
        header(&mut store, "shop.test")
    };
    let mut store = profile.store(&[SWITCH], false);
    sets(&mut store, "shop.test", b"login=old; Max-Age=9999");
    store.ends();
    drop(store);
    let key_file = profile.0.join("Key");
    let key = std::fs::read(&key_file).ok();
    match key {
        Some(_) => std::fs::write(&key_file, b"no key").expect("it is ours"),
        // The system has it, and does not have that of a file.
        None => {
            let bytes = std::fs::read(profile.file()).expect("it is written");
            let line = b"apiclient-cookies/1 system\n";
            let sealed = bytes.strip_prefix(line).expect("the system has the key");
            let bytes = [b"apiclient-cookies/1 file\n", sealed].concat();
            std::fs::write(profile.file(), bytes).expect("it is ours");
        }
    }
    let was = std::fs::read(profile.file()).expect("it is written");
    std::fs::write(profile.0.join("Cookies (not opened 1)"), b"of before").expect("it is ours");
    let mut store = profile.store(&[SWITCH], false);
    sets(&mut store, "shop.test", b"login=1; Max-Age=9999");
    assert_eq!(header(&mut store, "shop.test"), "login=1");
    assert_eq!(store.kept(), Kept::Not);
    assert!(store.has_unopened());
    store.removes(SiteName::new("shop.test").expect("it is short"));
    assert!(store.has_unopened(), "that file has what it had");
    sets(&mut store, "shop.test", b"login=2; Max-Age=9999");
    store.ends();
    assert_eq!(std::fs::read(profile.file()).expect("it stays"), was);

    store.removes_all().expect("they are ours");
    store.begins(os_crypt::keys_anew(&key_file).map(|keys| keys.of(STORE)));
    assert_eq!(header(&mut store, "shop.test"), "");
    assert!(!store.has_unopened());
    assert!(
        matches!(store.kept(), Kept::By(_)),
        "{:?}",
        store.troubles()
    );
    assert_eq!(store.troubles(), [""; 0]);
    drop(store);
    let left: Vec<_> = std::fs::read_dir(&profile.0)
        .expect("it is ours")
        .flatten()
        .map(|of| of.file_name())
        .collect();
    assert!(left.iter().all(|name| name == "Key"), "{left:?}");
    // The key of before is there again, as a keyring that was locked.
    if let Some(key) = key {
        std::fs::write(&key_file, key).expect("it is ours");
    }
    assert_eq!(has(true), "", "nothing of it comes back");
    println!("ok    a file whose key does not come stays, and goes as the person removes all");

    let mut store = profile.store(&[SWITCH], false);
    sets(&mut store, "shop.test", b"login=3; Max-Age=9999");
    store.ends();
    drop(store);
    assert_eq!(has(false), "login=3");
    println!("ok    and from then on cookies are kept again");
}

/// A file that ends each process which reads it is put aside, and the session goes on.
fn the_hostile_file() {
    let profile = Profile::new("begins");
    let mut store = profile.store(&[SWITCH], false);
    sets(&mut store, "good.test", b"login=1; Max-Age=9999");
    store.ends();
    drop(store);
    let mut store = profile.store(&[MODE, "begins"], false);
    let first = asks(&mut store, "good.test");
    assert!(first.is_err(), "{first:?}: it left without the cookies");
    assert_eq!(asks(&mut store, "good.test"), Ok(Carried::default()));
    assert!(profile.0.join("Cookies (not opened 1)").exists());
    println!(
        "ok    a file that ends each process: {:?}",
        store.troubles()
    );
}

/// What a question costs, for whoever reads this: the site of the store says it.
fn the_time() {
    let profile = Profile::new("time");
    let mut store = profile.store(&[SWITCH], false);
    for site in 0..60 {
        for name in 0..15 {
            let cookie = format!("name{name}={}; Max-Age=9999", "v".repeat(70));
            sets(&mut store, &format!("s{site}.test"), cookie.as_bytes());
        }
    }
    let mut took: Vec<Duration> = (0..2000)
        .map(|at| {
            std::thread::sleep(Duration::from_micros(500));
            let begun = Instant::now();
            header(&mut store, &format!("s{}.test", at % 60));
            begun.elapsed()
        })
        .collect();
    took.sort();
    let of = |part: usize| took[took.len() * part / 1000];
    let (half, most, last) = (of(500), of(950), of(990));
    println!("      a question: half {half:?}, 95 of 100 {most:?}, 99 of 100 {last:?}");
    let begun = Instant::now();
    is_sealed(&mut store);
    let whole = begun.elapsed();
    let begun = Instant::now();
    store.ends();
    println!(
        "      900 cookies: sealed within {whole:?}, written in {:?}",
        begun.elapsed()
    );
}

fn main() {
    apiclient_sandbox::enter_reaper_if_requested();
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == SWITCH) {
        cookie_process::main(&args);
    }
    if args.get(1).is_some_and(|a| a == MODE) {
        stand_in(&args[2]);
    }
    apiclient_check::install();
    if let Err(r) = apiclient_sandbox::available() {
        panic!("no sandbox: {}", r.0);
    }
    the_sandbox();
    the_file();
    the_password();
    the_zone();
    the_hostile_site();
    the_hostile_page();
    the_file_without_its_key();
    the_hostile_file();
    the_time();
}
