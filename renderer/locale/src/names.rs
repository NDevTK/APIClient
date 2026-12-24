//! What a locale calls languages, regions, scripts, calendars, currencies and the parts of a date, and how ICU's LocaleDisplayNames puts
//! the names of a tag's parts together.

use crate::data::{ALL, Locale};
use crate::resolve::list;
use crate::tag::Language;

/// Whose names, and in which form.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Names {
    pub locale: Locale,
    /// The shorter ones, where there are any.
    pub is_short: bool,
}

/// The parts of a date with the names that the table has for them.
pub const FIELDS: [(&str, &str); 12] = [
    ("era", "era"),
    ("year", "year"),
    ("quarter", "quarter"),
    ("month", "month"),
    ("weekOfYear", "week"),
    ("weekday", "weekday"),
    ("day", "day"),
    ("dayPeriod", "dayperiod"),
    ("hour", "hour"),
    ("minute", "minute"),
    ("second", "second"),
    ("timeZoneName", "zone"),
];

impl Names {
    fn text(self, name: &str) -> Option<&'static str> {
        self.locale.text(name).filter(|text| !text.is_empty())
    }

    /// Of a `language`, a `region`, a `script`, a `variant` or a `calendar`.
    fn name(self, kind: &str, code: &str) -> Option<&'static str> {
        let long = format!("name/{kind}/{code}");
        let short = self
            .is_short
            .then(|| self.text(&format!("{long}/short")))
            .flatten();
        short.or_else(|| self.text(&long))
    }

    pub fn script(self, code: &str) -> Option<&'static str> {
        self.name("script", code)
    }

    pub fn calendar(self, code: &str) -> Option<&'static str> {
        self.name("calendar", code)
    }

    /// A code that is no more has the name of the region that took its place.
    pub fn region(self, code: &str) -> Option<&'static str> {
        self.name("region", code).or_else(|| {
            if code.bytes().any(|b| b.is_ascii_lowercase()) {
                return None;
            }
            let other = ALL.text(&format!("alias/territory/{}", code.to_ascii_lowercase()))?;
            let long = Names {
                is_short: false,
                ..self
            };
            long.name("region", other.split(' ').next()?)
        })
    }

    /// By the code in capital letters, of one that is in use.
    pub fn currency(self, code: &str) -> Option<&'static str> {
        let is_known = list("currencies").any(|known| known == code);
        let name = self.text(&format!("currency/{code}/name"));
        name.filter(|name| is_known && *name != code)
    }

    /// By the first of its names in `FIELDS`, and a style.
    pub fn field(self, name: &str, style: &str) -> Option<&'static str> {
        let (_, name) = FIELDS.iter().find(|(of, _)| *of == name)?;
        match style {
            "long" => self.text(&format!("field/{name}")),
            style => self.text(&format!("field/{name}-{style}")),
        }
    }

    /// Of a tag in its canonical form. A dialect may have a name of its own; a part without a name stands for itself, or leaves the
    /// whole without one.
    pub fn language(self, of: &Language, is_dialect: bool, stands: bool) -> Option<String> {
        let Language {
            language,
            script,
            region,
            variants,
        } = of;
        let itself = |code: &str| stands.then(|| code.to_owned());
        let or = |name: Option<&'static str>, code: &str| {
            name.map(str::to_owned).or_else(|| itself(code))
        };
        let bare = Language {
            variants: Vec::new(),
            ..of.clone()
        }
        .to_string();
        let dialect = self.name("language", &bare).filter(|_| is_dialect);
        let mut parts = Vec::new();
        let own = match dialect {
            Some(name) => name.to_owned(),
            None => {
                if !script.is_empty() {
                    parts.push(or(self.script(script), script)?);
                }
                if !region.is_empty() {
                    parts.push(or(self.region(region), region)?);
                }
                // ICU's name of a tag without a language.
                let code = if language == "und" { "root" } else { language };
                or(self.name("language", language), code)?
            }
        };
        if !variants.is_empty() {
            let code = variants.join("_");
            let name = self.name("variant", &code);
            parts.push(or(name, &code.to_ascii_uppercase())?);
        }
        if parts.is_empty() {
            return Some(own);
        }
        let one = self.locale.say("name/one");
        let two = self.locale.say("name/two");
        let between = two
            .split_once("{1}")
            .and_then(|(_, rest)| rest.split_once("{2}"));
        let (between, _) = between.expect("a pattern of two parts");
        let mut rest = parts.join(between);
        // The brackets of the pattern stand around no others of the kind.
        let brackets = if one.contains('\u{FF08}') {
            ["\u{FF08}", "\u{FF3B}", "\u{FF09}", "\u{FF3D}"]
        } else {
            ["(", "[", ")", "]"]
        };
        for pair in brackets.chunks(2) {
            rest = rest.replace(pair[0], pair[1]);
        }
        Some(one.replace("{1}", &rest).replace("{0}", &own))
    }
}
