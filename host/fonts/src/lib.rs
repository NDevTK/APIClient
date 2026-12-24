//! The fonts of the machine, asked by the renderers that run its pages. The host has one table of them.
//!
//! The machine's font files are strangers' bytes, and the settings are its own files. So the zone finds the files, reads the settings
//! (settings.rs) and answers the questions (matching.rs), and what is in a file is told it by the font process (font_process.rs), which
//! is sandboxed and asks for ranges of one file at a time. A page's text is laid out and drawn by the renderer, in its own sandbox, from
//! the font's bytes. No font library of the machine's is asked: on Linux the choice is a port of fontconfig's (settings.rs, rules.rs,
//! matching.rs) with Chrome's questions over it, and holds on a machine with none; Windows and macOS have their directories
//! (directories.rs), and a font is chosen by CSS and by the families that Chrome names there (families.rs).

mod coverage;
mod face;
mod folding;
mod font_file;
mod font_list;
pub mod font_process;
mod font_table;
pub mod languages;
pub mod scanner;
mod sfnt;
mod style;

#[cfg(target_os = "linux")]
mod matching;
#[cfg(target_os = "linux")]
mod pattern;
#[cfg(target_os = "linux")]
mod rules;
#[cfg(target_os = "linux")]
pub mod settings;
#[cfg(target_os = "linux")]
mod text;
#[cfg(target_os = "linux")]
mod xml;

// The choice of the other two systems is tested on every one.
#[cfg(any(test, not(target_os = "linux")))]
mod families;
#[cfg(any(test, target_os = "macos"))]
mod macos;
#[cfg(any(test, windows))]
mod windows;

#[cfg(not(target_os = "linux"))]
#[path = "directories.rs"]
pub mod settings;
#[cfg(not(target_os = "linux"))]
use families as matching;
#[cfg(target_os = "macos")]
use macos::SYSTEM;
#[cfg(windows)]
use windows::SYSTEM;

#[cfg(all(test, target_os = "linux"))]
#[path = "../../../testing/native/font_oracle.rs"]
mod oracle;

pub use font_file::FontFile;
pub use font_table::{FontTable, Made};

/// Why there is no table where the machine has no font to have one of.
pub const NO_FONTS: &str = "the machine has no fonts";

/// Why a question has no answer at all: no renderer of ours asks this.
#[derive(Debug, PartialEq, Eq)]
pub struct Refused(pub &'static str);
