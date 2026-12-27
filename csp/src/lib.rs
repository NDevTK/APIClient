//! Content Security Policy Level 3 §2 Framework: a policy as it is stated, and the questions of §4 Integrations, each of one policy. Who asks
//! keeps the list, reports what is violated, and blocks where the policy is enforced.

mod framing;
pub mod sandbox;
mod source;

pub use framing::{Framing, Stated, Violated};
pub use source::{Algorithm, Keyword, Source};
use source::{matches, sources};
use url::Url;

/// §2.2 "Policies".
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Policy {
    directives: Vec<Directive>,
}

/// §2.3 "Directives".
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Directive {
    /// In small letters.
    pub name: String,
    pub value: Vec<String>,
    /// The value as §2.3.1 "Source Lists" has it, without the words that say nothing there.
    pub sources: Vec<Source>,
}

/// §4.2.3 "Should element's inline type behavior be blocked by Content Security Policy?": which kind it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Inline {
    Script,
    ScriptAttribute,
    /// A `javascript:` address.
    Navigation,
    Style,
    StyleAttribute,
}

impl Inline {
    /// §6.8.2 "Get the effective directive for inline checks".
    pub fn directive(self) -> &'static str {
        match self {
            Inline::Script | Inline::Navigation => "script-src-elem",
            Inline::ScriptAttribute => "script-src-attr",
            Inline::Style => "style-src-elem",
            Inline::StyleAttribute => "style-src-attr",
        }
    }

    fn is_script(self) -> bool {
        !matches!(self, Inline::Style | Inline::StyleAttribute)
    }
}

/// A request that a document or a worker makes, as §6.7.1 "Script directive checks" and §6.7.2 "URL Matching" look at it.
#[derive(Clone, Copy, Debug)]
pub struct Load<'a> {
    /// §6.8.1 "Get the effective directive for request".
    pub directive: &'static str,
    /// Its current address.
    pub url: &'a Url,
    /// How many redirects led there.
    pub redirects: u32,
    /// The nonce of the element behind it, or an empty text, and its integrity metadata.
    pub nonce: &'a str,
    pub integrity: &'a str,
    /// Whether the parser made the element of a script.
    pub is_parsers: bool,
}

/// As Chrome says it: its name and its words with a space between.
impl std::fmt::Display for Directive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)?;
        self.value.iter().try_for_each(|word| write!(f, " {word}"))
    }
}

/// Whether the address of a load decides, by this directive.
enum Judges<'a> {
    Allows,
    Blocks,
    Address(&'a Directive),
}

/// The words of a directive and the self-origin of its policy, which judge the addresses behind a redirect.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Guard {
    sources: Vec<Source>,
    own: Option<Url>,
}

impl Guard {
    /// `words`: the directive's value, with spaces between. `own`: the origin, serialized.
    pub fn new(words: &str, own: &str) -> Guard {
        let words: Vec<String> = words.split_ascii_whitespace().map(str::to_owned).collect();
        Guard {
            sources: sources(&words),
            own: Url::parse(own, None),
        }
    }

    /// How many source expressions it has, each of which a check looks at.
    pub fn count(&self) -> usize {
        self.sources.len()
    }

    /// Whether an address that so many redirects led to matches.
    pub fn allows(&self, url: &Url, redirects: u32) -> bool {
        matches(&self.sources, url, self.own.as_ref(), redirects)
    }
}

/// What the directive `trusted-types` allows: Trusted Types §4.2 "Integration with Content Security Policy".
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TypeNames<'a> {
    pub names: Vec<&'a str>,
    pub any: bool,
    pub duplicates: bool,
}

fn is_space(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\x0C' | '\r' | ' ')
}

/// The texts of the policies in the value of one header, which commas part.
pub fn split(header: &str) -> impl Iterator<Item = &str> {
    header.split(',').map(|text| text.trim_matches(is_space))
}

impl Policy {
    /// §2.2.1 "Parse a serialized CSP", or none where it has no directive.
    pub fn parse(text: &str) -> Option<Policy> {
        let mut directives: Vec<Directive> = Vec::new();
        for token in text.split(';').filter(|token| token.is_ascii()) {
            // Chrome 159 passes over a directive whose value has another character than its grammar does.
            if token.contains(|c: char| c.is_ascii_control() && !is_space(c)) {
                continue;
            }
            let mut words = token.split(is_space).filter(|word| !word.is_empty());
            let Some(name) = words.next().map(str::to_ascii_lowercase) else {
                continue;
            };
            if directives.iter().any(|of| of.name == name) {
                continue;
            }
            let value: Vec<String> = words.map(str::to_owned).collect();
            directives.push(Directive {
                sources: sources(&value),
                name,
                value,
            });
        }
        (!directives.is_empty()).then_some(Policy { directives })
    }

    /// One that a `meta` element states: §3.3 "The <meta> element" has directives that do not count there.
    pub fn of_meta(text: &str) -> Option<Policy> {
        let mut policy = Policy::parse(text)?;
        let is_none = |name: &str| matches!(name, "report-uri" | "frame-ancestors" | "sandbox");
        policy.directives.retain(|of| !is_none(&of.name));
        (!policy.directives.is_empty()).then_some(policy)
    }

    pub fn directive(&self, name: &str) -> Option<&Directive> {
        self.directives.iter().find(|of| of.name == name)
    }

    /// §6.8.4 "Should fetch directive execute": the one that decides where this is the effective directive.
    pub fn governs(&self, effective: &str) -> Option<&Directive> {
        let list = fallbacks(effective);
        list.iter().find_map(|name| self.directive(name))
    }

    /// Whether it says something that no part of the renderer applies: `sandbox`.
    pub fn is_ahead(&self) -> bool {
        self.directive("sandbox").is_some()
    }

    /// §6.7.2.1 "Does request violate policy?", or the response to it where `load` has its address. `own`: the address of the policy's
    /// self-origin, or none for an opaque one.
    pub fn blocks_load(&self, load: &Load<'_>, own: Option<&Url>) -> bool {
        match self.judges(load) {
            Judges::Allows => false,
            Judges::Blocks => true,
            Judges::Address(of) => !matches(&of.sources, load.url, own, load.redirects),
        }
    }

    /// What of it still judges the addresses that redirects lead the load to.
    pub fn guard(&self, load: &Load<'_>) -> Option<&Directive> {
        match self.judges(load) {
            Judges::Address(of) => Some(of),
            Judges::Allows | Judges::Blocks => None,
        }
    }

    fn judges(&self, load: &Load<'_>) -> Judges<'_> {
        let Some(directive) = self.governs(load.directive) else {
            return Judges::Allows;
        };
        let list = &directive.sources[..];
        // §6.7.1.1 "Script directives pre-request check". A worker has it where it is `script-src` that stands for `worker-src`.
        let is_script = match load.directive {
            "script-src-elem" => true,
            "worker-src" => directive.name == "script-src",
            _ => false,
        };
        let has_nonce = has_nonce(list, load.nonce);
        if (is_script || load.directive == "style-src-elem") && has_nonce
            || is_script && has_integrity(list, load.integrity)
        {
            return Judges::Allows;
        }
        match is_script && has(list, Keyword::StrictDynamic) {
            true if load.is_parsers => Judges::Blocks,
            true => Judges::Allows,
            false => Judges::Address(directive),
        }
    }

    /// §6.1.10.3 "script-src Inline Check" and those like it. `nonce`: that of an element that is nonceable, §6.7.3.1. `digest`: the hash of
    /// the source in base64.
    pub fn blocks_inline(
        &self,
        kind: Inline,
        nonce: Option<&str>,
        is_parsers: bool,
        digest: &mut dyn FnMut(Algorithm) -> String,
    ) -> bool {
        let Some(directive) = self.governs(kind.directive()) else {
            return false;
        };
        let list = &directive.sources[..];
        if allows_all(list, kind) {
            return false;
        }
        let is_element = matches!(kind, Inline::Script | Inline::Style);
        if is_element && nonce.is_some_and(|nonce| has_nonce(list, nonce)) {
            return false;
        }
        if !is_element && !has(list, Keyword::UnsafeHashes) {
            return true;
        }
        if kind == Inline::Script && !is_parsers && has(list, Keyword::StrictDynamic) {
            return false;
        }
        let mut is_it = |source: &Source| match source {
            Source::Hash(algorithm, expected) => digest(*algorithm) == *expected,
            _ => false,
        };
        !list.iter().any(&mut is_it)
    }

    /// §4.4.1 "EnsureCSPDoesNotBlockStringCompilation". `has_types`: whether the realm requires trusted types for scripts.
    pub fn blocks_eval(&self, has_types: bool) -> bool {
        self.governs("script-src").is_some_and(|of| {
            let is_typed = has_types && has(&of.sources, Keyword::TrustedTypesEval);
            !is_typed && !has(&of.sources, Keyword::UnsafeEval)
        })
    }

    /// §4.5.1 "EnsureCSPDoesNotBlockWasmByteCompilation".
    pub fn blocks_wasm(&self) -> bool {
        self.governs("script-src").is_some_and(|of| {
            !has(&of.sources, Keyword::UnsafeEval) && !has(&of.sources, Keyword::WasmUnsafeEval)
        })
    }

    /// §6.3.1.1 "Is base allowed for document?" and §6.4.1.1 "form-action Pre-Navigation Check": whether this directive, `base-uri` or
    /// `form-action`, does not match the address.
    pub fn blocks_address(&self, name: &str, url: &Url, own: Option<&Url>, redirects: u32) -> bool {
        self.directive(name)
            .is_some_and(|of| !matches(&of.sources, url, own, redirects))
    }

    /// §6.4.2.1 "frame-ancestors Navigation Response Check", of the origins of the documents around it, an opaque one being none.
    pub fn blocks_ancestors(&self, around: &[Option<Url>], own: Option<&Url>) -> bool {
        self.directive("frame-ancestors").is_some_and(|of| {
            let is_allowed = |url: &Url| matches(&of.sources, url, own, 0);
            !around
                .iter()
                .all(|url| url.as_ref().is_some_and(is_allowed))
        })
    }

    /// §6.3.3 `sandbox`: the words that it allows.
    pub fn sandbox(&self) -> Option<String> {
        self.directive("sandbox").map(|of| of.value.join(" "))
    }

    /// Whether a violation of this effective directive says what stood there: 'report-sample'.
    pub fn samples(&self, effective: &str) -> bool {
        self.governs(effective)
            .is_some_and(|of| has(&of.sources, Keyword::ReportSample))
    }

    /// Trusted Types §4.2.1 "require-trusted-types-for directive", whose one group is of scripts.
    pub fn requires_types(&self) -> bool {
        self.directive("require-trusted-types-for")
            .is_some_and(|of| of.value.iter().any(|word| word == "'script'"))
    }

    /// Trusted Types §4.2.2 "trusted-types directive".
    pub fn type_names(&self) -> Option<TypeNames<'_>> {
        let of = self.directive("trusted-types")?;
        let has = |word: &str| of.value.iter().any(|of| of.eq_ignore_ascii_case(word));
        let is_name = |word: &&str| {
            let is_one = |c: char| c.is_ascii_alphanumeric() || "-#=_/@.%".contains(c);
            word.chars().all(is_one)
        };
        let names = of.value.iter().map(|word| &word[..]);
        Some(TypeNames {
            names: names.filter(is_name).collect(),
            any: has("*"),
            duplicates: has("'allow-duplicates'"),
        })
    }
}

/// §6.8.3 "Get fetch directive fallback list".
fn fallbacks(effective: &str) -> &'static [&'static str] {
    match effective {
        "script-src" => &["script-src", "default-src"],
        "script-src-elem" => &["script-src-elem", "script-src", "default-src"],
        "script-src-attr" => &["script-src-attr", "script-src", "default-src"],
        "style-src-elem" => &["style-src-elem", "style-src", "default-src"],
        "style-src-attr" => &["style-src-attr", "style-src", "default-src"],
        "worker-src" => &["worker-src", "child-src", "script-src", "default-src"],
        "connect-src" => &["connect-src", "default-src"],
        "manifest-src" => &["manifest-src", "default-src"],
        "object-src" => &["object-src", "default-src"],
        "frame-src" => &["frame-src", "child-src", "default-src"],
        "media-src" => &["media-src", "default-src"],
        "font-src" => &["font-src", "default-src"],
        "img-src" => &["img-src", "default-src"],
        "default-src" => &["default-src"],
        _ => &[],
    }
}

fn has(list: &[Source], keyword: Keyword) -> bool {
    list.contains(&Source::Keyword(keyword))
}

/// §6.7.2.3 "Does nonce match source list?".
fn has_nonce(list: &[Source], nonce: &str) -> bool {
    // Chrome 159 looks at no space around the attribute's value.
    let nonce = nonce.trim_matches(is_space);
    let is_it = |source: &Source| matches!(source, Source::Nonce(of) if of == nonce);
    !nonce.is_empty() && list.iter().any(is_it)
}

/// §6.7.2.4 "Does integrity metadata match source list?".
fn has_integrity(list: &[Source], integrity: &str) -> bool {
    let stated = integrity.split_ascii_whitespace();
    let stated: Vec<Source> = stated.filter_map(source::integrity).collect();
    !stated.is_empty() && stated.iter().all(|of| list.contains(of))
}

/// §6.7.3.2 "Does a source list allow all inline behavior for type?".
fn allows_all(list: &[Source], kind: Inline) -> bool {
    let narrows = |source: &Source| match source {
        Source::Nonce(_) | Source::Hash(..) => true,
        Source::Keyword(Keyword::StrictDynamic) => kind.is_script(),
        _ => false,
    };
    has(list, Keyword::UnsafeInline) && !list.iter().any(narrows)
}

#[cfg(test)]
mod tests;
