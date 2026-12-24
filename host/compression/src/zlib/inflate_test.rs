//! inflate over streams zlib's deflate made from one text, whole and in pieces of input and output room, which
//! must all decode to the text. The text is 150003 bytes drawn from a fixed vocabulary by the LCG below; the
//! streams were made once by Python's zlib (`zlib.compressobj(level, zlib.DEFLATED, wbits)`): level 9 as a zlib
//! stream, level 1 raw, and level 6 as a zlib stream with a 512-byte window. Long text makes matches reach back
//! into the window across calls, and the window wrap.

use super::contrib::optimizations::inflate::InflateState;
use super::{Z_BUF_ERROR, Z_OK, Z_STREAM_END};

fn text() -> Vec<u8> {
    const WORDS: [&[u8]; 14] = [
        b"the ",
        b"quick ",
        b"brown ",
        b"fox ",
        b"jumps ",
        b"over ",
        b"lazy ",
        b"dog ",
        b"\n",
        b"zlib ",
        b"window ",
        b"\x00\xff ",
        b"0123456789 ",
        b"abcdefghijklmnopqrstuvwxyz ",
    ];
    let mut x: u64 = 1;
    let mut out = Vec::new();
    while out.len() < 150_000 {
        x = (x * 1_103_515_245 + 12_345) % (1 << 31);
        out.extend_from_slice(WORDS[((x >> 16) % 14) as usize]);
    }
    out
}

/// Decodes `stream` with window bits `wbits`, handing it over `in_step` bytes at a time into `out_step` bytes
/// of room a call.
fn decode(stream: &[u8], wbits: i32, in_step: usize, out_step: usize) -> Vec<u8> {
    let mut s = InflateState::new(wbits).expect("valid window bits");
    let mut out = Vec::new();
    let mut room = vec![0u8; out_step];
    let (mut pos, mut end) = (0, in_step.min(stream.len()));
    loop {
        let mut next_in = &stream[pos..end];
        let mut next_out = &mut room[..];
        let ret = s.inflate(&mut next_in, &mut next_out);
        let written = out_step - next_out.len();
        pos = end - next_in.len();
        out.extend_from_slice(&room[..written]);
        match ret {
            Z_STREAM_END => return out,
            Z_OK | Z_BUF_ERROR => {
                if pos == end {
                    assert!(end < stream.len(), "the stream ended early");
                    end = (end + in_step).min(stream.len());
                }
            }
            r => panic!("inflate answered {r}: {:?}", s.msg),
        }
    }
}

fn check(stream: &[u8], wbits: i32) {
    let text = text();
    for (in_step, out_step) in [
        (usize::MAX, 1 << 20),
        (1, 300),
        (7, 1),
        (4096, 4096),
        (100_000, 259),
    ] {
        assert!(
            decode(stream, wbits, in_step, out_step) == text,
            "{in_step} {out_step}"
        );
    }
}

#[test]
fn level_9_zlib() {
    check(include_bytes!("testdata/text_l9_zlib.bin"), 15);
}

#[test]
fn level_1_raw() {
    check(include_bytes!("testdata/text_l1_raw.bin"), -15);
}

#[test]
fn level_6_zlib_small_window() {
    check(include_bytes!("testdata/text_l6_w9_zlib.bin"), 9);
}

/// Stored blocks (RFC 1951 §3.2.4) of the text, 65535 bytes each, decode to it.
#[test]
fn stored_blocks() {
    let text = text();
    let mut stream = Vec::new();
    let mut chunks = text.chunks(65535).peekable();
    while let Some(c) = chunks.next() {
        stream.push(u8::from(chunks.peek().is_none()));
        let len = c.len() as u16;
        stream.extend_from_slice(&len.to_le_bytes());
        stream.extend_from_slice(&(!len).to_le_bytes());
        stream.extend_from_slice(c);
    }
    for (in_step, out_step) in [(usize::MAX, 1 << 20), (3, 1000), (70_000, 1)] {
        assert!(
            decode(&stream, -15, in_step, out_step) == text,
            "{in_step} {out_step}"
        );
    }
}

/// With window bits 0 each stream takes its own header's window, a reset included: a 2^9 window's stream, then a
/// 2^15 one's (zlib 1.4's inflateReset).
#[test]
fn reset_returns_to_the_window_asked_for() {
    let text = text();
    let mut s = InflateState::new(0).expect("0 is the header's window");
    for stream in [
        &include_bytes!("testdata/text_l6_w9_zlib.bin")[..],
        include_bytes!("testdata/text_l9_zlib.bin"),
    ] {
        let mut out = vec![0; text.len() + 1];
        let mut next_in = stream;
        let mut next_out = &mut out[..];
        let ret = s.inflate(&mut next_in, &mut next_out);
        assert_eq!(ret, Z_STREAM_END, "{:?}", s.msg);
        let left = next_out.len();
        assert_eq!(out[..out.len() - left], text);
        s.reset();
    }
}

/// A stream cut within a code: up to 14 bits are held when the next call, with much input, starts in the fast loop.
#[test]
fn cut_within_a_code() {
    // RFC 1951 §3.2.6: one last block of fixed codes, 800 of the literal 255 in nine bits of 1, and the end's seven of 0.
    let mut stream = vec![0b1111_1011];
    stream.extend([0xff; 899]);
    stream.extend([0b0000_0111, 0]);
    for cut in 1..32 {
        let mut s = InflateState::new(-15).expect("raw deflate's window bits");
        let mut out = [0; 1000];
        let mut next_out = &mut out[..];
        let (first, rest) = stream.split_at(cut);
        assert_eq!(s.inflate(&mut { first }, &mut next_out), Z_OK);
        assert_eq!(
            s.inflate(&mut { rest }, &mut next_out),
            Z_STREAM_END,
            "{cut}"
        );
        let left = next_out.len();
        assert_eq!(out[..1000 - left], [255; 800], "{cut}");
    }
}
