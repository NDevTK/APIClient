//! What the keys of a person do in what is edited where the system has keys of its own for that. Blink's EditingBehavior has one table for
//! Linux and Windows, and on macOS the system's StandardKeyBinding.dict names the command, so here a key of macOS is said by the one of that
//! table that does the same. The page hears of the key as it was pressed.
//!
//! Residual. Not covered: Ctrl+K and Ctrl+Y, which take the rest of a paragraph out and put it back, Ctrl+O, Ctrl+T and Ctrl+L, and a key held down
//! that offers accents. The next diff builds: the first two with a kill ring. Absence shows as: a person of macOS whose Ctrl+K does nothing.

use crate::visit::Keys;

const PLAIN: Keys = Keys {
    alt: false,
    control: false,
    meta: false,
    shift: false,
};

/// The key and what is held with it, for the commands of editing on this system.
pub fn bound(key: &str, keys: Keys) -> (&str, Keys) {
    match cfg!(target_os = "macos") {
        true => on_macos(key, keys),
        false => (key, keys),
    }
}

/// Whether a key, as `bound` has it, is one of the commands Copy or Cut, and then whether of the second. That of Paste comes back with what is
/// pasted.
pub fn copies(key: &str, keys: Keys) -> Option<bool> {
    let held = [keys.control, keys.shift, keys.alt, keys.meta];
    match (&key.to_ascii_lowercase()[..], held) {
        ("c" | "insert", [true, false, false, false]) => Some(false),
        ("x", [true, false, false, false]) => Some(true),
        ("delete", [false, true, false, false]) if !cfg!(target_os = "macos") => Some(true),
        _ => None,
    }
}

/// Ctrl with the button of the pointer is the other button on macOS: Blink's WebFrameWidgetImpl::HandleMouseDown, and no click comes of it.
pub fn asks_menu(button: u32, keys: Keys) -> bool {
    button == 2 || button == 0 && keys.control && cfg!(target_os = "macos")
}

/// Whether a turn of the wheel is for the size of the page, which on macOS is none: WebContentsImpl::HandleWheelEvent.
pub fn resizes(keys: Keys) -> bool {
    keys.control && !cfg!(target_os = "macos")
}

/// Whether a link opens beside its page by what is held: NavigationPolicyFromEventModifiers.
pub fn opens_beside(control: bool, meta: bool) -> bool {
    match cfg!(target_os = "macos") {
        true => meta,
        false => control,
    }
}

/// Whether what is held with a key still leaves it a text: Option writes the signs of a layout there.
pub fn writes(keys: Keys) -> bool {
    !keys.control && !keys.meta && (!keys.alt || cfg!(target_os = "macos"))
}

fn on_macos(key: &str, keys: Keys) -> (&str, Keys) {
    let shift = keys.shift;
    let plain = Keys { shift, ..PLAIN };
    let far = Keys {
        control: true,
        ..plain
    };
    match (keys.meta, keys.alt, keys.control) {
        (true, false, false) => match key {
            // By lines, and by the whole document.
            "ArrowLeft" => ("Home", plain),
            "ArrowRight" => ("End", plain),
            "ArrowUp" => ("Home", far),
            "ArrowDown" => ("End", far),
            "Backspace" => (key, Keys { shift: true, ..far }),
            _ => (key, far),
        },
        (false, true, false) => match key {
            // By words and by paragraphs.
            "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown" => (key, far),
            "Backspace" | "Delete" => (
                key,
                Keys {
                    shift: false,
                    ..far
                },
            ),
            _ => (key, plain),
        },
        (false, false, true) => match key {
            "a" => ("Home", plain),
            "e" => ("End", plain),
            "f" => ("ArrowRight", plain),
            "b" => ("ArrowLeft", plain),
            "n" => ("ArrowDown", plain),
            "p" => ("ArrowUp", plain),
            "d" => ("Delete", plain),
            "h" => ("Backspace", plain),
            "Enter" | "Backspace" | "Delete" => (key, plain),
            _ => ("", plain),
        },
        // They scroll, and with Shift they select to the ends of the document.
        (false, false, false) => match key {
            "Home" | "End" if shift => (key, far),
            "Home" | "End" => ("", plain),
            _ => (key, keys),
        },
        _ => ("", plain),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_of_macos_is_said_by_the_one_that_does_the_same() {
        let keys = |held: &str| Keys {
            alt: held.contains('o'),
            control: held.contains('^'),
            meta: held.contains('c'),
            shift: held.contains('s'),
        };
        let all = [
            ("ArrowLeft", "c", "Home", ""),
            ("ArrowRight", "cs", "End", "s"),
            ("ArrowUp", "c", "Home", "^"),
            ("ArrowLeft", "o", "ArrowLeft", "^"),
            ("ArrowRight", "os", "ArrowRight", "^s"),
            ("Backspace", "o", "Backspace", "^"),
            ("Backspace", "c", "Backspace", "^s"),
            ("z", "cs", "z", "^s"),
            ("b", "c", "b", "^"),
            ("b", "^", "ArrowLeft", ""),
            ("e", "^s", "End", "s"),
            ("k", "^", "", ""),
            ("å", "o", "å", ""),
            ("Home", "", "", ""),
            ("x", "", "x", ""),
        ];
        for (key, held, to, with) in all {
            assert_eq!(on_macos(key, keys(held)), (to, keys(with)), "{held} {key}");
        }
    }
}
