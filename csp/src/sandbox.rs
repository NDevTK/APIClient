//! HTML §7.1.5 Sandboxing: the "sandboxing flag set" of a document, by the words of all sandboxes around it. The renderer keeps the document
//! from what they forbid, and the zone judges by the same rule what leaves the renderer.
//!
//! Residual. Not covered: the flags that are none of `Flags`, so a form, a dialog and a new window are not kept from a document. The next diff
//! builds: each where it is asked for. Absence shows as: `alert()` in a sandboxed frame that returns as if somebody had seen it.

use std::collections::BTreeSet;

/// The flags that are set. None is of a document in no sandbox.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Flags(u32);

impl From<Flags> for u32 {
    fn from(of: Flags) -> u32 {
        of.0
    }
}

impl Flags {
    /// The "sandboxed navigation browsing context flag", which no word takes away.
    const NAVIGATION: u32 = 1;
    /// The "sandboxed top-level navigation" flags: without and with an activation by the person.
    const TOP: u32 = 1 << 1;
    const TOP_BY_PERSON: u32 = 1 << 2;
    const ORIGIN: u32 = 1 << 3;
    const SCRIPTS: u32 = 1 << 4;

    /// "Parse a sandboxing directive": those that these words leave set, or none where there is no sandbox.
    pub fn of(words: Option<&str>) -> Flags {
        let Some(words) = words else {
            return Flags::default();
        };
        let kept = [
            ("allow-top-navigation", Flags::TOP),
            (
                "allow-top-navigation-by-user-activation",
                Flags::TOP_BY_PERSON,
            ),
            ("allow-same-origin", Flags::ORIGIN),
            ("allow-scripts", Flags::SCRIPTS),
        ];
        let kept = kept.into_iter().filter(|(word, _)| !allows(words, word));
        let kept = kept.map(|(_, flag)| flag);
        Flags(kept.fold(Flags::NAVIGATION, |all, flag| all | flag))
    }

    /// Those that a number holds which `u32::from` gave.
    pub fn held(number: u32) -> Flags {
        Flags(number)
    }

    /// Those of a document in a sandbox with these within one with the others.
    pub fn with(self, around: Flags) -> Flags {
        Flags(self.0 | around.0)
    }

    fn has(self, flag: u32) -> bool {
        self.0 & flag != 0
    }

    /// Whether its origin is no one else's.
    pub fn is_alone(self) -> bool {
        self.has(Flags::ORIGIN)
    }

    pub fn runs_scripts(self) -> bool {
        !self.has(Flags::SCRIPTS)
    }

    /// §7.4.2.4 "allowed by sandboxing to navigate" the outermost window. `is_active`: whether the person did something in the document just now.
    pub fn may_go_top(self, is_active: bool) -> bool {
        !self.has(Flags::TOP) || is_active && !self.has(Flags::TOP_BY_PERSON)
    }

    /// The same of any other window that is not in the document.
    pub fn may_go_outside(self) -> bool {
        !self.has(Flags::NAVIGATION)
    }
}

/// The words that both sandboxes allow, or none where neither is one.
pub fn both(around: Option<&str>, own: Option<&str>) -> Option<String> {
    let words = |of: &str| {
        let all = of.split_ascii_whitespace();
        all.map(str::to_ascii_lowercase).collect::<BTreeSet<_>>()
    };
    let allowed = match (around, own) {
        (None, None) => return None,
        (Some(one), None) | (None, Some(one)) => words(one),
        (Some(a), Some(b)) => words(a).intersection(&words(b)).cloned().collect(),
    };
    Some(Vec::from_iter(allowed).join(" "))
}

/// Whether these words of `sandbox` have this one.
pub fn allows(sandbox: &str, word: &str) -> bool {
    let mut words = sandbox.split_ascii_whitespace();
    words.any(|of| of.eq_ignore_ascii_case(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_takes_its_own_flag_away() {
        let of = |words| Flags::of(Some(words));
        assert!(Flags::of(None).may_go_outside() && Flags::of(None).runs_scripts());
        let all = of("");
        assert!(all.is_alone() && !all.runs_scripts() && !all.may_go_outside());
        assert!(!all.may_go_top(true));
        let person = of("ALLOW-top-navigation-by-user-activation allow-scripts");
        assert!(person.may_go_top(true) && !person.may_go_top(false) && person.runs_scripts());
        assert!(of("allow-top-navigation").may_go_top(false));
        assert!(!of("allow-top-navigation").with(person).may_go_top(false));
    }

    #[test]
    fn a_frame_may_do_what_every_sandbox_around_it_allows() {
        let of = |around: Option<&str>, own: Option<&str>| both(around, own);
        assert_eq!(of(None, None), None);
        assert_eq!(of(None, Some("")).as_deref(), Some(""));
        let words = "allow-scripts ALLOW-SAME-ORIGIN";
        let both = of(Some(words), None).expect("it is in one");
        assert_eq!(both, "allow-same-origin allow-scripts");
        assert_eq!(
            of(Some(words), Some("allow-scripts allow-forms")).as_deref(),
            Some("allow-scripts")
        );
    }
}
