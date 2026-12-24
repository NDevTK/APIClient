//! PNG §8.1 Interlace methods: Adam7's seven passes, and the block of the image a pass's pixel stands for until later ones come.

#[derive(Clone, Copy, Debug)]
pub struct Pass {
    x: u32,
    y: u32,
    dx: u32,
    dy: u32,
}

const fn pass(x: u32, y: u32, dx: u32, dy: u32) -> Pass {
    Pass { x, y, dx, dy }
}

const PASSES: [Pass; 7] = [
    pass(0, 0, 8, 8),
    pass(4, 0, 8, 8),
    pass(0, 4, 4, 8),
    pass(2, 0, 4, 4),
    pass(0, 2, 2, 4),
    pass(1, 0, 2, 2),
    pass(0, 1, 1, 2),
];

impl Pass {
    pub fn columns(&self, width: u32) -> u32 {
        width.saturating_sub(self.x).div_ceil(self.dx)
    }

    pub fn lines(&self, height: u32) -> u32 {
        height.saturating_sub(self.y).div_ceil(self.dy)
    }

    pub fn left(&self, column: u32) -> u32 {
        self.x + column * self.dx
    }

    pub fn top(&self, line: u32) -> u32 {
        self.y + line * self.dy
    }

    /// The width and height of the block a pixel fills: what lies to its right and below it that no earlier pass has drawn.
    pub fn block(&self) -> (u32, u32) {
        (self.dx - self.x, self.dy - self.y)
    }
}

/// Each pass's columns and lines. A narrow image's pass of no columns has lines all the same.
pub fn sizes(width: u32, height: u32) -> impl Iterator<Item = (u32, u32)> {
    PASSES
        .iter()
        .map(move |p| (p.columns(width), p.lines(height)))
}

/// The passes with their lines, in the order the image data holds them. A pass with no pixel in the image holds no line.
pub struct Passes {
    width: u32,
    height: u32,
    pass: usize,
    line: u32,
}

impl Passes {
    pub fn new(width: u32, height: u32) -> Passes {
        Passes {
            width,
            height,
            pass: 0,
            line: 0,
        }
    }
}

impl Iterator for Passes {
    type Item = (Pass, u32);

    fn next(&mut self) -> Option<(Pass, u32)> {
        loop {
            let pass = *PASSES.get(self.pass)?;
            if pass.columns(self.width) > 0 && self.line < pass.lines(self.height) {
                self.line += 1;
                return Some((pass, self.line - 1));
            }
            self.pass += 1;
            self.line = 0;
        }
    }
}
