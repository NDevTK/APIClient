//! RFC 9651 Structured Field Values for HTTP §4.2.2 "Parsing a Dictionary", as far as its readers ask: the parameters are read and not kept.

/// §3.3 "Items", of the types that somebody asks for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Item {
    Token(String),
    Text(String),
    Other,
}

/// §3.2 "Dictionaries": the value of a key.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Member {
    Item(Item),
    /// §3.1.1 "Inner Lists".
    List(Vec<Item>),
}

/// The members of a dictionary in their order, a key that stands there twice with its last value, or none for what is no dictionary.
pub fn dictionary(text: &str) -> Option<Vec<(String, Member)>> {
    let mut all: Vec<(String, Member)> = Vec::new();
    let mut from = Text(text.trim_start_matches(' '));
    while !from.0.is_empty() {
        let key = from.key()?;
        let member = match from.takes('=') {
            true if from.0.starts_with('(') => from.list()?,
            true => Member::Item(from.item()?),
            false => {
                from.parameters()?;
                Member::Item(Item::Other)
            }
        };
        match all.iter_mut().find(|(of, _)| *of == key) {
            Some((_, was)) => *was = member,
            None => all.push((key, member)),
        }
        from.0 = from.0.trim_start_matches([' ', '\t']);
        if from.0.is_empty() {
            break;
        }
        if !from.takes(',') {
            return None;
        }
        from.0 = from.0.trim_start_matches([' ', '\t']);
        // A comma is before another member.
        if from.0.is_empty() {
            return None;
        }
    }
    Some(all)
}

/// What is left of the text.
struct Text<'a>(&'a str);

impl<'a> Text<'a> {
    fn takes(&mut self, sign: char) -> bool {
        let rest = self.0.strip_prefix(sign);
        self.0 = rest.unwrap_or(self.0);
        rest.is_some()
    }

    /// The signs up to the first that is none of these.
    fn run(&mut self, is_one: impl Fn(char) -> bool) -> &'a str {
        let end = self.0.find(|c| !is_one(c)).unwrap_or(self.0.len());
        let (run, rest) = self.0.split_at(end);
        self.0 = rest;
        run
    }

    /// §4.2.3.3 "Parsing a Key".
    fn key(&mut self) -> Option<String> {
        let is_first = |c: char| c.is_ascii_lowercase() || c == '*';
        if !self.0.starts_with(is_first) {
            return None;
        }
        let is_one = |c: char| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-' | '.' | '*')
        };
        Some(self.run(is_one).to_owned())
    }

    /// §4.2.1.2 "Parsing an Inner List", and its parameters.
    fn list(&mut self) -> Option<Member> {
        let mut items = Vec::new();
        self.takes('(');
        loop {
            self.run(|c| c == ' ');
            if self.takes(')') {
                self.parameters()?;
                return Some(Member::List(items));
            }
            items.push(self.item()?);
            if !self.0.starts_with([' ', ')']) {
                return None;
            }
        }
    }

    /// §4.2.3 "Parsing an Item".
    fn item(&mut self) -> Option<Item> {
        let item = self.bare()?;
        self.parameters()?;
        Some(item)
    }

    /// §4.2.3.2 "Parsing Parameters".
    fn parameters(&mut self) -> Option<()> {
        while self.takes(';') {
            self.run(|c| c == ' ');
            self.key()?;
            if self.takes('=') {
                self.bare()?;
            }
        }
        Some(())
    }

    /// §4.2.3.1 "Parsing a Bare Item".
    fn bare(&mut self) -> Option<Item> {
        match self.0.chars().next()? {
            '-' | '0'..='9' => self.number(),
            '"' => self.string(),
            '?' => {
                self.takes('?');
                (self.takes('0') || self.takes('1')).then_some(Item::Other)
            }
            // A byte sequence.
            ':' => {
                self.takes(':');
                self.run(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '='));
                self.takes(':').then_some(Item::Other)
            }
            // A date.
            '@' => {
                self.takes('@');
                let had = self.0;
                self.number()?;
                let number = &had[..had.len() - self.0.len()];
                (!number.contains('.')).then_some(Item::Other)
            }
            // A display string.
            '%' => {
                self.takes('%');
                if !self.takes('"') {
                    return None;
                }
                self.run(|c| matches!(c, ' '..='~') && c != '"');
                self.takes('"').then_some(Item::Other)
            }
            c if c.is_ascii_alphabetic() || c == '*' => {
                let is_one = |c: char| c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~:/".contains(c);
                Some(Item::Token(self.run(is_one).to_owned()))
            }
            _ => None,
        }
    }

    /// §4.2.4 "Parsing an Integer or Decimal".
    fn number(&mut self) -> Option<Item> {
        self.takes('-');
        let whole = self.run(|c| c.is_ascii_digit()).len();
        if whole == 0 {
            return None;
        }
        if self.takes('.') {
            let part = self.run(|c| c.is_ascii_digit()).len();
            return (whole <= 12 && (1..=3).contains(&part)).then_some(Item::Other);
        }
        (whole <= 15).then_some(Item::Other)
    }

    /// §4.2.5 "Parsing a String".
    fn string(&mut self) -> Option<Item> {
        self.takes('"');
        let mut text = String::new();
        loop {
            text.push_str(self.run(|c| matches!(c, ' '..='~') && c != '"' && c != '\\'));
            if self.takes('"') {
                return Some(Item::Text(text));
            }
            if !self.takes('\\') {
                return None;
            }
            match self.0.chars().next()? {
                c @ ('"' | '\\') => {
                    self.takes(c);
                    text.push(c);
                }
                _ => return None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dictionary_is_read_whole_or_not_at_all() {
        let token = |of: &str| Item::Token(of.to_owned());
        let said =
            dictionary("a=(self \"x\\\"y\" 1 -2.5 ?0 :YQ==: @7);p;q=*, b=*;r=\"t\" ,\tc, a=self");
        let expected = [
            ("a".to_owned(), Member::Item(token("self"))),
            ("b".to_owned(), Member::Item(token("*"))),
            ("c".to_owned(), Member::Item(Item::Other)),
        ];
        assert_eq!(said.as_deref(), Some(&expected[..]));
        let list = dictionary(" l=( a  \"b\" )");
        let items = vec![token("a"), Item::Text("b".to_owned())];
        assert_eq!(list, Some(vec![("l".to_owned(), Member::List(items))]));
        assert_eq!(dictionary(""), Some(Vec::new()));
        for wrong in [
            "A=1",
            "a=",
            "a=1,",
            "a=(1",
            "a=(1\"b\")",
            "a=1 b=2",
            "a=\"\u{e9}\"",
            "a=1.",
            "a=@1.5",
            "a=\"\\n\"",
        ] {
            assert_eq!(dictionary(wrong), None, "{wrong}");
        }
    }
}
