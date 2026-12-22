//! An emission's identity as engine/host/solver/novelty.h spells it: a kind and the first 128 bits of SHA-256
//! over the kind's canonical fields, written `<kind token> <32 lowercase hex>`. The engine is the only speller,
//! so the zone parses identities and never computes one, and the two sides cannot disagree about a spelling.
//! An identity names a fact (an address, a header on it, a sink and its source, a finding), never a build, so
//! it survives a build change; a change to a kind's fields is a new spelling (novelty.h's NOVELTY_SPELLING),
//! whose identities are disjoint from the old ones.

use std::fmt;

/// novelty.h's NOVELTY_KINDS, in its order.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Kind {
    /// solver/endpoint.c's record identity, which names a row and stands in no set.
    Endpoint,
    /// An endpoint: a method and a path template.
    Group,
    /// A query or body parameter's name on one endpoint.
    Param,
    /// A header name on one endpoint.
    Header,
    /// A program the page loads, by its address's template.
    Script,
    /// solver/solve.c's search identity: sink class and injection source.
    Sink,
    /// A fire-verified PoC for that same (class, source).
    Finding,
    /// A sender row a pinned detection demands of that search.
    Sender,
    /// solver/entry_point.c's entry point: an act and the listener it runs.
    Entry,
    /// A drive of uncalled code; the one counted kind, whose line carries how many drives of it were made.
    Drive,
}

impl Kind {
    pub const ALL: [Kind; 10] = [
        Kind::Endpoint,
        Kind::Group,
        Kind::Param,
        Kind::Header,
        Kind::Script,
        Kind::Sink,
        Kind::Finding,
        Kind::Sender,
        Kind::Entry,
        Kind::Drive,
    ];

    /// The kind's wire token, the first field of its set line.
    pub fn token(self) -> &'static str {
        match self {
            Kind::Endpoint => "endpoint",
            Kind::Group => "group",
            Kind::Param => "param",
            Kind::Header => "header",
            Kind::Script => "script",
            Kind::Sink => "sink",
            Kind::Finding => "finding",
            Kind::Sender => "sender",
            Kind::Entry => "entry",
            Kind::Drive => "drive",
        }
    }

    /// Whether a line of this kind carries a count: a fact the scheduler reads, never a credit.
    pub fn counted(self) -> bool {
        self == Kind::Drive
    }

    pub fn of_token(t: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.token() == t)
    }
}

/// One emission's identity.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Identity {
    pub kind: Kind,
    pub digest: u128,
}

impl Identity {
    /// `<kind token> <32 lowercase hex>`, exactly; anything else is not an identity.
    pub fn parse(s: &str) -> Option<Identity> {
        let (token, hex) = s.split_once(' ')?;
        let kind = Kind::of_token(token)?;
        if hex.len() != 32 || !hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return None;
        }
        let digest = u128::from_str_radix(hex, 16).expect("32 lowercase hex digits are a u128");
        Some(Identity { kind, digest })
    }
}

impl fmt::Display for Identity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {:032x}", self.kind.token(), self.digest)
    }
}

/// One line of a set text (novelty.h's novelty_learn grammar, without its newline): an identity, and for a
/// counted kind the count after it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Line {
    Plain(Identity),
    Counted(Identity, u64),
}

impl Line {
    /// A line as the engine writes it, or why it is not one: a counted kind carries a count of at least 1 in
    /// decimal with no leading zero, and every other kind carries none.
    pub fn parse(s: &str) -> Result<Line, &'static str> {
        let mut parts = s.splitn(3, ' ');
        let (token, hex) = (parts.next(), parts.next());
        let count = parts.next();
        let (Some(token), Some(hex)) = (token, hex) else {
            return Err("not `<kind> <32 hex>[ <count>]`");
        };
        let id = Identity::parse(&format!("{token} {hex}"))
            .ok_or("not `<kind> <32 lowercase hex>` of a kind novelty.h declares")?;
        match (id.kind.counted(), count) {
            (false, None) => Ok(Line::Plain(id)),
            (false, Some(_)) => Err("a count on a kind that is not counted"),
            (true, None) => Err("a counted kind with no count"),
            (true, Some(n)) => {
                if n.is_empty() || n.starts_with('0') || !n.bytes().all(|b| b.is_ascii_digit()) {
                    return Err("a count that is not a decimal of at least 1");
                }
                let n = n.parse::<u64>().map_err(|_| "a count wider than 64 bits")?;
                Ok(Line::Counted(id, n))
            }
        }
    }

    pub fn identity(self) -> Identity {
        match self {
            Line::Plain(id) | Line::Counted(id, _) => id,
        }
    }
}

impl fmt::Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Line::Plain(id) => write!(f, "{id}"),
            Line::Counted(id, n) => write!(f, "{id} {n}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The kinds, their tokens and which one is counted are novelty.h's NOVELTY_KINDS rows, in order.
    #[test]
    fn kinds_are_the_header() {
        let h = include_str!("../../../engine/host/solver/novelty.h");
        let rows: Vec<(String, bool)> = h
            .lines()
            .filter_map(|l| l.trim_start().strip_prefix("X(NOVELTY_"))
            .map(|r| {
                let f: Vec<&str> = r.split(',').map(str::trim).collect();
                let token = f[1].trim_matches('"').to_owned();
                let used = f[2].split(')').next();
                let counted = match used {
                    Some("NOVELTY_COUNTED") => true,
                    Some("NOVELTY_CREDIT" | "NOVELTY_NAME") => false,
                    _ => panic!("a NOVELTY_KINDS row of no use novelty.h lists: {r}"),
                };
                (token, counted)
            })
            .collect();
        let ours: Vec<(String, bool)> = Kind::ALL
            .iter()
            .map(|k| (k.token().to_owned(), k.counted()))
            .collect();
        assert_eq!(rows, ours, "NOVELTY_KINDS and Kind::ALL");
    }

    #[test]
    fn lines() {
        let hex = "3f3cd10f7581604d87d28e192080bc3b";
        let id = Identity::parse(&format!("endpoint {hex}")).expect("an engine-written identity");
        assert_eq!(id.to_string(), format!("endpoint {hex}"));
        assert_eq!(Line::parse(&format!("endpoint {hex}")), Ok(Line::Plain(id)));
        let drive = Line::parse(&format!("drive {hex} 12")).expect("a counted line");
        assert_eq!(drive.to_string(), format!("drive {hex} 12"));
        for bad in [
            format!("endpoint {}", hex.to_uppercase()),
            format!("endpoint {}", &hex[1..]),
            format!("endpoint +{}", &hex[1..]),
            format!("route {hex}"),
            format!("endpoint {hex} 3"),
            format!("drive {hex}"),
            format!("drive {hex} 0"),
            format!("drive {hex} 07"),
            format!("drive {hex} -1"),
            format!("endpoint  {hex}"),
        ] {
            assert!(Line::parse(&bad).is_err(), "{bad:?} is not a set line");
        }
    }
}
