//! A bitmap as Windows has it on its clipboard (Win32, "BITMAPV5HEADER structure"): a header and the pixels, which begin with the lowest row. What another
//! program put there becomes a BMP file, of which only the numbers are read here that say where its pixels begin.

/// The sizes of BITMAPINFOHEADER and BITMAPV5HEADER.
const INFO: usize = 40;
const V5: usize = 124;

const BI_BITFIELDS: u32 = 3;
const BI_ALPHABITFIELDS: u32 = 6;

/// "sRGB" and LCS_GM_IMAGES.
const LCS_SRGB: u32 = 0x7352_4742;
const LCS_GM_IMAGES: u32 = 4;

/// As Chromium's skia::CreateDIBV5ImageDataFromN32SkBitmap has it, of pixels that are multiplied by their alpha.
pub fn write([width, height]: [u32; 2], pixels: &[[u8; 4]]) -> Vec<u8> {
    let count = u32::try_from(pixels.len() * 4).expect("a picture that a message had");
    let mut all = Vec::with_capacity(V5 + pixels.len() * 4);
    let mut put = |numbers: &[u32]| numbers.iter().for_each(|n| all.extend(n.to_le_bytes()));
    // One plane of 32 bits for a pixel.
    put(&[V5 as u32, width, height, 32 << 16 | 1, BI_BITFIELDS, count]);
    put(&[0; 4]);
    put(&[0x00FF_0000, 0x0000_FF00, 0x0000_00FF, 0xFF00_0000]);
    put(&[LCS_SRGB]);
    // CIEXYZTRIPLE and the gammas, which a named space has none of.
    put(&[0; 12]);
    put(&[LCS_GM_IMAGES, 0, 0, 0]);
    debug_assert_eq!(all.len(), V5);
    for row in pixels.chunks(width.max(1) as usize).rev() {
        all.extend(row.iter().flat_map(|[r, g, b, a]| [*b, *g, *r, *a]));
    }
    all
}

/// A BMP file of what is on the clipboard as CF_DIB, or none where its header does not hold.
pub fn file(mut all: Vec<u8>) -> Option<Vec<u8>> {
    /// BITMAPFILEHEADER.
    const HEAD: usize = 14;
    let number = |at: usize| {
        let bytes = all.get(at..at + 4)?.try_into().ok()?;
        Some(u32::from_le_bytes(bytes))
    };
    let header = number(0)? as usize;
    if !(INFO..=V5).contains(&header) {
        return None;
    }
    let (depth, compression, used) = (number(12)? >> 16, number(16)?, number(32)? as usize);
    let masks = match (header, compression) {
        // In CF_DIB they are behind a header of any size, as Chromium's ReadBitmapInternal has it.
        (_, BI_BITFIELDS) => 12,
        (INFO, BI_ALPHABITFIELDS) => 16,
        _ => 0,
    };
    let colours = match (used, depth) {
        (0, 1..=8) => 1 << depth,
        (used, _) => used,
    };
    let from = colours.checked_mul(4)?.checked_add(header + masks)?;
    if from > all.len() {
        return None;
    }
    let mut head = b"BM".to_vec();
    let sizes = [HEAD + all.len(), 0, HEAD + from];
    for size in sizes {
        head.extend(u32::try_from(size).ok()?.to_le_bytes());
    }
    debug_assert_eq!(head.len(), HEAD);
    all.splice(0..0, head);
    Some(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bitmap_is_written_from_its_lowest_row() {
        let all = write([1, 2], &[[1, 2, 3, 4], [5, 6, 7, 8]]);
        assert_eq!(all.len(), V5 + 8);
        assert_eq!(all[V5..], [7, 6, 5, 8, 3, 2, 1, 4]);
    }

    #[test]
    fn a_file_is_made_of_a_header_that_holds() {
        let of = |header: u32, depth: u32, compression: u32, used: u32, rest: usize| {
            let mut all = Vec::new();
            for number in [header, 1, 1, depth << 16 | 1, compression, 0, 0, 0, used, 0] {
                all.extend(number.to_le_bytes());
            }
            all.resize(INFO + rest, 0);
            let at = file(all)?[10..14].try_into().expect("four bytes");
            Some(u32::from_le_bytes(at))
        };
        assert_eq!(of(40, 24, 0, 0, 4), Some(54));
        assert_eq!(of(40, 32, BI_BITFIELDS, 0, 16), Some(66));
        assert_eq!(of(40, 32, BI_ALPHABITFIELDS, 0, 20), Some(70));
        assert_eq!(of(124, 32, BI_BITFIELDS, 0, 100), Some(150));
        assert_eq!(of(40, 4, 0, 0, 64), Some(118));
        assert_eq!(of(40, 8, 0, 2, 8), Some(62));
        assert_eq!(of(40, 8, 0, 0, 1023), None, "its colours are cut");
        assert_eq!(of(40, 32, 0, u32::MAX, 4), None);
        assert_eq!(of(12, 24, 0, 0, 4), None, "an older header");
        assert_eq!(of(u32::MAX, 24, 0, 0, 4), None);
        assert_eq!(file(vec![40, 0]), None);
    }
}
