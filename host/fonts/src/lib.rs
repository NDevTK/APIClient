//! The fonts of the machine a visit runs on, asked by the visit's engine instances (engine/host/browser/core/fonts/
//! font_platform.h). A visit has one table: the person's instance and its solvers ask the same one, and it is named by the hash
//! of its fonts and their settings, which a recipe and a park state (environment.rs's `font-table`).
//!
//! The machine's font files are strangers' bytes, and the settings are its own files. So the zone finds the files, reads the settings
//! (settings.rs) and answers the questions (matching.rs), and what is in a file is told it by the font process (font_process.rs),
//! which is sandboxed and is handed one open file at a time. No font library of the machine's is asked: on Linux the choice is a
//! port of fontconfig's (settings.rs, rules.rs, matching.rs) with Chrome's questions over it, and holds on a machine with none.
//!
//! Named residual. Not covered: Windows and macOS, whose instances use the engine's own fonts. Next diff builds: DirectWrite's
//! system collection and CoreText's behind the same table. Absence shows as: Segoe UI drawn in DejaVu Sans on Windows.

#[cfg(target_os = "linux")]
mod coverage;
#[cfg(target_os = "linux")]
mod face;
#[cfg(target_os = "linux")]
mod font_list;
#[cfg(target_os = "linux")]
pub mod font_process;
#[cfg(target_os = "linux")]
mod font_table;
#[cfg(target_os = "linux")]
pub mod languages;
#[cfg(target_os = "linux")]
mod matching;
#[cfg(all(test, target_os = "linux"))]
#[path = "../../../testing/native/font_oracle.rs"]
mod oracle;
#[cfg(target_os = "linux")]
mod pattern;
#[cfg(target_os = "linux")]
mod question;
#[cfg(target_os = "linux")]
mod rules;
#[cfg(target_os = "linux")]
pub mod scanner;
#[cfg(target_os = "linux")]
pub mod settings;
#[cfg(target_os = "linux")]
mod sfnt;
#[cfg(target_os = "linux")]
mod text;
#[cfg(target_os = "linux")]
mod xml;

#[cfg(target_os = "linux")]
pub use font_table::FontTable;
/// What a table was made of.
#[cfg(target_os = "linux")]
pub use font_table::Made;

/// Why a visit has no table where the machine has no font to have one of.
pub const NO_FONTS: &str = "the machine has no fonts";

/// Why the zone gives an engine instance no answer: what it sent is no question or key an engine of this codebase sends, or the
/// file it asks for is another than the one it was named.
#[derive(Debug, PartialEq, Eq)]
pub struct Refused(pub &'static str);

/// The table of an OS whose fonts are not listed yet, which no machine has.
#[cfg(not(target_os = "linux"))]
#[derive(Debug)]
pub enum FontTable {}

#[cfg(not(target_os = "linux"))]
impl FontTable {
    pub fn of_the_machine(_kept: Option<&std::path::Path>) -> Result<FontTable, String> {
        Err("this OS's fonts are not listed yet".to_owned())
    }

    pub fn name(&self) -> &str {
        match *self {}
    }

    pub fn ask(&self, _question: &[u8]) -> Result<Vec<u8>, Refused> {
        match *self {}
    }

    pub fn file(&self, _key: &[u8]) -> Result<Vec<u8>, Refused> {
        match *self {}
    }
}
