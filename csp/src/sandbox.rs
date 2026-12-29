//! HTML §7.1.5 Sandboxing: the "sandboxing flag set" of a document, by the words of all sandboxes around it. The renderer keeps the document
//! from what they forbid, and the zone judges by the same rule what leaves the renderer.
//!
//! Residual. Not covered: a window with the sandbox of a page that opens it, so a document in one without `allow-popups-to-escape-sandbox` opens
//! none. The next diff builds: the flags of such a window, which a tab's documents have then. Absence shows as: a pop-up of a sandboxed page that
//! does not come.
//!
//! Residual. Not covered: the flags of pointer lock, of the Presentation API, of storage access and of custom protocols, since none of these is
//! built. The next diff builds: each with the first of them, asked where the request comes in. Absence shows as: a word of `sandbox` in
//! `renderer/web/src/tokens.rs` that `Flags::of` does not know.

use crate::Policy;

/// The flags that are set. None is of a document in no sandbox.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct Flags(u32);

impl From<Flags> for u32 {
    fn from(of: Flags) -> u32 {
        of.0
    }
}

impl Flags {
    pub const NONE: Flags = Flags(0);
    /// The "sandboxed navigation browsing context flag", which no word takes away.
    const NAVIGATION: u32 = 1;
    /// The "sandboxed top-level navigation" flags: without and with an activation by the person.
    const TOP: u32 = 1 << 1;
    const TOP_BY_PERSON: u32 = 1 << 2;
    const ORIGIN: u32 = 1 << 3;
    const SCRIPTS: u32 = 1 << 4;
    const FORMS: u32 = 1 << 5;
    /// The "sandboxed auxiliary navigation browsing context flag", and the "sandbox propagates to auxiliary browsing contexts flag".
    const POPUPS: u32 = 1 << 6;
    const PROPAGATES: u32 = 1 << 9;
    const MODALS: u32 = 1 << 7;
    const DOWNLOADS: u32 = 1 << 8;
    const ORIENTATION: u32 = 1 << 10;

    /// "Parse a sandboxing directive": those that these words leave set, or none where there is no sandbox.
    pub fn of(words: Option<&str>) -> Flags {
        let Some(words) = words else {
            return Flags::NONE;
        };
        let kept = [
            ("allow-top-navigation", Flags::TOP),
            (
                "allow-top-navigation-by-user-activation",
                Flags::TOP_BY_PERSON,
            ),
            ("allow-same-origin", Flags::ORIGIN),
            ("allow-scripts", Flags::SCRIPTS),
            ("allow-forms", Flags::FORMS),
            ("allow-popups", Flags::POPUPS),
            ("allow-popups-to-escape-sandbox", Flags::PROPAGATES),
            ("allow-modals", Flags::MODALS),
            ("allow-downloads", Flags::DOWNLOADS),
            ("allow-orientation-lock", Flags::ORIENTATION),
        ];
        let kept = kept.into_iter().filter(|(word, _)| !allows(words, word));
        let kept = kept.map(|(_, flag)| flag);
        Flags(kept.fold(Flags::NAVIGATION, |all, flag| all | flag))
    }

    /// "CSP-derived sandboxing flags" of the headers whose policies are enforced. Chrome 159 differs from the standard, which has the last
    /// `sandbox` decide: what one of them forbids is forbidden.
    pub fn stated<'a>(enforced: impl Iterator<Item = &'a str>) -> Flags {
        let policies = enforced.flat_map(crate::split);
        let words = policies.filter_map(|text| Policy::parse(text)?.sandbox());
        words.fold(Flags::NONE, |all, of| all.with(Flags::of(Some(&of))))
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

    /// Whether a document does by itself what a script could have it do, as an autofocus or a refresh: the "sandboxed automatic features browsing
    /// context flag" goes with the one of scripts.
    pub fn acts_alone(self) -> bool {
        self.runs_scripts()
    }

    /// §7.4.2.4 "allowed by sandboxing to navigate" the outermost window. `is_active`: whether the person did something in the document just now.
    pub fn may_go_top(self, is_active: bool) -> bool {
        !self.has(Flags::TOP) || is_active && !self.has(Flags::TOP_BY_PERSON)
    }

    /// Whether it may open a window that is in no sandbox by that.
    pub fn may_open_free(self) -> bool {
        !self.has(Flags::POPUPS | Flags::PROPAGATES)
    }

    /// Whether it may have the window of another tab go somewhere. `is_its`: whether it opened that.
    pub fn may_go_beside(self, is_its: bool) -> bool {
        !self.has(Flags::PROPAGATES) || is_its && !self.has(Flags::POPUPS)
    }

    /// The same of any other window that is not in the document.
    pub fn may_go_outside(self) -> bool {
        !self.has(Flags::NAVIGATION)
    }

    pub fn may_submit(self) -> bool {
        !self.has(Flags::FORMS)
    }

    /// Whether it may open a window.
    pub fn may_open(self) -> bool {
        !self.has(Flags::POPUPS)
    }

    /// Whether its `alert()` is shown, and whether the person is asked as it is left.
    pub fn may_show_dialogs(self) -> bool {
        !self.has(Flags::MODALS)
    }

    pub fn may_download(self) -> bool {
        !self.has(Flags::DOWNLOADS)
    }

    pub fn may_lock_orientation(self) -> bool {
        !self.has(Flags::ORIENTATION)
    }
}

/// Whether these words of `sandbox` have this one.
fn allows(sandbox: &str, word: &str) -> bool {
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
        assert!(!all.may_submit() && !all.may_open() && !all.may_show_dialogs());
        assert!(of("allow-forms").may_submit() && of("allow-popups").may_open());
        assert!(of("allow-modals").may_show_dialogs() && of("allow-downloads").may_download());
        assert!(of("allow-orientation-lock").may_lock_orientation() && !all.may_lock_orientation());
        let opens = of("allow-popups");
        assert!(!opens.may_open_free() && opens.may_go_beside(true) && !opens.may_go_beside(false));
        assert!(of("allow-popups allow-popups-to-escape-sandbox").may_open_free());
    }

    /// Two policies, of one header or of two: as Chrome 159, which holds a page to both.
    #[test]
    fn each_policy_forbids_for_itself() {
        let of = |headers: &[&str]| Flags::stated(headers.iter().copied());
        assert_eq!(of(&["img-src *", ""]), Flags::NONE);
        let both = of(&[
            "img-src *, sandbox allow-scripts allow-forms; img-src *",
            "sandbox allow-scripts allow-modals",
        ]);
        assert!(both.runs_scripts() && both.is_alone());
        assert!(!both.may_submit() && !both.may_show_dialogs());
        assert_eq!(both, of(&["sandbox allow-scripts"]));
    }
}
