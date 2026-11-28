//! The Windows backend: unbuilt (lib.rs states the residual). Each entry is a CHECK, so a Windows host never
//! runs a process outside a sandbox.

use std::path::Path;

use crate::{Exit, Role};

const UNBUILT: &str = "the Windows sandbox backend is unbuilt: build Chromium's sandbox/win model (a restricted \
                       token, a job object, low integrity or an AppContainer, an alternate desktop and the \
                       process mitigation policies) for the engine, network and chrome roles";

/// A named pipe once the backend is built; no value of it exists before then.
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
    pub(crate) fn kill(&self) {
        panic!("{UNBUILT}");
    }
    pub(crate) fn wait(self) -> Exit {
        panic!("{UNBUILT}");
    }
}

pub(crate) fn spawn(_spec: crate::Spec<'_>) -> Process {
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
