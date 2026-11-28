//! The shipped engine as this host embeds it: one wasmtime instance of the production ABI link, its imports,
//! and the `qjs_*` entries the host drives.

pub mod abi;
pub mod imports;
pub mod instance;
