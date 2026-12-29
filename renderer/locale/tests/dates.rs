//! Dates in formats as Chrome writes them. chrome.mjs makes the lines; with DATES or RANGES the file of that name is read instead.

use renderer_locale::calendar::Calendar;
use renderer_locale::data::Locale;
use renderer_locale::date::*;
use renderer_locale::pattern::WIDTHS;
use renderer_locale::range::{RangeFormat, Source};
use renderer_locale::zone::Zone;

fn options(text: &str) -> Vec<(&str, &str)> {
    let words: Vec<&str> = text.split(' ').collect();
    words.chunks(2).map(|pair| (pair[0], pair[1])).collect()
}

/// The format of the options that were given and those that hold, and how it counts hours.
fn format(given: &str, of: &str) -> (DateTimeFormat, HourCycle) {
    let (given, of) = (options(given), options(of));
    let find = |all: &[(&str, &str)], name: &str| {
        all.iter()
            .find(|own| own.0 == name)
            .map(|own| own.1.to_owned())
    };
    let tag = find(&of, "locale").unwrap();
    let locale = Locale::of(tag.split("-u-").next().unwrap()).unwrap();
    let zone = find(&of, "timeZone").unwrap();
    let zone = Zone::parse(&zone).unwrap();
    let calendar = Calendar::of(&find(&of, "calendar").unwrap()).unwrap();
    let cycle = find(&of, "hourCycle")
        .and_then(|name| HourCycle::of(&name))
        .unwrap_or(HourCycle::H23);
    let style = |name: &str| {
        find(&given, name).map(|own| WIDTHS.iter().position(|width| *width == own).unwrap())
    };
    let asked = match (style("dateStyle"), style("timeStyle")) {
        (None, None) => {
            let mut skeleton = String::new();
            for (name, value) in &given {
                match *name {
                    "fractionalSecondDigits" => skeleton += &"S".repeat(value.parse().unwrap()),
                    "hour12" | "hourCycle" | "calendar" | "timeZone" | "numberingSystem" => {}
                    name => skeleton += letters(name, value),
                }
            }
            let has = |all: &str| skeleton.contains(|c: char| all.contains(c));
            // ECMA-402 §11.1.2, step 38: without any field a date is by its numbers.
            if !has("yMEdBHmsS") {
                skeleton += "yMd";
            }
            Asked::Fields(skeleton)
        }
        (date, time) => Asked::Styles(date, time),
    };
    let system = find(&of, "numberingSystem").unwrap();
    let (pattern, numbers) = pattern(locale, calendar, &system, &asked, cycle);
    let format = DateTimeFormat {
        locale,
        calendar,
        pattern,
        numbers: numbers.map(str::to_owned),
        system,
        zone,
    };
    (format, cycle)
}

/// Every line of a file says the same as the engine does of its format and its times.
fn compare(name: &str, own: &str, parts: impl Fn(DateTimeFormat, HourCycle, &str) -> String) {
    let text = std::env::var(name).map(|name| std::fs::read_to_string(name).unwrap());
    let text = text.as_deref().unwrap_or(own);
    let (mut ran, mut wrong) = (0, 0);
    for line in text.lines().filter(|line| !line.starts_with('#')) {
        let [_, given, of, time, expected] =
            line.split('\t').collect::<Vec<_>>().try_into().unwrap();
        let (format, cycle) = format(given, of);
        let pattern = format!("{:?}", format.pattern);
        let own = parts(format, cycle, time);
        ran += 1;
        if own != expected {
            wrong += 1;
            if wrong <= 40 {
                println!("{line}\n  {pattern}\n  {own}");
            }
        }
    }
    println!("{ran} lines, {wrong} wrong");
    assert_eq!(wrong, 0);
}

#[test]
fn dates_are_written_as_chrome_writes_them() {
    compare("DATES", include_str!("dates.txt"), |format, _, time| {
        let parts = format.parts(time.parse().unwrap()).into_iter();
        let parts = parts.map(|part| format!("{} {}", part.kind, part.text));
        parts.collect::<Vec<_>>().join("|")
    });
}

#[test]
fn ranges_are_written_as_chrome_writes_them() {
    compare(
        "RANGES",
        include_str!("ranges.txt"),
        |format, cycle, times| {
            let (from, to) = times.split_once(' ').unwrap();
            let (from, to) = (from.parse().unwrap(), to.parse().unwrap());
            let single = format.parts(from);
            let parts = RangeFormat::new(format, cycle).parts(from, to);
            let parts = parts.unwrap_or_else(|| {
                let parts = single.into_iter();
                parts.map(|part| (part, Source::Shared)).collect()
            });
            let parts = parts.into_iter();
            let parts =
                parts.map(|(of, source)| format!("{} {} {}", of.kind, of.text, source.name()));
            parts.collect::<Vec<_>>().join("|")
        },
    );
}
