//! What the tree builder asks of an element by its name alone: HTML §13.2.4.2's categories and scopes.

use renderer_content::store::Name;
use renderer_dom::{QName, Space};

/// HTML §13.2.4.2 "special", but for the search element, which is none in Chrome 159: `<b><search></b>` shows it.
pub const SPECIAL: u8 = 1;
/// HTML §13.2.4.2 "formatting".
pub const FORMATTING: u8 = 2;
/// Ends the search for an element "in scope".
pub const SCOPE: u8 = 4;
/// Ends the search "in table scope".
pub const TABLE_SCOPE: u8 = 8;
/// HTML §13.2.6.3 "generate implied end tags", and those that "thoroughly" adds.
pub const IMPLIED: u8 = 16;
pub const IMPLIED_THOROUGHLY: u8 = 32;

const TAGS: [u8; Name::KNOWN] = {
    const fn mark(tags: &mut [u8; Name::KNOWN], names: &[Name], bit: u8) {
        let mut i = 0;
        while i < names.len() {
            tags[names[i].0 as usize] |= bit;
            i += 1;
        }
    }
    type N = Name;
    let mut tags = [0; Name::KNOWN];
    #[rustfmt::skip]
    mark(&mut tags, &[
        N::ADDRESS, N::APPLET, N::AREA, N::ARTICLE, N::ASIDE, N::BASE, N::BASEFONT, N::BGSOUND, N::BLOCKQUOTE, N::BODY, N::BR,
        N::BUTTON, N::CAPTION, N::CENTER, N::COL, N::COLGROUP, N::DD, N::DETAILS, N::DIR, N::DIV, N::DL, N::DT, N::EMBED,
        N::FIELDSET, N::FIGCAPTION, N::FIGURE, N::FOOTER, N::FORM, N::FRAME, N::FRAMESET, N::H1, N::H2, N::H3, N::H4, N::H5,
        N::H6, N::HEAD, N::HEADER, N::HGROUP, N::HR, N::HTML, N::IFRAME, N::IMG, N::INPUT, N::KEYGEN, N::LI, N::LINK, N::LISTING,
        N::MAIN, N::MARQUEE, N::MENU, N::META, N::NAV, N::NOEMBED, N::NOFRAMES, N::NOSCRIPT, N::OBJECT, N::OL, N::P, N::PARAM,
        N::PLAINTEXT, N::PRE, N::SCRIPT, N::SECTION, N::SELECT, N::SOURCE, N::STYLE, N::SUMMARY, N::TABLE, N::TBODY,
        N::TD, N::TEMPLATE, N::TEXTAREA, N::TFOOT, N::TH, N::THEAD, N::TITLE, N::TR, N::TRACK, N::UL, N::WBR, N::XMP,
    ], SPECIAL);
    #[rustfmt::skip]
    mark(&mut tags, &[
        N::A, N::B, N::BIG, N::CODE, N::EM, N::FONT, N::I, N::NOBR, N::S, N::SMALL, N::STRIKE, N::STRONG, N::TT, N::U,
    ], FORMATTING);
    #[rustfmt::skip]
    mark(&mut tags, &[
        N::APPLET, N::CAPTION, N::HTML, N::TABLE, N::TD, N::TH, N::MARQUEE, N::OBJECT, N::SELECT, N::TEMPLATE,
    ], SCOPE);
    mark(&mut tags, &[N::HTML, N::TABLE, N::TEMPLATE], TABLE_SCOPE);
    #[rustfmt::skip]
    mark(&mut tags, &[
        N::DD, N::DT, N::LI, N::OPTGROUP, N::OPTION, N::P, N::RB, N::RP, N::RT, N::RTC,
    ], IMPLIED | IMPLIED_THOROUGHLY);
    #[rustfmt::skip]
    mark(&mut tags, &[
        N::CAPTION, N::COLGROUP, N::TBODY, N::TD, N::TFOOT, N::TH, N::THEAD, N::TR,
    ], IMPLIED_THOROUGHLY);
    tags
};

/// Whether `name` has one of `bits`.
#[inline]
pub fn has(name: QName, bits: u8) -> bool {
    match name.space() {
        Space::Html => TAGS
            .get(name.local().0 as usize)
            .is_some_and(|tag| tag & bits != 0),
        // The foreign elements that are special and those that end a scope are the same.
        _ => {
            bits & (SPECIAL | SCOPE) != 0
                && (is_text_point(name) || is_svg_point(name) || is_annotation(name))
        }
    }
}

/// HTML §13.2.6 "MathML text integration point".
pub fn is_text_point(name: QName) -> bool {
    name.space() == Space::MathMl
        && matches!(
            name.local(),
            Name::MI | Name::MO | Name::MN | Name::MS | Name::MTEXT
        )
}

/// The SVG elements that are HTML integration points (HTML §13.2.6).
pub fn is_svg_point(name: QName) -> bool {
    name.space() == Space::Svg
        && matches!(
            name.local(),
            Name::FOREIGN_OBJECT | Name::DESC | Name::TITLE
        )
}

pub fn is_annotation(name: QName) -> bool {
    name == QName::math(Name::ANNOTATION_XML)
}

pub const TEMPLATE: QName = QName::html(Name::TEMPLATE);
