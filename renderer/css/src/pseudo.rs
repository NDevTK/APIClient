//! The pseudo-classes and pseudo-elements that Chrome 159 parses, each a row: its name and what it may stand behind. Those with an
//! argument are `Simple`s of their own, but for the pseudo-elements'.

/// What a pseudo-element lets stand behind it, and what of that a pseudo-class is.
pub mod group {
    /// `:focus-within` and `:hover`.
    pub const WITHIN: u16 = 1 << 0;
    /// The rest of the user action pseudo-classes.
    pub const USER: u16 = 1 << 1;
    pub const ABLED: u16 = 1 << 2;
    pub const SCROLLBAR: u16 = 1 << 3;
    pub const CURRENT: u16 = 1 << 4;
    pub const WINDOW: u16 = 1 << 5;
    pub const ONLY: u16 = 1 << 6;
    pub const TARGET: u16 = 1 << 7;
    /// What an element is by itself, behind a pseudo-element that is one.
    pub const ELEMENT: u16 = 1 << 8;
    /// Of a pseudo-element: `::marker` may stand behind it.
    pub const MARKER: u16 = 1 << 9;
    /// Of a pseudo-element: `::scroll-marker` may.
    pub const SCROLL_MARKER: u16 = 1 << 10;
    /// Of a pseudo-element: those may that the box of any element has, and one that is `BOXED` says that it is such a one.
    pub const BOXED: u16 = 1 << 11;
}
use group::*;

macro_rules! rows {
    ($(#[$doc:meta])* $of:ident: $($id:ident $name:literal $groups:expr,)*) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        #[repr(u8)]
        pub enum $of { $($id,)* }
        impl $of {
            const ALL: &[($of, &str, u16)] = &[$(($of::$id, $name, $groups),)*];

            fn all_named(name: &str) -> impl Iterator<Item = $of> {
                Self::ALL.iter().filter(move |row| row.1 == name).map(|row| row.0)
            }

            pub fn name(self) -> &'static str {
                Self::ALL[self as usize].1
            }

            pub fn groups(self) -> u16 {
                Self::ALL[self as usize].2
            }
        }
    };
}

rows! {
    /// A pseudo-class without an argument.
    State:
    Active "active" USER | SCROLLBAR | ELEMENT,
    ActiveViewTransition "active-view-transition" ELEMENT,
    AnyLink "any-link" ELEMENT,
    Autofill "autofill" ELEMENT,
    Buffering "buffering" ELEMENT,
    Checked "checked" ELEMENT,
    CornerPresent "corner-present" SCROLLBAR,
    Current "current" CURRENT,
    Decrement "decrement" SCROLLBAR,
    Default "default" ELEMENT,
    Defined "defined" ELEMENT,
    Disabled "disabled" ABLED | SCROLLBAR | ELEMENT,
    DoubleButton "double-button" SCROLLBAR,
    Empty "empty" 0,
    Enabled "enabled" ABLED | SCROLLBAR | ELEMENT,
    End "end" SCROLLBAR,
    FirstChild "first-child" 0,
    FirstOfType "first-of-type" 0,
    Focus "focus" USER | ELEMENT,
    FocusVisible "focus-visible" USER | ELEMENT,
    FocusWithin "focus-within" WITHIN | ELEMENT,
    Fullscreen "fullscreen" ELEMENT,
    Future "future" ELEMENT,
    Horizontal "horizontal" SCROLLBAR,
    Hover "hover" WITHIN | SCROLLBAR | ELEMENT,
    InRange "in-range" ELEMENT,
    Increment "increment" SCROLLBAR,
    Indeterminate "indeterminate" ELEMENT,
    InterestSource "interest-source" ELEMENT,
    InterestTarget "interest-target" ELEMENT,
    Invalid "invalid" ELEMENT,
    LastChild "last-child" 0,
    LastOfType "last-of-type" 0,
    Link "link" ELEMENT,
    Modal "modal" ELEMENT,
    Muted "muted" ELEMENT,
    NoButton "no-button" SCROLLBAR,
    OnlyChild "only-child" ONLY,
    OnlyOfType "only-of-type" 0,
    Open "open" ELEMENT,
    Optional "optional" ELEMENT,
    OutOfRange "out-of-range" ELEMENT,
    Past "past" ELEMENT,
    Paused "paused" ELEMENT,
    PictureInPicture "picture-in-picture" ELEMENT,
    PlaceholderShown "placeholder-shown" ELEMENT,
    Playing "playing" ELEMENT,
    PopoverOpen "popover-open" ELEMENT,
    ReadOnly "read-only" ELEMENT,
    ReadWrite "read-write" ELEMENT,
    Required "required" ELEMENT,
    Root "root" 0,
    Scope "scope" 0,
    Seeking "seeking" ELEMENT,
    SingleButton "single-button" SCROLLBAR,
    Stalled "stalled" ELEMENT,
    Start "start" SCROLLBAR,
    Target "target" ELEMENT,
    TargetAfter "target-after" TARGET | ELEMENT,
    TargetBefore "target-before" TARGET | ELEMENT,
    TargetCurrent "target-current" TARGET | ELEMENT,
    UserInvalid "user-invalid" ELEMENT,
    UserValid "user-valid" ELEMENT,
    Valid "valid" ELEMENT,
    Vertical "vertical" SCROLLBAR,
    Visited "visited" ELEMENT,
    VolumeLocked "volume-locked" ELEMENT,
    WindowInactive "window-inactive" WINDOW | SCROLLBAR | ELEMENT,
    XrOverlay "xr-overlay" ELEMENT,
    WebkitAnyLink "-webkit-any-link" ELEMENT,
    WebkitAutofill "-webkit-autofill" ELEMENT,
    WebkitFullScreen "-webkit-full-screen" ELEMENT,
    DialogInTopLayer "-internal-dialog-in-top-layer" ELEMENT,
    PopoverInTopLayer "-internal-popover-in-top-layer" ELEMENT,
    ListBox "-internal-list-box" ELEMENT,
    AutofillPreviewed "-internal-autofill-previewed" ELEMENT,
    AutofillSelected "-internal-autofill-selected" ELEMENT,
    WebkitDrag "-webkit-drag" ELEMENT,
    WebkitFullPageMedia "-webkit-full-page-media" ELEMENT,
    WebkitFullScreenAncestor "-webkit-full-screen-ancestor" ELEMENT,
}

rows! {
    /// A pseudo-element. Its number stands beside its argument, which `Argument` says the form of.
    Element:
    After "after" MARKER | BOXED,
    Backdrop "backdrop" BOXED,
    // What an `img` that shows no image has in the place of one, and the sign beside its text. No text has their names either.
    AltText "" 0,
    Before "before" MARKER | BOXED,
    BrokenImage "" 0,
    Checkmark "checkmark" BOXED,
    Column "column" SCROLL_MARKER,
    Cue "cue" WITHIN | USER,
    CuePart "cue" 0,
    // The box around the fields of a date and the sign behind them.
    DateParts "" 0,
    // The summary that the browser has for a details element without one. No text has its name: `browser_sheet` puts it into its rules.
    DefaultSummary "" 0,
    DetailsContent "details-content" ELEMENT | BOXED,
    FileSelectorButton "file-selector-button" WITHIN | USER | BOXED,
    FirstLetter "first-letter" 0,
    FirstLine "first-line" 0,
    GrammarError "grammar-error" 0,
    Highlight "highlight" 0,
    Marker "marker" BOXED,
    // The label of an `optgroup`. No text has its name either.
    OptgroupLabel "" 0,
    Part "part" ELEMENT,
    PermissionIcon "permission-icon" ELEMENT | BOXED,
    Picker "picker" ELEMENT | BOXED,
    PickerIcon "picker-icon" BOXED,
    Placeholder "placeholder" BOXED,
    ScrollButton "scroll-button" WITHIN | USER | ABLED | BOXED,
    ScrollMarker "scroll-marker" WITHIN | USER | TARGET | BOXED,
    ScrollMarkerGroup "scroll-marker-group" WITHIN | BOXED,
    SearchText "search-text" CURRENT,
    Selection "selection" WINDOW,
    Slotted "slotted" 0,
    SpellingError "spelling-error" 0,
    TargetText "target-text" 0,
    ViewTransition "view-transition" BOXED,
    ViewTransitionGroup "view-transition-group" ONLY | BOXED,
    ViewTransitionGroupChildren "view-transition-group-children" ONLY | BOXED,
    ViewTransitionImagePair "view-transition-image-pair" ONLY | BOXED,
    ViewTransitionNew "view-transition-new" ONLY | BOXED,
    ViewTransitionOld "view-transition-old" ONLY | BOXED,
    WebkitResizer "-webkit-resizer" SCROLLBAR,
    WebkitScrollbar "-webkit-scrollbar" SCROLLBAR,
    WebkitScrollbarButton "-webkit-scrollbar-button" SCROLLBAR,
    WebkitScrollbarCorner "-webkit-scrollbar-corner" SCROLLBAR,
    WebkitScrollbarThumb "-webkit-scrollbar-thumb" SCROLLBAR,
    WebkitScrollbarTrack "-webkit-scrollbar-track" SCROLLBAR,
    WebkitScrollbarTrackPiece "-webkit-scrollbar-track-piece" SCROLLBAR,
    // Any other name that begins with `-webkit-`, its argument.
    Webkit "" WITHIN | USER,
}

/// What stands between a pseudo-element's parentheses.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Argument {
    None,
    /// A name of the author's.
    Name,
    /// Names, with space between them.
    Names,
    /// `<pt-name-and-class-selector>` (css-view-transitions-2 §4.1).
    Transition,
    /// `select`.
    Select,
    /// A side of a scroll container, or `*` for any.
    Side,
    /// A compound selector.
    Compound,
    /// A list of them.
    Compounds,
}

impl State {
    pub fn named(name: &str) -> Option<State> {
        State::all_named(name).next()
    }
}

impl Element {
    /// The pseudo-element of the name, the one with or the one without an argument.
    pub fn named(name: &str, function: bool) -> Option<Element> {
        // As in Chrome 159 these are other names of two that the standards have.
        match name {
            "-webkit-file-upload-button" if !function => return Some(Element::FileSelectorButton),
            "-webkit-input-placeholder" if !function => return Some(Element::Placeholder),
            _ => {}
        }
        let row = Element::all_named(name).find(|e| (e.argument() != Argument::None) == function);
        // Appendix B: any other name that begins so is a pseudo-element which matches nothing.
        let other = !function && name.starts_with("-webkit-");
        row.or(other.then_some(Element::Webkit))
    }

    /// With its argument, where that says which pseudo-element it is and not by which of its names it was written.
    pub fn with(self, argument: u32) -> (Element, u32) {
        let is_said = self == Element::Webkit || self.argument() != Argument::None;
        (self, if is_said { argument } else { 0 })
    }

    /// Whether it is a box that the browser has in a control or a part of a scroll bar, which have states of their own.
    pub fn has_states(self) -> bool {
        matches!(self, Element::Webkit | Element::FileSelectorButton)
            || self.groups() & SCROLLBAR != 0
    }

    pub fn argument(self) -> Argument {
        match self {
            Element::Highlight => Argument::Name,
            Element::Part => Argument::Names,
            Element::ViewTransitionGroup
            | Element::ViewTransitionGroupChildren
            | Element::ViewTransitionImagePair
            | Element::ViewTransitionNew
            | Element::ViewTransitionOld => Argument::Transition,
            Element::Picker => Argument::Select,
            Element::ScrollButton => Argument::Side,
            Element::CuePart => Argument::Compounds,
            Element::Slotted => Argument::Compound,
            _ => Argument::None,
        }
    }

    /// Whether `other` may stand behind it.
    pub fn holds(self, other: Element) -> bool {
        match self {
            Element::Slotted => other.groups() & BOXED != 0,
            _ if self.groups() & ELEMENT != 0 => {
                !matches!(other, Element::Part | Element::Slotted | Element::CuePart)
            }
            _ if self.groups() & MARKER != 0 => other == Element::Marker,
            _ => self.groups() & SCROLL_MARKER != 0 && other == Element::ScrollMarker,
        }
    }

    /// The Level 2 ones, which one colon may introduce.
    pub fn is_legacy(self) -> bool {
        matches!(
            self,
            Element::After | Element::Before | Element::FirstLetter | Element::FirstLine
        )
    }
}

/// The states of the parts of a control and of a scroll bar, a bit each: selectors-4 §3.6.2 "Pseudo-classing Pseudo-elements". The parser has those
/// from `HORIZONTAL` on behind a part of a bar alone.
pub mod state {
    use super::State;
    use crate::selector::Simple;

    pub const HOVER: u16 = 1;
    pub const ACTIVE: u16 = 1 << 1;
    pub const FOCUS: u16 = 1 << 2;
    pub const FOCUS_VISIBLE: u16 = 1 << 3;
    pub const HORIZONTAL: u16 = 1 << 4;
    pub const VERTICAL: u16 = 1 << 5;
    pub const DECREMENT: u16 = 1 << 6;
    pub const INCREMENT: u16 = 1 << 7;
    pub const START: u16 = 1 << 8;
    pub const END: u16 = 1 << 9;
    pub const SINGLE_BUTTON: u16 = 1 << 10;
    pub const ENABLED: u16 = 1 << 11;

    /// All that stand in a compound, or none where another thing does.
    pub(crate) fn all(parts: &[Simple]) -> Option<u16> {
        parts.iter().try_fold(0, |all, part| {
            let own = match part {
                Simple::State(State::Hover) => HOVER,
                Simple::State(State::Active) => ACTIVE,
                Simple::State(State::Focus) => FOCUS,
                Simple::State(State::FocusVisible) => FOCUS_VISIBLE,
                Simple::State(State::Horizontal) => HORIZONTAL,
                Simple::State(State::Vertical) => VERTICAL,
                Simple::State(State::Decrement) => DECREMENT,
                Simple::State(State::Increment) => INCREMENT,
                Simple::State(State::Start) => START,
                Simple::State(State::End) => END,
                Simple::State(State::SingleButton) => SINGLE_BUTTON,
                Simple::State(State::Enabled) => ENABLED,
                _ => return None,
            };
            Some(all | own)
        })
    }
}
