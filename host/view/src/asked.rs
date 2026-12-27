//! What a path was asked of what it read on its way to a record, and what it was answered. The paths of a page share their first questions,
//! so each stands once, behind the one that came before it. A renderer chooses how many there are: a reader goes over as many as it shows.

use crate::unknown::How;
use std::sync::Arc;

/// A text that a question names.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Words {
    /// All of it, where it is short.
    pub begin: String,
    /// Of how many UTF-16 units it is.
    pub length: u32,
    /// The text that it is a part of, where it is no short one.
    pub behind: Option<Arc<str>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum At {
    Somewhere,
    Start,
    End,
}

/// What was asked of a text.
#[derive(Clone, PartialEq, Debug)]
pub enum What {
    Equals(Words),
    Has(Words, At),
    /// Whether it is of so many units, both ends included.
    Length(u32, u32),
    /// Whether it converts to a number between these, and whether each of them is one.
    Number([(f64, bool); 2]),
    /// The pattern and the flags of a regular expression.
    Matches(Words, String),
    Json,
    /// A question in words.
    Other(String),
}

/// A source, by the renderer's name. Whose it is the record says.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct From {
    pub source: String,
    /// Where it is JSON, the names on the way to the value in it.
    pub path: Vec<String>,
    pub how: How,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Question {
    /// What the text was read from, each once.
    pub of: Vec<From>,
    /// The text that the path had there. None where it had none.
    pub example: Option<Words>,
    pub what: What,
    pub yes: bool,
    /// The path was told the answer, which its text does not have.
    pub is_given: bool,
}

/// The questions of a path, from its last one back.
#[derive(Clone, Debug, Default)]
pub struct Trail(Option<Arc<Asked>>);

#[derive(Debug)]
struct Asked {
    question: Question,
    before: Trail,
    /// How many there are up to this one.
    count: usize,
}

impl Trail {
    pub fn with(&self, question: Question) -> Trail {
        Trail(Some(Arc::new(Asked {
            question,
            before: self.clone(),
            count: self.count() + 1,
        })))
    }

    pub fn count(&self) -> usize {
        self.0.as_ref().map_or(0, |of| of.count)
    }

    /// From the last one back.
    pub fn questions(&self) -> impl Iterator<Item = &Question> {
        let all = std::iter::successors(self.0.as_deref(), |of| of.before.0.as_deref());
        all.map(|of| &of.question)
    }
}

/// Two are the same that end in the very same question, which no reader takes for another.
impl PartialEq for Trail {
    fn eq(&self, other: &Trail) -> bool {
        match (&self.0, &other.0) {
            (Some(own), Some(other)) => Arc::ptr_eq(own, other),
            (own, other) => own.is_none() && other.is_none(),
        }
    }
}

impl Eq for Trail {}

impl Drop for Asked {
    /// One behind the other, since they are as many as a renderer says.
    fn drop(&mut self) {
        let mut next = self.before.0.take();
        while let Some(mut of) = next.and_then(Arc::into_inner) {
            next = of.before.0.take();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn question(length: u32) -> Question {
        Question {
            of: Vec::new(),
            example: None,
            what: What::Length(length, length),
            yes: true,
            is_given: false,
        }
    }

    #[test]
    fn paths_share_their_first_questions() {
        let first = Trail::default().with(question(1));
        let [one, two] = [2, 3].map(|length| first.with(question(length)));
        let lengths =
            |of: &Trail| -> Vec<What> { of.questions().map(|of| of.what.clone()).collect() };
        assert_eq!(lengths(&two), [What::Length(3, 3), What::Length(1, 1)]);
        assert_eq!((first.count(), one.count()), (1, 2));
        assert!(one == one.clone() && one != two && Trail::default() != one);
    }

    /// A long one needs no stack where it goes.
    #[test]
    fn a_long_trail_ends() {
        let mut trail = Trail::default();
        for length in 0..1_000_000 {
            trail = trail.with(question(length));
        }
        assert_eq!(trail.count(), 1_000_000);
        drop(trail);
    }
}
