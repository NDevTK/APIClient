//! This repository's renderer as the host runs it, which keeps all that the thread of its documents hears, and again as a program that runs a visit
//! from what was kept, with no host, no sandbox and nothing by chance: `heard_renderer --again <file>`. What a visit costs is counted so to the
//! instruction, and the same visit by two builds. testing/heard.mjs takes the file out of the memory of the one that runs a page.

use apiclient_messages::ToHost;
use apiclient_renderer_process::{run, runs_again, says};
use apiclient_sandbox::Channel;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering::Relaxed};

const MOST: usize = 256 << 20;
/// The script finds these two by their names.
static HEARD: [AtomicU8; MOST] = [const { AtomicU8::new(0) }; MOST];
static LENGTH: AtomicUsize = AtomicUsize::new(0);

fn keeps(bytes: &[u8]) {
    let at = LENGTH.load(Relaxed);
    let room = HEARD.get(at..at + bytes.len());
    for (to, byte) in room.expect("a shorter visit").iter().zip(bytes) {
        to.store(*byte, Relaxed);
    }
    LENGTH.store(at + bytes.len(), Relaxed);
}

/// What it would say is made as ever, and nobody takes it.
fn says_none(message: &ToHost, _: &Channel) -> std::io::Result<()> {
    std::hint::black_box(apiclient_messages::frame(message));
    Ok(())
}

fn main() {
    let given: Vec<String> = std::env::args().skip(1).collect();
    match &given[..] {
        [again, file] if again == "--again" => runs_again(
            &std::fs::read(file).expect("a file that was kept"),
            says_none,
        ),
        _ => {
            // This program itself never reads them.
            std::hint::black_box((&HEARD, &LENGTH));
            run(says, Some(keeps))
        }
    }
}
