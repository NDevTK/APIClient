//! What the person selects and writes, as Blink's core/editing: the selection of a page, where a caret goes, and the clipboard.

pub mod backspace;
pub mod clipboard;
pub mod clipboard_item;
pub mod clipboard_promise;
pub mod commands;
pub mod composition;
pub mod draft;
pub mod drop;
pub mod edits;
pub mod exec;
pub mod field_commands;
pub mod frame_selection;
pub mod key_bindings;
pub mod replace;
pub mod sanitized;
pub mod selection_controller;
pub mod steps;
pub mod style;
pub mod styled_markup;
pub mod text_finder;
pub mod undo;
