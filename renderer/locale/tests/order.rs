//! Texts in the order that Chrome has them. order.mjs makes the lines; with ORDER the file of that name is read instead.

use renderer_locale::collate::*;
use renderer_locale::resolve::resolve;

/// The units of a text of JSON.
fn text(json: &str) -> Vec<u16> {
    let mut out = Vec::new();
    let mut chars = json[1..json.len() - 1].chars();
    while let Some(c) = chars.next() {
        match (c, if c == '\\' { chars.next() } else { None }) {
            (_, Some('u')) => {
                let digits: String = chars.by_ref().take(4).collect();
                out.push(u16::from_str_radix(&digits, 16).unwrap());
            }
            (_, Some('b')) => out.push(8),
            (_, Some('f')) => out.push(12),
            (_, Some(c)) | (c, None) => out.extend(c.encode_utf16(&mut [0; 2]).iter()),
        }
    }
    out
}

#[test]
fn texts_are_ordered_as_in_chrome() {
    let all = std::env::var("ORDER").map(|name| std::fs::read_to_string(name).unwrap());
    let all = all.as_deref().unwrap_or(include_str!("order.txt"));
    let mut wrong = Vec::new();
    for line in all.lines() {
        let [tag, options, a, b, sign] = line.split('\t').collect::<Vec<_>>().try_into().unwrap();
        let words: Vec<&str> = options.split(' ').collect();
        let find = |name: &str| {
            words
                .chunks(2)
                .find(|pair| pair[0] == name)
                .map(|pair| pair[1])
        };
        let of = resolve(&[tag], "en-US", &[("co", find("collation"))]);
        let tags = of.locale.tags();
        let kind = match find("usage") {
            Some("search") => "search",
            _ => of.values[0].as_deref().unwrap_or(usual_type(&tags)),
        };
        let mut collator = Collator::new(&tags, kind);
        collator.sensitivity = match find("sensitivity") {
            Some("base") => Sensitivity::Base,
            Some("accent") => Sensitivity::Accent,
            Some("case") => Sensitivity::Case,
            _ => Sensitivity::Variant,
        };
        collator.is_numeric = find("numeric").is_some();
        collator.case_first = match find("caseFirst") {
            Some("upper") => CaseFirst::Upper,
            Some("lower") => CaseFirst::Lower,
            Some(_) => CaseFirst::Neither,
            None => collator.case_first,
        };
        if let Some(ignores) = find("ignorePunctuation") {
            collator.ignores_punctuation = ignores == "true";
        }
        let own = collator.compare(&text(a), &text(b)) as i32;
        if own.to_string() != sign {
            wrong.push(format!("{line}\t{own}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {}\n{}",
        wrong.len(),
        all.lines().count(),
        wrong.join("\n")
    );
}
