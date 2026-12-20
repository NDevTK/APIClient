//! zstd's decompress/zstd_decompress_block.c: a block's header (RFC 8878 §3.1.1.2 Blocks) and a compressed
//! block's decoding into the frame's output, against the history the frame decoder tracks.

use crate::third_party::zstd::common::zstd_internal::{
    BlockProperties, BlockType, ZSTD_BLOCKHEADERSIZE, read_le24,
};
use crate::third_party::zstd::{ErrorCode, ZstdResult};

/// ZSTD_getcBlockSize: the block header at the start of `src`. The block's size in the input: Block_Size, or 1
/// for an RLE block, whose one byte regenerates `orig_size` bytes.
pub fn get_c_block_size(src: &[u8]) -> ZstdResult<(usize, BlockProperties)> {
    if src.len() < ZSTD_BLOCKHEADERSIZE {
        return Err(ErrorCode::SrcSizeWrong);
    }
    let c_block_header = read_le24(src);
    let c_size = c_block_header >> 3;
    let bp = BlockProperties {
        last_block: c_block_header & 1 != 0,
        block_type: match (c_block_header >> 1) & 3 {
            0 => BlockType::Raw,
            1 => BlockType::Rle,
            2 => BlockType::Compressed,
            _ => BlockType::Reserved,
        },
        orig_size: c_size,
    };
    match bp.block_type {
        BlockType::Rle => Ok((1, bp)),
        BlockType::Reserved => Err(ErrorCode::CorruptionDetected),
        _ => Ok((c_size as usize, bp)),
    }
}

/// Which buffer a history pointer points into: the raw-content dictionary, the stream's own output buffer, or
/// the caller's output in a one-pass decode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Buf {
    Dict,
    OutBuff,
    Dst,
}

/// A position in one of those buffers; C's pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pos {
    pub buf: Buf,
    pub off: usize,
}

/// The DCtx's history pointers. Matches reach back through the current segment (from `prefix_start`) and then
/// the one before it, the extDict: the `ext_len` bytes that end at `dict_end`. C keeps virtualStart, which is
/// `ext_len` before `prefix_start`.
#[derive(Clone, Copy, Debug, Default)]
pub struct History {
    pub previous_dst_end: Option<Pos>,
    pub prefix_start: Option<Pos>,
    pub ext_len: usize,
    pub dict_end: Option<Pos>,
}

impl History {
    /// ZSTD_checkContinuity: output going to `dst` that does not follow the last output starts a new segment,
    /// and the previous segment becomes the extDict.
    pub fn check_continuity(&mut self, dst: Pos, dst_size: usize) {
        if Some(dst) != self.previous_dst_end && dst_size > 0 {
            self.dict_end = self.previous_dst_end;
            self.ext_len = match (self.previous_dst_end, self.prefix_start) {
                (Some(end), Some(start)) => {
                    assert_eq!(end.buf, start.buf, "a segment lies in one buffer");
                    end.off - start.off
                }
                (None, None) => 0,
                (end, start) => unreachable!("segment {start:?}..{end:?} has one end"),
            };
            self.prefix_start = Some(dst);
            self.previous_dst_end = Some(dst);
        }
    }
}

/// ZSTD_decompressBlock_internal: decodes the compressed block `src` into `dst` from `op`, at most `capacity`
/// bytes, and answers the count.
///
/// Named residual. Not covered: the Literals_Section and Sequences_Section (RFC 8878 §3.1.1.3 Compressed
/// Blocks). Next diff: the literals section with its Huffman decoding, then the sequences with FSE. Its absence
/// shows as every compressed block failing to decode.
pub fn decompress_block_internal(
    _history: &History,
    _dst: &mut [u8],
    _op: usize,
    _capacity: usize,
    _src: &[u8],
    _streaming: bool,
) -> ZstdResult<usize> {
    debug_assert!(
        false,
        "a compressed block reached a decoder without its literals and sequences sections; build them"
    );
    Err(ErrorCode::Generic)
}
