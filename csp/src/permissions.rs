//! Permissions Policy: which of the browser's features a document may use, by what its response says and by what the documents around it hand
//! down. The renderer answers scripts by it, and the zone keeps its own of each document, whichever renderer has that.
//!
//! Residual. Not covered: `document.domain`, by which two origins are one to §4.7, the reports of §8, and what each feature does where it is
//! off, but for "fullscreen". The next diffs build: each with its feature. Absence shows as: a feature that works in a frame without `allow`.

use crate::source::{matches, sources};
use crate::structured::{self, Item, Member};
use url::Url;

/// §4.8 "Default Allowlists": which documents a feature is for where nobody said anything.
#[derive(Clone, Copy, PartialEq, Eq)]
enum For {
    Own,
    All,
    /// None, as Chrome has it for one that a site has to ask for.
    None,
}

/// §4.1 "Policy-controlled Features": those that Chrome 159 names, in its order for a page without a header.
const FEATURES: [(&str, For); 78] = [
    ("geolocation", For::Own),
    ("ch-ua-full-version-list", For::Own),
    ("cross-origin-isolated", For::Own),
    ("screen-wake-lock", For::Own),
    ("on-device-speech-recognition", For::Own),
    ("translator", For::Own),
    ("publickey-credentials-get", For::Own),
    ("ch-ua-arch", For::Own),
    ("compute-pressure", For::Own),
    ("focus-without-user-activation", For::All),
    ("ch-prefers-reduced-transparency", For::Own),
    ("deferred-fetch", For::Own),
    ("web-app-installation", For::Own),
    ("usb", For::Own),
    ("ch-save-data", For::All),
    ("publickey-credentials-create", For::Own),
    ("deferred-fetch-minimal", For::All),
    ("ch-downlink", For::Own),
    ("ch-ua-form-factors", For::Own),
    ("otp-credentials", For::Own),
    ("payment", For::Own),
    ("ch-ua", For::All),
    ("ch-ua-model", For::Own),
    ("ch-ect", For::Own),
    ("autoplay", For::Own),
    ("camera", For::Own),
    ("language-detector", For::Own),
    ("private-state-token-issuance", For::All),
    ("digital-credentials-get", For::Own),
    ("accelerometer", For::Own),
    ("ch-ua-platform-version", For::Own),
    ("idle-detection", For::Own),
    ("language-model", For::Own),
    ("speaker-selection", For::Own),
    ("ch-viewport-height", For::Own),
    ("captured-surface-control", For::Own),
    ("local-fonts", For::Own),
    ("ch-ua-platform", For::All),
    ("midi", For::Own),
    ("ch-ua-full-version", For::Own),
    ("xr-spatial-tracking", For::Own),
    ("clipboard-read", For::Own),
    ("gamepad", For::All),
    ("display-capture", For::Own),
    ("keyboard-map", For::Own),
    ("aria-notify", For::All),
    ("local-network", For::Own),
    ("ch-ua-high-entropy-values", For::All),
    ("ch-width", For::Own),
    ("ch-prefers-reduced-motion", For::Own),
    ("encrypted-media", For::Own),
    ("local-network-access", For::Own),
    ("gyroscope", For::Own),
    ("serial", For::Own),
    ("ch-rtt", For::Own),
    ("ch-ua-mobile", For::All),
    ("window-management", For::Own),
    ("unload", For::None),
    ("ch-dpr", For::Own),
    ("ch-prefers-color-scheme", For::Own),
    ("ch-ua-wow64", For::Own),
    ("fullscreen", For::Own),
    ("identity-credentials-get", For::Own),
    ("private-state-token-redemption", For::All),
    ("hid", For::Own),
    ("summarizer", For::Own),
    ("ch-ua-bitness", For::Own),
    ("digital-credentials-create", For::Own),
    ("storage-access", For::All),
    ("sync-xhr", For::All),
    ("ch-device-memory", For::Own),
    ("ch-viewport-width", For::Own),
    ("picture-in-picture", For::All),
    ("loopback-network", For::Own),
    ("magnetometer", For::Own),
    ("clipboard-write", For::Own),
    ("media-playback-while-not-visible", For::All),
    ("microphone", For::Own),
];

/// One of them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Feature(usize);

impl Feature {
    pub fn named(name: &str) -> Option<Feature> {
        FEATURES.iter().position(|of| of.0 == name).map(Feature)
    }

    pub fn all() -> impl Iterator<Item = Feature> {
        (0..FEATURES.len()).map(Feature)
    }

    pub fn name(self) -> &'static str {
        FEATURES[self.0].0
    }

    fn is_for(self) -> For {
        FEATURES[self.0].1
    }
}

/// §4.3 "Inherited policies": those that are "Disabled" for a document, a bit each, of which one that is in no other has none.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Inherited(u128);

impl Inherited {
    fn has(self, feature: Feature) -> bool {
        self.0 >> feature.0 & 1 == 0
    }

    /// As the numbers that `of_parts` reads.
    pub fn parts(self) -> [u32; 4] {
        [0, 32, 64, 96].map(|at| (self.0 >> at) as u32)
    }

    pub fn of_parts(parts: [u32; 4]) -> Inherited {
        let parts = parts.into_iter().rev();
        Inherited(parts.fold(0, |all, part| all << 32 | u128::from(part)))
    }
}

/// An origin as a policy compares it: the address of one that has a serialization, or none for an opaque one, which is no other's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum To<'a> {
    /// That of the document that the policy is of.
    Own,
    Of(&'a Url),
    Opaque,
}

/// §4.7 "Allowlists".
#[derive(Clone, PartialEq, Eq, Default, Debug)]
struct Allowlist {
    is_all: bool,
    has_own: bool,
    /// It names the origin that `src` leads to: its address, or none for an opaque one, which then stands for whatever opaque one is there, as
    /// in Chrome 159.
    src: Option<Option<Url>>,
    /// "Expressions", as they are written.
    others: Vec<String>,
}

impl Allowlist {
    /// `own`: the origin of the document that it is of.
    fn matches(&self, to: To<'_>, own: Option<&Url>) -> bool {
        let is_same = |of: &Url, to: &Url| of.origin().is_same(&to.origin());
        let to = match to {
            _ if self.is_all => return true,
            To::Own if self.has_own => return true,
            To::Own => own,
            To::Of(to) => Some(to),
            To::Opaque => None,
        };
        let Some(to) = to else {
            return self.src == Some(None);
        };
        self.has_own && own.is_some_and(|own| is_same(own, to))
            || matches!(&self.src, Some(Some(src)) if is_same(src, to))
            || matches(&sources(&self.others), to, None, 0)
    }
}

/// What the attributes of an iframe say: §9.4 "Process permissions policy attributes".
#[derive(Clone, Copy, Debug)]
pub struct Attributes<'a> {
    pub allow: &'a str,
    pub allows_full_screen: bool,
    /// Its "declared origin": the address of that, or none for an opaque one.
    pub declared: Option<&'a Url>,
}

/// §4.2 "Policies": that of a document.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct Policy {
    inherited: Inherited,
    declared: Vec<(usize, Allowlist)>,
    /// The origin of the document, or none for an opaque one.
    own: Option<Url>,
}

impl Policy {
    /// §9.6 "Create a Permissions Policy for a navigable from response": of a document at this origin with this header, whose values are one text.
    pub fn new(inherited: Inherited, own: Option<Url>, header: &str) -> Policy {
        let stated = structured::dictionary(header).unwrap_or_default();
        let one = |(name, member): (String, Member)| {
            let feature = Feature::named(&name)?;
            let is = |item: &Item, word: &str| matches!(item, Item::Token(of) if of == word);
            // §5.2 and Chrome 159 have an address alone stand for a list of it, which §9.2 does not.
            let items = match member {
                Member::Item(item) => vec![item],
                Member::List(items) => items,
            };
            let others = items.iter().filter_map(|item| match item {
                Item::Text(of) if !sources(std::slice::from_ref(of)).is_empty() => Some(of.clone()),
                _ => None,
            });
            let list = Allowlist {
                is_all: items.iter().any(|item| is(item, "*")),
                has_own: items.iter().any(|item| is(item, "self")),
                src: None,
                others: others.collect(),
            };
            Some((feature.0, list))
        };
        Policy {
            inherited,
            declared: stated.into_iter().filter_map(one).collect(),
            own,
        }
    }

    /// §9.8 "Get feature value for origin".
    fn gives(&self, feature: Feature, to: To<'_>) -> bool {
        let stated = self.declared.iter().find(|(of, _)| *of == feature.0);
        self.inherited.has(feature)
            && stated.is_none_or(|(_, list)| list.matches(to, self.own.as_ref()))
    }

    /// What the documents around it withhold.
    pub fn withheld(&self) -> Inherited {
        self.inherited
    }

    fn is_own(&self, to: To<'_>) -> bool {
        match (to, &self.own) {
            (To::Own, _) => true,
            (To::Of(to), Some(own)) => own.origin().is_same(&to.origin()),
            _ => false,
        }
    }

    /// §9.9 "Check permissions policy".
    pub fn allows(&self, feature: Feature, to: To<'_>) -> bool {
        let is_stated = self.declared.iter().any(|(of, _)| *of == feature.0);
        let is_for = is_stated
            || match feature.is_for() {
                For::All => true,
                For::Own => self.is_own(to),
                For::None => false,
            };
        is_for && self.gives(feature, to)
    }

    /// Whether the document itself may use the feature of this name.
    pub fn has(&self, name: &str) -> bool {
        let feature = Feature::named(name).expect("a feature of the table");
        self.allows(feature, To::Own)
    }

    /// §9.5 "Create a Permissions Policy for a navigable": what a document of the origin `to` has in an iframe of this one.
    pub fn hands_down(&self, of: &Attributes<'_>, to: To<'_>) -> Inherited {
        let container = self.container(of);
        let gives = |feature: Feature| {
            let stated = container.iter().find(|(of, _)| *of == feature.0);
            self.gives(feature, To::Own)
                && self.gives(feature, to)
                && match (stated, feature.is_for()) {
                    (Some((_, list)), _) => list.matches(to, self.own.as_ref()),
                    (None, For::All) => true,
                    (None, For::Own) => self.is_own(to),
                    (None, For::None) => false,
                }
        };
        let withheld = Feature::all().filter(|feature| !gives(*feature));
        Inherited(withheld.fold(0, |all, feature| all | 1 << feature.0))
    }

    /// §9.3 "Parse policy directive", and `allowfullscreen`.
    fn container(&self, of: &Attributes<'_>) -> Vec<(usize, Allowlist)> {
        let mut all: Vec<(usize, Allowlist)> = Vec::new();
        for said in of.allow.split(';') {
            let mut words = said.split_ascii_whitespace();
            let Some(feature) = words.next().and_then(Feature::named) else {
                continue;
            };
            if all.iter().any(|(of, _)| *of == feature.0) {
                continue;
            }
            let words: Vec<&str> = words.collect();
            let has = |word: &str| words.iter().any(|of| of.eq_ignore_ascii_case(word));
            let origin = |word: &&str| {
                let url = Url::parse(word, None)?;
                let has_name = !url.username().is_empty() || !url.password().is_empty();
                let origin = url.origin().to_string();
                let is_one = url.scheme() != "blob" && !has_name && origin != "null";
                is_one.then_some(origin)
            };
            let list = Allowlist {
                is_all: has("*"),
                has_own: has("'self'"),
                src: (words.is_empty() || has("'src'")).then(|| of.declared.cloned()),
                others: words.iter().filter_map(origin).collect(),
            };
            all.push((feature.0, list));
        }
        let full = Feature::named("fullscreen")
            .expect("a feature of the table")
            .0;
        if of.allows_full_screen && !all.iter().any(|(of, _)| *of == full) {
            let list = Allowlist {
                is_all: true,
                ..Allowlist::default()
            };
            all.push((full, list));
        }
        all
    }

    /// §7.1.2 "Frame policies": the "observable policy" of an iframe of this document.
    pub fn observed(&self, of: &Attributes<'_>) -> Policy {
        let to = match of.declared {
            Some(url) => To::Of(url),
            None => To::Opaque,
        };
        Policy {
            inherited: self.hands_down(of, to),
            declared: Vec::new(),
            own: of.declared.cloned(),
        }
    }

    /// `getAllowlistForFeature`: the origins as they are written, the document's own first.
    pub fn allowlist(&self, feature: Feature) -> Vec<String> {
        let own = || self.own.iter().map(|own| own.origin().to_string());
        if !self.inherited.has(feature) {
            return Vec::new();
        }
        let stated = self.declared.iter().find(|(of, _)| *of == feature.0);
        match (stated, feature.is_for()) {
            (Some((_, list)), _) if list.is_all => vec!["*".to_owned()],
            (Some((_, list)), _) => {
                let own = own().filter(|_| list.has_own);
                own.chain(list.others.iter().cloned()).collect()
            }
            (None, For::All) => vec!["*".to_owned()],
            (None, For::Own) => own().collect(),
            (None, For::None) => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(of: &str) -> Url {
        Url::parse(of, None).expect("an address")
    }

    /// The zone's part: a page of another origin in a frame, as a video site embeds its player.
    #[test]
    fn a_frame_has_what_each_document_around_it_hands_down() {
        let (top, player) = (url("https://top.test/"), url("https://player.test/embed"));
        let hands = |header: &str, allow: &str, allows_full_screen, declared| {
            let page = Policy::new(Inherited::default(), Some(top.clone()), header);
            let of = Attributes {
                allow,
                allows_full_screen,
                declared,
            };
            let has = |to| Policy::new(page.hands_down(&of, to), None, "").has("fullscreen");
            [has(To::Of(&player)), has(To::Opaque)]
        };
        let there = Some(&player);
        assert_eq!(hands("", "", false, there), [false, false]);
        assert_eq!(
            hands("", "autoplay; fullscreen", false, there),
            [true, false]
        );
        assert_eq!(hands("", "fullscreen", false, None), [false, true]);
        assert_eq!(hands("", "", true, there), [true, true]);
        assert_eq!(hands("", "fullscreen 'none'", true, there), [false, false]);
        let elsewhere = url("https://other.test/");
        assert_eq!(
            hands("", "fullscreen", false, Some(&elsewhere)),
            [false, false]
        );
        assert_eq!(
            hands("fullscreen=self", "fullscreen *", true, there),
            [false, false]
        );
        let named = "fullscreen=(self \"https://player.test\")";
        assert_eq!(hands(named, "fullscreen", false, there), [true, false]);
    }

    #[test]
    fn what_is_handed_down_goes_as_numbers() {
        let page = Policy::new(
            Inherited::default(),
            Some(url("https://top.test/")),
            "unload=*",
        );
        let of = Attributes {
            allow: "fullscreen",
            allows_full_screen: false,
            declared: None,
        };
        let given = page.hands_down(&of, To::Opaque);
        assert_eq!(Inherited::of_parts(given.parts()), given);
        let has = |name| given.has(Feature::named(name).expect("one of the table"));
        assert!(!has("microphone") && has("media-playback-while-not-visible") && has("fullscreen"));
    }
}
