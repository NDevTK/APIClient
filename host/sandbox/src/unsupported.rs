//! The backend of every target that is not a shipped one (the host ships for Linux and Windows): each entry is a
//! CHECK, so no process runs outside a sandbox there, while the rest of the workspace builds and tests on it as
//! portable coverage. No backend is to be built for these targets.

use std::path::Path;

use crate::{Exit, Role};

const UNBUILT: &str =
    "this target has no sandbox backend: the host ships for Linux and Windows only";

/// No value of it exists.
pub(crate) struct Stream(std::convert::Infallible);

impl std::io::Read for &Stream {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        match self.0 {}
    }
}

impl std::io::Write for &Stream {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        match self.0 {}
    }
    fn flush(&mut self) -> std::io::Result<()> {
        match self.0 {}
    }
}

pub(crate) fn stream_pair() -> (Stream, Stream) {
    panic!("{UNBUILT}");
}

pub(crate) struct Process;

impl Process {
    pub(crate) fn end(self, _grace: std::time::Duration) -> Exit {
        panic!("{UNBUILT}");
    }
}

/// No value of it exists.
pub(crate) struct Pump(std::convert::Infallible);

impl Pump {
    pub(crate) fn new() -> Pump {
        panic!("{UNBUILT}");
    }
    pub(crate) fn add(&mut self, _process: Process, _chan: Stream) -> u64 {
        match self.0 {}
    }
    pub(crate) fn send(&mut self, _id: u64, _frame: Vec<u8>) {
        match self.0 {}
    }
    pub(crate) fn end(&mut self, _id: u64, _grace: std::time::Duration) {
        match self.0 {}
    }
    pub(crate) fn abandon(&mut self, _id: u64) {
        match self.0 {}
    }
    pub(crate) fn next(&mut self, _id: u64) -> crate::pump::PeerEvent {
        match self.0 {}
    }
    pub(crate) fn next_any(&mut self) -> Option<(u64, crate::pump::PeerEvent)> {
        match self.0 {}
    }
    pub(crate) fn poll(&mut self) {
        match self.0 {}
    }
    pub(crate) fn forget(&mut self, _id: u64) {
        match self.0 {}
    }
}

pub(crate) fn spawn(_spec: crate::Spec<'_>) -> Result<Process, crate::Refused> {
    panic!("{UNBUILT}");
}

pub(crate) fn lockdown(_role: Role, _read: &[&Path]) -> Stream {
    panic!("{UNBUILT}");
}

pub(crate) fn seal(_role: Role) {
    panic!("{UNBUILT}");
}

pub(crate) fn enter_reaper_if_requested() {}

pub(crate) fn policy_kill() -> Exit {
    panic!("{UNBUILT}");
}

pub(crate) fn attempt_exec() {
    panic!("{UNBUILT}");
}

pub(crate) mod platform {
    use super::UNBUILT;

    pub(crate) fn monotonic_ns() -> u64 {
        panic!("{UNBUILT}");
    }
    pub(crate) fn fill_random(_out: &mut [u8]) {
        panic!("{UNBUILT}");
    }
    pub(crate) fn owner_token() -> String {
        panic!("{UNBUILT}");
    }
}
