//! The Encoding Standard, <https://encoding.spec.whatwg.org/>: §4.2 Names and labels, §6 Hooks for standards, and the decoder and the encoder of
//! each encoding (§8 to §14).
//!
//! A decoder takes its bytes in pieces of any size. All that it keeps between two is in one number, so that a path's state can hold it.

mod decode;
mod encode;
mod index;

pub use decode::Decoder;
pub use encode::{Encoder, encoded};

/// One of the standard's encodings, UTF-8 where nothing else is said.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Encoding(u8);

/// §4.2 Names and labels: the name and the labels of each.
#[rustfmt::skip]
const ENCODINGS: [(&str, &str); 40] = [
    ("UTF-8", "unicode-1-1-utf-8 unicode11utf8 unicode20utf8 utf-8 utf8 x-unicode20utf8"),
    ("IBM866", "866 cp866 csibm866 ibm866"),
    ("ISO-8859-2", "csisolatin2 iso-8859-2 iso-ir-101 iso8859-2 iso88592 iso_8859-2 iso_8859-2:1987 l2 latin2"),
    ("ISO-8859-3", "csisolatin3 iso-8859-3 iso-ir-109 iso8859-3 iso88593 iso_8859-3 iso_8859-3:1988 l3 latin3"),
    ("ISO-8859-4", "csisolatin4 iso-8859-4 iso-ir-110 iso8859-4 iso88594 iso_8859-4 iso_8859-4:1988 l4 latin4"),
    ("ISO-8859-5", "csisolatincyrillic cyrillic iso-8859-5 iso-ir-144 iso8859-5 iso88595 iso_8859-5 iso_8859-5:1988"),
    ("ISO-8859-6", "arabic asmo-708 csiso88596e csiso88596i csisolatinarabic ecma-114 iso-8859-6 iso-8859-6-e iso-8859-6-i iso-ir-127 iso8859-6 iso88596 iso_8859-6 iso_8859-6:1987"),
    ("ISO-8859-7", "csisolatingreek ecma-118 elot_928 greek greek8 iso-8859-7 iso-ir-126 iso8859-7 iso88597 iso_8859-7 iso_8859-7:1987 sun_eu_greek"),
    ("ISO-8859-8", "csiso88598e csisolatinhebrew hebrew iso-8859-8 iso-8859-8-e iso-ir-138 iso8859-8 iso88598 iso_8859-8 iso_8859-8:1988 visual"),
    ("ISO-8859-8-I", "csiso88598i iso-8859-8-i logical"),
    ("ISO-8859-10", "csisolatin6 iso-8859-10 iso-ir-157 iso8859-10 iso885910 l6 latin6"),
    ("ISO-8859-13", "iso-8859-13 iso8859-13 iso885913"),
    ("ISO-8859-14", "iso-8859-14 iso8859-14 iso885914"),
    ("ISO-8859-15", "csisolatin9 iso-8859-15 iso8859-15 iso885915 iso_8859-15 l9"),
    ("ISO-8859-16", "iso-8859-16"),
    ("KOI8-R", "cskoi8r koi koi8 koi8-r koi8_r"),
    ("KOI8-U", "koi8-ru koi8-u"),
    ("macintosh", "csmacintosh mac macintosh x-mac-roman"),
    ("windows-874", "dos-874 iso-8859-11 iso8859-11 iso885911 tis-620 windows-874"),
    ("windows-1250", "cp1250 windows-1250 x-cp1250"),
    ("windows-1251", "cp1251 windows-1251 x-cp1251"),
    ("windows-1252", "ansi_x3.4-1968 ascii cp1252 cp819 csisolatin1 ibm819 iso-8859-1 iso-ir-100 iso8859-1 iso88591 iso_8859-1 iso_8859-1:1987 l1 latin1 us-ascii windows-1252 x-cp1252"),
    ("windows-1253", "cp1253 windows-1253 x-cp1253"),
    ("windows-1254", "cp1254 csisolatin5 iso-8859-9 iso-ir-148 iso8859-9 iso88599 iso_8859-9 iso_8859-9:1989 l5 latin5 windows-1254 x-cp1254"),
    ("windows-1255", "cp1255 windows-1255 x-cp1255"),
    ("windows-1256", "cp1256 windows-1256 x-cp1256"),
    ("windows-1257", "cp1257 windows-1257 x-cp1257"),
    ("windows-1258", "cp1258 windows-1258 x-cp1258"),
    ("x-mac-cyrillic", "x-mac-cyrillic x-mac-ukrainian"),
    ("GBK", "chinese csgb2312 csiso58gb231280 gb2312 gb_2312 gb_2312-80 gbk iso-ir-58 x-gbk"),
    ("gb18030", "gb18030"),
    ("Big5", "big5 big5-hkscs cn-big5 csbig5 x-x-big5"),
    ("EUC-JP", "cseucpkdfmtjapanese euc-jp x-euc-jp"),
    ("ISO-2022-JP", "csiso2022jp iso-2022-jp"),
    ("Shift_JIS", "csshiftjis ms932 ms_kanji shift-jis shift_jis sjis windows-31j x-sjis"),
    ("EUC-KR", "cseuckr csksc56011987 euc-kr iso-ir-149 korean ks_c_5601-1987 ks_c_5601-1989 ksc5601 ksc_5601 windows-949"),
    ("replacement", "csiso2022kr hz-gb-2312 iso-2022-cn iso-2022-cn-ext iso-2022-kr replacement"),
    ("UTF-16BE", "unicodefffe utf-16be"),
    ("UTF-16LE", "csunicode iso-10646-ucs-2 ucs-2 unicode unicodefeff utf-16 utf-16le"),
    ("x-user-defined", "x-user-defined"),];

impl Encoding {
    pub const UTF_8: Encoding = Encoding::named("UTF-8");
    pub const UTF_16BE: Encoding = Encoding::named("UTF-16BE");
    pub const UTF_16LE: Encoding = Encoding::named("UTF-16LE");
    pub const WINDOWS_1252: Encoding = Encoding::named("windows-1252");
    pub const REPLACEMENT: Encoding = Encoding::named("replacement");
    pub const X_USER_DEFINED: Encoding = Encoding::named("x-user-defined");

    /// The one of this name, written as `name` gives it.
    const fn named(name: &str) -> Encoding {
        let mut at = 0;
        loop {
            let (of, name) = (ENCODINGS[at].0.as_bytes(), name.as_bytes());
            let mut same = 0;
            while same < of.len() && same < name.len() && of[same] == name[same] {
                same += 1;
            }
            if same == of.len() && same == name.len() {
                return Encoding(at as u8);
            }
            at += 1;
        }
    }

    /// §4.2 "get an encoding" from a label.
    pub fn of_label(label: &str) -> Option<Encoding> {
        let is_space = |c| matches!(c, '\t' | '\n' | '\x0C' | '\r' | ' ');
        let label = label.trim_matches(is_space).to_ascii_lowercase();
        let has = |of: &(&str, &str)| of.1.split(' ').any(|of| of == label);
        let at = ENCODINGS.iter().position(has)?;
        Some(Encoding(at as u8))
    }

    /// The name as the standard writes it.
    pub fn name(self) -> &'static str {
        ENCODINGS[usize::from(self.0)].0
    }

    /// §4.3 "get an output encoding".
    pub fn output(self) -> Encoding {
        match self {
            Encoding::REPLACEMENT | Encoding::UTF_16BE | Encoding::UTF_16LE => Encoding::UTF_8,
            of => of,
        }
    }

    /// §6 "BOM sniff": the encoding that a byte order mark names, and how many bytes the mark has.
    pub fn of_mark(bytes: &[u8]) -> Option<(Encoding, usize)> {
        match bytes {
            [0xEF, 0xBB, 0xBF, ..] => Some((Encoding::UTF_8, 3)),
            [0xFE, 0xFF, ..] => Some((Encoding::UTF_16BE, 2)),
            [0xFF, 0xFE, ..] => Some((Encoding::UTF_16LE, 2)),
            _ => None,
        }
    }

    /// A number for the encoding, 0 for UTF-8, and `of_number` gives the encoding again.
    pub fn number(self) -> u8 {
        self.0
    }

    pub fn of_number(number: u8) -> Encoding {
        assert!(
            usize::from(number) < ENCODINGS.len(),
            "the number of an encoding"
        );
        Encoding(number)
    }
}

impl std::fmt::Debug for Encoding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

/// How its bytes are read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Family {
    Utf8,
    /// Whether the first byte of a unit is the greater.
    Utf16(bool),
    Single(index::Index),
    /// Whether an encoder is GBK's.
    Gb18030(bool),
    Big5,
    EucJp,
    Iso2022Jp,
    ShiftJis,
    EucKr,
    Replacement,
    UserDefined,
}

impl Encoding {
    fn family(self) -> Family {
        match self.name() {
            "UTF-8" => Family::Utf8,
            "UTF-16BE" => Family::Utf16(true),
            "UTF-16LE" => Family::Utf16(false),
            "GBK" => Family::Gb18030(true),
            "gb18030" => Family::Gb18030(false),
            "Big5" => Family::Big5,
            "EUC-JP" => Family::EucJp,
            "ISO-2022-JP" => Family::Iso2022Jp,
            "Shift_JIS" => Family::ShiftJis,
            "EUC-KR" => Family::EucKr,
            "replacement" => Family::Replacement,
            "x-user-defined" => Family::UserDefined,
            // They stand in the order of the indexes, and the two of Hebrew have one.
            _ => {
                let place = usize::from(self.0) - 1;
                let eight = usize::from(Encoding::named("ISO-8859-8").0) - 1;
                Family::Single(index::single(place - usize::from(place > eight)))
            }
        }
    }
}
