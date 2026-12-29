//! A table that is given Ahem, whose letters are all as wide as the text is high, as the machine's one font.

use renderer_faces::{Ask, FaceTable, Font, Question};
use renderer_layout::caret_flow::segments;
use renderer_layout::justify::Justify;
use renderer_layout::lines::{Faces, Units};
use renderer_layout::style::{
    Collapse, Family, Float, Font as Asked, Length, LineHeight, TextAlign, TextStyle,
};
use renderer_layout::unit::LayoutUnit;
use std::sync::Arc;
use unicode::segment::Kind;

const AHEM: &[u8] = include_bytes!("../../layout/tests/Ahem.ttf");

fn style(families: &[&str]) -> TextStyle {
    TextStyle {
        font: Asked {
            families: families
                .iter()
                .map(|name| Family::Named((*name).to_owned()))
                .collect(),
            size: Float::of(20.0),
            weight: Float::of(700.0),
            stretch: Float::of(80.0),
            is_italic: true,
            makes: [true; 2],
            is_optical: true,
            axes: Vec::new(),
            features: Vec::new(),
        }
        .into(),
        line_height: LineHeight::Normal,
        letter_spacing: Float::of(1.0),
        word_spacing: Float::of(3.0),
        collapse: Collapse::Collapse,
        wraps: true,
        aligns: [TextAlign::Start; 2],
        justify: Justify::Auto,
        is_hyphened: true,
        hyphen: None,
        divides: false,
        indent: Length::ZERO,
        is_rtl: false,
        bidi: "normal",
        tab_size: LineHeight::Times(Float::of(8.0)),
        transform: Vec::new(),
        word_break: "normal",
        overflow_wrap: "normal",
        line_break: "auto",
        kept: [2, 2],
    }
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Answers each question by this, and gives the one file in two pieces.
fn answer(table: &mut FaceTable, by: impl Fn(&Question) -> Option<Font>) -> Vec<Ask> {
    let asks = table.asks();
    for ask in &asks {
        match ask {
            Ask::Question(number, question) => table.answered(*number, by(question)),
            Ask::File(file) => {
                table.came(*file, Some(AHEM.into()));
            }
        }
    }
    asks
}

const OWN: Font = Font {
    file: 4,
    instance: 0,
};

#[test]
fn a_text_waits_for_its_faces_and_then_no_more() {
    let mut table = FaceTable::default();
    let (style, text) = (style(&["None", "Ahem"]), units("a b\u{301}\u{0416}"));
    let by = |question: &Question| match question {
        Question::Family(name, look) => {
            assert_eq!((look.weight, look.width, look.is_italic), (700, 4, true));
            (name == "Ahem").then_some(OWN)
        }
        _ => None,
    };
    assert!(!table.has(&style, &text));
    assert!(!table.has(&style, &text), "it asks nothing twice");
    // The families and the standard one in one round, then the file, then the character that it lacks.
    assert_eq!(answer(&mut table, by).len(), 3);
    assert!(!table.has(&style, &text));
    assert_eq!(answer(&mut table, by), [Ask::File(4)]);
    assert!(!table.has(&style, &text));
    let last = answer(&mut table, by);
    assert_eq!(
        last,
        [Ask::Question(4, Question::Character('\u{0416}', false))]
    );
    assert!(table.has(&style, &text) && table.asks().is_empty());
    let mut widths = vec![5.0];
    table.advances(
        &style,
        &text,
        Units::is_from_left(0..text.len()),
        &mut widths,
    );
    let is_near = |(is, stated): (&f32, f32)| (is - stated).abs() < 1.0 / 1024.0;
    let mut all = widths.iter().zip([5.0, 21.0, 24.0, 21.0]);
    assert!(all.all(is_near), "{widths:?}");
    assert_eq!(widths.len(), 1 + text.len());
    // Ahem is neither bold nor slanted.
    let made = table.first(&style).expect("a font").made();
    assert!(made.is_bold && made.is_slanted);
    let metrics = table.metrics(&style);
    let whole = LayoutUnit::whole;
    assert_eq!((metrics.ascent, metrics.descent), (whole(16), whole(4)));
}

/// An emoji is asked for as one, and as another character where no emoji's font has it.
#[test]
fn an_emoji_is_asked_for_first() {
    let mut table = FaceTable::default();
    let (style, text) = (style(&["Ahem"]), units("\u{1F600}"));
    let mut asked = Vec::new();
    while !table.has(&style, &text) {
        let by = |question: &Question| matches!(question, Question::Family(..)).then_some(OWN);
        asked.extend(answer(&mut table, by));
    }
    let asked = asked.into_iter().filter_map(|ask| match ask {
        Ask::Question(_, Question::Character(c, is_emoji)) => Some((c, is_emoji)),
        _ => None,
    });
    let asked: Vec<_> = asked.collect();
    assert_eq!(asked, [('\u{1F600}', true), ('\u{1F600}', false)]);
}

/// A machine without a font, and one whose font is none, lay every text out as nothing.
#[test]
fn a_machine_may_have_no_font() {
    let (style, text) = (style(&["Ahem"]), units("a"));
    let mut table = FaceTable::default();
    while !table.has(&style, &text) {
        answer(&mut table, |_| None);
    }
    let mut widths = Vec::new();
    table.advances(
        &style,
        &text,
        Units::is_from_left(0..text.len()),
        &mut widths,
    );
    assert_eq!(widths, [0.0]);
    let mut table = FaceTable::default();
    while !table.has(&style, &text) {
        for ask in table.asks() {
            match ask {
                Ask::Question(number, _) => table.answered(number, Some(OWN)),
                Ask::File(file) => table.came(file, Some(b"no font".into())),
            }
        }
    }
    table.advances(
        &style,
        &text,
        Units::is_from_left(0..text.len()),
        &mut widths,
    );
    assert_eq!(widths, [0.0, 0.0]);
}

/// The machine's font for the first letter may have the others too, and be there already. A line that begins behind that letter is drawn all the same,
/// wherever in a word that is.
#[test]
fn a_part_of_a_text_has_what_all_of_it_has() {
    let mut table = FaceTable::default();
    let style = style(&["None"]);
    let by = |question: &Question| matches!(question, Question::Character(..)).then_some(OWN);
    let texts = [
        "a",
        "abcd",
        "\u{4F60}\u{597D}\u{FF0C}\u{4E16}\u{754C}",
        "a \u{E1B}\u{E31}\u{E49}\u{E19} \u{E19}\u{E49}\u{E33}",
        "\u{645}\u{64F}\u{631}\u{652}\u{62D}\u{628}\u{627} a",
        "a\u{1F469}\u{200D}\u{1F467} \u{1F1E9}\u{1F1EA}\u{1F1EB}\u{1F1F7} 1\u{FE0F}\u{20E3} \u{2764}\u{FE0F}\u{1F44D}\u{1F3FD}",
    ];
    for text in texts.map(units) {
        while !table.has(&style, &text) {
            answer(&mut table, by);
        }
        // No line ends within one of these.
        for start in segments(&text, Kind::Grapheme) {
            let start = start as usize;
            let rest = Units::is_from_left(start..text.len());
            let mut widths = Vec::new();
            table.advances(&style, &text, rest, &mut widths);
            assert_eq!(widths.len(), text.len() - start);
        }
    }
}

/// A text that nobody asked the faces of ends no renderer that is shipped: they are asked for, and it is to be drawn again.
#[test]
#[cfg_attr(debug_assertions, should_panic(expected = "a text is measured once"))]
fn a_text_that_was_not_asked_about_is_drawn_again() {
    let mut table = FaceTable::default();
    let (style, text) = (style(&["None"]), units("ab"));
    let mut widths = Vec::new();
    let all = || Units::is_from_left(0..2);
    table.advances(&style, &text, all(), &mut widths);
    assert_eq!(widths, [0.0; 2]);
    assert!(table.takes_late() && !table.takes_late());
    let by = |question: &Question| matches!(question, Question::Character(..)).then_some(OWN);
    while !table.has(&style, &text) {
        answer(&mut table, by);
    }
    widths.clear();
    table.advances(&style, &text, all(), &mut widths);
    assert!(widths[0] > 20.0 && !table.takes_late());
}

/// A shape that is kept says no more than what a table says that is asked for nothing else, whatever else of the text, the font or the spaces
/// between letters is another.
#[test]
fn a_kept_shape_is_that_of_its_text_alone() {
    let ready = |style: &TextStyle, text: &[u16]| {
        let mut table = FaceTable::default();
        while !table.has(style, text) {
            answer(&mut table, |_| Some(OWN));
        }
        table
    };
    let text = units("a bc d\u{5D0}\u{5D1} a bc");
    let (narrow, mut wide, mut large) = (style(&["Ahem"]), style(&["Ahem"]), style(&["Ahem"]));
    wide.letter_spacing = Float::of(7.0);
    Arc::make_mut(&mut large.font).size = Float::of(31.0);
    let mut kept = ready(&narrow, &text);
    let ranges = [
        (0..4, false),
        (2..4, false),
        (6..8, true),
        (6..8, false),
        (9..11, false),
    ];
    for _ in 0..2 {
        for style in [&narrow, &wide, &large] {
            for (range, is_rtl) in ranges.clone() {
                let units = Units { range, is_rtl };
                let mut own = ready(style, &text);
                let said = |table: &mut FaceTable| {
                    let mut widths = Vec::new();
                    table.advances(style, &text, units.clone(), &mut widths);
                    let all = table.glyphs(style, &text, units.clone()).into_iter();
                    let all = all.map(|of| (of.glyph, of.unit, of.at));
                    (all.collect::<Vec<_>>(), widths)
                };
                assert_eq!(said(&mut kept), said(&mut own), "{units:?}");
            }
        }
    }
}
