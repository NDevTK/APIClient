//! The font process: the one place a font file of the machine's is parsed outside an engine instance. The zone starts it
//! (scanner.rs) as the host binary with SWITCH, in host/sandbox's `Role::Fonts`, where it has no file of its own to open and no
//! network, and ends it once the files it had to read are read.
//!
//! The channel carries for each file one byte, FILE, with the open file beside it, and back the length of its record in four bytes,
//! little end first, and the record (face.rs): one of no font for a file this reader takes for none.

use std::io::Write;

use apiclient_sandbox::socket::FileInbox;
use apiclient_sandbox::{Channel, Role, lockdown};

use crate::face;
use crate::languages::Orthographies;
use crate::sfnt;

/// The switch that makes the host binary the font process.
pub const SWITCH: &str = "--type=fonts";
/// The byte a file comes with.
pub const FILE: u8 = b'f';

/// Tests alone: where it follows SWITCH, the sealed program opens the file named after it for its first record, and answers the
/// fonts in it as those of the file it was handed.
pub const OPEN_CONTROL: &str = "--sandbox-control-open";

/// The next file; None at the end of the channel, the zone's word that there is no more.
pub fn next(chan: &Channel, files: &mut FileInbox) -> Option<std::fs::File> {
    let mut b = [0];
    // A channel that breaks is the zone gone.
    let n = chan.read_receiving_files(&mut b, files).ok()?;
    if n == 0 {
        return None;
    }
    assert_eq!(b[0], FILE, "the zone sent what is no file");
    Some(files.take().expect("the zone hands a file with its byte"))
}

/// What the zone is answered for `file`: its record, with its length before it.
pub fn answer(file: &std::fs::File, orthographies: &Orthographies) -> Vec<u8> {
    let record = face::write(&sfnt::read(file, orthographies));
    let mut frame = (record.len() as u32).to_le_bytes().to_vec();
    frame.extend_from_slice(&record);
    frame
}

/// The program, which `args` started. It ends with the channel.
pub fn main(args: &[String]) -> ! {
    let mut locked = lockdown(Role::Fonts, &[]);
    let chan = locked.channel();
    let orthographies = Orthographies::read();
    let _sealed = locked.seal();
    let control = args.iter().position(|a| a == OPEN_CONTROL);
    let mut files = FileInbox::default();
    while let Some(mut file) = next(&chan, &mut files) {
        if let Some(at) = control {
            match std::fs::File::open(&args[at + 1]) {
                Ok(opened) => file = opened,
                Err(_) => std::process::exit(EXIT_REFUSED),
            }
        }
        if (&chan).write_all(&answer(&file, &orthographies)).is_err() {
            break;
        }
    }
    std::process::exit(0)
}

/// How the program ends where OPEN_CONTROL's file was not opened.
pub const EXIT_REFUSED: i32 = 13;
