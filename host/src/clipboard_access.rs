//! What an instance may do with the person's clipboard (Clipboard API §8 Clipboard Actions) and X11's PRIMARY: one read
//! for a paste, one write for a copy or a cut and one for a selection, while its world performs that act of the person's.
//! The zone reads the act off its own record of what it handed the instance (attest_person_act), so what the engine
//! states about itself grants nothing.
//! The text is the person's: it goes to that paste alone, and no log, record or solving instance is told it.

use apiclient_engine::protocol::{
    PERSON_KEY_ALT, PERSON_KEY_CONTROL, PERSON_KEY_META, PERSON_KEY_SHIFT,
};
use apiclient_window::clipboard::Selection;

/// What one act may still do, each once: read a selection for its paste, and put a text on the clipboard for its copy or
/// cut and on PRIMARY for what it selected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Access {
    pub read: Option<Selection>,
    write: bool,
    write_primary: bool,
}

impl Access {
    /// The act's one write to `on` taken, or false where it has none.
    pub fn take_write(&mut self, on: Selection) -> bool {
        std::mem::take(match on {
            Selection::Clipboard => &mut self.write,
            Selection::Primary => &mut self.write_primary,
        })
    }
}

/// What the act whose record attest_person_act composed is for: a press of a key that copies, cuts, pastes or selects in
/// Chrome 159 on Linux, which the engine's editing_behavior.c performs, or a release of a mouse button, the middle one
/// pasting PRIMARY and the primary one ending what a drag or a click selected. Nothing for every other act.
pub fn of_act(record: &str) -> Access {
    let mut fields = record.split('\t');
    let kind = fields.next().expect("an attested act states its kind");
    if kind != "key" && kind != "release" {
        return Access::default();
    }
    let detail = fields.nth(2).expect("an attested act is six fields");
    let d: serde_json::Value = serde_json::from_str(detail).expect("the zone composed the detail");
    if kind == "release" {
        let button = d["button"].as_u64().expect("the zone states the button");
        return Access {
            read: (button == 1).then_some(Selection::Primary),
            write_primary: button == 0,
            ..Access::default()
        };
    }
    if d["pressed"] != true {
        return Access::default();
    }
    let held = d["modifiers"]
        .as_u64()
        .expect("the zone states the modifiers held");
    let held = u32::try_from(held).expect("the modifiers are bits of a u32")
        & (PERSON_KEY_SHIFT | PERSON_KEY_CONTROL | PERSON_KEY_ALT | PERSON_KEY_META);
    const CONTROL_SHIFT: u32 = PERSON_KEY_CONTROL | PERSON_KEY_SHIFT;
    let key = d["key"].as_str().expect("the zone states the key");
    let key = key.to_ascii_lowercase();
    let reads = matches!(
        (key.as_str(), held),
        ("v", PERSON_KEY_CONTROL | CONTROL_SHIFT) | ("insert", PERSON_KEY_SHIFT)
    );
    Access {
        read: reads.then_some(Selection::Clipboard),
        write: matches!(
            (key.as_str(), held),
            ("c" | "x" | "insert", PERSON_KEY_CONTROL) | ("delete", PERSON_KEY_SHIFT)
        ),
        write_primary: held & PERSON_KEY_SHIFT != 0 || (key == "a" && held == PERSON_KEY_CONTROL),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn act(kind: &str, detail: serde_json::Value) -> Access {
        of_act(&format!("{kind}\t\tdocument\t{detail}\tparse#4\tcomplete"))
    }

    fn key(key: &str, modifiers: u32, pressed: bool) -> Access {
        act(
            "key",
            serde_json::json!({"pressed": pressed, "key": key, "modifiers": modifiers}),
        )
    }

    #[test]
    fn a_pressed_chord_copies_or_pastes_once() {
        use apiclient_engine::protocol::PERSON_KEY_CAPS_LOCK as CAPS;
        const C: u32 = PERSON_KEY_CONTROL;
        const S: u32 = PERSON_KEY_SHIFT;
        for (k, held, reads, writes) in [
            ("v", C, true, false),
            ("V", C | S, true, false),
            ("V", C | CAPS, true, false),
            ("Insert", S, true, false),
            ("c", C, false, true),
            ("x", C, false, true),
            ("Insert", C, false, true),
            ("Delete", S, false, true),
            ("v", 0, false, false),
            ("v", C | PERSON_KEY_ALT, false, false),
            ("c", C | S, false, false),
            ("Insert", 0, false, false),
            ("a", C, false, false),
        ] {
            let mut a = key(k, held, true);
            let read = reads.then_some(Selection::Clipboard);
            assert_eq!(a.read, read, "{k} with {held}");
            assert_eq!(
                a.take_write(Selection::Clipboard),
                writes,
                "{k} with {held}"
            );
            assert!(!a.take_write(Selection::Clipboard), "one act writes once");
        }
        assert_eq!(
            key("v", C, false),
            Access::default(),
            "a release is no paste"
        );
    }

    #[test]
    fn primary_is_what_a_selecting_act_leaves_and_a_middle_click_pastes() {
        let release = |b: u32| act("release", serde_json::json!({"button": b}));
        let press = act("press", serde_json::json!({"button": 1}));
        assert_eq!(press, Access::default());
        assert_eq!(release(1).read, Some(Selection::Primary));
        assert!(!release(1).take_write(Selection::Primary));
        assert!(release(0).take_write(Selection::Primary));
        assert_eq!((release(0).read, release(2)), (None, Access::default()));
        assert!(key("ArrowLeft", PERSON_KEY_SHIFT, true).take_write(Selection::Primary));
        assert!(key("a", PERSON_KEY_CONTROL, true).take_write(Selection::Primary));
        assert!(!key("ArrowLeft", 0, true).take_write(Selection::Primary));
    }
}
