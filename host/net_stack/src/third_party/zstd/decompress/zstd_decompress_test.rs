//! The frame and stream decoder over frames built here from raw and RLE blocks (RFC 8878 §3.1.1.2 Blocks),
//! whole and in pieces of input and output.

use super::zstd_decompress::{DCtx, FrameHeader, FrameType, InBuffer, OutBuffer, get_frame_header};
use crate::third_party::zstd::ErrorCode;
use crate::third_party::zstd::common::xxhash::Xxh64State;
use crate::third_party::zstd::common::zstd_internal::ZSTD_CONTENTSIZE_UNKNOWN;

/// A block: Last_Block, Block_Type (0 raw, 1 RLE) and its content (an RLE block's one byte and size).
enum Block<'a> {
    Raw(&'a [u8]),
    Rle(u8, u32),
}

/// A frame of `blocks` with Frame_Header_Descriptor `fhd`, the given window descriptor and content size field
/// bytes, and a checksum over the content when `fhd` asks for one.
fn frame(fhd: u8, window: Option<u8>, fcs: &[u8], blocks: &[Block<'_>]) -> (Vec<u8>, Vec<u8>) {
    let mut f = 0xFD2F_B528u32.to_le_bytes().to_vec();
    f.push(fhd);
    f.extend(window);
    f.extend_from_slice(fcs);
    let mut content = Vec::new();
    for (i, block) in blocks.iter().enumerate() {
        let last = u32::from(i + 1 == blocks.len());
        let (ty, size, body): (u32, u32, Vec<u8>) = match block {
            Block::Raw(b) => (0, b.len() as u32, b.to_vec()),
            Block::Rle(b, n) => (1, *n, vec![*b]),
        };
        f.extend_from_slice(&(last | (ty << 1) | (size << 3)).to_le_bytes()[..3]);
        f.extend_from_slice(&body);
        match block {
            Block::Raw(b) => content.extend_from_slice(b),
            Block::Rle(b, n) => content.extend(std::iter::repeat_n(*b, *n as usize)),
        }
    }
    if fhd & 4 != 0 {
        let mut h = Xxh64State::new(0);
        h.update(&content);
        f.extend_from_slice(&(h.digest() as u32).to_le_bytes());
    }
    (f, content)
}

/// Decodes `input` handed in pieces of `in_step` bytes into rooms of `out_step`, the way a caller loops, and
/// answers the output and the last call's result.
fn decode(
    dctx: &mut DCtx,
    input: &[u8],
    in_step: usize,
    out_step: usize,
) -> (Vec<u8>, Result<usize, ErrorCode>) {
    let mut output = Vec::new();
    let mut fed = 0;
    let mut room = vec![0u8; out_step];
    let mut result;
    loop {
        let end = (fed + in_step).min(input.len());
        let mut inb = InBuffer {
            src: &input[fed..end],
            pos: 0,
        };
        let mut outb = OutBuffer {
            dst: &mut room,
            pos: 0,
        };
        result = dctx.decompress_stream(&mut outb, &mut inb);
        let written = outb.pos;
        output.extend_from_slice(&room[..written]);
        if result.is_err() {
            break;
        }
        fed += inb.pos;
        if fed == input.len() && result == Ok(0) {
            break;
        }
        // With input left, every call moves something.
        assert!(inb.pos > 0 || written > 0, "no progress at input {fed}");
    }
    (output, result)
}

#[test]
fn frame_header_fields() {
    let mut zfh = FrameHeader {
        frame_content_size: 0,
        window_size: 0,
        block_size_max: 0,
        frame_type: FrameType::Skippable,
        header_size: 0,
        dict_id: 0,
        checksum_flag: false,
    };
    // Window_Descriptor 0x5b: exponent 11 + 10, mantissa 3, so 2^21 + 3 * 2^18. A two-byte Dictionary_ID and
    // a two-byte Frame_Content_Size (stored minus 256).
    let header = [0x28, 0xB5, 0x2F, 0xFD, 0x46, 0x5B, 0x34, 0x12, 0x00, 0x01];
    assert_eq!(get_frame_header(&mut zfh, &header[..9]), Ok(10));
    assert_eq!(get_frame_header(&mut zfh, &header), Ok(0));
    assert_eq!(zfh.frame_type, FrameType::Frame);
    assert_eq!(zfh.header_size, 10);
    assert_eq!(zfh.window_size, (1 << 21) + 3 * (1 << 18));
    assert_eq!(zfh.block_size_max, 128 * 1024);
    assert_eq!(zfh.dict_id, 0x1234);
    assert_eq!(zfh.frame_content_size, 0x100 + 256);
    assert!(zfh.checksum_flag);

    // Single_Segment with a one-byte Frame_Content_Size: the window is the content.
    assert_eq!(
        get_frame_header(&mut zfh, &[0x28, 0xB5, 0x2F, 0xFD, 0x20, 0x07]),
        Ok(0)
    );
    assert_eq!(
        (zfh.window_size, zfh.frame_content_size, zfh.block_size_max),
        (7, 7, 7)
    );

    // No content size field and no single segment: the size is unknown.
    assert_eq!(
        get_frame_header(&mut zfh, &[0x28, 0xB5, 0x2F, 0xFD, 0x00, 0x00]),
        Ok(0)
    );
    assert_eq!(zfh.frame_content_size, ZSTD_CONTENTSIZE_UNKNOWN);
    assert_eq!(zfh.window_size, 1024);

    // The reserved bit, and a window exponent past ZSTD_WINDOWLOG_MAX.
    assert_eq!(
        get_frame_header(&mut zfh, &[0x28, 0xB5, 0x2F, 0xFD, 0x08, 0x00]),
        Err(ErrorCode::FrameParameterUnsupported)
    );
    assert_eq!(
        get_frame_header(&mut zfh, &[0x28, 0xB5, 0x2F, 0xFD, 0x00, 22 << 3]),
        Err(ErrorCode::FrameParameterWindowTooLarge)
    );

    // A skippable frame's header, and short prefixes checked against both magic numbers.
    assert_eq!(
        get_frame_header(&mut zfh, &[0x5A, 0x2A, 0x4D, 0x18, 9, 0, 0, 0]),
        Ok(0)
    );
    assert_eq!(zfh.frame_type, FrameType::Skippable);
    assert_eq!(
        (zfh.dict_id, zfh.frame_content_size, zfh.header_size),
        (10, 9, 8)
    );
    assert_eq!(get_frame_header(&mut zfh, &[0x5A, 0x2A]), Ok(5));
    assert_eq!(get_frame_header(&mut zfh, &[0x28, 0xB5, 0x2F]), Ok(5));
    assert_eq!(
        get_frame_header(&mut zfh, &[0x28, 0xB6]),
        Err(ErrorCode::PrefixUnknown)
    );
}

/// Frames of raw and RLE blocks decode to their content however input and output are cut: whole (one pass),
/// and a byte of input or output at a time (block by block through the window).
#[test]
fn raw_and_rle_blocks_in_any_pieces() {
    let text: Vec<u8> = (0..3000u32).map(|i| (i * 7 % 256) as u8).collect();
    let cases = [
        // Unknown content size, window 2^10 (descriptor 0), checksum.
        frame(
            0x04,
            Some(0x00),
            &[],
            &[
                Block::Raw(&text[..700]),
                Block::Rle(b'z', 300),
                Block::Raw(&text[700..1000]),
            ],
        ),
        // Content size in four bytes, window 2^11, no checksum.
        frame(
            0x80,
            Some(0x08),
            &1300u32.to_le_bytes(),
            &[Block::Rle(0, 1024), Block::Raw(&text[..276])],
        ),
        // Single segment, content size in two bytes (minus 256), checksum, an empty raw block in the middle.
        frame(
            0x64,
            None,
            &(2900u16 - 256).to_le_bytes(),
            &[
                Block::Raw(&text[..2000]),
                Block::Raw(&[]),
                Block::Rle(9, 900),
            ],
        ),
    ];
    for (n, (input, content)) in cases.iter().enumerate() {
        for (in_step, out_step) in [
            (input.len(), 1 << 16),
            (1, 1 << 16),
            (input.len(), 1),
            (7, 13),
            (1, 1),
        ] {
            let mut dctx = DCtx::new();
            let (output, result) = decode(&mut dctx, input, in_step, out_step);
            assert_eq!(
                result,
                Ok(0),
                "case {n}, input {in_step}, output {out_step}"
            );
            assert!(
                &output == content,
                "case {n}, input {in_step}, output {out_step}"
            );
        }
    }
}

/// Two frames, one skippable frame between them, decode as their contents concatenated.
#[test]
fn skippable_frames_and_concatenation() {
    let (a, ca) = frame(0x00, Some(0x00), &[], &[Block::Raw(b"first ")]);
    let (b, cb) = frame(0x24, None, &[6], &[Block::Raw(b"second")]);
    let mut input = a.clone();
    input.extend_from_slice(&[0x50, 0x2A, 0x4D, 0x18, 4, 0, 0, 0, 0xDE, 0xAD, 0xBE, 0xEF]);
    input.extend_from_slice(&b);
    let mut want = ca;
    want.extend_from_slice(&cb);
    for (in_step, out_step) in [(input.len(), 1 << 16), (1, 1 << 16), (3, 2)] {
        let mut dctx = DCtx::new();
        let (output, result) = decode(&mut dctx, &input, in_step, out_step);
        assert_eq!(result, Ok(0));
        assert_eq!(output, want, "input {in_step}, output {out_step}");
    }
}

#[test]
fn checksum_and_content_size_are_checked() {
    let (mut input, _) = frame(0x04, Some(0x00), &[], &[Block::Raw(b"checked")]);
    *input.last_mut().unwrap() ^= 1;
    for in_step in [input.len(), 1] {
        let (_, result) = decode(&mut DCtx::new(), &input, in_step, 64);
        assert_eq!(result, Err(ErrorCode::ChecksumWrong), "input {in_step}");
    }
    // Frame_Content_Size 5 over 7 bytes of content, in one pass and through the window.
    let (input, _) = frame(0x20, None, &[5], &[Block::Raw(b"content")]);
    for out_step in [64, 1] {
        let (_, result) = decode(&mut DCtx::new(), &input, input.len(), out_step);
        assert_eq!(
            result,
            Err(ErrorCode::CorruptionDetected),
            "output {out_step}"
        );
    }
}

/// A frame declaring a 9 MiB window is refused under a 2^23 limit when it goes through the window, and
/// decoded when it fits the caller's room in one pass, which zstd does not limit.
#[test]
fn window_limit() {
    let body = vec![b'w'; 1000];
    // Window_Descriptor 0x69: 2^23 + 1 * 2^20.
    let (input, content) = frame(
        0x80,
        Some(0x69),
        &1000u32.to_le_bytes(),
        &[Block::Raw(&body)],
    );
    let mut dctx = DCtx::new();
    dctx.set_window_log_max(23).unwrap();
    let (output, result) = decode(&mut dctx, &input, input.len(), 999);
    assert_eq!(result, Err(ErrorCode::FrameParameterWindowTooLarge));
    assert!(output.is_empty());
    let mut dctx = DCtx::new();
    dctx.set_window_log_max(23).unwrap();
    let (output, result) = decode(&mut dctx, &input, input.len(), 1000);
    assert_eq!(result, Ok(0));
    assert_eq!(output, content);
    assert_eq!(DCtx::new().set_window_log_max(32), Err(ErrorCode::Generic));
}

/// A header cut short waits for more input; bytes that are no magic number fail at once.
#[test]
fn short_and_foreign_input() {
    let mut dctx = DCtx::new();
    let mut room = [0u8; 16];
    let mut outb = OutBuffer {
        dst: &mut room,
        pos: 0,
    };
    let mut inb = InBuffer {
        src: &[0x28, 0xB5, 0x2F, 0xFD, 0x04],
        pos: 0,
    };
    // The header needs its Window_Descriptor, then a block header.
    assert_eq!(dctx.decompress_stream(&mut outb, &mut inb), Ok(1 + 3));
    assert_eq!(inb.pos, 5);

    let mut dctx = DCtx::new();
    let mut inb = InBuffer {
        src: &[0xDE, 0xAD, 0xBE, 0xEF, 1, 2, 3, 4],
        pos: 0,
    };
    assert_eq!(
        dctx.decompress_stream(&mut outb, &mut inb),
        Err(ErrorCode::PrefixUnknown)
    );
    assert_eq!(inb.pos, 0, "an error moves no position");
}

/// ZSTD_NO_FORWARD_PROGRESS_MAX calls that move nothing fail: with output pending and no room, or with no
/// input.
#[test]
fn no_forward_progress() {
    let (input, _) = frame(0x00, Some(0x00), &[], &[Block::Raw(b"pending output")]);
    let mut dctx = DCtx::new();
    let mut room = [0u8; 4];
    let mut inb = InBuffer {
        src: &input,
        pos: 0,
    };
    let mut outb = OutBuffer {
        dst: &mut room,
        pos: 0,
    };
    assert_eq!(dctx.decompress_stream(&mut outb, &mut inb), Ok(1));
    assert_eq!(outb.pos, 4);
    let mut empty: [u8; 0] = [];
    let mut results = Vec::new();
    for _ in 0..16 {
        let mut outb = OutBuffer {
            dst: &mut empty,
            pos: 0,
        };
        results.push(dctx.decompress_stream(&mut outb, &mut inb));
    }
    assert!(results[..15].iter().all(|r| r.is_ok()));
    assert_eq!(results[15], Err(ErrorCode::NoForwardProgressDestFull));

    // A raw block waits for its bytes. (A frame not yet begun answers an empty input with a hint before
    // counting, as zstd does.)
    let mut dctx = DCtx::new();
    let mut outb = OutBuffer {
        dst: &mut room,
        pos: 0,
    };
    let mut inb = InBuffer {
        src: &input[..9],
        pos: 0,
    };
    assert!(dctx.decompress_stream(&mut outb, &mut inb).is_ok());
    assert_eq!(inb.pos, 9);
    for i in 0..16 {
        let mut outb = OutBuffer {
            dst: &mut room,
            pos: 0,
        };
        let mut inb = InBuffer { src: &[], pos: 0 };
        let r = dctx.decompress_stream(&mut outb, &mut inb);
        if i < 15 {
            assert!(r.is_ok());
        } else {
            assert_eq!(r, Err(ErrorCode::NoForwardProgressInputEmpty));
        }
    }
}

/// The test text: byte i of an LCG's stream over 32 letters, the input testdata/literals_*.zst compress. They
/// were made by upstream zstd 10da6ba6's compressor (a scratch build) at level 19 with ZSTD_c_minMatch 7 and a
/// checksum, so the text, which has no repeat that long, is all literals: literals_140000.zst holds a
/// 131072-literal four-stream Huffman block and a Treeless_Literals_Block, literals_200.zst one single-stream
/// block.
fn lcg_text(n: usize) -> Vec<u8> {
    let mut x: u64 = 1;
    (0..n)
        .map(|_| {
            x = (x * 1_103_515_245 + 12_345) % (1 << 31);
            b'a' + ((x >> 16) % 32) as u8
        })
        .collect()
}

/// Huffman-coded literals, one stream and four, a table and its repeat, decode whatever the room: in one pass
/// with room for the literals past the block (ZSTD_in_dst), in one pass without it, and through the window
/// (literals split between the window and the extra buffer).
#[test]
fn huffman_literals() {
    for (data, n) in [
        (
            &include_bytes!("../testdata/literals_140000.zst")[..],
            140_000,
        ),
        (&include_bytes!("../testdata/literals_200.zst")[..], 200),
    ] {
        let text = lcg_text(n);
        for (in_step, out_step) in [
            (data.len(), 1 << 20),
            (data.len(), n),
            (data.len(), 4096),
            (1000, 1 << 20),
            (1, 7),
        ] {
            let (output, result) = decode(&mut DCtx::new(), data, in_step, out_step);
            assert_eq!(
                result,
                Ok(0),
                "{n} bytes, input {in_step}, output {out_step}"
            );
            assert!(
                output == text,
                "{n} bytes, input {in_step}, output {out_step}"
            );
        }
    }
}

/// A Huffman stream not consumed exactly, and a Treeless_Literals_Block with no table before it, fail.
#[test]
fn huffman_literals_corrupt() {
    let data = include_bytes!("../testdata/literals_200.zst");
    // The block's last byte (before the checksum) is the end of its Huffman stream's bits; the sequence count
    // after it is 0. The stream's final byte (just before that count) is changed.
    let mut bad = data.to_vec();
    let at = bad.len() - 4 - 2;
    bad[at] ^= 0x40;
    for out_step in [1 << 20, 16] {
        let (_, result) = decode(&mut DCtx::new(), &bad, bad.len(), out_step);
        assert!(result.is_err(), "output {out_step}");
    }
    // The block's literals header turned to Treeless_Literals_Block (type 3).
    let mut treeless = data.to_vec();
    let lit_header = 6 + 3;
    assert_eq!(treeless[lit_header] & 3, 2);
    treeless[lit_header] |= 3;
    let (_, result) = decode(&mut DCtx::new(), &treeless, treeless.len(), 1 << 20);
    assert_eq!(result, Err(ErrorCode::DictionaryCorrupted));
}

/// A compressed block of `literals` as a Raw_Literals_Block (type 0) or an RLE_Literals_Block (type 1) with a
/// three-byte header, and no sequences, in a frame of unknown size with a window of 2^17.
fn literals_frame(lit_type: u8, literals: &[u8], n: usize) -> Vec<u8> {
    let mut block = vec![
        lit_type | (3 << 2) | ((n as u8 & 0xF) << 4),
        (n >> 4) as u8,
        (n >> 12) as u8,
    ];
    block.extend_from_slice(literals);
    block.push(0);
    let mut f = 0xFD2F_B528u32.to_le_bytes().to_vec();
    f.extend_from_slice(&[0x00, 7 << 3]);
    f.extend_from_slice(&(1 | (2 << 1) | ((block.len() as u32) << 3)).to_le_bytes()[..3]);
    f.extend_from_slice(&block);
    f
}

/// Raw literals (copied, since only the sequence count follows them) and RLE literals, each also beyond the
/// extra buffer's 64 KiB, split between the window and that buffer.
#[test]
fn raw_and_rle_literals() {
    let text = lcg_text(100_000);
    for n in [5, 40, 70_000, 100_000] {
        let raw = literals_frame(0, &text[..n], n);
        let rle = literals_frame(1, b"q", n);
        for (in_step, out_step) in [
            (usize::MAX, 1 << 20),
            (usize::MAX, n),
            (usize::MAX, 333),
            (17, 1 << 20),
        ] {
            let (output, result) = decode(&mut DCtx::new(), &raw, in_step.min(raw.len()), out_step);
            assert_eq!(result, Ok(0), "raw {n}, input {in_step}, output {out_step}");
            assert!(
                output == text[..n],
                "raw {n}, input {in_step}, output {out_step}"
            );
            let (output, result) = decode(&mut DCtx::new(), &rle, in_step.min(rle.len()), out_step);
            assert_eq!(result, Ok(0), "rle {n}, input {in_step}, output {out_step}");
            assert!(
                output.iter().all(|&b| b == b'q') && output.len() == n,
                "rle {n}"
            );
        }
    }
    // Literals past the block's maximum, and a sequences section that does not end where the block does.
    let (_, result) = decode(
        &mut DCtx::new(),
        &literals_frame(0, &text[..5], 1 << 17 | 1),
        64,
        64,
    );
    assert!(result.is_err());
    let mut trailing = literals_frame(0, &text[..5], 5);
    trailing[6] += 8; // Block_Size one larger.
    trailing.push(0);
    let (_, result) = decode(&mut DCtx::new(), &trailing, trailing.len(), 64);
    assert_eq!(result, Err(ErrorCode::CorruptionDetected));
}

/// Words from a fixed list picked by the LCG of lcg_text: the text testdata/words_*.zst compress, with
/// repeats near and far.
fn word_text(n: usize) -> Vec<u8> {
    const WORDS: [&str; 16] = [
        "zstd",
        "window",
        "offset",
        "literal",
        "match",
        "sequence",
        "frame",
        "block",
        "huffman",
        "entropy",
        "repeat",
        "dictionary",
        "stream",
        "chrome",
        "decoder",
        "the",
    ];
    let mut x: u64 = 1;
    let mut out = Vec::new();
    while out.len() < n {
        x = (x * 1_103_515_245 + 12_345) % (1 << 31);
        out.extend_from_slice(WORDS[((x >> 16) % 16) as usize].as_bytes());
        out.push(b' ');
    }
    out.truncate(n);
    out
}

/// Frames with sequences, made by a scratch build of upstream zstd 10da6ba6's compressor over word_text(60000):
/// words_w10.zst at level 19 with a 1 KiB window (ZSTD_c_windowLog 10) and a checksum, so the stream's window
/// wraps many times and matches reach into the extDict; words_w17.zst at level 3 with a 128 KiB window;
/// words_l1.zst at level 1 with a checksum. Each decodes in one pass and through the window, in pieces.
#[test]
fn sequences() {
    let text = word_text(60_000);
    for (name, data) in [
        ("w10", &include_bytes!("../testdata/words_w10.zst")[..]),
        ("w17", &include_bytes!("../testdata/words_w17.zst")[..]),
        ("l1", &include_bytes!("../testdata/words_l1.zst")[..]),
    ] {
        for (in_step, out_step) in [
            (data.len(), 1 << 20),
            (data.len(), 60_000),
            (data.len(), 4096),
            (999, 1 << 20),
            (1, 1),
            (13, 3333),
        ] {
            let (output, result) = decode(&mut DCtx::new(), data, in_step, out_step);
            assert_eq!(result, Ok(0), "{name}, input {in_step}, output {out_step}");
            assert!(output == text, "{name}, input {in_step}, output {out_step}");
        }
    }
}

/// words_dict.zst: word_text(60000) compressed at level 19 against word_text(3000) as a raw-content
/// dictionary (ZSTD_dct_rawContent), decoded with that dictionary loaded by reference; without it, it fails.
#[test]
fn raw_content_dictionary() {
    let text = word_text(60_000);
    let data = include_bytes!("../testdata/words_dict.zst");
    let dict: std::rc::Rc<[u8]> = word_text(3000).into();
    for (in_step, out_step) in [(data.len(), 1 << 20), (data.len(), 4096), (7, 1)] {
        let mut dctx = DCtx::new();
        dctx.load_dictionary_raw_content(dict.clone());
        let (output, result) = decode(&mut dctx, data, in_step, out_step);
        assert_eq!(result, Ok(0), "input {in_step}, output {out_step}");
        assert!(output == text, "input {in_step}, output {out_step}");
    }
    let (_, result) = decode(&mut DCtx::new(), data, data.len(), 1 << 20);
    assert!(result.is_err());
}

/// A frame with sequences and a checksum, corrupted anywhere, never panics, and decodes to the text or fails:
/// some bits the format ignores (upstream zstd decodes byte 103 ^ 0x80 to the same text).
#[test]
fn sequences_corrupt() {
    let data = include_bytes!("../testdata/words_w10.zst");
    let text = word_text(60_000);
    for at in (6..data.len()).step_by(97) {
        for flip in [0x01, 0x80] {
            let mut bad = data.to_vec();
            bad[at] ^= flip;
            for out_step in [1 << 20, 1000] {
                let (output, result) = decode(&mut DCtx::new(), &bad, bad.len(), out_step);
                assert!(
                    result.is_err() || output == text,
                    "byte {at} ^ {flip:#x}, output {out_step}"
                );
            }
        }
    }
}

/// A Frame_Content_Size of 0 leaves a compressed block no room, so no segment starts and the block (with no
/// literals and no sequences) decodes to nothing, in one pass and through a window of no bytes; with a
/// dictionary loaded too.
#[test]
fn compressed_block_with_no_room() {
    let mut input = 0xFD2F_B528u32.to_le_bytes().to_vec();
    input.extend_from_slice(&[0x80, 0x00, 0, 0, 0, 0]);
    input.extend_from_slice(&[1 | (2 << 1) | (2 << 3), 0, 0, 0x00, 0x00]);
    for dict in [false, true] {
        for in_step in [input.len(), 1] {
            let mut dctx = DCtx::new();
            if dict {
                dctx.load_dictionary_raw_content(word_text(100).into());
            }
            let (output, result) = decode(&mut dctx, &input, in_step, 8);
            assert_eq!(result, Ok(0), "dictionary {dict}, input {in_step}");
            assert!(output.is_empty());
        }
    }
}
