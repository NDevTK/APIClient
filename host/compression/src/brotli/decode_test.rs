//! The decoder over brotli's own corpus (tests/testdata at the pinned revision, the inputs of its CMake
//! compatibility tests, each `*.compressed*` file decoding to the file it names), over the Brotli files of
//! Chromium's net/data/filter_unittests (BrotliSourceStreamTest, with and without the raw dictionary), and over
//! the compound dictionary cases of brotli's java/org/brotli/dec/CompoundDictionaryTest. Every stream is decoded
//! whole and split across many calls, and both must agree. The RFC 7932 tables are checked against the check
//! values the RFC and brotli's generated sources state.

use std::rc::Rc;

use super::common::dictionary::BROTLI_DICTIONARY;
use super::common::transform::{
    BROTLI_TRANSFORMS, BrotliWordTransformType, PREFIX_SUFFIX, PREFIX_SUFFIX_MAP,
};
use super::dec::decode::{BrotliDecoderErrorCode, BrotliDecoderResult, brotli_decoder_decompress};
use super::dec::prefix::CMD_LUT;
use super::dec::state::BrotliDecoderState;

/// RFC 7932 Appendix C Computing CRC-32 Check Values.
fn crc32(v: &[u8]) -> u32 {
    const POLY: u32 = 0xedb88320;
    let mut crc = 0xffffffffu32;
    for &b in v {
        let mut c = (crc ^ u32::from(b)) & 0xff;
        for _ in 0..8 {
            c = if c & 1 != 0 { POLY ^ (c >> 1) } else { c >> 1 };
        }
        crc = c ^ (crc >> 8);
    }
    crc ^ 0xffffffff
}

/// What a decode in pieces reached: the last call's result and error code, the output, and the input
/// consumed.
#[derive(Debug, PartialEq)]
pub(super) struct Decoded {
    pub result: BrotliDecoderResult,
    pub error_code: BrotliDecoderErrorCode,
    pub output: Vec<u8>,
    pub consumed: usize,
}

/// Decodes `input` handed over in pieces whose sizes cycle through `in_steps`, into output room whose sizes
/// cycle through `out_steps`, until the decoder succeeds, fails, or needs input past the end and has written
/// all it holds: a call that needs more input pushes out what the room allows, and a reader drains the rest
/// with calls that hand it none.
pub(super) fn decode_in_steps(
    dictionary: &[&[u8]],
    input: &[u8],
    in_steps: &[usize],
    out_steps: &[usize],
) -> Decoded {
    let mut s = BrotliDecoderState::new();
    for d in dictionary {
        assert!(s.attach_dictionary(Rc::from(*d)));
    }
    let mut output = Vec::new();
    let (mut in_pos, mut in_end) = (0, in_steps[0].min(input.len()));
    let (mut in_step, mut out_step) = (0, 0);
    loop {
        let room_len = out_steps[out_step % out_steps.len()];
        let mut room = vec![0u8; room_len];
        out_step += 1;
        let mut next_in = &input[in_pos..in_end];
        let mut next_out = &mut room[..];
        let result = s.decompress_stream(&mut next_in, &mut next_out);
        let written = room_len - next_out.len();
        in_pos = in_end - next_in.len();
        output.extend_from_slice(&room[..written]);
        match result {
            BrotliDecoderResult::NeedsMoreInput => {
                assert_eq!(
                    in_pos, in_end,
                    "needing more input before consuming all of it"
                );
                if in_end == input.len() {
                    if written == 0 {
                        break;
                    }
                    continue;
                }
                in_step += 1;
                in_end = in_end
                    .saturating_add(in_steps[in_step % in_steps.len()])
                    .min(input.len());
            }
            BrotliDecoderResult::NeedsMoreOutput => {
                assert_ne!(written, 0, "needing more output after writing none")
            }
            BrotliDecoderResult::Success | BrotliDecoderResult::Error => {
                let last = s.decompress_stream(&mut &[0u8][..], &mut &mut [0u8; 1][..]);
                if result == BrotliDecoderResult::Error {
                    assert_eq!(last, BrotliDecoderResult::Error, "a call after an error");
                }
                return Decoded {
                    result,
                    error_code: s.error_code(),
                    output,
                    consumed: in_pos,
                };
            }
        }
    }
    Decoded {
        result: BrotliDecoderResult::NeedsMoreInput,
        error_code: s.error_code(),
        output,
        consumed: in_pos,
    }
}

/// The ways each stream is split: whole; a byte of input and of output at a time; and input and output in
/// pieces of varied sizes. Output room of a byte at a time is used only where the output is short.
fn splits(output_len: usize) -> Vec<(Vec<usize>, Vec<usize>)> {
    let whole = (vec![usize::MAX], vec![output_len + 1]);
    let bytewise_out = if output_len <= 1 << 16 {
        vec![1]
    } else {
        vec![1, 4093]
    };
    vec![
        whole,
        (vec![1], bytewise_out),
        (
            vec![2, 3, 5, 8, 13, 21, 34, 55, 89, 144, 233],
            vec![17, 1, 1000, 3],
        ),
        (vec![4096], vec![65536]),
    ]
}

/// Decodes `input` whole and split; every split reaches the same result. A stream that decodes, or ends
/// early, gives the same output and consumes the same input however it is split. A failing one gives the
/// output before its error, which is longer when splitting pushed more out before the error was found; its
/// error code can differ too, as an overlong meta-block is found by the first push of output or at the
/// meta-block's end.
pub(super) fn decode_every_way(
    dictionary: &[&[u8]],
    input: &[u8],
    output_len_hint: usize,
) -> Decoded {
    let mut ways = splits(output_len_hint).into_iter();
    let (in_steps, out_steps) = ways.next().expect("the whole decode");
    let whole = decode_in_steps(dictionary, input, &in_steps, &out_steps);
    for (in_steps, out_steps) in ways {
        let split = decode_in_steps(dictionary, input, &in_steps, &out_steps);
        assert_eq!(
            split.result, whole.result,
            "{in_steps:?} {out_steps:?}: {:?} {:?}",
            split.error_code, whole.error_code
        );
        if whole.result == BrotliDecoderResult::Error {
            let n = split.output.len().min(whole.output.len());
            assert!(
                split.output[..n] == whole.output[..n],
                "{in_steps:?} {out_steps:?}: the outputs differ"
            );
        } else {
            assert_eq!(split.consumed, whole.consumed, "{in_steps:?} {out_steps:?}");
            assert!(
                split.output == whole.output,
                "{in_steps:?} {out_steps:?}: the outputs differ"
            );
        }
    }
    whole
}

fn read(path: &str) -> Vec<u8> {
    let path = format!("{}/src/brotli/{path}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// brotli's compatibility tests: every `*.compressed*` file of tests/testdata decodes to the file its name
/// starts with.
#[test]
fn compatibility() {
    let dir = format!("{}/src/brotli/testdata", env!("CARGO_MANIFEST_DIR"));
    let mut inputs: Vec<String> = std::fs::read_dir(&dir)
        .expect("the corpus")
        .map(|e| {
            e.expect("a corpus entry")
                .file_name()
                .into_string()
                .expect("a corpus name")
        })
        .filter(|name| name.contains(".compressed"))
        .collect();
    inputs.sort();
    assert_eq!(inputs.len(), 45, "the corpus's compressed files");
    for name in inputs {
        let reference = &name[..name.find(".compressed").expect("a compressed file")];
        let expected = read(&format!("testdata/{reference}"));
        let compressed = read(&format!("testdata/{name}"));
        let decoded = decode_every_way(&[], &compressed, expected.len());
        assert_eq!(
            decoded.result,
            BrotliDecoderResult::Success,
            "{name}: {:?}",
            decoded.error_code
        );
        assert!(
            decoded.output == expected,
            "{name} decodes to other bytes than {reference}"
        );
        assert_eq!(decoded.consumed, compressed.len(), "{name}");
    }
}

/// BrotliSourceStreamTest's google.br.
#[test]
fn filter_unittests_google_br() {
    let expected = read("filter_unittests/google.txt");
    let decoded = decode_every_way(&[], &read("filter_unittests/google.br"), expected.len());
    assert_eq!(decoded.result, BrotliDecoderResult::Success);
    assert!(decoded.output == expected);
}

/// BrotliSourceStreamTest.WithDictionary: google.sbr against the raw dictionary test.dict, whole and in two
/// prefixes.
#[test]
fn filter_unittests_with_dictionary() {
    let expected = read("filter_unittests/google.txt");
    let dictionary = read("filter_unittests/test.dict");
    let sbr = read("filter_unittests/google.sbr");
    for pieces in [
        vec![&dictionary[..]],
        vec![&dictionary[..1000], &dictionary[1000..]],
    ] {
        let decoded = decode_every_way(&pieces, &sbr, expected.len());
        assert_eq!(
            decoded.result,
            BrotliDecoderResult::Success,
            "{:?}",
            decoded.error_code
        );
        assert!(decoded.output == expected);
    }
}

/// CompoundDictionaryTest: one copy of 22 bytes from past the window, read from the static dictionary without
/// prefixes and from the prefixes when attached, whole or in two pieces.
#[test]
fn compound_dictionary() {
    const ONE_COPY: [u8; 11] = [
        0xa1, 0xa8, 0x00, 0xc0, 0x2f, 0x01, 0x10, 0xc4, 0x44, 0x09, 0x00,
    ];
    const TEXT: &[u8] = b"Kot lomom kolol slona!";
    let decoded = decode_every_way(&[], &ONE_COPY, TEXT.len());
    assert_eq!(decoded.result, BrotliDecoderResult::Success);
    assert_eq!(decoded.output, b"alternate\" type=\"appli");
    let decoded = decode_every_way(&[TEXT], &ONE_COPY, TEXT.len());
    assert_eq!(
        (decoded.result, &decoded.output[..]),
        (BrotliDecoderResult::Success, TEXT)
    );
    let decoded = decode_every_way(&[&TEXT[..13], &TEXT[13..]], &ONE_COPY, TEXT.len());
    assert_eq!(
        (decoded.result, &decoded.output[..]),
        (BrotliDecoderResult::Success, TEXT)
    );
}

/// BrotliDecoderAttachDictionary refuses a prefix once decoding has begun, and a sixteenth.
#[test]
fn attach_dictionary_limits() {
    let mut s = BrotliDecoderState::new();
    for _ in 0..15 {
        assert!(s.attach_dictionary(Rc::from(&b"x"[..])));
    }
    assert!(!s.attach_dictionary(Rc::from(&b"x"[..])));
    let mut s = BrotliDecoderState::new();
    let mut input = &[0x1b_u8][..];
    assert_eq!(
        s.decompress_stream(&mut input, &mut &mut [][..]),
        BrotliDecoderResult::NeedsMoreInput
    );
    assert!(!s.attach_dictionary(Rc::from(&b"x"[..])));
}

/// DecompressBrotliCert's one-shot decode: the output room bounds the stream, and bytes after the stream are
/// ignored.
#[test]
fn decompress_one_shot() {
    let compressed = read("testdata/quickfox.compressed");
    let expected = read("testdata/quickfox");
    let mut out = vec![0u8; expected.len()];
    assert_eq!(
        brotli_decoder_decompress(&compressed, &mut out),
        (BrotliDecoderResult::Success, expected.len())
    );
    assert_eq!(out, expected);
    let mut trailing = compressed.clone();
    trailing.extend_from_slice(b"trailing");
    assert_eq!(
        brotli_decoder_decompress(&trailing, &mut out),
        (BrotliDecoderResult::Success, expected.len())
    );
    let mut short = vec![0u8; expected.len() - 1];
    assert_eq!(
        brotli_decoder_decompress(&compressed, &mut short).0,
        BrotliDecoderResult::Error
    );
    let mut long = vec![0u8; expected.len() + 1];
    assert_eq!(
        brotli_decoder_decompress(&compressed, &mut long),
        (BrotliDecoderResult::Success, expected.len())
    );
    assert_eq!(
        brotli_decoder_decompress(&compressed[..10], &mut long).0,
        BrotliDecoderResult::Error
    );
}

/// RFC 7932 Appendix A: the dictionary is 122,784 bytes with CRC-32 0x5136cb04, bucketed as dictionary.h
/// asserts.
#[test]
fn rfc7932_dictionary() {
    let d = &BROTLI_DICTIONARY;
    assert_eq!((d.data.len(), crc32(d.data)), (122784, 0x5136cb04));
    for i in 0..31 {
        let bits = u32::from(d.size_bits_by_length[i]);
        let bucket = if bits != 0 { (i as u32) << bits } else { 0 };
        assert_eq!(
            d.offsets_by_length[i + 1],
            d.offsets_by_length[i] + bucket,
            "length {i}"
        );
    }
    assert_eq!(d.offsets_by_length[31] as usize, d.data.len());
}

/// RFC 7932 Appendix B: the 121 transforms, each as its prefix and a zero, the RFC's number for its type, and its
/// suffix and a zero, are 648 bytes with CRC-32 0x3d965f81.
#[test]
fn rfc7932_transforms() {
    use BrotliWordTransformType::*;
    let string = |id: u8| {
        let s = &PREFIX_SUFFIX[usize::from(PREFIX_SUFFIX_MAP[usize::from(id)])..];
        &s[1..1 + usize::from(s[0])]
    };
    let mut bytes = Vec::new();
    for t in &BROTLI_TRANSFORMS {
        bytes.extend_from_slice(string(t.prefix_id));
        bytes.push(0);
        let n = t.transform_type as u8;
        bytes.push(match t.transform_type {
            Identity => 0,
            UppercaseFirst => 1,
            UppercaseAll => 2,
            OmitFirst1 | OmitFirst2 | OmitFirst3 | OmitFirst4 | OmitFirst5 | OmitFirst6
            | OmitFirst7 | OmitFirst8 | OmitFirst9 => n - OmitFirst1 as u8 + 3,
            _ => n - OmitLast1 as u8 + 12,
        });
        bytes.extend_from_slice(string(t.suffix_id));
        bytes.push(0);
    }
    assert_eq!((bytes.len(), crc32(&bytes)), (648, 0x3d965f81));
}

/// kCmdLut as BrotliDecoderInitCmdLut computes it is prefix_inc.h's table: each element's six fields, the offsets
/// little-endian, have the CRC-32 of the table in prefix_inc.h at the pinned revision.
#[test]
fn cmd_lut() {
    let mut bytes = Vec::new();
    for e in &CMD_LUT {
        bytes.extend_from_slice(&[
            e.insert_len_extra_bits,
            e.copy_len_extra_bits,
            e.distance_code as u8,
            e.context,
        ]);
        bytes.extend_from_slice(&e.insert_len_offset.to_le_bytes());
        bytes.extend_from_slice(&e.copy_len_offset.to_le_bytes());
    }
    assert_eq!((bytes.len(), crc32(&bytes)), (5632, 0x4cbb9a0e));
}
