//! The process that makes the keys of a site from the person's password, in the sandbox of the cookie process and apart from it, since a try takes
//! as much memory and time as a guess is to cost. It has one question and ends with it, with all that it had. The key of the password never leaves
//! it: what does is one key for each store of the one site that was asked for (HKDF, RFC 5869), by which no other site opens.

use std::ffi::OsStr;
use std::io::{Read as _, Write as _};
use std::sync::mpsc::{Receiver, channel as answers};
use std::time::Instant;

use apiclient_messages::cookies::PART;
use apiclient_messages::password::{Answers, Asks, Cost, Keys};
use apiclient_sandbox::pump::Waker;
use apiclient_sandbox::{
    END_GRACE, Priority, Role, Sandboxed, Spec, channel, ended_record, lockdown, process_record,
};
use crypto::digest::EvpMd;
use crypto::hkdf::hkdf_expand;
use crypto::mem::{crypto_memcmp, openssl_cleanse};
use crypto::scrypt::{self, Refused, scrypt};

use crate::parts::{Values, frames};

/// The switch that makes the host binary this process.
pub const SWITCH: &str = "--type=password";

/// What a first password is given. A later version may raise it as the person opens a site: what was made stands beside its cost.
pub const COST: Cost = Cost {
    n: 1 << 18,
    r: 8,
    p: 1,
};

type Key = [u8; 32];

fn bytes(words: &[u32; 8]) -> Key {
    let mut key = Key::default();
    for (four, word) in key.as_chunks_mut().0.iter_mut().zip(words) {
        *four = word.to_le_bytes();
    }
    key
}

fn words(key: &Key) -> [u32; 8] {
    std::array::from_fn(|at| u32::from_le_bytes(key.as_chunks().0[at]))
}

/// What the process answers.
pub fn answer(asks: &Asks) -> Answers {
    let Cost { n, r, p } = asks.cost;
    let mut key = Key::default();
    let cost = scrypt::Cost { n, r, p };
    match scrypt(&mut key, &asks.password, &bytes(&asks.salt), cost) {
        Ok(()) => {}
        Err(Refused::Memory) => return Answers::Memory,
        Err(Refused::Cost) => unreachable!("the zone states a cost of ours: {cost:?}"),
    }
    let of = |what: &str| {
        let mut out = Key::default();
        let info = [b"APIClient lock 1 ", what.as_bytes()].concat();
        hkdf_expand(&mut out, EvpMd::Sha256, &key, &info).expect("it is short");
        out
    };
    let check = of("check");
    let is_wrong = |known: &[u32; 8]| crypto_memcmp(&bytes(known), &check) != 0;
    let answer = match asks.check.as_ref().is_some_and(is_wrong) {
        true => Answers::Wrong,
        false => {
            let of = |store: &str| words(&of(&format!("{store} {}", &*asks.site)));
            Answers::Keys {
                check: words(&check),
                keys: Keys {
                    cookies: of("cookies"),
                    local_storage: of("local storage"),
                    site_storage: of("site storage"),
                },
            }
        }
    };
    openssl_cleanse(&mut key);
    answer
}

/// The program.
pub fn main() -> ! {
    let mut locked = lockdown(Role::Cookies, &[]);
    let mut zone = locked.channel();
    let _sealed = locked.seal();
    let mut values = Values::default();
    let mut part = vec![0; PART];
    loop {
        let asks = values.take::<Asks>();
        if let Some(asks) = asks.expect("the zone says what its types say") {
            let _ = zone.write_all(&frames(&answer(&asks)));
            std::process::exit(0);
        }
        match zone.read(&mut part) {
            Ok(0) | Err(_) => std::process::exit(0),
            Ok(n) => values.push(&part[..n]),
        }
    }
}

/// Has a process answer this, and wakes the session as it did. An error says why none does.
pub fn asks(asks: Asks, session: Waker) -> Receiver<Result<Answers, String>> {
    let (says, said) = answers();
    let run = move || {
        // The session may have ended.
        let _ = says.send(asked(&asks));
        session.wake();
    };
    let thread = std::thread::Builder::new().name("password".to_owned());
    thread.spawn(run).expect("the OS refused a thread");
    said
}

fn asked(asks: &Asks) -> Result<Answers, String> {
    let began = Instant::now();
    let me = std::env::current_exe().expect("this binary's path");
    let (mut chan, child) = channel();
    let process = Sandboxed::spawn(Spec {
        role: Role::Cookies,
        program: &me,
        args: &["apiclient-password", SWITCH].map(OsStr::new),
        env: &[],
        read: &[],
        channel: child,
        region: None,
        priority: Priority::UserBlocking,
    });
    let process = process.map_err(|refused| refused.0)?;
    let mut question = frames(asks);
    let given = chan.write_all(&question);
    openssl_cleanse(&mut question);
    let (mut values, mut part) = (Values::default(), vec![0; PART]);
    let answer = given.map_err(|why| why.to_string()).and_then(|()| {
        loop {
            let answer = values.take::<Answers>();
            if let Some(answer) = answer.map_err(|wrong| format!("{wrong:?}"))? {
                return Ok(answer);
            }
            match chan.read(&mut part) {
                Ok(0) => return Err("it ended".to_owned()),
                Ok(n) => values.push(&part[..n]),
                Err(why) => return Err(why.to_string()),
            }
        }
    });
    openssl_cleanse(&mut part);
    let pids = process.pids();
    apiclient_check::emit(&process_record(Role::Cookies, &pids));
    drop(chan);
    let exit = process.end(END_GRACE);
    apiclient_check::emit(&ended_record(Role::Cookies, &pids, exit));
    eprintln!("[host] @PASSWORD {}", began.elapsed().as_millis());
    answer.map_err(|why| format!("the process that makes the key of a password: {why} ({exit:?})"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_messages::Bytes;
    use apiclient_messages::cookies::SiteName;

    fn tried(password: &str, check: Option<[u32; 8]>, site: &str) -> Answers {
        answer(&Asks {
            password: Bytes::new(password.as_bytes()).expect("it is short"),
            cost: Cost { n: 16, r: 8, p: 1 },
            salt: [7; 8],
            check,
            site: SiteName::new(site).expect("a site"),
        })
    }

    #[test]
    fn a_password_opens_what_it_locked_and_each_site_has_keys_of_its_own() {
        let Answers::Keys { check, keys } = tried("one", None, "bank.test") else {
            panic!("the first is no wrong one");
        };
        let again = tried("one", Some(check), "bank.test");
        assert_eq!(
            again,
            Answers::Keys {
                check,
                keys: keys.clone()
            }
        );
        assert_eq!(tried("One", Some(check), "bank.test"), Answers::Wrong);
        let Answers::Keys { keys: other, .. } = tried("one", Some(check), "shop.test") else {
            panic!("it is the password");
        };
        let all = |of: &Keys| [of.cookies, of.local_storage, of.site_storage];
        let mut all = [all(&keys), all(&other), [check; 3]].concat();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), 7);
    }
}
