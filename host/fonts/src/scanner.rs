//! The zone's side of the font process: it opens a font file, serves the ranges of it that the process asks for, and takes back the
//! record of what is in it. What the process says is input, since the file decides it: a message that is not of the form, a record that
//! is too large, a range of another file, and a process that ends or leaves the zone waiting are that file's failure. The process is
//! then ended, and the next file is read by another one.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use apiclient_messages::fonts::{File, ToFontProcess, ToZone};
use apiclient_messages::{Bytes, Reader, frame};
use apiclient_sandbox::pump::{Next, Peer, PeerEvent, Pump};
use apiclient_sandbox::{
    END_GRACE, Priority, Role, Sandboxed, Spec, channel, ended_record, process_record,
};

use crate::face::{self, FontFace};
use crate::font_file::FontFile;
use crate::font_process::SWITCH;

/// How long a file may take, all its ranges together.
const WITHIN: Duration = Duration::from_secs(10);
/// The largest record taken: over what a collection of every system's largest fonts states.
const RECORD_MAX: usize = 64 << 20;
/// How long a process that broke its conversation has to have ended by itself, which its record then says.
const BROKEN_GRACE: Duration = Duration::from_millis(100);

/// The font process, started with the first file there is to read.
pub struct Scanner {
    program: PathBuf,
    args: Vec<OsString>,
    pump: Pump,
    process: Option<Process>,
    /// How many it has started.
    pub started: u32,
}

struct Process {
    peer: Peer,
    reader: Reader<ToZone>,
    /// The number of the file that it was given last.
    file: u32,
    /// Whether its @PROCESS record was written.
    is_stated: bool,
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
            pump: Pump::new(),
            process: None,
            started: 0,
        }
    }

    fn start(&mut self) -> Result<&mut Process, String> {
        if self.process.is_none() {
            let args: Vec<&OsStr> = self.args.iter().map(OsString::as_os_str).collect();
            let (chan, child) = channel();
            let process = Sandboxed::spawn(Spec {
                role: Role::Fonts,
                program: &self.program,
                args: &args,
                env: &[],
                read: &[],
                channel: child,
                region: None,
                priority: Priority::UserBlocking,
            })
            .map_err(|refused| refused.0)?;
            self.started += 1;
            self.process = Some(Process {
                peer: self.pump.add(process, chan),
                reader: Reader::default(),
                file: 0,
                is_stated: false,
            });
        }
        Ok(self.process.as_mut().expect("it was started"))
    }

    /// The fonts in `file`, and the record they came in; none where it is no font file this reads. An error is of the process, or of a
    /// file that was changed meanwhile.
    pub fn read(&mut self, file: &FontFile) -> Result<(Vec<FontFace>, Vec<u8>), String> {
        let pump = self.pump.clone();
        let read = self.start()?.read(&pump, file);
        read.map_err(|why| {
            let exit = self.end(BROKEN_GRACE);
            format!("the font process {why} ({exit})")
        })
        .and_then(|read| match file.is_as_it_was() {
            true => Ok(read),
            false => Err("it was changed while it was read".to_owned()),
        })
    }

    /// Ends the process, with the record of that.
    fn end(&mut self, grace: Duration) -> String {
        let process = self.process.take().expect("a started process");
        let pids = process.peer.pids();
        let exit = process.peer.end_and_reap(grace);
        apiclient_check::emit(&ended_record(Role::Fonts, &pids, exit));
        format!("{exit:?}")
    }
}

impl Drop for Scanner {
    fn drop(&mut self) {
        if self.process.is_some() {
            // The end of the channel is the process's end.
            self.end(END_GRACE);
        }
    }
}

impl Process {
    fn read(&mut self, pump: &Pump, file: &FontFile) -> Result<(Vec<FontFace>, Vec<u8>), String> {
        self.file += 1;
        let given = File(self.file);
        let size = file.stamp.size();
        let give = ToFontProcess::File { file: given, size };
        self.peer.send(frame(&give));
        let until = Instant::now() + WITHIN;
        let mut record = Vec::new();
        loop {
            match self.hear(pump, until)? {
                ToZone::Ask {
                    file: of,
                    at,
                    length,
                } if of == given && length as usize <= ToFontProcess::RANGE => {
                    let mut bytes = vec![0; length as usize];
                    let bytes = file.read(at, &mut bytes).then_some(bytes);
                    let bytes = bytes.map(|bytes| Bytes::new(bytes).expect("at most RANGE"));
                    self.peer
                        .send(frame(&ToFontProcess::Range { file: of, bytes }));
                }
                ToZone::Record {
                    file: of,
                    bytes,
                    last,
                } if of == given => {
                    record.extend_from_slice(&bytes);
                    if record.len() > RECORD_MAX {
                        return Err(format!("answered with more than {RECORD_MAX} bytes"));
                    }
                    if last {
                        let faces = face::read(&record);
                        let faces = faces.ok_or("answered with what is no record")?;
                        return Ok((faces, record));
                    }
                }
                _ => return Err("spoke of what it was not given".to_owned()),
            }
        }
    }

    /// Its next message, no later than `until`.
    fn hear(&mut self, pump: &Pump, until: Instant) -> Result<ToZone, String> {
        loop {
            match self.reader.take() {
                Ok(Some(message)) => return Ok(message),
                Ok(None) => {}
                Err(wrong) => return Err(format!("said what is no message: {wrong:?}")),
            }
            match pump.next_any(Some(until)) {
                Some(Next::Peer(_, PeerEvent::Bytes(bytes))) => self.reader.push(&bytes),
                Some(Next::Peer(..)) | None => return Err("ended".to_owned()),
                Some(Next::Due) => return Err("left the zone waiting".to_owned()),
                // The person's stop is the session's to act on.
                Some(Next::Stop | Next::Woken) => {}
            }
            if !self.is_stated {
                // The program has run by now, so its pid is in its sandbox's list.
                self.is_stated = true;
                apiclient_check::emit(&process_record(Role::Fonts, &self.peer.pids()));
            }
        }
    }
}
