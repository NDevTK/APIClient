//! The macOS backend: unbuilt. `available` and `spawn` refuse with RESIDUAL, so nothing runs outside a sandbox;
//! the rest of the workspace builds and tests here.
//!
//! Named residual. Not covered: every role on macOS. Next diff: a Seatbelt profile per role, following
//! Chromium's sandbox/mac, applied before the program reads a byte it did not make. Its absence shows as the
//! macOS sandbox probe refusing.

pub(crate) mod platform;

use std::path::Path;

use crate::{Exit, Role};

const UNBUILT: &str = "the macOS sandbox backend is unbuilt: build a Seatbelt profile per role, following \
                       Chromium's sandbox/mac";

/// Why no sandbox starts here.
const RESIDUAL: &str = "the macOS sandbox backend (a Seatbelt profile per role, following Chromium's sandbox/mac) \
                        is unbuilt, so no sandboxed process starts on macOS";

pub(crate) fn available() -> Result<(), crate::Refused> {
    Err(crate::Refused(RESIDUAL.to_owned()))
}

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
    pub(crate) fn add(&mut self, _process: Process, _chan: Stream, _role: Role) -> u64 {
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
    pub(crate) fn pids(&mut self, _id: u64) -> Vec<u32> {
        match self.0 {}
    }
    pub(crate) fn live(&self, _role: Role) -> usize {
        match self.0 {}
    }
    pub(crate) fn forget(&mut self, _id: u64) {
        match self.0 {}
    }
}

pub(crate) fn spawn(_spec: crate::Spec<'_>) -> Result<Process, crate::Refused> {
    available().map(|()| unreachable!("available refuses on macOS"))
}

pub(crate) fn lockdown(_role: Role, _read: &[&Path]) -> Stream {
    panic!("{UNBUILT}");
}

pub(crate) fn seal(_role: Role) {
    panic!("{UNBUILT}");
}

pub(crate) fn enter_reaper_if_requested() {}

pub(crate) fn abort_exit() -> Exit {
    panic!("{UNBUILT}");
}

pub(crate) fn policy_kill() -> Exit {
    panic!("{UNBUILT}");
}

pub(crate) fn attempt_exec() {
    panic!("{UNBUILT}");
}
