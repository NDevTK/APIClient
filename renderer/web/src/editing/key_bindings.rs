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
