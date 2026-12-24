//! The person's font settings: fonts.conf and what it includes, where a machine has them, and the built-in ones where it has none.
//! They are the machine's own files, read in the zone, and still input: a file that is malformed, too large or no file is
//! refused with why, and the rest stand. (fontconfig gives up all of them for one it cannot read.) What is read of them is what
//! chooses a face: the directories, the fonts taken and left out, and the rules on a pattern and on a font as it is read.
//!
//! Named residual. Not covered: rules on what this reader has no value of (UNREAD), and an element it does not know, which are
//! passed over and counted. Next diff builds: a font's spacing (its advances), layout features and hinting read beside its names,
//! and the comparisons by them. Absence shows as: `unread` in the visit's @FONTTABLE record.

use std::collections::{BTreeMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sha2::{Digest, Sha256};

use crate::coverage::{Coverage, LAST};
use crate::languages::{LangSet, normalized};
use crate::pattern::{Binding, Object, Pattern, Truth, Value};
use crate::rules::{Change, Compare, Edit, Expr, Join, Mode, Rule, Step, Test, Which};
use crate::text::glob;
use crate::xml::{self, Element};

/// Where fontconfig's own build looks for its settings.
const SYSTEM: &str = "/etc/fonts";
/// The settings of a machine with none.
const BUILT_IN: &str = include_str!("built_in.conf");

/// The largest settings file read, the most of them, and the most in one another: a system's are some forty of a few kilobytes,
/// three deep.
const FILE_MAX: u64 = 4 << 20;
const FILES_MAX: usize = 4096;
const INCLUDES_MAX: usize = 64;

/// The objects a font has no value of here, or a pattern's value of which is compared with none.
const UNREAD: [Object; 5] = [
    Object::SPACING,
    Object::CAPABILITY,
    Object::FONT_HAS_HINT,
    Object::HASH,
    Object::RASTERIZER,
];

/// What the settings are a function of besides their files: the process's environment, or a test's own.
#[derive(Clone, Debug, Default)]
pub struct Surroundings {
    pub home: Option<PathBuf>,
    pub config_home: Option<PathBuf>,
    pub data_home: Option<PathBuf>,
    pub data_dirs: Vec<PathBuf>,
    /// FONTCONFIG_FILE and the directories of FONTCONFIG_PATH.
    pub file: Option<PathBuf>,
    pub path: Vec<PathBuf>,
    /// The person's languages, most wanted first (FcGetDefaultLangs).
    pub languages: Vec<String>,
}

impl Surroundings {
    /// Of the process: the XDG base directories (XDG Base Directory Specification "Environment variables"), fontconfig's own
    /// variables and the locale.
    pub fn of_the_process() -> Surroundings {
        let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
        let dirs = |v: OsString| std::env::split_paths(&v).collect::<Vec<_>>();
        let home = var("HOME").map(PathBuf::from);
        let under_home = |dir: &str| home.as_ref().map(|h| h.join(dir));
        Surroundings {
            config_home: var("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .or_else(|| under_home(".config")),
            data_home: var("XDG_DATA_HOME")
                .map(PathBuf::from)
                .or_else(|| under_home(".local/share")),
            data_dirs: var("XDG_DATA_DIRS").map_or_else(
                || vec!["/usr/local/share".into(), "/usr/share".into()],
                dirs,
            ),
            file: var("FONTCONFIG_FILE").map(PathBuf::from),
            path: var("FONTCONFIG_PATH").map(dirs).unwrap_or_default(),
            languages: languages_of(|name| var(name).map(|v| v.to_string_lossy().into_owned())),
            home,
        }
    }
}

/// FcGetDefaultLangs: of the first of its variables that says something, each language of its list. A LC_CTYPE of `UTF-8` alone
/// says none.
fn languages_of(var: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let said = var("FC_LANG")
        .or_else(|| var("LC_ALL"))
        .or_else(|| var("LC_CTYPE").filter(|v| !v.eq_ignore_ascii_case("UTF-8")))
        .or_else(|| var("LANG"));
    let mut langs = Vec::new();
    for lang in said.iter().flat_map(|s| s.split(':')) {
        if let Some(l) = normalized(lang).filter(|l| !langs.contains(l)) {
            langs.push(l);
        }
    }
    if langs.is_empty() {
        langs.push("en".to_owned());
    }
    langs
}

/// What rules are on: a pattern asked for, or a font as it is read (FcMatchKind).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Asked,
    Font,
}

/// Fonts named by where their file is or by what they are.
#[derive(Debug, Default)]
struct Selector {
    globs: Vec<Vec<u8>>,
    patterns: Vec<Pattern>,
}

impl Selector {
    fn has_file(&self, path: &Path) -> bool {
        let path = path.as_os_str().as_encoded_bytes();
        self.globs.iter().any(|g| glob(g, path))
    }

    fn has_font(&self, font: &Pattern) -> bool {
        self.patterns.iter().any(|p| lists(p, font))
    }
}

/// FcListPatternMatchAny: whether each object of `p` has each of its values in `font`.
pub fn lists(p: &Pattern, font: &Pattern) -> bool {
    p.fields().iter().all(|(object, wanted)| {
        *object == Object::NAMELANG
            || wanted.iter().all(|w| {
                font.values(*object)
                    .iter()
                    .any(|has| crate::rules::compare(&has.value, Compare::Listing, true, &w.value))
            })
    })
}

#[derive(Debug, Default)]
pub struct Settings {
    /// Where fonts are, in order.
    pub dirs: Vec<PathBuf>,
    /// The person's languages.
    pub languages: Vec<String>,
    /// The rules on a pattern asked for, and on a font as it is read.
    pub asked: Vec<Rule>,
    pub scanned: Vec<Rule>,
    accept: Selector,
    reject: Selector,
    /// What was passed over, by what it is, with how often.
    pub unread: BTreeMap<String, u32>,
    /// The files that were refused, with why.
    pub refused: Vec<String>,
    /// The hash of every file and of the languages.
    pub hash: [u8; 32],
}

/// A reading of settings.
struct Reading<'a> {
    around: &'a Surroundings,
    settings: Settings,
    made_up: Vec<String>,
    /// The files read, by where they really are, so that none is read twice.
    seen: HashSet<PathBuf>,
    hash: Sha256,
}

impl Settings {
    /// The machine's settings, or the built-in ones where it has none that can be read.
    pub fn read(around: &Surroundings) -> Settings {
        let mut r = Reading::new(around);
        let main = around.file.clone().unwrap_or_else(|| "fonts.conf".into());
        if r.found(&main).is_some() {
            r.include(&main, false, 0);
            if !r.settings.dirs.is_empty() {
                return r.done();
            }
            r.settings
                .refused
                .push(format!("{}: it names no font directory", main.display()));
        }
        let refused = r.settings.refused;
        let mut r = Reading::new(around);
        r.settings.refused = refused;
        r.document(BUILT_IN.as_bytes(), Path::new("the built-in settings"), 0)
            .expect("the built-in settings are well formed");
        r.done()
    }

    /// FcConfigAcceptFilename, of a font file or a directory of them.
    pub fn accepts_file(&self, path: &Path) -> bool {
        self.accept.has_file(path) || !self.reject.has_file(path)
    }

    /// FcConfigAcceptFont.
    pub fn accepts_font(&self, font: &Pattern) -> bool {
        self.accept.has_font(font) || !self.reject.has_font(font)
    }
}

/// strtol of the whole of `s`, base 0.
fn integer(s: &str) -> Option<i32> {
    let s = s.trim_start();
    let (negative, s) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let hex = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X"));
    let (digits, base) = match hex {
        Some(h) => (h, 16),
        None if s.len() > 1 && s.starts_with('0') => (&s[1..], 8),
        None => (s, 10),
    };
    if !digits.starts_with(|c: char| c.is_digit(base)) {
        return None;
    }
    let v = i64::from_str_radix(digits, base).ok()?;
    i32::try_from(if negative { -v } else { v }).ok()
}

/// FcNameBool.
fn truth(s: &str) -> Option<Truth> {
    let lower = s.to_ascii_lowercase();
    let mut c = lower.chars();
    match (c.next()?, c.next()) {
        ('t' | 'y' | '1', _) | ('o', Some('n')) => Some(Truth::True),
        ('f' | 'n' | '0', _) | ('o', Some('f')) => Some(Truth::False),
        ('d' | 'x' | '2', _) | ('o', Some('r')) => Some(Truth::DontCare),
        _ => None,
    }
}

/// fcname.c's _FcBaseConstants, without the names whose value is that of true: the first of a name is what it stands for.
const CONSTANTS: [(&str, i32); 48] = [
    ("thin", 0),
    ("extralight", 40),
    ("ultralight", 40),
    ("demilight", 55),
    ("semilight", 55),
    ("light", 50),
    ("book", 75),
    ("regular", 80),
    ("normal", 80),
    ("medium", 100),
    ("demibold", 180),
    ("semibold", 180),
    ("bold", 200),
    ("extrabold", 205),
    ("ultrabold", 205),
    ("black", 210),
    ("heavy", 210),
    ("extrablack", 215),
    ("ultrablack", 215),
    ("roman", 0),
    ("italic", 100),
    ("oblique", 110),
    ("ultracondensed", 50),
    ("extracondensed", 63),
    ("condensed", 75),
    ("semicondensed", 87),
    ("semiexpanded", 113),
    ("expanded", 125),
    ("extraexpanded", 150),
    ("ultraexpanded", 200),
    ("proportional", 0),
    ("dual", 90),
    ("mono", 100),
    ("charcell", 110),
    ("unknown", 0),
    ("rgb", 1),
    ("bgr", 2),
    ("vrgb", 3),
    ("vbgr", 4),
    ("none", 5),
    ("hintnone", 0),
    ("hintslight", 1),
    ("hintmedium", 2),
    ("hintfull", 3),
    ("lcdnone", 0),
    ("lcddefault", 1),
    ("lcdlight", 2),
    ("lcdlegacy", 3),
];

/// And those whose value is that of true.
const TRUE_CONSTANTS: [&str; 11] = [
    "antialias",
    "hinting",
    "verticallayout",
    "autohint",
    "globaladvance",
    "outline",
    "scalable",
    "minspace",
    "embolden",
    "embeddedbitmap",
    "decorative",
];

fn constant(name: &str) -> Option<i32> {
    let named = CONSTANTS.iter().find(|c| c.0.eq_ignore_ascii_case(name));
    named.map(|c| c.1).or_else(|| {
        TRUE_CONSTANTS
            .iter()
            .any(|c| c.eq_ignore_ascii_case(name))
            .then_some(1)
    })
}

fn comparison(name: &str) -> Option<Compare> {
    Some(match name {
        "eq" => Compare::Equal,
        "not_eq" => Compare::NotEqual,
        "less" => Compare::Less,
        "less_eq" => Compare::LessEqual,
        "more" => Compare::More,
        "more_eq" => Compare::MoreEqual,
        "contains" => Compare::Contains,
        "not_contains" => Compare::NotContains,
        _ => return None,
    })
}

impl<'a> Reading<'a> {
    fn new(around: &'a Surroundings) -> Reading<'a> {
        Reading {
            around,
            settings: Settings::default(),
            made_up: Vec::new(),
            seen: HashSet::new(),
            hash: Sha256::new(),
        }
    }

    fn done(mut self) -> Settings {
        for lang in &self.around.languages {
            self.hash.update(lang.as_bytes());
            self.hash.update([0]);
        }
        self.settings.languages = self.around.languages.clone();
        self.settings.hash = self.hash.finalize().into();
        self.settings
    }

    fn unread(&mut self, what: String) {
        *self.settings.unread.entry(what).or_default() += 1;
    }

    fn refuse(&mut self, path: &Path, why: &str) {
        let line = format!("{}: {why}", path.display());
        self.settings.refused.push(line);
    }

    /// `~` at the front of a path is the person's home.
    fn at_home(&self, path: &str) -> Option<PathBuf> {
        match path.strip_prefix('~') {
            Some(rest) => {
                let home = self.around.home.as_ref()?;
                Some(home.join(rest.trim_start_matches('/')))
            }
            None => Some(path.into()),
        }
    }

    /// FcConfigGetFilename: where the settings file or directory `name` is.
    fn found(&self, name: &Path) -> Option<PathBuf> {
        let named = name.to_str().and_then(|n| self.at_home(n));
        let named = named.unwrap_or_else(|| name.to_owned());
        if named.is_absolute() {
            return named.exists().then_some(named);
        }
        let dirs = self.around.path.iter().map(PathBuf::as_path);
        dirs.chain([Path::new(SYSTEM)])
            .map(|d| d.join(&named))
            .find(|p| p.exists())
    }

    fn include(&mut self, name: &Path, may_be_missing: bool, depth: usize) {
        let Some(path) = self.found(name) else {
            if !may_be_missing {
                self.refuse(name, "it is not there");
            }
            return;
        };
        let real = match fs::canonicalize(&path) {
            Ok(real) => real,
            Err(e) => return self.refuse(&path, &e.to_string()),
        };
        if self.seen.contains(&real) {
            return;
        }
        if depth == INCLUDES_MAX || self.seen.len() == FILES_MAX {
            return self.refuse(&path, "it is one include too many");
        }
        self.seen.insert(real.clone());
        if real.is_dir() {
            let listed = match fs::read_dir(&path) {
                Ok(d) => d,
                Err(e) => return self.refuse(&path, &e.to_string()),
            };
            let of_settings = |n: &OsStr| {
                let n = n.as_encoded_bytes();
                n[0].is_ascii_digit() && n.len() > 5 && n.ends_with(b".conf")
            };
            let mut names: Vec<OsString> = listed
                .flatten()
                .map(|e| e.file_name())
                .filter(|n| of_settings(n))
                .collect();
            names.sort();
            for n in names {
                self.include(&path.join(n), may_be_missing, depth + 1);
            }
            return;
        }
        let read = || -> Result<Vec<u8>, String> {
            let io = |e: std::io::Error| e.to_string();
            // Opening what is no regular file could wait for ever.
            if !fs::metadata(&real).map_err(io)?.is_file() {
                return Err("it is no file".to_owned());
            }
            let mut bytes = Vec::new();
            let file = fs::File::open(&real).map_err(io)?;
            file.take(FILE_MAX + 1)
                .read_to_end(&mut bytes)
                .map_err(io)?;
            if bytes.len() as u64 > FILE_MAX {
                return Err("it is larger than settings are".to_owned());
            }
            Ok(bytes)
        };
        let done = read().and_then(|bytes| self.document(&bytes, &real, depth));
        if let Err(why) = done {
            self.refuse(&path, &why);
        }
    }

    /// One file, which is at `path`.
    fn document(&mut self, bytes: &[u8], path: &Path, depth: usize) -> Result<(), String> {
        let root = xml::read(bytes)?;
        if root.name != "fontconfig" {
            return Err(format!("a <{}> where <fontconfig> stands", root.name));
        }
        self.hash.update((bytes.len() as u64).to_le_bytes());
        self.hash.update(bytes);
        for e in root.elements() {
            match e.name.as_str() {
                "dir" | "remap-dir" => self.dir(e, path),
                "reset-dirs" => self.settings.dirs.clear(),
                "include" => {
                    let missing = e.attribute("ignore_missing").and_then(truth);
                    let missing = missing.is_some_and(|t| t != Truth::False);
                    let name = PathBuf::from(e.text());
                    match (e.attribute("prefix"), &self.around.config_home) {
                        (Some("xdg"), Some(home)) => {
                            self.include(&home.join(name), missing, depth + 1);
                        }
                        (Some("xdg"), None) => {}
                        _ => self.include(&name, missing, depth + 1),
                    }
                }
                "match" => self.rule(e),
                "alias" => self.alias(e),
                "selectfont" => self.select(e),
                "description" | "cachedir" | "cache" | "config" => {}
                name if name.starts_with("its:") => {}
                name => self.unread(format!("<{name}>")),
            }
        }
        Ok(())
    }

    fn dir(&mut self, e: &Element, file: &Path) {
        let named = e.text();
        let mut dirs = Vec::new();
        match e.attribute("prefix") {
            Some("xdg") => {
                dirs.extend(self.around.data_home.iter().map(|d| d.join(&named)));
                dirs.extend(self.around.data_dirs.iter().map(|d| d.join(&named)));
            }
            Some("relative") => dirs.extend(file.parent().map(|d| d.join(&named))),
            _ => dirs.extend(self.at_home(&named)),
        }
        for dir in dirs {
            // A path from the process's own directory would be another one at each start.
            if named.is_empty() || !dir.is_absolute() {
                self.unread("<dir> of no place".to_owned());
            } else if !self.settings.dirs.contains(&dir) {
                self.settings.dirs.push(dir);
            }
        }
    }

    fn object(&mut self, name: &str) -> Object {
        Object::named(name, &mut self.made_up)
    }

    /// FcParseTest's, FcParseEdit's and the operators' operand `e`; None for what is none, which is counted.
    fn expr(&mut self, e: &Element, on: Target) -> Option<Expr> {
        let text = || e.text();
        let is = |v| Some(Expr::Is(v));
        let read = match e.name.as_str() {
            "int" => integer(&text()).and_then(|i| is(Value::Integer(i))),
            "double" => {
                let number = text().trim_start().parse().ok();
                number.and_then(|d| is(Value::Double(d)))
            }
            "string" | "family" => is(Value::text(&text())),
            "bool" => truth(&text()).and_then(|t| is(Value::Bool(t))),
            "const" => constant(&text()).and_then(|c| is(Value::Integer(c))),
            "matrix" => is(Value::Void),
            "range" => {
                let ends: Vec<Expr> = e.elements().filter_map(|c| self.expr(c, on)).collect();
                match ends.as_slice() {
                    [Expr::Is(a), Expr::Is(b)] => match (a.number(), b.number()) {
                        (Some(a), Some(b)) if a <= b => is(Value::Range(a, b)),
                        _ => None,
                    },
                    _ => None,
                }
            }
            "charset" => {
                let mut ranges = Vec::new();
                for part in e.elements() {
                    let value = self.expr(part, on);
                    if let Some((a, b)) = value.and_then(|v| match v {
                        Expr::Is(v) => v.ends(),
                        _ => None,
                    }) {
                        ranges.push(((a as u32).min(LAST), (b as u32).min(LAST)));
                    }
                }
                (!ranges.is_empty())
                    .then(|| Expr::Is(Value::Coverage(Arc::new(Coverage::of(ranges)))))
            }
            "langset" => {
                let mut set = LangSet::default();
                e.elements()
                    .filter(|c| c.name == "string")
                    .for_each(|c| set.add(&c.text()));
                is(Value::Languages(Arc::new(set)))
            }
            // A pattern asked for has no font to ask.
            "name" if on == Target::Asked && e.attribute("target") == Some("font") => {
                is(Value::Void)
            }
            "name" => Some(Expr::Of(self.object(&text()))),
            name => {
                let mut parts: Vec<Expr> = Vec::new();
                for part in e.elements() {
                    parts.push(self.expr(part, on)?);
                }
                operation(name, parts)
            }
        };
        if read.is_none() {
            self.unread(format!("<{}> of no value", e.name));
        }
        read
    }

    /// The values a test or an edit states; None where one is none.
    fn exprs(&mut self, e: &Element, on: Target) -> Option<Vec<Expr>> {
        e.elements().map(|c| self.expr(c, on)).collect()
    }

    fn test(&mut self, e: &Element, on: Target) -> Option<Test> {
        let which = match e.attribute("qual") {
            None | Some("any") => Which::Any,
            Some("all") => Which::All,
            Some("first") => Which::First,
            Some("not_first") => Which::NotFirst,
            Some(_) => return None,
        };
        let marks = match e.attribute("target") {
            None | Some("default") => true,
            Some("pattern") => on == Target::Asked,
            Some("scan") => on == Target::Font,
            Some(_) => false,
        };
        let values = self.exprs(e, on)?;
        Some(Test {
            object: self.object(e.attribute("name")?),
            which,
            compare: match e.attribute("compare") {
                Some(name) => comparison(name)?,
                None => Compare::Equal,
            },
            ignore_blanks: e.attribute("ignore-blanks").and_then(truth) == Some(Truth::True),
            values: (!values.is_empty()).then_some(values)?,
            marks,
        })
    }

    fn edit(&mut self, e: &Element, on: Target) -> Option<Edit> {
        let mode = match e.attribute("mode") {
            None | Some("assign") => Mode::Assign,
            Some("assign_replace") => Mode::AssignReplace,
            Some("prepend") => Mode::Prepend,
            Some("prepend_first") => Mode::PrependFirst,
            Some("append") => Mode::Append,
            Some("append_last") => Mode::AppendLast,
            Some("delete") => Mode::Delete,
            Some("delete_all") => Mode::DeleteAll,
            Some(_) => return None,
        };
        let object = self.object(e.attribute("name")?);
        if on == Target::Font && !object.is_builtin() {
            return None;
        }
        Some(Edit {
            object,
            mode,
            values: self.exprs(e, on)?,
            binding: binding(e)?,
        })
    }

    /// FcParseMatch. A rule on a font already chosen (`target="font"`) says how it is drawn, and chooses none.
    fn rule(&mut self, e: &Element) {
        let on = match e.attribute("target") {
            None | Some("pattern") => Target::Asked,
            Some("scan") => Target::Font,
            Some("font") => return,
            Some(_) => return self.unread("<match> of another target".to_owned()),
        };
        let mut rule = Rule::new();
        for step in e.elements() {
            let read = match step.name.as_str() {
                "test" => self.test(step, on).map(Step::Test),
                "edit" => self.edit(step, on).map(Step::Edit),
                _ => None,
            };
            let Some(read) = read else {
                return self.unread("<match> with a part of no meaning".to_owned());
            };
            let (object, read_by_none) = match &read {
                Step::Test(t) => (t.object, on == Target::Font),
                Step::Edit(e) => (e.object, true),
            };
            if UNREAD.contains(&object) && read_by_none {
                let name = step.attribute("name").expect("a step with an object");
                return self.unread(format!("<match> on {name}"));
            }
            rule.push(read);
        }
        match on {
            Target::Asked => self.settings.asked.push(rule),
            Target::Font => self.settings.scanned.push(rule),
        }
    }

    /// FcParseAlias: a family's `prefer` before it, its `accept` behind it and its `default` last.
    fn alias(&mut self, e: &Element) {
        let mut rule = Rule::new();
        let mut names = Vec::new();
        for part in e.elements() {
            match part.name.as_str() {
                "family" => names.push(Expr::Is(Value::text(&part.text()))),
                "test" => match self.test(part, Target::Asked) {
                    Some(t) => rule.push(Step::Test(t)),
                    None => return self.unread("<alias> with a test of no meaning".to_owned()),
                },
                "prefer" | "accept" | "default" => {}
                name => self.unread(format!("<{name}> in <alias>")),
            }
        }
        let Some(binding) = binding(e).filter(|_| !names.is_empty()) else {
            return self.unread("<alias> of no family".to_owned());
        };
        rule.push(Step::Test(Test {
            object: Object::FAMILY,
            which: Which::Any,
            compare: Compare::Equal,
            ignore_blanks: true,
            values: names,
            marks: true,
        }));
        for (name, mode) in [
            ("prefer", Mode::Prepend),
            ("accept", Mode::Append),
            ("default", Mode::AppendLast),
        ] {
            let Some(list) = e.elements().find(|p| p.name == name) else {
                continue;
            };
            let families = list.elements().filter(|f| f.name == "family");
            rule.push(Step::Edit(Edit {
                object: Object::FAMILY,
                mode,
                values: families.map(|f| Expr::Is(Value::text(&f.text()))).collect(),
                binding,
            }));
        }
        self.settings.asked.push(rule);
    }

    fn select(&mut self, e: &Element) {
        for list in e.elements() {
            let accept = match list.name.as_str() {
                "acceptfont" => true,
                "rejectfont" => false,
                name => {
                    self.unread(format!("<{name}> in <selectfont>"));
                    continue;
                }
            };
            for one in list.elements() {
                let mut selected = Selector::default();
                match one.name.as_str() {
                    "glob" => {
                        let path = self.at_home(&one.text());
                        let bytes = path.map(|p| p.into_os_string().into_encoded_bytes());
                        selected.globs.extend(bytes);
                    }
                    "pattern" => match self.font(one) {
                        Some(p) => selected.patterns.push(p),
                        None => self.unread("<pattern> of no meaning".to_owned()),
                    },
                    name => self.unread(format!("<{name}> in <selectfont>")),
                }
                let into = match accept {
                    true => &mut self.settings.accept,
                    false => &mut self.settings.reject,
                };
                into.globs.append(&mut selected.globs);
                into.patterns.append(&mut selected.patterns);
            }
        }
    }

    /// FcParsePattern; None where a part of it is none, or is on what fonts have no value of here.
    fn font(&mut self, e: &Element) -> Option<Pattern> {
        let mut p = Pattern::default();
        for part in e.elements() {
            let object = self.object(part.attribute("name").filter(|_| part.name == "patelt")?);
            if UNREAD.contains(&object) {
                return None;
            }
            for value in self.exprs(part, Target::Font)? {
                match value {
                    Expr::Is(v) if object.takes(&v) => p.add(object, v),
                    _ => return None,
                }
            }
        }
        Some(p)
    }
}

fn binding(e: &Element) -> Option<Binding> {
    match e.attribute("binding") {
        None | Some("weak") => Some(Binding::Weak),
        Some("strong") => Some(Binding::Strong),
        Some("same") => Some(Binding::Same),
        Some(_) => None,
    }
}

/// The operator `name` over `parts`. One of two operands takes any number of them from the right, and is its operand where it has
/// one alone (FcPopBinary).
fn operation(name: &str, mut parts: Vec<Expr>) -> Option<Expr> {
    let join = match name {
        "or" => Join::Or,
        "and" => Join::And,
        "plus" => Join::Plus,
        "minus" => Join::Minus,
        "times" => Join::Times,
        "divide" => Join::Divide,
        "if" => {
            let [c, a, b]: [Expr; 3] = parts.try_into().ok()?;
            return Some(Expr::If(Box::new((c, a, b))));
        }
        _ => {
            let change = match name {
                "not" => Change::Not,
                "floor" => Change::Floor,
                "ceil" => Change::Ceil,
                "round" => Change::Round,
                "trunc" => Change::Trunc,
                _ => {
                    let compare = comparison(name)?;
                    let fold = |b, a| Expr::Compare(compare, Box::new((a, b)));
                    return parts.into_iter().rev().reduce(fold);
                }
            };
            return Some(Expr::Change(change, Box::new(parts.pop()?)));
        }
    };
    let fold = |b, a| Expr::Join(join, Box::new((a, b)));
    parts.into_iter().rev().reduce(fold)
}
