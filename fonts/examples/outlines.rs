//! Prints the outlines of characters as the calls that draw them on a canvas: `outlines <font file> <size> <text> [tag=value]...`, a
//! line for each character with its code and the calls' numbers behind a letter for each.

use fonts::{Drawing, Face, Piece};

fn main() {
    let mut given = std::env::args().skip(1);
    let mut next = || given.next().expect("a font, a size and a text");
    let (file, size, text) = (next(), next(), next());
    let size: f32 = size.parse().expect("a size");
    let axes: Vec<([u8; 4], f32)> = given
        .map(|axis| {
            let (tag, value) = axis.split_once('=').expect("an axis and its value");
            let tag = *tag.as_bytes().first_chunk().expect("four letters");
            (tag, value.parse().expect("a number"))
        })
        .collect();
    let bytes = std::fs::read(&file).expect("a file that is read");
    let face = Face::read(bytes.into(), 0).expect("a font").instance(&axes);
    for c in text.chars() {
        let glyph = face.glyph(c).unwrap_or(0);
        print!("{} {}", u32::from(c), face.advance(glyph));
        if let Drawing::Outline(pieces) = face.drawing(glyph, size) {
            for piece in pieces.iter() {
                let (letter, points) = match *piece {
                    Piece::Move(to) => ('M', vec![to]),
                    Piece::Line(to) => ('L', vec![to]),
                    Piece::Quad(points) => ('Q', points.to_vec()),
                    Piece::Cubic(points) => ('C', points.to_vec()),
                    Piece::Close => ('Z', vec![]),
                };
                print!(" {letter}");
                points.iter().flatten().for_each(|v| print!(" {v}"));
            }
        }
        println!();
    }
}
