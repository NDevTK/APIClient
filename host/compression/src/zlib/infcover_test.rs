//! Chromium's third_party/zlib/contrib/tests/infcover.cc at 159.0.8154.112 (zlib's test/infcover.c), the cases
//! that run inflate() over a raw or zlib stream: cover_support's and cover_wrap's streams, cover_inflate's
//! `try` cases and cover_fast. Each states the code inflate's first call answers, and for an error the message.
//!
//! Not ported, with the API they exercise: the gzip-wrapper cases (window bits 31 and 47: "bad gzip method",
//! "bad gzip flags", "bad header crc", "check gzip length", "bad zlib header check", "incorrect data check",
//! "incorrect length check" and cover_CVE_2022_37434), cover_back's inflateBack, inflatePrime, inflateSync,
//! inflateCopy, inflateSetDictionary and the memory-limit cases, none of which is ported. infcover's `try` runs
//! with Z_TREES, which only makes inflate return earlier; here it runs with Z_NO_FLUSH.

use super::contrib::optimizations::inflate::InflateState;
use super::{Z_BUF_ERROR, Z_DATA_ERROR, Z_NEED_DICT, Z_OK, Z_STREAM_END, Z_STREAM_ERROR};

/// h2b: the bytes of `hex`, whitespace-separated hexadecimal digits, one or two each.
fn h2b(hex: &str) -> Vec<u8> {
    hex.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).expect("a hex byte"))
        .collect()
}

/// inf: inflates `hex` fed `step` bytes at a time (all at once for 0) into output room of `len` each call;
/// the first call answers `err`, and the stream is inflated until its input is consumed or it stops.
fn inf(hex: &str, what: &str, step: usize, win: i32, len: usize, err: i32) {
    let mut strm = match InflateState::new(win) {
        Ok(s) => s,
        Err(e) => {
            assert_eq!(e, err, "{what}: inflateInit2");
            return;
        }
    };
    let input = h2b(hex);
    let step = if step == 0 || step > input.len() {
        input.len()
    } else {
        step
    };
    let mut out = vec![0u8; len];
    let (mut pos, mut end) = (0, step);
    let mut first = true;
    loop {
        let mut next_in = &input[pos..end];
        let mut next_out = &mut out[..];
        let ret = strm.inflate(&mut next_in, &mut next_out);
        if first {
            assert_eq!(ret, err, "{what}: {:?}", strm.msg);
            first = false;
        }
        pos = end - next_in.len();
        if ret != Z_OK && ret != Z_BUF_ERROR {
            break;
        }
        // The unconsumed input and the next step of it.
        end = (end + step).min(input.len());
        if pos == end {
            break;
        }
    }
}

/// try: a raw stream inflated whole into output room of eight times its length; `err` 1 expects the error
/// `id`, 0 expects none.
fn try_(hex: &str, id: &str, err: i32) {
    let input = h2b(hex);
    let mut out = vec![0u8; input.len() << 3];
    let mut strm = InflateState::new(-15).expect("raw inflate");
    let mut pos = 0;
    let ret = loop {
        let mut next_in = &input[pos..];
        let mut next_out = &mut out[..];
        let ret = strm.inflate(&mut next_in, &mut next_out);
        assert_ne!(ret, Z_STREAM_ERROR, "{id}");
        let full = next_out.is_empty();
        pos = input.len() - next_in.len();
        if ret == Z_DATA_ERROR || ret == Z_NEED_DICT || ret == Z_STREAM_END || ret == Z_BUF_ERROR {
            break ret;
        }
        if pos == input.len() && !full {
            break ret;
        }
    };
    if err != 0 {
        assert_eq!(ret, Z_DATA_ERROR, "{id}");
        assert_eq!(strm.msg, Some(id));
    } else {
        assert_ne!(ret, Z_DATA_ERROR, "{id}: {:?}", strm.msg);
    }
}

#[test]
fn cover_support() {
    inf("63 0", "force window allocation", 0, -15, 1, Z_OK);
    inf("63 18 5", "force window replacement", 0, -8, 259, Z_OK);
    inf(
        "63 18 68 30 d0 0 0",
        "force split window update",
        4,
        -8,
        259,
        Z_OK,
    );
    inf("3 0", "use fixed blocks", 0, -15, 1, Z_STREAM_END);
    inf("", "bad window size", 0, 1, 0, Z_STREAM_ERROR);
}

#[test]
fn cover_wrap() {
    inf("77 85", "bad zlib method", 0, 15, 0, Z_DATA_ERROR);
    inf("8 99", "set window size from header", 0, 0, 0, Z_OK);
    inf("78 9c", "bad zlib window size", 0, 8, 0, Z_DATA_ERROR);
    inf(
        "78 9c 63 0 0 0 1 0 1",
        "check adler32",
        0,
        15,
        1,
        Z_STREAM_END,
    );
    inf("8 b8 0 0 0 1", "need dictionary", 0, 8, 0, Z_NEED_DICT);
    inf("78 9c 63 0", "compute adler32", 0, 15, 1, Z_OK);
}

#[test]
fn cover_inflate() {
    try_("0 0 0 0 0", "invalid stored block lengths", 1);
    try_("3 0", "fixed", 0);
    try_("6", "invalid block type", 1);
    try_("1 1 0 fe ff 0", "stored", 0);
    try_("fc 0 0", "too many length or distance symbols", 1);
    try_("4 0 fe ff", "invalid code lengths set", 1);
    try_("4 0 24 49 0", "invalid bit length repeat", 1);
    try_("4 0 24 e9 ff ff", "invalid bit length repeat", 1);
    try_("4 0 24 e9 ff 6d", "invalid code -- missing end-of-block", 1);
    try_(
        "4 80 49 92 24 49 92 24 71 ff ff 93 11 0",
        "invalid literal/lengths set",
        1,
    );
    try_(
        "4 80 49 92 24 49 92 24 f b4 ff ff c3 84",
        "invalid distances set",
        1,
    );
    try_(
        "4 c0 81 8 0 0 0 0 20 7f eb b 0 0",
        "invalid literal/length code",
        1,
    );
    try_("2 7e ff ff", "invalid distance code", 1);
    try_(
        "c c0 81 0 0 0 0 0 90 ff 6b 4 0",
        "invalid distance too far back",
        1,
    );
    try_("5 c0 21 d 0 0 0 80 b0 fe 6d 2f 91 6c", "pull 17", 0);
    try_(
        "5 e0 81 91 24 cb b2 2c 49 e2 f 2e 8b 9a 47 56 9f fb fe ec d2 ff 1f",
        "long code",
        0,
    );
    try_("ed c0 1 1 0 0 0 40 20 ff 57 1b 42 2c 4f", "length extra", 0);
    try_(
        "ed cf c1 b1 2c 47 10 c4 30 fa 6f 35 1d 1 82 59 3d fb be 2e 2a fc f c",
        "long distance and extra",
        0,
    );
    try_(
        "ed c0 81 0 0 0 0 80 a0 fd a9 17 a9 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 6",
        "window end",
        0,
    );
    inf(
        "2 8 20 80 0 3 0",
        "inflate_fast TYPE return",
        0,
        -15,
        258,
        Z_STREAM_END,
    );
    inf("63 18 5 40 c 0", "window wrap", 3, -8, 300, Z_OK);
}

#[test]
fn cover_fast() {
    inf(
        "e5 e0 81 ad 6d cb b2 2c c9 01 1e 59 63 ae 7d ee fb 4d fd b5 35 41 68 ff 7f 0f 0 0 0",
        "fast length extra bits",
        0,
        -8,
        258,
        Z_DATA_ERROR,
    );
    inf(
        "25 fd 81 b5 6d 59 b6 6a 49 ea af 35 6 34 eb 8c b9 f6 b9 1e ef 67 49 50 fe ff ff 3f 0 0",
        "fast distance extra bits",
        0,
        -8,
        258,
        Z_DATA_ERROR,
    );
    inf(
        "3 7e 0 0 0 0 0",
        "fast invalid distance code",
        0,
        -8,
        258,
        Z_DATA_ERROR,
    );
    inf(
        "1b 7 0 0 0 0 0",
        "fast invalid literal/length code",
        0,
        -8,
        258,
        Z_DATA_ERROR,
    );
    inf(
        "d c7 1 ae eb 38 c 4 41 a0 87 72 de df fb 1f b8 36 b1 38 5d ff ff 0",
        "fast 2nd level codes and too far back",
        0,
        -8,
        258,
        Z_DATA_ERROR,
    );
    inf(
        "63 18 5 8c 10 8 0 0 0 0",
        "very common case",
        0,
        -8,
        259,
        Z_OK,
    );
    inf(
        "63 60 60 18 c9 0 8 18 18 18 26 c0 28 0 29 0 0 0",
        "contiguous and wrap around window",
        6,
        -8,
        259,
        Z_OK,
    );
    inf(
        "63 0 3 0 0 0 0 0",
        "copy direct from output",
        0,
        -8,
        259,
        Z_STREAM_END,
    );
}
