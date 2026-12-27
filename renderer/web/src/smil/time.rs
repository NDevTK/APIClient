//! SMIL Animation 3 §3.2 Timing Attributes: the times that attributes of an animation element say, and how they are counted, as Blink's SMILTime
//! has them.

/// So many millionths of a second, before the two that are no time of the clock: one that never comes, and one that nobody knows.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct Time(pub i64);

impl Time {
    pub const ZERO: Time = Time(0);
    pub const UNRESOLVED: Time = Time(i64::MAX);
    pub const INDEFINITE: Time = Time(i64::MAX - 1);
    pub const LATEST: Time = Time(i64::MAX - 2);
    pub const EARLIEST: Time = Time(i64::MIN);
    /// The least that is between two.
    pub const LEAST: Time = Time(1);

    pub fn seconds(of: f64) -> Time {
        let of = (of * 1e6).round();
        Time(of as i64).min(Time::LATEST)
    }

    pub fn as_seconds(self) -> f64 {
        self.0 as f64 / 1e6
    }

    pub fn is_finite(self) -> bool {
        self < Time::INDEFINITE
    }

    /// Whether it is a time of the clock, and not the first.
    pub fn is_some(self) -> bool {
        self.is_finite() && self != Time::ZERO
    }

    pub fn plus(self, other: Time) -> Time {
        match (self.is_finite(), other.is_finite()) {
            (false, _) => self,
            (_, false) => other,
            _ => Time(self.0.saturating_add(other.0)).min(Time::LATEST),
        }
    }

    pub fn less(self, other: Time) -> Time {
        match (self.is_finite(), other.is_finite()) {
            (false, _) => self,
            (_, false) => other,
            _ => Time(self.0.saturating_sub(other.0)).min(Time::LATEST),
        }
    }
}

/// A number and nothing beside it.
fn number(text: &str) -> Option<f64> {
    let is_plain = text
        .bytes()
        .all(|c| c.is_ascii_digit() || b"+-.eE".contains(&c));
    text.parse()
        .ok()
        .filter(|v: &f64| is_plain && v.is_finite())
}

/// "Timecount-val": a number with a unit, or of seconds.
pub fn offset(text: &str) -> Option<Time> {
    let text = text.trim();
    let units = [("h", 3600.0), ("min", 60.0), ("ms", 0.001), ("s", 1.0)];
    let unit = units
        .iter()
        .find_map(|(name, by)| Some((text.strip_suffix(name)?, by)));
    let (text, by) = unit.unwrap_or((text, &1.0));
    Some(Time::seconds(number(text)? * by))
}

/// "Clock-value", or `indefinite`.
pub fn clock(text: &str) -> Option<Time> {
    let text = text.trim();
    if text == "indefinite" {
        return Some(Time::INDEFINITE);
    }
    let parts: Vec<&str> = text.split(':').collect();
    let (hours, minutes, seconds) = match parts[..] {
        [_] => return offset(text),
        [minutes, seconds] => ("0", minutes, seconds),
        [hours, minutes, seconds] => (hours, minutes, seconds),
        _ => return None,
    };
    let whole = |text: &str| {
        let is_plain = !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit());
        text.parse::<u32>().ok().filter(|_| is_plain)
    };
    let (full, rest) = seconds.split_once('.').unwrap_or((seconds, "0"));
    if minutes.len() != 2 || full.len() != 2 || rest.is_empty() {
        return None;
    }
    let (hours, minutes) = (whole(hours)?, whole(minutes)?);
    let seconds = number(seconds).filter(|seconds| *seconds < 60.0 && *seconds >= 0.0)?;
    let all = f64::from(hours) * 3600.0 + f64::from(minutes) * 60.0 + seconds;
    (minutes < 60).then(|| Time::seconds(all))
}

/// What a time in `begin` or `end` goes by that is none of the clock.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Base {
    /// "Syncbase-value": the beginning or the end of another one.
    Begin,
    End,
    /// "Repeat-value": the so manieth time that another one begins again.
    Repeat(u32),
    /// "Event-value": an event of this name.
    Event(String),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Condition {
    /// The id of the element that it is of, if it says one.
    pub of: Option<String>,
    pub base: Base,
    pub offset: Time,
}

/// Where the id ends that a condition begins with, and the id. A dot in it has a `\` before it.
fn before_dot(text: &str) -> Option<(String, &str)> {
    let mut id = String::new();
    let mut is_escaped = false;
    for (at, c) in text.char_indices() {
        match c {
            _ if is_escaped => {
                id.push(c);
                is_escaped = false;
            }
            '\\' => is_escaped = true,
            '.' => return Some((id, &text[at + 1..])),
            c => id.push(c),
        }
    }
    None
}

impl Condition {
    /// SVGSMILElement::ParseCondition.
    pub fn of(text: &str) -> Option<Condition> {
        let text = text.trim();
        let sign = text.find('+').or_else(|| text.find('-'));
        let (name, by) = match sign {
            None => (text, Time::ZERO),
            Some(at) => {
                let by = offset(&text[at + 1..])?;
                let is_less = text.as_bytes()[at] == b'-';
                (text[..at].trim(), if is_less { Time(-by.0) } else { by })
            }
        };
        let (of, name) = match before_dot(name) {
            Some((id, name)) => (Some(id), name),
            None => (None, name),
        };
        let has_id = of.as_ref().is_some_and(|id| !id.is_empty());
        let count = name
            .strip_prefix("repeat(")
            .and_then(|v| v.strip_suffix(')'));
        let base = match name {
            "" => return None,
            "begin" if has_id => Base::Begin,
            "end" if has_id => Base::End,
            "begin" | "end" => return None,
            _ if count.is_some() => Base::Repeat(count?.parse().ok()?),
            _ if name.starts_with("accesskey(") => return None,
            name => Base::Event(name.to_string()),
        };
        Some(Condition {
            of: of.filter(|id| !id.is_empty()),
            base,
            offset: by,
        })
    }
}

/// What `begin` or `end` says: times of the clock, and what others go by.
#[derive(Clone, Default, Debug)]
pub struct Said {
    pub times: Vec<Time>,
    pub conditions: Vec<Condition>,
}

impl Said {
    pub fn of(text: &str) -> Said {
        let mut said = Said::default();
        for item in text.split(';').filter(|item| !item.is_empty()) {
            match clock(item) {
                Some(time) => said.times.push(time),
                None => said.conditions.extend(Condition::of(item)),
            }
        }
        said
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_values() {
        let some = |seconds: f64| Some(Time::seconds(seconds));
        for (text, wanted) in [
            ("02:30:03", some(9003.0)),
            ("50:00:10.25", some(180_010.25)),
            ("02:33", some(153.0)),
            ("00:10.5", some(10.5)),
            ("3.2h", some(11_520.0)),
            ("45min", some(2700.0)),
            (" 30s ", some(30.0)),
            ("5ms", some(0.005)),
            ("12.467", some(12.467)),
            ("-3s", some(-3.0)),
            ("indefinite", Some(Time::INDEFINITE)),
            ("2:33", None),
            ("02:60", None),
            ("02:33.", None),
            ("3 s", None),
            ("s", None),
            ("", None),
            ("inf", None),
        ] {
            assert_eq!(clock(text), wanted, "{text}");
        }
    }

    #[test]
    fn conditions() {
        let one = |of: Option<&str>, base, offset| Condition {
            of: of.map(String::from),
            base,
            offset: Time::seconds(offset),
        };
        let said = Said::of(
            "0s; a.begin + 2s;b\\.c.end-1; click; x.repeat(3) ;begin;y.accesskey(a);d.mouseover+.5s",
        );
        assert_eq!(said.times, [Time::ZERO]);
        let wanted = [
            one(Some("a"), Base::Begin, 2.0),
            one(Some("b.c"), Base::End, -1.0),
            one(None, Base::Event("click".into()), 0.0),
            one(Some("x"), Base::Repeat(3), 0.0),
            one(Some("d"), Base::Event("mouseover".into()), 0.5),
        ];
        assert_eq!(said.conditions, wanted);
    }
}
