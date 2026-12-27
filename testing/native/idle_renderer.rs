//! A renderer that takes what it is sent and says nothing, in the place of the one that solves: the control of
//! testing/solving_sends_native.mjs, which compares what leaves the machine with each.

use apiclient_sandbox::{Role, lockdown};
use std::io::Read;

fn main() {
    let mut locked = lockdown(Role::Renderer, &[]);
    let mut channel = locked.channel();
    locked.seal();
    let mut bytes = [0; 4096];
    while channel.read(&mut bytes).is_ok_and(|count| count > 0) {}
}
