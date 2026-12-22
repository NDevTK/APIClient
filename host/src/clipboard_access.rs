//! What an instance may do with the person's clipboard (Clipboard API §8 Clipboard Actions): one read for a paste and
//! one write for a copy or a cut, while its world performs that act of the person's. The zone reads the act off its own
//! record of the key it handed the instance (attest_person_act), so what the engine states about itself grants nothing.
//! The text is the person's: it goes to that paste alone, and no log, record or solving instance is told it.

use apiclient_engine::protocol::{
    PERSON_KEY_ALT, PERSON_KEY_CONTROL, PERSON_KEY_META, PERSON_KEY_SHIFT,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Read,
    Write,
}

/// What the act whose record attest_person_act composed is for: a press of one of the keys that copy, cut or paste in
/// Chrome 159 on Linux, which the engine's editing_behavior.c performs. None for every other act.
pub fn of_act(record: &str) -> Option<Access> {
    let mut fields = record.split('\t');
    if fields.next() != Some("key") {
        return None;
    }
    let detail = fields.nth(2).expect("an attested act is six fields");
    let k: serde_json::Value = serde_json::from_str(detail).expect("the zone composed the detail");
    if k["pressed"] != true {
        return None;
    }
    let held = k["modifiers"]
        .as_u64()
        .expect("the zone states the modifiers held");
    let held = u32::try_from(held).expect("the modifiers are bits of a u32")
        & (PERSON_KEY_SHIFT | PERSON_KEY_CONTROL | PERSON_KEY_ALT | PERSON_KEY_META);
    const CONTROL_SHIFT: u32 = PERSON_KEY_CONTROL | PERSON_KEY_SHIFT;
    let key = k["key"].as_str().expect("the zone states the key");
    match (key.to_ascii_lowercase().as_str(), held) {
        ("c" | "x" | "insert", PERSON_KEY_CONTROL) | ("delete", PERSON_KEY_SHIFT) => {
            Some(Access::Write)
        }
        ("v", PERSON_KEY_CONTROL | CONTROL_SHIFT) | ("insert", PERSON_KEY_SHIFT) => {
            Some(Access::Read)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn act(kind: &str, key: &str, modifiers: u32, pressed: bool) -> Option<Access> {
        let detail = serde_json::json!({"pressed": pressed, "key": key, "modifiers": modifiers});
        of_act(&format!("{kind}\t\tdocument\t{detail}\tparse#4\tcomplete"))
    }

    #[test]
    fn a_pressed_chord_is_the_only_act_that_reaches_the_clipboard() {
        use apiclient_engine::protocol::PERSON_KEY_CAPS_LOCK as CAPS;
        const C: u32 = PERSON_KEY_CONTROL;
        const S: u32 = PERSON_KEY_SHIFT;
        for (key, held, may) in [
            ("v", C, Some(Access::Read)),
            ("V", C | S, Some(Access::Read)),
            ("V", C | CAPS, Some(Access::Read)),
            ("Insert", S, Some(Access::Read)),
            ("c", C, Some(Access::Write)),
            ("x", C, Some(Access::Write)),
            ("Insert", C, Some(Access::Write)),
            ("Delete", S, Some(Access::Write)),
            ("v", 0, None),
            ("v", C | PERSON_KEY_ALT, None),
            ("c", C | S, None),
            ("Insert", 0, None),
            ("a", C, None),
        ] {
            assert_eq!(act("key", key, held, true), may, "{key} with {held}");
        }
        assert_eq!(act("key", "v", C, false), None, "a release is no paste");
        assert_eq!(act("press", "v", C, true), None);
    }
}
