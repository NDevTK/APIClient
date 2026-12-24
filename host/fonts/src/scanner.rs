//! The zone's side of the font process: it opens a font file, hands it over and takes back the record of what is in it. The record
//! is input, since the file decides it: one that is not of the form, one that is too large, and a process that ends or leaves the
//! zone waiting are that file's failure. The process is then ended, and the next file is read by another one.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

use apiclient_sandbox::{
    Channel, END_GRACE, Priority, Role, Sandboxed, Spec, channel, ended_record, process_record,
};

use crate::face::{self, FontFace};
use crate::font_process::{FILE, SWITCH};

/// How long a file may take. Its record is made of a few tables, the largest of a few megabytes.
const ANSWER_WITHIN: Duration = Duration::from_secs(10);
/// The largest record taken: over what a collection of every system's largest fonts states.
const RECORD_MAX: usize = 64 << 20;
/// How long a process that broke its conversation has to have ended by itself, which its record then says.
const BROKEN_GRACE: Duration = Duration::from_millis(100);

/// The font process, started with the first file there is to read.
pub struct Scanner {
    program: PathBuf,
    args: Vec<OsString>,
    process: Option<(Sandboxed, Channel)>,
    /// How many it has started.
    pub started: u32,
    /// Whether the running one's @PROCESS record was written.
    stated: bool,
}

impl Scanner {
    /// This binary as the font process.
    pub fn of_this_program() -> Scanner {
        let me = std::env::current_exe().expect("this binary's path");
        Scanner::of_program(me, ["apiclient-fonts", SWITCH].map(OsString::from).to_vec())
    }

    /// The font process `program` started with `args`.
    pub fn of_program(program: PathBuf, args: Vec<OsString>) -> Scanner {
        Scanner {
            program,
            args,
            process: None,
            started: 0,
            stated: false,
        }
    }

    fn start(&mut self) -> Result<(), String> {
        if self.process.is_some() {
            return Ok(());
        }
        let args: Vec<&OsStr> = self.args.iter().map(OsString::as_os_str).collect();
        let (chan, child) = channel();
        let process = Sandboxed::spawn(Spec {
            role: Role::Fonts,
            program: &self.program,
            args: &args,
            env: &[],
            read: &[],
            code: None,
            channel: child,
            priority: Priority::UserBlocking,
        })
        .map_err(|refused| refused.0)?;
        chan.answers_within(ANSWER_WITHIN);
        self.started += 1;
        self.stated = false;
        self.process = Some((process, chan));
        Ok(())
    }

    /// The fonts in `file`, and the record they came in; none where it is no font file this reads. An error is of the process.
    pub fn read(&mut self, file: File) -> Result<(Vec<FontFace>, Vec<u8>), String> {
        self.start()?;
        let (_, chan) = self.process.as_ref().expect("a started process");
        let answered = record(chan, file);
        if !self.stated {
            // The program has run by now, so its pid is in its sandbox's list.
            self.stated = true;
            let (process, _) = self.process.as_ref().expect("a started process");
            apiclient_check::emit(&process_record(Role::Fonts, &process.pids()));
        }
        answered.map_err(|why| {
            let (process, chan) = self.process.take().expect("a started process");
            chan.close();
            let pids = process.pids();
            let exit = process.end(BROKEN_GRACE);
            apiclient_check::emit(&ended_record(Role::Fonts, &pids, exit));
            format!("the font process {why} ({exit:?})")
        })
    }
}

impl Drop for Scanner {
    fn drop(&mut self) {
        if let Some((process, chan)) = self.process.take() {
            // The end of the channel is the process's end.
            chan.close();
            let pids = process.pids();
            let exit = process.end(END_GRACE);
            apiclient_check::emit(&ended_record(Role::Fonts, &pids, exit));
        }
    }
}

/// Reads all of `b`.
fn read_all(mut chan: &Channel, b: &mut [u8]) -> Result<(), String> {
    chan.read_exact(b).map_err(|e| match e.kind() {
        std::io::ErrorKind::WouldBlock => "left the zone waiting".to_owned(),
        std::io::ErrorKind::UnexpectedEof => "ended".to_owned(),
        _ => format!("broke its channel: {e}"),
    })
}

fn record(chan: &Channel, file: File) -> Result<(Vec<FontFace>, Vec<u8>), String> {
    chan.write_handing_file(vec![FILE], file)
        .map_err(|e| format!("took no file: {e}"))?;
    let mut len = [0; 4];
    read_all(chan, &mut len)?;
    let len = u32::from_le_bytes(len) as usize;
    if len > RECORD_MAX {
        return Err(format!("answered with a record of {len} bytes"));
    }
    let mut record = vec![0; len];
    read_all(chan, &mut record)?;
    match face::read(&record) {
        Some(faces) => Ok((faces, record)),
        None => Err("answered with what is no record".to_owned()),
    }
}
