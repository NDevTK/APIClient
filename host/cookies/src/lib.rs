//! The cookies of the profile. One sandboxed process alone has them and the keys to their file (cookie_process.rs, `Role::Cookies`); the host asks it
//! by messages for what a request carries and tells it what a reply sets (cookie_store.rs), and has the file as sealed bytes alone (cookie_file.rs). So
//! what reads the files of the profile finds no login, and what gets hold of the host's memory finds those alone that were in requests lately.
#![forbid(unsafe_code)]

mod cookie_file;
pub mod cookie_process;
mod cookie_store;
mod parts;
pub mod password;
pub mod sealed;
pub mod server;

pub use cookie_store::{Carried, CookieStore, Kept};
