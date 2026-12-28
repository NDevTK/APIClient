//! What a glyph looks like at a size: its outline as Skia is given it, or its picture.

use crate::strikes::Picture;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// A piece of an outline, in pixels from the glyph's origin, with y growing downwards.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Piece {
    Move([f32; 2]),
    Line([f32; 2]),
    Quad([[f32; 2]; 2]),
    Cubic([[f32; 2]; 3]),
    Close,
}

/// What is painted for a glyph.
#[derive(Clone, PartialEq, Debug)]
pub enum Drawing {
    /// A space, a glyph that the font does not have, or one whose bytes do not hold together.
    Nothing,
    /// Filled by the nonzero rule.
    Outline(Arc<[Piece]>),
    /// In colours of its own.
    Picture(Picture),
}

/// Those of a face that were asked for last: a page has a letter many times.
#[derive(Clone, Default, Debug)]
pub struct Drawings(Arc<Mutex<HashMap<Of, Drawing>>>);

/// A glyph, its size, and whether it leans.
type Of = (u16, u32, bool);

/// How many are kept at the most.
const KEPT: usize = 4096;

impl Drawings {
    pub(crate) fn of(&self, of: Of, make: impl FnOnce() -> Drawing) -> Drawing {
        let all = || self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = all().get(&of) {
            return known.clone();
        }
        let made = make();
        let mut all = all();
        if all.len() >= KEPT {
            all.clear();
        }
        all.insert(of, made.clone());
        made
    }
}

/// Collects contours as Skia's `VerbsPointsPen` does: a contour begins with its first piece that goes anywhere.
#[derive(Default)]
pub(crate) struct Pen {
    pieces: Vec<Piece>,
    has_begun: bool,
    at: [f32; 2],
}

impl Pen {
    pub fn go(&mut self, to: [f32; 2]) {
        if self.has_begun {
            self.close();
            self.has_begun = false;
        }
        self.at = down(to);
    }

    pub fn line(&mut self, to: [f32; 2]) {
        self.to([to], |[to]| Piece::Line(to));
    }

    pub fn quad(&mut self, control: [f32; 2], to: [f32; 2]) {
        self.to([control, to], Piece::Quad);
    }

    pub fn cubic(&mut self, one: [f32; 2], two: [f32; 2], to: [f32; 2]) {
        self.to([one, two, to], Piece::Cubic);
    }

    fn to<const N: usize>(&mut self, to: [[f32; 2]; N], piece: fn([[f32; 2]; N]) -> Piece) {
        let to = to.map(down);
        if to.iter().all(|point| *point == self.at) {
            return;
        }
        if !self.has_begun {
            self.has_begun = true;
            self.pieces.push(Piece::Move(self.at));
        }
        self.at = to[N - 1];
        self.pieces.push(piece(to));
    }

    pub fn close(&mut self) {
        if self.pieces.last().is_some_and(|last| *last != Piece::Close) {
            self.pieces.push(Piece::Close);
        }
    }

    pub fn end(self) -> Drawing {
        match self.pieces.is_empty() {
            true => Drawing::Nothing,
            false => Drawing::Outline(self.pieces.into()),
        }
    }
}

fn down([x, y]: [f32; 2]) -> [f32; 2] {
    [x, -y]
}
