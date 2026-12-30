//! The compiler, for a build whose functions have the same names on every system: cargo puts the machine into the name of each crate, and a
//! profile (`rustc -Cprofile-use`) finds a function by its name. `RUSTC_WRAPPER=<this program> cargo build ...`.

use std::env;
use std::process::{Command, exit};

/// What follows an argument, as `--crate-name x` has it.
fn behind<'a>(given: &'a [String], name: &str) -> &'a str {
    let at = given.iter().position(|of| of == name);
    at.and_then(|at| given.get(at + 1)).map_or("", |of| of)
}

fn main() {
    let mut given: Vec<String> = env::args().skip(1).collect();
    let of = [
        env::var("CARGO_PKG_NAME").unwrap_or_default(),
        env::var("CARGO_PKG_VERSION").unwrap_or_default(),
        behind(&given, "--crate-name").to_owned(),
        behind(&given, "--crate-type").to_owned(),
    ];
    let own = format!("metadata={}", of.join("-"));
    for at in 1..given.len() {
        if given[at - 1] == "-C" && given[at].starts_with("metadata=") {
            given[at].clone_from(&own);
        }
    }
    let ended = Command::new(&given[0]).args(&given[1..]).status();
    exit(ended.expect("the compiler begins").code().unwrap_or(1));
}
