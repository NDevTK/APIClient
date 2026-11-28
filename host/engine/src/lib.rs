//! The shipped engine as this host embeds it: one wasmtime instance of the production ABI link in a sandboxed
//! engine process (engine_process.rs), its imports, the `qjs_*` entries, and the zone's side of the process
//! (process.rs) that carries them over the protocol (protocol.rs).

pub mod abi;
pub mod engine_process;
pub mod imports;
pub mod instance;
pub mod process;
pub mod protocol;
