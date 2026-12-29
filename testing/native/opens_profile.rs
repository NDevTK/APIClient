//! What whoever has the system's key can read in a profile: a line for each file with what of it opens, as JSON. A block or a
//! record that is sealed by the person's password as well stays shut, and of a file that does not open at all `text` is null.
//!
//!   opens_profile <the user data directory>

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;

use apiclient_cookies::sealed;
use apiclient_messages::Field;
use apiclient_messages::sealed::{Entry, Shelf, Shelves};
use apiclient_net_stack::json_object;
use apiclient_sandbox::os_crypt::{Key, Keys, keys};
use apiclient_seal::{Records, SiteKey, value_of};

/// All records behind one another, or none where the first does not open.
fn texts(records: &mut Records<'_>, key: &Key) -> Option<Vec<u8>> {
    let first = records.next(key)?;
    let others = std::iter::from_fn(|| records.next(key));
    Some(others.fold(first, |all, next| [all, next].concat()))
}

/// A line says who has the key.
fn cookies(bytes: &[u8], key: &Key) -> Option<Vec<u8>> {
    let line = bytes.iter().position(|of| *of == b'\n')?;
    let (open, locked) = sealed::read(&bytes[line + 1..], &[*key]).ok()?;
    let mut text = Vec::new();
    open.iter().for_each(|of| of.write(&mut text));
    let sites = locked.iter().filter_map(|of| of.site());
    sites.for_each(|of| of.write(&mut text));
    Some(text)
}

/// The first record says whose the file is, and has the key to the others.
fn local_storage(name: &str, bytes: &[u8], key: &Key) -> Option<Vec<u8>> {
    let mut records = Records::of(name, bytes);
    let mut text = records.next(key)?;
    let own = value_of::<Entry>(&text).and_then(|entry| SiteKey::of(&entry, None));
    text.extend(
        own.and_then(|own| texts(&mut records, &own))
            .unwrap_or_default(),
    );
    Some(text)
}

/// A file in the directory of a shelf, by the key that stands there.
fn site_storage(dir: &Path, name: &str, bytes: &[u8], key: &Key) -> Option<Vec<u8>> {
    let sites = std::fs::read(dir.join("Sites")).ok()?;
    let all: Shelves = value_of(&texts(&mut Records::of("Sites", &sites), key)?)?;
    let is_its = |of: &&Shelf| name.starts_with(&format!("{}/", of.number));
    let own = SiteKey::of(&all.all.iter().find(is_its)?.entry, None)?;
    texts(&mut Records::of(name, bytes), &own)
}

fn opened(name: &str, dir: &Path, bytes: &[u8], keys: &Keys) -> Option<Vec<u8>> {
    let of = |store: &str| *keys.of(store).key;
    match name.split_once('/') {
        None if name == "Cookies" => cookies(bytes, &of("cookies")),
        None => texts(&mut Records::of(name, bytes), &of(name)),
        Some(("Local Storage", file)) => local_storage(file, bytes, &of("local storage")),
        Some(("Site Storage", "Sites")) => {
            texts(&mut Records::of("Sites", bytes), &of("site storage"))
        }
        Some(("Site Storage", file)) => {
            site_storage(&dir.join("Site Storage"), file, bytes, &of("site storage"))
        }
        Some((_, file)) => texts(&mut Records::of(file, bytes), &of(file)),
    }
}

fn files(dir: &Path, all: &mut Vec<PathBuf>) {
    for of in std::fs::read_dir(dir).expect("the profile is there") {
        let of = of.expect("one of the directory").path();
        match of.is_dir() {
            true => files(&of, all),
            false => all.push(of),
        }
    }
}

/// None where a host took the file away meanwhile. Windows lets nobody have one that the host puts in the place of another just then.
fn read(path: &Path) -> Option<Vec<u8>> {
    for _ in 0..50 {
        match std::fs::read(path) {
            Ok(bytes) => return Some(bytes),
            Err(why) if why.kind() == ErrorKind::NotFound => return None,
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
    }
    panic!("nobody has {} for five seconds", path.display());
}

fn main() {
    let dir = std::env::args_os().nth(1).expect("a user data directory");
    let dir = PathBuf::from(dir).join("Default");
    let keys = keys(&dir.join("Key"), false).expect("the host made one");
    let mut all = Vec::new();
    files(&dir, &mut all);
    for path in all {
        let name = path.strip_prefix(&dir).expect("it is in there");
        let parts = name.iter().map(|part| part.to_string_lossy());
        let name = Vec::from_iter(parts).join("/");
        let Some(bytes) = read(&path) else {
            continue;
        };
        let text = opened(&name, &dir, &bytes, &keys);
        let text = text.map(|text| String::from_utf8_lossy(&text).into_owned());
        println!("{}", json_object!("name": name, "text": text));
    }
}
