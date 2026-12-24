//! Dates in formats as Chrome writes them. chrome.mjs makes the lines; with DATES the file of that name is read instead.

use renderer_locale::calendar::Calendar;
use renderer_locale::data::Locale;
use renderer_locale::date::*;
use renderer_locale::pattern::WIDTHS;
use renderer_locale::zone::Zone;

fn options(text: &str) -> Vec<(&str, &str)> {
    let words: Vec<&str> = text.split(' ').collect();
    words.chunks(2).map(|pair| (pair[0], pair[1])).collect()
}

#[test]
fn dates_are_written_as_chrome_writes_them() {
    let text = std::env::var("DATES").map(|name| std::fs::read_to_string(name).unwrap());
    let text = text.as_deref().unwrap_or(include_str!("dates.txt"));
    let (mut ran, mut wrong) = (0, 0);
    for line in text.lines().filter(|line| !line.starts_with('#')) {
        let [_, given, of, time, parts] = line.split('\t').collect::<Vec<_>>().try_into().unwrap();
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
        let format = DateTimeFormat {
            locale,
            calendar,
            pattern: pattern(locale, calendar, &system, &asked, cycle),
            system,
            zone,
        };
        let own = format.parts(time.parse().unwrap());
        let own: Vec<_> = own
            .iter()
            .map(|part| format!("{} {}", part.kind, part.text))
            .collect();
        ran += 1;
        if own.join("|") != parts {
            wrong += 1;
            if wrong <= 40 {
                println!("{line}\n  {:?}\n  {}", format.pattern, own.join("|"));
            }
        }
    }
    println!("{ran} dates, {wrong} wrong");
    assert_eq!(wrong, 0);
}
