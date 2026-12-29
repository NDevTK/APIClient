//! The sealed file as the cookie process reads and writes it (messages/src/sealed.rs): AES-256-GCM (NIST SP 800-38D), a key for each block and a nonce
//! for each sealing, all drawn by HKDF-Expand (RFC 5869) from the number that the zone draws for each file.

use apiclient_messages::cookies::{Refused, SiteName};
use apiclient_messages::sealed::{Cookies, Entry, File, OPEN, PASSWORD};
use apiclient_messages::{Bytes, Field, List, Piece};
use crypto::aes::key_wrap;
use crypto::cipher::{AEAD_NONCE_SIZE, EvpAead, EvpAeadCtx};
use crypto::digest::EvpMd;
use crypto::hkdf::hkdf_expand;

pub type Key = [u8; 32];

/// What every sealing is bound to: what is sealed, and the version of its form.
const ENTRY: &[u8] = b"apiclient cookies 1 entry";
const BLOCK: &[u8] = b"apiclient cookies 1 block";

fn gcm(key: &Key) -> EvpAeadCtx {
    EvpAeadCtx::new(EvpAead::Aes256Gcm, key).expect("the key is as long as its type says")
}

/// Numbers that nobody can guess, no two the same.
pub struct Drawn {
    from: Key,
    count: u32,
}

impl Drawn {
    pub fn of(from: Key) -> Drawn {
        Drawn { from, count: 0 }
    }

    pub fn bytes<const N: usize>(&mut self) -> [u8; N] {
        self.count += 1;
        let mut out = [0; N];
        let count = self.count.to_le_bytes();
        hkdf_expand(&mut out, EvpMd::Sha256, &self.from, &count).expect("each is short");
        out
    }
}

fn seals(drawn: &mut Drawn, key: &Key, what: &[u8], value: &impl Field) -> Vec<u8> {
    let nonce: [u8; AEAD_NONCE_SIZE] = drawn.bytes();
    let mut text = Vec::new();
    value.write(&mut text);
    [&nonce[..], &gcm(key).seal_vec(&nonce, what, &text)].concat()
}

fn opens<T: Field>(key: &Key, what: &[u8], sealed: &[u8]) -> Result<T, Refused> {
    let (nonce, sealed) = sealed.split_first_chunk().ok_or(Refused::Form)?;
    let text = gcm(key).open_vec(nonce, what, sealed);
    Piece::whole(&text.ok_or(Refused::Seal)?).map_err(|_| Refused::Form)
}

/// A block that nobody here has the key to: it is behind the person's password, or in a way that this version has not. It stands in each file that is written as it stood in the one that was read.
pub struct Locked {
    entry: Entry,
    block: Vec<u8>,
}

impl Locked {
    pub fn site(&self) -> Option<&SiteName> {
        self.entry.site.as_ref()
    }

    /// What a site has behind the password: `own` is the key of its block, and `by` the one of the password.
    pub fn of(site: SiteName, (by, own): (&Key, &Key), drawn: &mut Drawn, all: &Cookies) -> Locked {
        Locked {
            entry: Entry {
                site: Some(site),
                lock: PASSWORD,
                key: Bytes::new(key_wrap::wrapped(by, own)).expect("a key is short"),
            },
            block: seals(drawn, own, BLOCK, all),
        }
    }

    /// Its own key with what it has, or none where `by` is not the key of the password.
    pub fn opens(&self, by: &Key) -> Option<(Key, Cookies)> {
        let own = key_wrap::unwrapped(by, &self.entry.key);
        let own = own.filter(|_| self.entry.lock == PASSWORD)?;
        let all = opens(&own, BLOCK, &self.block).ok()?;
        Some((own, all))
    }
}

/// What is in the file: all that is open, and what is not. `keys`: one of them sealed it.
pub fn read(bytes: &[u8], keys: &[Key]) -> Result<(Vec<Cookies>, Vec<Locked>), Refused> {
    let file: File = Piece::whole(bytes).map_err(|_| Refused::Form)?;
    if file.entries.len() != file.blocks.len() {
        return Err(Refused::Form);
    }
    let (mut open, mut locked) = (Vec::new(), Vec::new());
    for (entry, block) in file.entries.iter().zip(file.blocks.iter()) {
        let tries = keys.iter().map(|key| opens(key, ENTRY, entry));
        let read = tries.reduce(|first, next| first.or(next));
        let entry: Entry = read.expect("there is a key")?;
        if entry.lock != OPEN {
            let block = block.to_vec();
            locked.push(Locked { entry, block });
            continue;
        }
        let key = Key::try_from(&entry.key[..]).map_err(|_| Refused::Form)?;
        open.push(opens(&key, BLOCK, block)?);
    }
    Ok((open, locked))
}

/// The file of these and of what is locked. None where that is more than a file takes.
pub fn write<'l>(
    key: &Key,
    mut drawn: Drawn,
    cookies: &Cookies,
    locked: impl Iterator<Item = &'l Locked>,
) -> Option<Vec<u8>> {
    let own: Key = drawn.bytes();
    let entry = Entry {
        site: None,
        lock: OPEN,
        key: Bytes::new(own).expect("a key is short"),
    };
    let block = seals(&mut drawn, &own, BLOCK, cookies);
    let locked = locked.map(|of| (&of.entry, &of.block));
    let (mut entries, mut blocks) = (Vec::new(), Vec::new());
    for (entry, block) in std::iter::once((&entry, &block)).chain(locked) {
        entries.push(Bytes::new(seals(&mut drawn, key, ENTRY, entry))?);
        blocks.push(Bytes::new(block.clone())?);
    }
    let file = File {
        entries: List::new(entries)?,
        blocks: List::new(blocks)?,
    };
    let mut bytes = Vec::new();
    file.write(&mut bytes);
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty(session: u64) -> Cookies {
        let all = List::new(Vec::new()).expect("none are few");
        Cookies { session, all }
    }

    #[test]
    fn a_file_opens_with_its_key_alone_and_unchanged() {
        let bytes = write(&[1; 32], Drawn::of([9; 32]), &empty(5), [].iter()).expect("it is short");
        let (open, locked) = read(&bytes, &[[2; 32], [1; 32]]).expect("one of them is it");
        assert_eq!((open, locked.len()), (vec![empty(5)], 0));
        assert_eq!(read(&bytes, &[[2; 32]]).err(), Some(Refused::Seal));
        for at in 0..bytes.len() {
            let mut other = bytes.clone();
            other[at] ^= 1;
            assert!(read(&other, &[[1; 32]]).is_err(), "byte {at} was changed");
            assert!(read(&bytes[..at], &[[1; 32]]).is_err(), "it ends at {at}");
        }
    }

    /// A block with a lock that this version has not goes from file to file as it is, under a new key of the system too.
    #[test]
    fn a_locked_block_is_written_back_as_it_was() {
        let site = SiteName::new("https://bank.test");
        let locked = Locked {
            entry: Entry {
                site: site.clone(),
                lock: 7,
                key: Bytes::new(vec![3; 60]).expect("it is short"),
            },
            block: b"sealed by a password".to_vec(),
        };
        let first =
            write(&[1; 32], Drawn::of([9; 32]), &empty(5), [locked].iter()).expect("it is short");
        let (_, locked) = read(&first, &[[1; 32]]).expect("it is ours");
        let second =
            write(&[2; 32], Drawn::of([8; 32]), &empty(6), locked.iter()).expect("it is short");
        let (open, locked) = read(&second, &[[2; 32]]).expect("it is ours");
        assert_eq!(open, [empty(6)]);
        let [of] = &locked[..] else {
            panic!("one is locked");
        };
        assert_eq!(of.site(), site.as_ref());
        assert_eq!((of.entry.lock, &of.entry.key[..]), (7, &[3; 60][..]));
        assert_eq!(of.block, b"sealed by a password");
    }
}
