//! DOM §4.9 Interface Element's namespace and local name, and an attribute's, as one number: equal numbers are equal names.

use renderer_content::store::Name;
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
}

const SPACES: [Space; 7] = [
    Space::None,
    Space::Html,
    Space::Svg,
    Space::MathMl,
    Space::XLink,
    Space::Xml,
    Space::Xmlns,
];

/// Bits of the number that are the local name's.
const LOCAL: u32 = 29;

/// A namespace and a local name. The prefix follows from the namespace, as the HTML parser gives it: `xlink`, `xml` and
/// `xmlns` have their own, but for the attribute `xmlns` itself, and the others have none.
///
/// Residual: DOM §4.5 createElementNS takes any namespace and prefix, for which the eighth number stands: it names an
/// entry of the store that spells all three. Its absence shows as soon as that method is bound.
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

    pub(crate) const fn number(self) -> u32 {
        self.0
    }

    pub(crate) const fn of(number: u32) -> QName {
        QName(number)
    }

    /// The name as a value, for a row: a name in no namespace is that of its text.
    pub fn value(self) -> Value {
        Value::name(self.0)
    }

    pub fn of_value(v: Value) -> Option<QName> {
        // The highest bit of the namespace is where a script's value would say that it is a symbol.
        v.as_name().or(v.as_symbol()).map(QName)
    }
}
