//! DOM §4.9 Interface Element's namespace and local name, and an attribute's, as one number: equal numbers are equal names.

use renderer_base::Text;
use renderer_content::store::{Name, Store};
use renderer_heap::Value;

/// Infra §8 Namespaces, those that markup can give.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Space {
    None = 0,
    Html = 1,
    Svg = 2,
    MathMl = 3,
    XLink = 4,
    Xml = 5,
    Xmlns = 6,
    /// Any other, or one of these with a prefix that it does not give: see [`QName::written`]. An element of HTML, SVG or MathML has its
    /// own namespace whatever its prefix: see [`QName::apart`].
    Other = 7,
}

const SPACES: [Space; 8] = [
    Space::None,
    Space::Html,
    Space::Svg,
    Space::MathMl,
    Space::XLink,
    Space::Xml,
    Space::Xmlns,
    Space::Other,
];

/// The texts of the namespaces, by their numbers.
const URIS: [&str; 7] = [
    "",
    "http://www.w3.org/1999/xhtml",
    "http://www.w3.org/2000/svg",
    "http://www.w3.org/1998/Math/MathML",
    "http://www.w3.org/1999/xlink",
    "http://www.w3.org/XML/1998/namespace",
    "http://www.w3.org/2000/xmlns/",
];

/// Bits of the number that are the local name's.
const LOCAL: u32 = 29;

/// A namespace, a prefix and a local name. The prefix follows from the namespace, as the HTML parser gives it: `xlink`, `xml` and
/// `xmlns` have their own, but for the attribute `xmlns` itself, and the others have none. A name for which that does not hold
/// has the number of a text of the store that spells the three.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct QName(u32);

impl QName {
    pub const fn new(space: Space, local: Name) -> QName {
        assert!(local.0 >> LOCAL == 0, "the store has 2^29 names");
        QName((space as u32) << LOCAL | local.0)
    }

    pub const fn html(local: Name) -> QName {
        QName::new(Space::Html, local)
    }

    pub const fn svg(local: Name) -> QName {
        QName::new(Space::Svg, local)
    }

    pub const fn math(local: Name) -> QName {
        QName::new(Space::MathMl, local)
    }

    /// The name of an attribute in no namespace.
    pub const fn plain(local: Name) -> QName {
        QName::new(Space::None, local)
    }

    #[inline(always)]
    pub fn space(self) -> Space {
        SPACES[(self.0 >> LOCAL) as usize]
    }

    #[inline(always)]
    pub const fn local(self) -> Name {
        Name(self.0 & ((1 << LOCAL) - 1))
    }

    #[inline(always)]
    pub const fn is_html(self) -> bool {
        self.0 >> LOCAL == Space::Html as u32
    }

    /// The name as a value, for a row: a name in no namespace is that of its text.
    pub fn value(self) -> Value {
        Value::name(self.0)
    }

    pub fn of_value(v: Value) -> Option<QName> {
        // The highest bit of the namespace is where a script's value would say that it is a symbol.
        v.as_name().or(v.as_symbol()).map(QName)
    }

    /// The name of any namespace, prefix and local name: `None` for no namespace and for no prefix.
    ///
    /// Residual. Not covered: an attribute of XML's namespace with another prefix, whose number is not that of its namespace and local name.
    /// The next diff builds: the prefix of an attribute beside its name, as an element has it. Absence shows as: a text whose `x:lang` chooses
    /// no language.
    pub fn written(
        store: &Store,
        uri: Option<&Text>,
        prefix: Option<&Text>,
        local: &Text,
    ) -> QName {
        let space = match uri {
            None => Some(Space::None),
            Some(uri) => {
                let uri = uri.to_string();
                let at = URIS.iter().skip(1).position(|of| **of == uri);
                at.map(|at| SPACES[at + 1])
            }
        };
        if let Some(space) = space {
            let name = QName::new(space, store.intern(local.clone()));
            if name.prefix(store).as_ref() == prefix {
                return name;
            }
        }
        // No part has U+0000: a prefix and a local name may not have it, and in a namespace it comes first and is found last.
        let mut units: Vec<u16> = local.units().collect();
        units.push(0);
        units.extend(prefix.into_iter().flat_map(Text::units));
        units.push(0);
        units.extend(uri.into_iter().flat_map(Text::units));
        QName::new(Space::Other, store.intern(Text::from_units(&units)))
    }

    /// The parts of a name of the space `Other`: the local name, the prefix and the namespace.
    fn parts(self, store: &Store) -> [Vec<u16>; 3] {
        let units: Vec<u16> = store.text(self.local()).units().collect();
        let mut parts = units.splitn(3, |unit| *unit == 0).map(<[u16]>::to_vec);
        std::array::from_fn(|_| parts.next().expect("a name written with its parts"))
    }

    /// The namespace, or none.
    pub fn uri(self, store: &Store) -> Option<Text> {
        match self.space() {
            Space::None => None,
            Space::Other => {
                let [_, _, uri] = self.parts(store);
                (!uri.is_empty()).then(|| Text::from_units(&uri))
            }
            space => Some(Text::from(URIS[space as usize])),
        }
    }

    /// Whether that is its namespace.
    pub fn is_of(self, store: &Store, uri: Option<Name>) -> bool {
        match (self.space(), uri) {
            (Space::Other, uri) => self.uri(store).as_ref() == uri.map(|uri| store.text(uri)),
            (Space::None, uri) => uri.is_none(),
            (_, None) => false,
            (space, Some(uri)) => {
                let units = store.text(uri).units();
                units.eq(URIS[space as usize].bytes().map(u16::from))
            }
        }
    }

    /// Whether it is XLink's `href`, whatever its prefix: scripts that set it by its namespace often give none.
    pub fn is_link(self, store: &Store) -> bool {
        match self.space() {
            Space::XLink => self.local() == store.name("href"),
            Space::Other => {
                let [local, _, uri] = self.parts(store);
                let is = |part: &[u16], of: &str| part.iter().copied().eq(of.encode_utf16());
                is(&local, "href") && is(&uri, URIS[Space::XLink as usize])
            }
            _ => false,
        }
    }

    pub fn prefix(self, store: &Store) -> Option<Text> {
        match self.space() {
            Space::XLink => Some(Text::from("xlink")),
            Space::Xml => Some(Text::from("xml")),
            Space::Xmlns if self.local() != Name::XMLNS => Some(Text::from("xmlns")),
            Space::Other => {
                let [_, prefix, _] = self.parts(store);
                (!prefix.is_empty()).then(|| Text::from_units(&prefix))
            }
            _ => None,
        }
    }

    /// The local name as a name of its own, which `local` is not for one of the space `Other`.
    pub fn local_name(self, store: &Store) -> Name {
        match self.space() {
            Space::Other => {
                let [local, ..] = self.parts(store);
                store.intern(Text::from_units(&local))
            }
            _ => self.local(),
        }
    }

    /// DOM §4.9 "qualified name": the prefix, a colon and the local name.
    pub fn qualified(self, store: &Store) -> Name {
        let Some(prefix) = self.prefix(store) else {
            return self.local_name(store);
        };
        let mut units: Vec<u16> = prefix.units().collect();
        units.push(u16::from(b':'));
        units.extend(store.text(self.local_name(store)).units());
        store.intern(Text::from_units(&units))
    }

    /// The name by which an element of HTML, SVG or MathML is what it is, and beside it the prefix it was written with, or the empty name.
    /// Another name stays whole.
    pub fn apart(self, store: &Store) -> (QName, Name) {
        if self.space() == Space::Other {
            let [local, prefix, uri] = self.parts(store).map(|units| Text::from_units(&units));
            let bare = QName::written(store, Some(&uri), None, &local);
            if matches!(bare.space(), Space::Html | Space::Svg | Space::MathMl) {
                return (bare, store.intern(prefix));
            }
        }
        (self, Name::EMPTY)
    }
}
