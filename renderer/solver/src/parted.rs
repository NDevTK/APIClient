//! A text that several sources have a part in, as a key that a page puts together of two members, `kind + '-' + number`: what the first of them has to
//! hold so that the whole is what the page compares it with, whatever the others hold yet.

use crate::fact::{Fact, Step};
use crate::groups::{find, program};
use renderer_base::Text;
use renderer_js::pattern::literal;
use renderer_js::store::Name;
use renderer_js::unknown::Holds;
use renderer_string_domain::Test;
use std::rc::Rc;

impl Fact {
    /// The fact about this source's own part of the text, where the page's units say where that ends. `None` where no other source has a part in it.
    /// The facts are those that the path has of the source: of one text it may be asked several times, as a table's names are by halves.
    pub fn first<'a>(
        &'a self,
        name: Name,
        facts: impl Iterator<Item = &'a Rc<Fact>>,
    ) -> Option<Fact> {
        let is_other = |step: &Step| matches!(step, Step::Of(source) if *source != name);
        if !self.steps.iter().any(is_other) {
            return None;
        }
        let parts = parts(&self.steps)?;
        let has = |part: &Vec<Step>| part.contains(&Step::Of(name));
        let at = parts.iter().position(has)?;
        if parts[at + 1..].iter().any(has) || parts[at].iter().any(is_other) {
            return None;
        }
        let known = |part: &Vec<Step>| match &part[..] {
            [Step::Known(text)] => Some(literal(text)),
            _ => None,
        };
        // It ends at the first of the page's own units behind it, and takes all where another source follows at once.
        let own = match parts.get(at + 1) {
            Some(next) if known(next).is_none() => "([^]*)",
            _ => "([^]*?)",
        };
        let written = parts.iter().enumerate().map(|(i, part)| match known(part) {
            Some(known) => known,
            None if i == at => own.to_owned(),
            None => "[^]*?".to_owned(),
        });
        let source = format!("^{}$", written.collect::<String>());
        let program = program(&source, &Text::from(""), None)?;
        let of_it = facts.map(|fact| &**fact);
        let of_it = of_it.filter(|fact| fact.steps == self.steps);
        let said: Vec<(&[Text], bool)> = std::iter::once(self)
            .chain(of_it)
            .filter_map(|fact| Some((fact.texts()?, fact.yes)))
            .collect();
        let all = said.iter().filter(|(_, yes)| *yes).map(|(texts, _)| *texts);
        let all = all.min_by_key(|texts| texts.len())?;
        let is_left = |text: &&Text| said.iter().all(|(of, yes)| of.contains(text) == *yes);
        let mut left = all.iter().filter(is_left);
        let (text, found) = left.find_map(|text| Some((text, find(&program, text, 0)?)))?;
        let (from, to) = found.group(1)?;
        let units: Vec<u16> = text.units().collect();
        Some(Fact {
            yes: true,
            test: Test::Equal(Text::from_units(&units[from as usize..to as usize])),
            holds: Holds::AtHand,
            steps: Rc::from(&parts[at][..]),
            ..self.clone()
        })
    }

    /// The texts of which it says whether the text is one.
    fn texts(&self) -> Option<&[Text]> {
        match (&self.test, &self.pattern) {
            (Test::Equal(text), _) => Some(std::slice::from_ref(text)),
            (Test::Pattern(_), Some(pattern)) => pattern.names.as_deref(),
            _ => None,
        }
    }
}

/// The steps of each text that the whole is put together of, one behind the other.
fn parts(steps: &[Step]) -> Option<Vec<Vec<Step>>> {
    let mut made: Vec<Vec<Vec<Step>>> = Vec::new();
    for step in steps {
        match step {
            Step::Known(_) | Step::Of(_) | Step::Made(_) => made.push(vec![vec![step.clone()]]),
            Step::Join => {
                let right = made.pop()?;
                made.last_mut()?.extend(right);
            }
            // Of what was put together before it is one text.
            Step::Cut(_) | Step::Group(_) | Step::Decode { .. } | Step::Case { .. } => {
                let of = made.last_mut()?;
                let joins = std::iter::repeat_n(Step::Join, of.len() - 1);
                let mut one: Vec<Step> = of.drain(..).flatten().collect();
                one.extend(joins);
                one.push(step.clone());
                of.push(one);
            }
        }
    }
    made.pop().filter(|_| made.is_empty())
}

#[cfg(test)]
mod tests {
    use crate::fact::{Fact, Step};
    use renderer_base::Text;
    use renderer_js::store::Store;
    use renderer_string_domain::{Place, Test};
    use std::rc::Rc;

    #[test]
    fn the_first_of_two_ends_at_the_units_between() {
        let store = Store::new();
        let [a, b] = ["a", "b"].map(|name| store.name(name));
        let known = |text: &str| Step::Known(Text::from(text));
        let steps = |between: Option<&str>| {
            let mut steps = vec![known("<"), Step::Of(a), Step::Join];
            steps.extend(between.map(known));
            steps.extend(between.map(|_| Step::Join));
            steps.extend([Step::Of(b), Step::Join]);
            steps
        };
        let first = |steps: Vec<Step>, name, text: &str| {
            let fact = Fact {
                test: Test::Equal(Text::from(text)),
                ..Fact::holding(Text::from(""), Place::End, steps.into())
            };
            let first = fact.first(name, [].iter())?;
            assert_eq!(first.steps[..], [Step::Of(name)]);
            match first.test {
                Test::Equal(text) => Some(text.to_string()),
                _ => None,
            }
        };
        let is = |text: &str| Some(text.to_owned());
        assert_eq!(first(steps(Some("-")), a, "<html-0-1"), is("html"));
        assert_eq!(first(steps(Some("-")), b, "<html-0-1"), is("0-1"));
        assert_eq!(first(steps(None), a, "<html"), is("html"));
        assert_eq!(first(steps(Some("-")), a, "html-0"), None);
        assert_eq!(first(vec![Step::Of(a)], a, "html"), None);
        let told = |text: &str, yes| Fact {
            yes,
            test: Test::Equal(Text::from(text)),
            ..Fact::holding(Text::from(""), Place::End, steps(Some("-")).into())
        };
        let (is, is_not) = (Rc::new(told("<b-1", true)), told("<a-1", false));
        assert_eq!(is_not.first(a, [].iter()).map(|fact| fact.yes), None);
        let first = is_not.first(a, [is].iter()).expect("the text that is left");
        assert!(first.yes && matches!(&first.test, Test::Equal(text) if text.to_string() == "b"));
    }
}
