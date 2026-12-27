//! The font process: the one place outside a renderer where a font file of the machine's is parsed. The zone starts it (scanner.rs) as
//! the host binary with SWITCH, in host/sandbox's `Role::Fonts`, where it has no file and no network, and ends it once the files it had
//! to read are read.
//!
//! The two speak messages/src/fonts.rs: it is given a file by its number and size, asks for ranges of it, and answers with the record
//! of what is in it (face.rs), one of no font for a file this reader takes for none.

use std::io::{Read, Write};

use apiclient_messages::fonts::{File, ToFontProcess, ToZone};
use apiclient_messages::{Bytes, Reader, frame};
use apiclient_sandbox::{Channel, Role, lockdown};

use crate::face;
use crate::languages::Orthographies;
use crate::sfnt;
pub use crate::sfnt::Source;

/// The switch that makes the host binary the font process.
pub const SWITCH: &str = "--type=fonts";

/// Tests alone: where it follows SWITCH, the sealed program opens the file named after it before it reads the first one.
pub const OPEN_CONTROL: &str = "--sandbox-control-open";

/// The process's end of the conversation. The channel's end is the process's.
pub struct Zone {
    pub chan: Channel,
    reader: Reader<ToFontProcess>,
}

/// A file as the process has it.
pub struct Asked<'a> {
    pub zone: &'a std::cell::RefCell<Zone>,
    pub file: File,
    size: u64,
}

impl Zone {
    pub fn new(chan: Channel) -> Zone {
        Zone {
            chan,
            reader: Reader::default(),
        }
    }

    pub fn say(&mut self, message: &ToZone) {
        if self.chan.write_all(&frame(message)).is_err() {
            std::process::exit(0);
        }
    }

    pub fn hear(&mut self) -> ToFontProcess {
        loop {
            if let Some(message) = self
                .reader
                .take()
                .expect("the zone says what its types say")
            {
                return message;
            }
            let mut bytes = vec![0; ToFontProcess::RANGE];
            match self.chan.read(&mut bytes) {
                Ok(0) | Err(_) => std::process::exit(0),
                Ok(n) => self.reader.push(&bytes[..n]),
            }
        }
    }
}

impl Source for Asked<'_> {
    fn read_at(&self, mut at: u64, b: &mut [u8]) -> bool {
        let is_inside = at
            .checked_add(b.len() as u64)
            .is_some_and(|end| end <= self.size);
        is_inside
            && b.chunks_mut(ToFontProcess::RANGE).all(|part| {
                let mut zone = self.zone.borrow_mut();
                let length = part.len() as u32;
                zone.say(&ToZone::Ask {
                    file: self.file,
                    at,
                    length,
                });
                at += u64::from(length);
                let ToFontProcess::Range { file, bytes } = zone.hear() else {
                    panic!("the zone gave another file while a range of this one is out");
                };
                assert_eq!(
                    file, self.file,
                    "the zone answers for the file that is read"
                );
                bytes.map(|bytes| part.copy_from_slice(&bytes)).is_some()
            })
    }
}

/// The next file the zone gives.
pub fn next(zone: &std::cell::RefCell<Zone>) -> Asked<'_> {
    match zone.borrow_mut().hear() {
        ToFontProcess::File { file, size } => Asked { zone, file, size },
        ToFontProcess::Range { .. } => panic!("the zone gave a range that nobody asked for"),
    }
}

/// Answers with the record of what is in `of`.
pub fn answer(of: &Asked<'_>, orthographies: &Orthographies) {
    let record = face::write(&sfnt::read(of, orthographies));
    // A record is never empty: it begins with its count.
    let mut parts = record.chunks(ToFontProcess::RANGE).peekable();
    while let Some(part) = parts.next() {
        of.zone.borrow_mut().say(&ToZone::Record {
            file: of.file,
            bytes: Bytes::new(part).expect("a chunk is no longer"),
            last: parts.peek().is_none(),
        });
    }
}

/// The program, which `args` started. It ends with the channel.
pub fn main(args: &[String]) -> ! {
    let mut locked = lockdown(Role::Fonts, &[]);
    let zone = Zone::new(locked.channel()).into();
    let orthographies = Orthographies::read();
    let _sealed = locked.seal();
    if let Some(at) = args.iter().position(|a| a == OPEN_CONTROL)
        && std::fs::File::open(&args[at + 1]).is_err()
    {
        std::process::exit(EXIT_REFUSED);
    }
    loop {
        answer(&next(&zone), &orthographies);
    }
}

/// How the program ends where OPEN_CONTROL's file was not opened.
pub const EXIT_REFUSED: i32 = 13;
