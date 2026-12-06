//! The zone's own bitmap font: printable ASCII (0x20 to 0x7E) as 5 by 7 glyphs authored here, so the zone draws
//! its confirmation surface without parsing a font file, which is an untrusted complex format the trusted zone
//! never decodes. A byte outside the set has no glyph, and drawing one is a fault of the zone's own text.

/// The first and last byte the font draws.
pub const FIRST: u8 = 0x20;
pub const LAST: u8 = 0x7E;
/// A glyph's columns and rows of font pixels.
pub const COLUMNS: u32 = 5;
pub const ROWS: u32 = 7;

/// One line per byte from FIRST, in order: the byte, then its seven rows left to right, `#` an inked pixel.
const SOURCE: &str = "  ..... ..... ..... ..... ..... ..... .....
! ..#.. ..#.. ..#.. ..#.. ..#.. ..... ..#..
\" .#.#. .#.#. ..... ..... ..... ..... .....
# .#.#. .#.#. ##### .#.#. ##### .#.#. .#.#.
$ ..#.. .#### #.#.. .###. ..#.# ####. ..#..
% ##... ##..# ...#. ..#.. .#... #..## ...##
& .##.. #..#. #.#.. .#... #.#.# #..#. .##.#
' ..#.. ..#.. ..... ..... ..... ..... .....
( ...#. ..#.. .#... .#... .#... ..#.. ...#.
) .#... ..#.. ...#. ...#. ...#. ..#.. .#...
* ..... ..#.. #.#.# .###. #.#.# ..#.. .....
+ ..... ..#.. ..#.. ##### ..#.. ..#.. .....
, ..... ..... ..... ..... .##.. ..#.. .#...
- ..... ..... ..... ##### ..... ..... .....
. ..... ..... ..... ..... ..... .##.. .##..
/ ..... ....# ...#. ..#.. .#... #.... .....
0 .###. #...# #..## #.#.# ##..# #...# .###.
1 ..#.. .##.. ..#.. ..#.. ..#.. ..#.. .###.
2 .###. #...# ....# ...#. ..#.. .#... #####
3 ##### ...#. ..#.. ...#. ....# #...# .###.
4 ...#. ..##. .#.#. #..#. ##### ...#. ...#.
5 ##### #.... ####. ....# ....# #...# .###.
6 ..##. .#... #.... ####. #...# #...# .###.
7 ##### ....# ...#. ..#.. .#... .#... .#...
8 .###. #...# #...# .###. #...# #...# .###.
9 .###. #...# #...# .#### ....# ...#. .##..
: ..... .##.. .##.. ..... .##.. .##.. .....
; ..... .##.. .##.. ..... .##.. ..#.. .#...
< ...#. ..#.. .#... #.... .#... ..#.. ...#.
= ..... ..... ##### ..... ##### ..... .....
> .#... ..#.. ...#. ....# ...#. ..#.. .#...
? .###. #...# ....# ...#. ..#.. ..... ..#..
@ .###. #...# ....# .##.# #.#.# #.#.# .###.
A .###. #...# #...# ##### #...# #...# #...#
B ####. #...# #...# ####. #...# #...# ####.
C .###. #...# #.... #.... #.... #...# .###.
D ###.. #..#. #...# #...# #...# #..#. ###..
E ##### #.... #.... ####. #.... #.... #####
F ##### #.... #.... ####. #.... #.... #....
G .###. #...# #.... #.### #...# #...# .####
H #...# #...# #...# ##### #...# #...# #...#
I .###. ..#.. ..#.. ..#.. ..#.. ..#.. .###.
J ..### ...#. ...#. ...#. ...#. #..#. .##..
K #...# #..#. #.#.. ##... #.#.. #..#. #...#
L #.... #.... #.... #.... #.... #.... #####
M #...# ##.## #.#.# #.#.# #...# #...# #...#
N #...# #...# ##..# #.#.# #..## #...# #...#
O .###. #...# #...# #...# #...# #...# .###.
P ####. #...# #...# ####. #.... #.... #....
Q .###. #...# #...# #...# #.#.# #..#. .##.#
R ####. #...# #...# ####. #.#.. #..#. #...#
S .#### #.... #.... .###. ....# ....# ####.
T ##### ..#.. ..#.. ..#.. ..#.. ..#.. ..#..
U #...# #...# #...# #...# #...# #...# .###.
V #...# #...# #...# #...# #...# .#.#. ..#..
W #...# #...# #...# #.#.# #.#.# #.#.# .#.#.
X #...# #...# .#.#. ..#.. .#.#. #...# #...#
Y #...# #...# .#.#. ..#.. ..#.. ..#.. ..#..
Z ##### ....# ...#. ..#.. .#... #.... #####
[ .###. .#... .#... .#... .#... .#... .###.
\\ ..... #.... .#... ..#.. ...#. ....# .....
] .###. ...#. ...#. ...#. ...#. ...#. .###.
^ ..#.. .#.#. #...# ..... ..... ..... .....
_ ..... ..... ..... ..... ..... ..... #####
` .#... ..#.. ...#. ..... ..... ..... .....
a ..... ..... .###. ....# .#### #...# .####
b #.... #.... #.##. ##..# #...# #...# ####.
c ..... ..... .###. #.... #.... #...# .###.
d ....# ....# .##.# #..## #...# #...# .####
e ..... ..... .###. #...# ##### #.... .###.
f ..##. .#..# .#... ###.. .#... .#... .#...
g ..... .#### #...# #...# .#### ....# .###.
h #.... #.... #.##. ##..# #...# #...# #...#
i ..#.. ..... .##.. ..#.. ..#.. ..#.. .###.
j ...#. ..... ..##. ...#. ...#. #..#. .##..
k #.... #.... #..#. #.#.. ##... #.#.. #..#.
l .##.. ..#.. ..#.. ..#.. ..#.. ..#.. .###.
m ..... ..... ##.#. #.#.# #.#.# #...# #...#
n ..... ..... #.##. ##..# #...# #...# #...#
o ..... ..... .###. #...# #...# #...# .###.
p ..... ..... ####. #...# ####. #.... #....
q ..... ..... .##.# #..## .#### ....# ....#
r ..... ..... #.##. ##..# #.... #.... #....
s ..... ..... .###. #.... .###. ....# ####.
t .#... .#... ###.. .#... .#... .#..# ..##.
u ..... ..... #...# #...# #...# #..## .##.#
v ..... ..... #...# #...# #...# .#.#. ..#..
w ..... ..... #...# #...# #.#.# #.#.# .#.#.
x ..... ..... #...# .#.#. ..#.. .#.#. #...#
y ..... ..... #...# #...# .#### ....# .###.
z ..... ..... ##### ...#. ..#.. .#... #####
{ ...#. ..#.. ..#.. .#... ..#.. ..#.. ...#.
| ..#.. ..#.. ..#.. ..#.. ..#.. ..#.. ..#..
} .#... ..#.. ..#.. ...#. ..#.. ..#.. .#...
~ ..... ..... .#... #.#.# ...#. ..... .....
";

const GLYPHS: usize = (LAST - FIRST + 1) as usize;
/// A line of SOURCE: the byte, a space, seven rows of five and a space after each.
const LINE: usize = 2 + 7 * 6;

/// SOURCE as each glyph's rows, bit 4 the leftmost column. Built at compile time: a line out of order or of
/// another shape fails the build.
const FONT: [[u8; ROWS as usize]; GLYPHS] = {
    let src = SOURCE.as_bytes();
    assert!(
        src.len() == GLYPHS * LINE,
        "the font source holds one line per glyph"
    );
    let mut font = [[0u8; ROWS as usize]; GLYPHS];
    let mut g = 0;
    while g < GLYPHS {
        let line = g * LINE;
        assert!(
            src[line] == FIRST + g as u8,
            "the font source's lines are in byte order"
        );
        assert!(src[line + 1] == b' ' && src[line + LINE - 1] == b'\n');
        let mut r = 0;
        while r < ROWS as usize {
            let mut c = 0;
            while c < COLUMNS as usize {
                let p = src[line + 2 + r * 6 + c];
                assert!(p == b'#' || p == b'.', "a glyph's pixel is `#` or `.`");
                if p == b'#' {
                    font[g][r] |= 1 << (COLUMNS as usize - 1 - c);
                }
                c += 1;
            }
            assert!(r == 6 || src[line + 2 + r * 6 + 5] == b' ');
            r += 1;
        }
        g += 1;
    }
    font
};

/// Whether the font draws `b`.
pub fn draws(b: u8) -> bool {
    (FIRST..=LAST).contains(&b)
}

/// `text` drawn into `target`, `width` pixels wide, from (x, y) at `px` pixels per font pixel in `color`, each
/// glyph advancing COLUMNS + 1 font pixels; what falls outside the target is clipped. Asserts every byte is one
/// the font draws: the zone draws only text it produced, and a byte with no glyph would show as nothing.
pub fn draw(target: &mut [u32], width: u32, x: u32, y: u32, px: u32, color: u32, text: &str) {
    let height = target.len() as u32 / width;
    for (i, b) in text.bytes().enumerate() {
        assert!(
            draws(b),
            "the zone drew byte {b:#04x}, which its font has no glyph for; its text is ASCII it serialized"
        );
        let glyph = &FONT[usize::from(b - FIRST)];
        let gx = x + i as u32 * (COLUMNS + 1) * px;
        for (r, bits) in glyph.iter().enumerate() {
            for c in 0..COLUMNS {
                if bits & (1 << (COLUMNS - 1 - c)) == 0 {
                    continue;
                }
                let (x0, y0) = (gx + c * px, y + r as u32 * px);
                for yy in y0..(y0 + px).min(height) {
                    for xx in x0..(x0 + px).min(width) {
                        target[(yy * width + xx) as usize] = color;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every printable byte has a glyph, the space is blank and every other glyph inks something.
    #[test]
    fn every_printable_byte_has_a_glyph() {
        for b in FIRST..=LAST {
            let inked = FONT[usize::from(b - FIRST)].iter().any(|r| *r != 0);
            assert_eq!(inked, b != b' ', "{:?}", b as char);
        }
        assert!(!draws(0x1F) && !draws(0x7F) && !draws(0xC3));
    }

    /// A glyph lands at its pixels and scale.
    #[test]
    fn a_glyph_is_drawn_at_scale() {
        let mut t = vec![0u32; 12 * 14];
        draw(&mut t, 12, 0, 0, 2, 1, "I");
        // `I`'s top row is .###., two pixels per font pixel.
        assert_eq!(&t[..12], &[0, 0, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0]);
    }

    #[test]
    #[should_panic(expected = "no glyph")]
    fn a_byte_outside_the_set_is_a_fault() {
        let mut t = vec![0u32; 64];
        draw(&mut t, 8, 0, 0, 1, 1, "\u{e9}");
    }
}
