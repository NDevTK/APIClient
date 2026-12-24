//! The JSON the cases are written in.

#[derive(Clone, PartialEq, Debug)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    Text(Vec<u16>),
    List(Vec<Json>),
}

#[allow(dead_code, reason = "each test reads other kinds of cases")]
impl Json {
    pub fn text(text: &str) -> Json {
        Json::Text(text.encode_utf16().collect())
    }

    pub fn list(&self) -> &[Json] {
        match self {
            Json::List(list) => list,
            other => panic!("{other:?} is no list"),
        }
    }

    pub fn units(&self) -> &[u16] {
        match self {
            Json::Text(units) => units,
            other => panic!("{other:?} is no text"),
        }
    }

    /// Whether it is a list that begins with this text.
    pub fn is(&self, tag: &str) -> bool {
        matches!(self, Json::List(list) if list.first() == Some(&Json::text(tag)))
    }

    pub fn read(text: &str) -> Json {
        let mut at = text.chars().peekable();
        value(&mut at)
    }
}

type At<'a> = std::iter::Peekable<std::str::Chars<'a>>;

fn spaces(at: &mut At) {
    while at.next_if(|c| c.is_whitespace()).is_some() {}
}

fn value(at: &mut At) -> Json {
    spaces(at);
    match at.next().expect("a value") {
        '[' => {
            let mut list = Vec::new();
            loop {
                spaces(at);
                match at.peek().expect("the end of a list") {
                    ']' => {
                        at.next();
                        return Json::List(list);
                    }
                    ',' => {
                        at.next();
                    }
                    _ => list.push(value(at)),
                }
            }
        }
        '"' => {
            let mut units = Vec::new();
            loop {
                match at.next().expect("the end of a text") {
                    '"' => return Json::Text(units),
                    '\\' => match at.next().expect("an escape") {
                        'u' => {
                            let digits: String = at.by_ref().take(4).collect();
                            units.push(u16::from_str_radix(&digits, 16).expect("four digits"));
                        }
                        'n' => units.push(10),
                        't' => units.push(9),
                        'r' => units.push(13),
                        'f' => units.push(12),
                        'b' => units.push(8),
                        c => units.push(c as u16),
                    },
                    c => units.extend_from_slice(c.encode_utf16(&mut [0; 2])),
                }
            }
        }
        first => {
            let mut word = String::from(first);
            while let Some(c) = at.next_if(|c| !matches!(c, ',' | ']') && !c.is_whitespace()) {
                word.push(c);
            }
            match word.as_str() {
                "null" => Json::Null,
                "true" => Json::Bool(true),
                "false" => Json::Bool(false),
                word => Json::Number(word.parse().expect("a number")),
            }
        }
    }
}
