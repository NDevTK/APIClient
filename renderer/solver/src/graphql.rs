//! What a GraphQL document says of its variables: GraphQL (September 2025) §2.11 Variables and §2.12 Type References.

use renderer_js::spot::Sort;

/// A variable of an operation, as the operation declares it.
#[derive(PartialEq, Debug)]
pub(crate) struct Variable<'d> {
    pub name: &'d str,
    /// `None` of a type that the schema names, which is an enumeration or an object that is given.
    pub sort: Option<Sort>,
    /// A request may leave it out: it may be null, or has a default.
    pub is_optional: bool,
}

/// The next token of a document, and what is behind it. A string is one, and no comma, space or comment is.
fn token(mut rest: &str) -> Option<(&str, &str)> {
    loop {
        rest = rest.trim_start_matches([' ', '\t', '\r', '\n', ',', '\u{feff}']);
        if !rest.starts_with('#') {
            break;
        }
        rest = rest.split_once('\n').map_or("", |(_, behind)| behind);
    }
    let first = rest.chars().next()?;
    let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let end = match first {
        '"' if rest.starts_with("\"\"\"") => rest[3..].find("\"\"\"").map(|at| at + 6),
        '"' => {
            let mut is_escaped = false;
            let ends = |c: char| {
                let is_end = c == '"' && !is_escaped;
                is_escaped = c == '\\' && !is_escaped;
                is_end
            };
            rest[1..].find(ends).map(|at| at + 2)
        }
        c if is_name(c) => rest.find(|c| !is_name(c)),
        c => Some(c.len_utf8()),
    };
    Some(rest.split_at(end.unwrap_or(rest.len())))
}

/// The variables of the first operation of the document.
pub(crate) fn variables(document: &str) -> Vec<Variable<'_>> {
    let mut all = Vec::new();
    let mut rest = document;
    let mut next = || {
        let (of, behind) = token(rest)?;
        rest = behind;
        Some(of)
    };
    // A fragment may stand before it, and has its own selection.
    let mut depth = 0;
    loop {
        match next() {
            Some("query" | "mutation" | "subscription") if depth == 0 => break,
            Some("{") => depth += 1,
            Some("}") => depth -= 1,
            Some(_) => {}
            None => return all,
        }
    }
    let mut of = next();
    if of.is_some_and(|of| of != "(" && of != "{" && of != "@") {
        of = next();
    }
    if of != Some("(") {
        return all;
    }
    of = next();
    while of == Some("$") {
        let (Some(name), Some(":")) = (next(), next()) else {
            return all;
        };
        let mut kind = next();
        let is_list = kind == Some("[");
        let mut depth = u32::from(is_list);
        while depth > 0 {
            match next() {
                Some("[") => depth += 1,
                Some("]") => depth -= 1,
                Some(_) => {}
                None => return all,
            }
        }
        let sort = match kind.take() {
            _ if is_list => Some(Sort::List),
            Some("Int" | "Float") => Some(Sort::Number),
            Some("Boolean") => Some(Sort::Boolean),
            Some("String" | "ID") => Some(Sort::Text),
            _ => None,
        };
        of = next();
        let is_required = of == Some("!");
        if is_required {
            of = next();
        }
        let has_default = of == Some("=");
        // The default and the directives, up to the next variable. A default holds none.
        let mut depth = 0;
        while !(depth == 0 && matches!(of, Some("$" | ")") | None)) {
            match of {
                Some("(" | "{" | "[") => depth += 1,
                Some(")" | "}" | "]") => depth -= 1,
                Some(_) => {}
                None => return all,
            }
            of = next();
        }
        all.push(Variable {
            name,
            sort,
            is_optional: !is_required || has_default,
        });
    }
    all
}

#[cfg(test)]
mod tests {
    use super::{Sort, Variable, variables};

    #[test]
    fn an_operation_declares_its_variables() {
        let document = "fragment F on T { a(b: \"query (\") }\n# query Q($no: Int)\n
            query Rewind($year: Int!, $refresh: Boolean = false @a(b: [1]), $ids: [[ID!]!]! $in: In = {a: \"\\\")\"}, $zone: String) { me }
            query Other($other: Int) { me }";
        let one = |name, sort, is_optional| Variable {
            name,
            sort,
            is_optional,
        };
        let all = [
            one("year", Some(Sort::Number), false),
            one("refresh", Some(Sort::Boolean), true),
            one("ids", Some(Sort::List), false),
            one("in", None, true),
            one("zone", Some(Sort::Text), true),
        ];
        assert_eq!(variables(document), all);
        for document in [
            "{ me }",
            "query { me }",
            "query A { me }",
            "query A($",
            "",
            "mutation",
        ] {
            assert_eq!(variables(document), []);
        }
    }
}
