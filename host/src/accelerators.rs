//! The browser's own keys: chrome/browser/ui/accelerator_table.cc of 159.0.8154.112, for Windows and Linux, and what a page may hold back of them
//! (BrowserCommandController::IsReservedCommandOrKey).
//!
//! On macOS (chrome/browser/global_keyboard_shortcuts_mac.mm and the menu bar's keys) Command goes with the letters and digits of that table,
//! and Ctrl with Tab, Page Up and Page Down alone. The page hears of each as it is.
//!
//! Residual. Not covered: Command with a comma, H, M and Q, which are the menu bar's, and the commands of what this browser does not have: bookmarks,
//! printing, saving a page, its source, the list of downloads. The next diff builds: each with the thing itself. Absence shows as: a key that does what
//! the page does with it and nothing more.

use apiclient_window::{Key, Modifiers};

use crate::own_list::OwnList;
use crate::zoom_levels::Zooms;

/// What the browser does by a key, or by a place in one of its menus.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    NewWindow,
    NewTab,
    CloseTab,
    CloseWindow,
    RestoreTab,
    /// The tab so many beside the one before the person.
    Beside(isize),
    /// The one at this place, or the last.
    At(Option<usize>),
    /// Puts the tab so many places on.
    MovesTab(isize),
    Back,
    Forward,
    Reload,
    /// The same past the cache.
    ReloadAnew,
    Stop,
    Location,
    /// The address bar, for words that are looked for: IDC_FOCUS_SEARCH.
    Search,
    /// One of the lists of what the profile keeps.
    List(OwnList),
    /// The text of the clipboard into what has the keys: the browser's part of an editing command, since no page reads that.
    Paste,
    /// The bar that finds words in the page, and its next place, or the one before.
    Find,
    FindNext(bool),
    FullScreen,
    Zoom(Zooms),
    /// The marker of the page's origin, to be written: this browser's own.
    Marker,
    /// What the browser says of the page's site, by Firefox's key for that, since Chrome has none and gives this one to editors, which hear of it first.
    Site,
    /// The solver panel, which stands where Chrome's developer tools do.
    Panel,
}

impl Command {
    /// What this key is for.
    pub fn of(key: &Key) -> Option<Command> {
        match cfg!(target_os = "macos") {
            true => Command::on_macos(key),
            false => Command::by_table(key),
        }
    }

    fn on_macos(key: &Key) -> Option<Command> {
        let Modifiers {
            alt,
            control,
            meta,
            shift,
            ..
        } = key.modifiers;
        let code = &key.code[..];
        let is_of_tabs = matches!(code, "Tab" | "PageUp" | "PageDown");
        let own = match (meta, control, alt, shift, code) {
            (false, false, false, _, "F5") => return None,
            (true, false, false, false, "ArrowLeft" | "BracketLeft") => Command::Back,
            (true, false, false, false, "ArrowRight" | "BracketRight") => Command::Forward,
            (true, false, true, false, "ArrowLeft") | (true, false, false, true, "BracketLeft") => {
                Command::Beside(-1)
            }
            (true, false, true, false, "ArrowRight")
            | (true, false, false, true, "BracketRight") => Command::Beside(1),
            (true, true, false, false, "KeyF") => Command::FullScreen,
            (true, false, true, false, "KeyI") => Command::Panel,
            (true, false, true, false, "KeyF") => Command::Search,
            (true, false, false, false, "KeyY") => Command::List(OwnList::History),
            // Option writes signs, and Command goes with no key of a table where Ctrl does not stand for it.
            (_, _, true, _, _) | (true, true, ..) | (true, _, _, _, "Tab" | "F4" | "F5") => {
                return None;
            }
            (false, true, ..) if !is_of_tabs => return None,
            _ => {
                let mut key = key.clone();
                key.modifiers.control = meta || control;
                key.modifiers.meta = false;
                // Those with a letter of their own there, whose letters here are the system's and the menu bar's.
                let own =
                    |of: &Command| !matches!(of, Command::Search | Command::List(OwnList::History));
                return Command::by_table(&key).filter(own);
            }
        };
        Some(own)
    }

    fn by_table(key: &Key) -> Option<Command> {
        let Modifiers {
            alt,
            control,
            meta,
            shift,
            alt_graph,
            ..
        } = key.modifiers;
        if meta || alt_graph {
            return None;
        }
        let code = &key.code[..];
        // A letter is where the person's layout has it, and a digit the one of the row or of the pad.
        let letter = &key.key.to_ascii_lowercase()[..];
        let digit = code.strip_prefix("Digit").or(code.strip_prefix("Numpad"));
        let digit = digit.and_then(|digit| digit.parse::<usize>().ok());
        let at = |digit: usize| match digit {
            0 => None,
            9 => Some(Command::At(None)),
            digit => Some(Command::At(Some(digit - 1))),
        };
        Some(match (control, alt, shift) {
            (true, false, false) => match (letter, code) {
                ("n", _) => Command::NewWindow,
                ("t", _) => Command::NewTab,
                ("w", _) | (_, "F4") => Command::CloseTab,
                ("r", _) => Command::Reload,
                ("l", _) => Command::Location,
                ("e" | "k", _) => Command::Search,
                ("h", _) => Command::List(OwnList::History),
                ("v", _) => Command::Paste,
                ("f", _) => Command::Find,
                ("i", _) => Command::Site,
                ("g", _) => Command::FindNext(true),
                (_, "F5" | "BrowserRefresh") => Command::ReloadAnew,
                (_, "Tab" | "PageDown") => Command::Beside(1),
                (_, "PageUp") => Command::Beside(-1),
                ("=" | "+", _) | (_, "Equal" | "NumpadAdd") => Command::Zoom(Zooms::In),
                ("-", _) | (_, "Minus" | "NumpadSubtract") => Command::Zoom(Zooms::Out),
                (_, "Digit0" | "Numpad0") => Command::Zoom(Zooms::Reset),
                _ => at(digit?)?,
            },
            (true, false, true) => match (letter, code) {
                ("t", _) => Command::RestoreTab,
                (_, "Delete") => Command::List(OwnList::SiteData),
                ("v", _) => Command::Paste,
                ("g", _) => Command::FindNext(false),
                ("w", _) => Command::CloseWindow,
                ("l", _) => Command::Marker,
                ("r", _) => Command::ReloadAnew,
                (_, "Tab") => Command::Beside(-1),
                (_, "PageDown") => Command::MovesTab(1),
                (_, "PageUp") => Command::MovesTab(-1),
                ("=" | "+", _) | (_, "Equal") => Command::Zoom(Zooms::In),
                ("-" | "_", _) | (_, "Minus") => Command::Zoom(Zooms::Out),
                _ => return None,
            },
            (false, true, false) => match (letter, code) {
                ("d", _) => Command::Location,
                (_, "ArrowLeft") => Command::Back,
                (_, "ArrowRight") => Command::Forward,
                _ if cfg!(target_os = "linux") => at(digit?)?,
                _ => return None,
            },
            (false, false, true) => match code {
                "Insert" => Command::Paste,
                "F3" => Command::FindNext(false),
                "F5" | "BrowserRefresh" => Command::ReloadAnew,
                _ => return None,
            },
            (false, false, false) => match code {
                "Escape" => Command::Stop,
                "F3" => Command::FindNext(true),
                "F5" | "BrowserRefresh" => Command::Reload,
                "BrowserBack" => Command::Back,
                "BrowserForward" => Command::Forward,
                "F11" => Command::FullScreen,
                "F12" => Command::Panel,
                _ => return None,
            },
            (true, true, _) | (false, true, true) => return None,
        })
    }

    /// Whether the browser does it before a page hears of the key: kReservedCommandIds. In full screen the way out of it alone is so. No page keeps
    /// the person from the solver panel either, where Chrome lets one hold F12 back from the developer tools.
    pub fn is_reserved(self, is_full_screen: bool) -> bool {
        match self {
            Command::Panel => true,
            Command::FullScreen => is_full_screen,
            Command::NewTab
            | Command::NewWindow
            | Command::CloseTab
            | Command::CloseWindow
            | Command::RestoreTab
            | Command::Beside(_) => !is_full_screen,
            _ => false,
        }
    }

    /// Whether a key that is held down does it again and again: kRepeatableCommandIds.
    pub fn repeats(self) -> bool {
        matches!(
            self,
            Command::Beside(_) | Command::MovesTab(_) | Command::Paste | Command::FindNext(_)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(chord: &str) -> Key {
        let mut parts: Vec<&str> = chord.split('+').collect();
        let code = parts.pop().expect("a key");
        let has = |name| parts.contains(&name);
        let letter = code.strip_prefix("Key").map(str::to_owned);
        Key {
            pressed: true,
            key: letter.unwrap_or(code.to_owned()),
            code: code.to_owned(),
            location: 0,
            repeat: false,
            modifiers: Modifiers {
                control: has("Ctrl"),
                meta: has("Cmd"),
                shift: has("Shift"),
                alt: has("Alt"),
                ..Modifiers::default()
            },
            key_code: 0,
            text: String::new(),
            composes: None,
        }
    }

    #[test]
    fn a_key_does_what_it_does_in_chrome_for_mac() {
        let all = [
            ("Cmd+KeyT", Some(Command::NewTab)),
            ("Ctrl+KeyT", None),
            ("Cmd+KeyV", Some(Command::Paste)),
            ("Cmd+Shift+KeyG", Some(Command::FindNext(false))),
            ("Ctrl+Tab", Some(Command::Beside(1))),
            ("Cmd+Tab", None),
            ("Cmd+ArrowLeft", Some(Command::Back)),
            ("Alt+ArrowLeft", None),
            ("Cmd+Alt+ArrowRight", Some(Command::Beside(1))),
            ("Cmd+Alt+KeyI", Some(Command::Panel)),
            ("Cmd+Alt+KeyF", Some(Command::Search)),
            ("Cmd+KeyY", Some(Command::List(OwnList::History))),
            ("Cmd+KeyH", None),
            ("Cmd+KeyK", None),
            ("Escape", Some(Command::Stop)),
            ("F5", None),
        ];
        for (chord, command) in all {
            assert_eq!(Command::on_macos(&key(chord)), command, "{chord}");
        }
    }

    #[test]
    fn a_key_does_what_it_does_in_chrome() {
        let all = [
            ("Ctrl+KeyN", Some(Command::NewWindow)),
            ("Ctrl+KeyT", Some(Command::NewTab)),
            ("Ctrl+Shift+KeyT", Some(Command::RestoreTab)),
            ("Ctrl+F4", Some(Command::CloseTab)),
            ("Ctrl+Shift+Tab", Some(Command::Beside(-1))),
            ("Ctrl+Digit1", Some(Command::At(Some(0)))),
            ("Ctrl+Numpad8", Some(Command::At(Some(7)))),
            ("Ctrl+Digit9", Some(Command::At(None))),
            ("Ctrl+Digit0", Some(Command::Zoom(Zooms::Reset))),
            ("Ctrl+Equal", Some(Command::Zoom(Zooms::In))),
            ("Ctrl+Shift+Equal", Some(Command::Zoom(Zooms::In))),
            ("Ctrl+NumpadSubtract", Some(Command::Zoom(Zooms::Out))),
            ("Ctrl+KeyV", Some(Command::Paste)),
            ("Shift+Insert", Some(Command::Paste)),
            ("Ctrl+KeyF", Some(Command::Find)),
            ("Ctrl+KeyI", Some(Command::Site)),
            ("Shift+F3", Some(Command::FindNext(false))),
            ("F5", Some(Command::Reload)),
            ("Shift+F5", Some(Command::ReloadAnew)),
            ("Ctrl+F5", Some(Command::ReloadAnew)),
            ("Alt+ArrowLeft", Some(Command::Back)),
            ("ArrowLeft", None),
            ("Ctrl+Alt+KeyT", None),
            ("Shift+F11", None),
            ("Ctrl+KeyK", Some(Command::Search)),
            ("Ctrl+KeyE", Some(Command::Search)),
            ("Ctrl+KeyH", Some(Command::List(OwnList::History))),
            ("KeyT", None),
        ];
        for (chord, does) in all {
            assert_eq!(Command::by_table(&key(chord)), does, "{chord}");
        }
    }

    #[test]
    fn a_page_may_hold_back_what_it_may_in_chrome() {
        let is =
            |chord: &str, is_full| Command::by_table(&key(chord)).map(|of| of.is_reserved(is_full));
        for chord in [
            "Ctrl+KeyT",
            "Ctrl+KeyW",
            "Ctrl+Shift+KeyT",
            "Ctrl+Tab",
            "Ctrl+PageUp",
        ] {
            assert_eq!(
                (is(chord, false), is(chord, true)),
                (Some(true), Some(false)),
                "{chord}"
            );
        }
        for chord in [
            "F5",
            "Ctrl+KeyR",
            "Alt+ArrowLeft",
            "Ctrl+KeyL",
            "Ctrl+Digit1",
            "Ctrl+Minus",
            "Escape",
        ] {
            assert_eq!(is(chord, false), Some(false), "{chord}");
        }
        assert_eq!(
            (is("F11", false), is("F11", true)),
            (Some(false), Some(true))
        );
    }
}
