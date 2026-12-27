//! Numbers in formats as Chrome writes them. chrome.mjs makes the lines; with NUMBERS the file of that name is read instead.

use renderer_locale::data::Locale;
use renderer_locale::decimal::{Mode, Number};
use renderer_locale::number::*;

fn format(of: &[&str]) -> NumberFormat {
    let number = |at: usize| of[at].parse::<u32>().ok();
    let width = |text: &str| match text {
        "long" => Width::Long,
        "narrow" => Width::Narrow,
        _ => Width::Short,
    };
    let tag = of[0].split("-u-").next().unwrap();
    NumberFormat {
        locale: Locale::of(tag).unwrap_or_else(|| panic!("no locale {tag}")),
        system: of[1].to_owned(),
        style: match of[2] {
            "decimal" => Style::Decimal,
            "percent" => Style::Percent,
            "currency" => Style::Currency {
                code: of[3].to_owned(),
                shown: match of[4] {
                    "code" => Shown::Code,
                    "narrowSymbol" => Shown::NarrowSymbol,
                    "name" => Shown::Name,
                    _ => Shown::Symbol,
                },
                is_accounting: of[5] == "accounting",
            },
            _ => Style::Unit {
                unit: of[6].to_owned(),
                width: width(of[7]),
            },
        },
        notation: match of[8] {
            "scientific" => Notation::Scientific,
            "engineering" => Notation::Engineering,
            "compact" => Notation::Compact(width(of[9])),
            _ => Notation::Standard,
        },
        grouping: match of[10] {
            "false" => Grouping::Never,
            "always" => Grouping::Always,
            "min2" => Grouping::Min2,
            _ => Grouping::Auto,
        },
        sign: match of[11] {
            "always" => Sign::Always,
            "never" => Sign::Never,
            "exceptZero" => Sign::ExceptZero,
            "negative" => Sign::Negative,
            _ => Sign::Auto,
        },
        digits: Digits {
            least_whole: number(12).unwrap(),
            fraction: number(13).zip(number(14)),
            significant: number(15).zip(number(16)),
            priority: match of[17] {
                // What a compact number has by itself.
                "auto" if of[8] == "compact" && of[13..17] == ["0", "0", "1", "2"] => {
                    Priority::More
                }
                "morePrecision" => Priority::More,
                "lessPrecision" => Priority::Less,
                _ => Priority::Auto,
            },
            increment: number(18).unwrap(),
            mode: match of[19] {
                "ceil" => Mode::Ceil,
                "floor" => Mode::Floor,
                "expand" => Mode::Expand,
                "trunc" => Mode::Trunc,
                "halfCeil" => Mode::HalfCeil,
                "halfFloor" => Mode::HalfFloor,
                "halfTrunc" => Mode::HalfTrunc,
                "halfEven" => Mode::HalfEven,
                _ => Mode::HalfExpand,
            },
            strips: of[20] == "stripIfInteger",
        },
    }
}

#[test]
fn numbers_are_written_as_in_chrome() {
    let own = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/numbers.txt").to_owned();
    let all = std::fs::read_to_string(std::env::var("NUMBERS").unwrap_or(own)).expect("cases");
    let (mut wrong, mut count) = (Vec::new(), 0);
    for line in all.lines().skip(1) {
        let of: Vec<&str> = line.split('\t').collect();
        let parts = format(&of).parts(&Number::parse(of[21]));
        let found: Vec<_> = parts
            .iter()
            .map(|part| format!("{} {}", part.kind, part.text))
            .collect();
        // Chrome says nothing of the priority there.
        if of[17] == "auto"
            && !of[13].is_empty()
            && !of[15].is_empty()
            && of[20] == "stripIfInteger"
        {
            continue;
        }
        count += 1;
        if found.join("|") != of[22] {
            wrong.push(format!(
                "{}\n   {}\n   not {}",
                of[..22].join(" "),
                found.join("|"),
                of[22]
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {count}\n{}",
        wrong.len(),
        wrong[..wrong.len().min(25)].join("\n")
    );
}
