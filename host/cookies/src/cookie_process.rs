//! The cookie process: the one place where the cookies of the profile are. The zone starts it (cookie_store.rs) as the host binary with SWITCH, in
//! host/sandbox's `Role::Cookies`, where it has no file, no network and no window, and says the keys and the sealed file as the first of its questions
//! (messages/src/cookies.rs).

use std::io::{Read, Write};

use apiclient_messages::cookies::{KEYS, PART, Question};
use apiclient_sandbox::{Channel, Role, lockdown};

use crate::parts::{Values, frames};
use crate::server::Server;

/// The switch that makes the host binary the cookie process.
pub const SWITCH: &str = "--type=cookies";

/// The name of this store among those of the profile, by which its key is drawn.
pub const STORE: &str = "cookies";

/// Tests alone: where it follows SWITCH, the sealed program opens the file named after it before it answers.
pub const OPEN_CONTROL: &str = "--sandbox-control-open";
/// How the program ends where OPEN_CONTROL's file was not opened.
pub const EXIT_REFUSED: i32 = 13;

/// The process's end of the conversation. The channel's end is the process's.
pub struct Zone {
    pub chan: Channel,
    values: Values,
}

impl Zone {
    pub fn new(chan: Channel) -> Zone {
        Zone {
            chan,
            values: Values::default(),
        }
    }

    /// The keys, which come before anything else.
    pub fn keys(&mut self) -> [[u8; 32]; 2] {
        let mut keys = [0; KEYS];
        if self.chan.read_exact(&mut keys).is_err() {
            std::process::exit(0);
        }
        let of = |at: usize| keys[32 * at..][..32].try_into().expect("half of them");
        [of(0), of(1)]
    }

    pub fn hears(&mut self) -> Question {
        loop {
            let question = self.values.take();
            if let Some(question) = question.expect("the zone says what its types say") {
                return question;
            }
            let mut bytes = vec![0; PART];
            match self.chan.read(&mut bytes) {
                Ok(0) | Err(_) => std::process::exit(0),
                Ok(n) => self.values.push(&bytes[..n]),
            }
        }
    }

    /// Answers with what `server` has for the question.
    pub fn answers(&mut self, server: &mut Server, question: Question) {
        if let Some(answer) = server.answer(question)
            && self.chan.write_all(&frames(&answer)).is_err()
        {
            std::process::exit(0);
        }
    }
}

/// The program, which `args` started. It ends with the channel.
pub fn main(args: &[String]) -> ! {
    let mut locked = lockdown(Role::Cookies, &[]);
    let mut zone = Zone::new(locked.channel());
    let _sealed = locked.seal();
    if let Some(at) = args.iter().position(|a| a == OPEN_CONTROL)
        && std::fs::File::open(&args[at + 1]).is_err()
    {
        std::process::exit(EXIT_REFUSED);
    }
    let mut server = Server::with(zone.keys());
    loop {
        let question = zone.hears();
        zone.answers(&mut server, question);
    }
}
