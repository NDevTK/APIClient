//! The machine's font lookup beside fontconfig's own, where the machine has fontconfig's programs: what fc-scan says is in each font
//! file, and what fc-match answers for each family installed, the generic families and two hundred random names, each regular, bold
//! and italic, and in a few languages. fontconfig is asked here and nowhere else: a page's fonts are never its answer.
//!
//!   cargo test --profile host-dev -p apiclient-fonts --lib oracle -- --nocapture
//!
//! Three settings are read by both: the ones the environment leads to (FONTCONFIG_FILE's, or the system's), the built-in ones of a
//! machine with none, and font_settings.conf, which holds every kind of rule. The locale is the environment's. A row that differs is
//! printed, and fails the test where fontconfig is VERSION's, which the lookup is a port of.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::process::Command;

use crate::face::FontFace;
use crate::font_list::files;
use crate::languages::Orthographies;
use crate::matching::Machine;
use crate::pattern::{Object, Pattern, Value};
use crate::rules::substitute;
use crate::settings::{Settings, Surroundings};
use crate::sfnt;

/// What a pattern says of `object`, in the words of fontconfig's format of it.
fn said(p: &Pattern, object: Object) -> String {
    // printf's %g: six digits, and no zero at a fraction's end.
    let number = |n: f64| {
        let digits = n.abs().max(1.0).log10() as usize + 1;
        let text = format!("{n:.*}", 6usize.saturating_sub(digits));
        match text.contains('.') {
            true => text.trim_end_matches('0').trim_end_matches('.').to_owned(),
            false => format!("{n}"),
        }
    };
    let values = p.values(object).iter().map(|i| match &i.value {
        Value::Integer(i) => number(f64::from(*i)),
        Value::Double(d) => number(*d),
        Value::Range(a, b) => format!("[{} {}]", number(*a), number(*b)),
        Value::Text(t) => t.as_str().to_owned(),
        Value::Bool(b) => format!("{b:?}"),
        Value::Coverage(c) => {
            let hex = |r: &(u32, u32)| match r.0 == r.1 {
                true => format!("{:x}", r.0),
                false => format!("{:x}-{:x}", r.0, r.1),
            };
            c.ranges().iter().map(hex).collect::<Vec<_>>().join(" ")
        }
        Value::Languages(l) => l
            .names()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
            .join("|"),
        Value::Void => String::new(),
    });
    values.collect::<Vec<_>>().join(",")
}

/// The objects a record is compared by, and fontconfig's name of each.
const SCANNED: [(Object, &str); 20] = [
    (Object::INDEX, "index"),
    (Object::FAMILY, "family"),
    (Object::STYLE, "style"),
    (Object::FULLNAME, "fullname"),
    (Object::POSTSCRIPT_NAME, "postscriptname"),
    (Object::WEIGHT, "weight"),
    (Object::WIDTH, "width"),
    (Object::SLANT, "slant"),
    (Object::SIZE, "size"),
    (Object::PIXEL_SIZE, "pixelsize"),
    (Object::FOUNDRY, "foundry"),
    (Object::FONTFORMAT, "fontformat"),
    (Object::FONTVERSION, "fontversion"),
    (Object::OUTLINE, "outline"),
    (Object::SCALABLE, "scalable"),
    (Object::COLOR, "color"),
    (Object::SYMBOL, "symbol"),
    (Object::DECORATIVE, "decorative"),
    (Object::LANG, "lang"),
    (Object::CHARSET, "charset"),
];

/// What `program` of fontconfig's answers, on the settings in `file` or the environment's.
fn asked(file: Option<&Path>, program: &str, args: &[&str]) -> Option<String> {
    let mut command = Command::new(program);
    if let Some(file) = file {
        command.env("FONTCONFIG_FILE", file);
        // fontconfig keeps what it read of a directory with the rules on fonts that were then in force, so a cache is of one
        // settings file.
        let cache = std::env::temp_dir().join(format!("font-oracle-{}", std::process::id()));
        command.env("XDG_CACHE_HOME", cache);
    }
    let out = command.args(args).output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// A field of fc-scan's in this reader's words.
fn theirs(object: Object, text: &str) -> String {
    match object {
        Object::LANG => text
            .split('|')
            .filter(|l| !l.is_empty())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
            .join("|"),
        // Control characters are counted by fontconfig where their glyph has an outline, and by this reader never.
        Object::CHARSET => {
            let hex = |s: &str| u32::from_str_radix(s, 16).expect("a character");
            let kept = text.split(' ').filter(|r| !r.is_empty()).filter_map(|r| {
                let (a, b) = r.split_once('-').unwrap_or((r, r));
                let (a, b) = (hex(a).max(0x20), hex(b));
                (a <= b).then(|| {
                    if a == b {
                        format!("{a:x}")
                    } else {
                        format!("{a:x}-{b:x}")
                    }
                })
            });
            kept.collect::<Vec<_>>().join(" ")
        }
        _ => text.to_owned(),
    }
}

struct Told {
    rows: usize,
    wrong: Vec<String>,
}

fn scans(
    file: Option<&Path>,
    settings: &Settings,
    fonts: &HashMap<String, Vec<FontFace>>,
) -> Option<Told> {
    let mut told = Told {
        rows: 0,
        wrong: Vec::new(),
    };
    let format: Vec<String> = SCANNED.iter().map(|(_, n)| format!("%{{{n}}}")).collect();
    let format = format!("%{{variable}}\x1f{}\n\x1e", format.join("\x1f"));
    for (path, _) in files(settings) {
        let Some(path) = path.to_str() else { continue };
        let out = asked(file, "fc-scan", &["--format", &format, path])?;
        let mut all: Vec<Vec<&str>> = out
            .split('\x1e')
            .map(|r| r.trim_end_matches('\n').split('\x1f').collect())
            .collect();
        // A variable font's whole range, and a file of a kind that is no sfnt.
        all.retain(|r| r.len() == SCANNED.len() + 1 && r[0] == "False");
        let mut ours: Vec<Pattern> = fonts[path]
            .iter()
            .flat_map(|f| f.patterns(Path::new(path)))
            .collect();
        // fc-scan states a font after the settings' rules on fonts.
        ours.iter_mut()
            .for_each(|p| substitute(&settings.scanned, p));
        told.rows += 1;
        if ours.is_empty() && !path.ends_with("tf") && !path.ends_with(".ttc") {
            continue;
        }
        if all.len() != ours.len() {
            told.wrong.push(format!(
                "{path}: {} fonts, fontconfig {}",
                ours.len(),
                all.len()
            ));
            continue;
        }
        for (row, p) in all.iter().zip(&ours) {
            for ((object, name), field) in SCANNED.iter().zip(&row[1..]) {
                let (mine, theirs) = (said(p, *object), theirs(*object, field));
                if mine != theirs {
                    // From where a long list first differs.
                    let alike = mine
                        .chars()
                        .zip(theirs.chars())
                        .take_while(|(a, b)| a == b)
                        .count();
                    let cut = |s: &str| {
                        s.chars()
                            .skip(alike.saturating_sub(40))
                            .take(120)
                            .collect::<String>()
                    };
                    told.wrong.push(format!(
                        "{path} {name}: {:?}, fontconfig {:?}",
                        cut(&mine),
                        cut(&theirs)
                    ));
                }
            }
        }
    }
    Some(told)
}

/// Names like no installed one, the same at each run.
fn random_names(n: usize) -> Vec<String> {
    let mut state = 0x2545_f491_4f6c_dd1du64;
    let mut next = |below: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % below
    };
    let word = |next: &mut dyn FnMut(u64) -> u64| {
        let letters = (0..3 + next(7)).map(|_| char::from(b'a' + next(26) as u8));
        letters.collect::<String>()
    };
    (0..n)
        .map(|_| match next(3) {
            0 => word(&mut next),
            1 => format!("{} {}", word(&mut next), word(&mut next)),
            _ => format!("{} Sans", word(&mut next)),
        })
        .collect()
}

fn matches(file: Option<&Path>, machine: &Machine) -> Option<Told> {
    let mut names: BTreeSet<String> = BTreeSet::new();
    for f in machine.fonts() {
        names.extend(
            f.values(Object::FAMILY)
                .iter()
                .filter_map(|i| i.value.as_str())
                .map(str::to_owned),
        );
    }
    for generic in [
        "",
        "serif",
        "sans-serif",
        "sans",
        "monospace",
        "cursive",
        "fantasy",
        "system-ui",
        "emoji",
        "math",
        "ui-serif",
    ] {
        names.insert(generic.to_owned());
    }
    for known in [
        "Arial",
        "Helvetica",
        "Times New Roman",
        "Times",
        "Courier New",
        "Courier",
        "Calibri",
        "Cambria",
        "Georgia",
        "Verdana",
        "Segoe UI",
        "Roboto",
        "Inter",
        "MS Gothic",
        "SimSun",
        "Symbol",
    ] {
        names.insert(known.to_owned());
    }
    names.extend(random_names(200));
    let mut told = Told {
        rows: 0,
        wrong: Vec::new(),
    };
    for name in &names {
        for (weight, slant, width, lang) in [
            (80, 0, 100, ""),
            (200, 0, 100, ""),
            (80, 100, 100, ""),
            (50, 110, 75, ""),
            (80, 0, 100, "ja"),
            (80, 0, 100, "ar"),
            (80, 0, 100, "zh-hk"),
        ] {
            let mut p = Pattern::default();
            if !name.is_empty() {
                p.add(Object::FAMILY, Value::text(name));
            }
            let escaped: String = name
                .chars()
                .flat_map(|c| ("\\-:,".contains(c)).then_some('\\').into_iter().chain([c]))
                .collect();
            let mut text = format!("{escaped}:weight={weight}:slant={slant}:width={width}");
            p.add(Object::WEIGHT, Value::Integer(weight));
            p.add(Object::SLANT, Value::Integer(slant));
            p.add(Object::WIDTH, Value::Integer(width));
            if !lang.is_empty() {
                text += &format!(":lang={lang}");
                p.add(
                    Object::LANG,
                    Value::Languages(crate::languages::LangSet::of(lang).into()),
                );
            }
            let out = asked(file, "fc-match", &["--format", "%{file}#%{index}", &text])?;
            let mine = machine.nearest_to(p).map(|f| {
                let f = &machine.fonts()[f];
                format!("{}#{}", said(f, Object::FILE), said(f, Object::INDEX))
            });
            told.rows += 1;
            if mine.as_deref() != Some(out.as_str()) {
                told.wrong.push(format!(
                    "{text}: {}, fontconfig {out}",
                    mine.unwrap_or_default()
                ));
            }
        }
    }
    // Every font in its order, which character fallback goes through.
    for (text, lang) in [
        (":lang=ja:scalable=true", "ja"),
        (":lang=ko:scalable=true", "ko"),
        (":lang=hi:scalable=true", "hi"),
        (":scalable=true", ""),
    ] {
        let mut p = Pattern::default();
        if !lang.is_empty() {
            p.add(
                Object::LANG,
                Value::Languages(crate::languages::LangSet::of(lang).into()),
            );
        }
        p.add(Object::SCALABLE, Value::Bool(true.into()));
        let out = asked(
            file,
            "fc-match",
            &["-a", "--format", "%{variable} %{file}#%{index}\n", text],
        )?;
        // A Type 1 font, which no page is laid out in here, is none of ours.
        let ours = |l: &&str| !l.contains(".pf") && !l.contains(".pcf");
        let theirs: Vec<&str> = out
            .lines()
            .filter_map(|l| l.strip_prefix("False "))
            .filter(ours)
            .collect();
        let mine: Vec<String> = machine
            .all_nearest_to(p)
            .into_iter()
            .map(|f| {
                let f = &machine.fonts()[f];
                format!("{}#{}", said(f, Object::FILE), said(f, Object::INDEX))
            })
            .collect();
        told.rows += 1;
        if mine != theirs {
            let at = mine
                .iter()
                .zip(&theirs)
                .position(|(a, b)| a != b)
                .unwrap_or(mine.len().min(theirs.len()));
            told.wrong.push(format!(
                "{text}: {} of {} fonts in order, then {:?}, fontconfig {:?}",
                at,
                theirs.len(),
                mine.get(at),
                theirs.get(at)
            ));
        }
    }
    Some(told)
}

/// Both on one kind of settings, None where the machine has no fontconfig. Answers how many rows differ.
fn compare(name: &str, file: Option<&Path>) -> Option<usize> {
    let mut around = Surroundings::of_the_process();
    if let Some(file) = file {
        around.file = Some(file.to_owned());
    }
    let settings = Settings::read(&around);
    println!(
        "{name}: {} rules, {} on fonts, unread {:?}, refused {:?}, fonts in {:?}",
        settings.asked.len(),
        settings.scanned.len(),
        settings.unread,
        settings.refused,
        settings.dirs
    );
    let orthographies = Orthographies::read();
    let mut fonts = HashMap::new();
    let mut patterns = Vec::new();
    for (path, _) in files(&settings) {
        let faces = crate::font_list::open(&path).map(|(f, _)| sfnt::read(&f, &orthographies));
        let faces = faces.unwrap_or_default();
        patterns.extend(faces.iter().flat_map(|f| f.patterns(&path)));
        fonts.insert(path.to_string_lossy().into_owned(), faces);
    }
    let scanned = scans(file, &settings, &fonts)?;
    let machine = Machine::new(settings, patterns.into_iter());
    let matched = matches(file, &machine).expect("fc-match beside fc-scan");
    let wrong: Vec<&String> = scanned.wrong.iter().chain(&matched.wrong).collect();
    for row in &wrong {
        println!("  {row}");
    }
    println!(
        "{name}: {} fonts; {} files scanned, {} fields differ; {} questions, {} differ",
        machine.fonts().len(),
        scanned.rows,
        scanned.wrong.len(),
        matched.rows,
        matched.wrong.len()
    );
    Some(wrong.len())
}

const VERSION: &str = "2.15.";

#[test]
fn oracle() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let built_in = here.join("src/built_in.conf");
    let written = here.join("../../testing/native/font_settings.conf");
    let mut wrong = 0;
    for (name, file) in [
        ("the environment's settings", None),
        ("the built-in settings", Some(built_in.as_path())),
        ("font_settings.conf", Some(written.as_path())),
    ] {
        let Some(n) = compare(name, file) else {
            println!("font oracle: this machine has no fc-scan, and nothing was compared");
            return;
        };
        wrong += n;
    }
    let _ = std::fs::remove_dir_all(
        std::env::temp_dir().join(format!("font-oracle-{}", std::process::id())),
    );
    let version = Command::new("fc-match").arg("--version").output();
    let version = version.expect("fc-match beside fc-scan");
    let version = [version.stdout, version.stderr].concat();
    let version = String::from_utf8_lossy(&version);
    if !version.contains(VERSION) {
        println!(
            "font oracle: {} is no {VERSION}x, and no row fails",
            version.trim()
        );
        return;
    }
    assert_eq!(wrong, 0, "the lookup answers other than fontconfig");
}
