//! The images of the tests: BMP files of 32 bits a pixel in the page's own text, which Chrome reads as well.

pub struct Bitmap {
    /// Another one for other bytes.
    pub name: u32,
    pub size: [i32; 2],
    /// Red, green, blue and alpha, from the uppermost row on.
    #[allow(dead_code, reason = "layout's own tests ask for the size alone")]
    pub pixels: Vec<[u8; 4]>,
}

fn bytes(base64: &str) -> Vec<u8> {
    let digit = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let digits: Vec<u8> = base64.trim_end_matches('=').bytes().map(digit).collect();
    let four = digits.chunks(4).flat_map(|four| {
        let whole =
            four.iter().fold(0u32, |all, d| all << 6 | u32::from(*d)) << (6 * (4 - four.len()));
        whole.to_be_bytes()[1..four.len()].to_vec()
    });
    four.collect()
}

pub fn read(address: &str) -> Option<Bitmap> {
    let file = bytes(address.strip_prefix("data:image/bmp;base64,")?);
    let number = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().expect("four bytes"));
    let size = [number(18), number(22)].map(|side| side as i32);
    // Without a mask of its own nothing says that the last byte is an alpha.
    let has_alpha = number(66) != 0;
    let rows = file[number(10) as usize..]
        .chunks(size[0] as usize * 4)
        .rev();
    let pixels = rows.flat_map(|row| row.chunks(4)).map(|pixel| {
        let alpha = if has_alpha { pixel[3] } else { 255 };
        [pixel[2], pixel[1], pixel[0], alpha]
    });
    let name = file
        .iter()
        .fold(7u32, |all, byte| all.wrapping_mul(31) ^ u32::from(*byte));
    Some(Bitmap {
        name,
        size,
        pixels: pixels.collect(),
    })
}
