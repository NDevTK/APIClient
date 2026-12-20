//! zstd's decompress/zstd_decompress_block.c: a block's header (RFC 8878 §3.1.1.2 Blocks) and a compressed
//! block's decoding into the frame's output, against the history the frame decoder tracks.

use super::huf_decompress::HufDTable;
use crate::third_party::zstd::common::zstd_internal::{
    BlockProperties, BlockType, WILDCOPY_OVERLENGTH, ZSTD_BLOCKHEADERSIZE, read_le16, read_le24,
    read_le32,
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

/// ZSTD_LITBUFFEREXTRASIZE: the DCtx's own literal buffer, which takes literals that do not fit the output.
pub const ZSTD_LITBUFFEREXTRASIZE: usize = 1 << 16;
/// MIN_CBLOCK_SIZE, MIN_LITERALS_FOR_4_STREAMS and LONGNBSEQ.
const MIN_CBLOCK_SIZE: usize = 2;
const MIN_LITERALS_FOR_4_STREAMS: usize = 6;
const LONGNBSEQ: usize = 0x7F00;
/// ZSTD_HUFFDTABLE_CAPACITY_LOG.
const ZSTD_HUFFDTABLE_CAPACITY_LOG: u32 = 12;

/// Which buffer the literals are read from: the output (after or inside the block's room), the DCtx's extra
/// buffer, or the block's own input (Raw_Literals_Block referenced in place).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LitBuf {
    Dst,
    Extra,
    Src,
}

/// ZSTD_litLocation_e.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LitLocation {
    NotInDst,
    InDst,
    Split,
}

/// The DCtx's literal pointers: litBuffer..litBufferEnd and litPtr, as indices into `buf`. When split, the
/// first literals are in the output and the last ZSTD_LITBUFFEREXTRASIZE in the extra buffer.
#[derive(Clone, Copy, Debug)]
struct Literals {
    location: LitLocation,
    buf: LitBuf,
    buffer: usize,
    buffer_end: usize,
    ptr: usize,
    size: usize,
}

/// ZSTD_DCtx's block decoding state: the entropy tables a block may repeat from the previous one, and the
/// literal buffers.
pub struct BlockDecoder {
    huf_table: HufDTable,
    /// litEntropy: a Huffman table exists for Treeless_Literals_Block.
    lit_entropy: bool,
    lit_extra_buffer: Vec<u8>,
    lits: Literals,
}

impl Default for BlockDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl BlockDecoder {
    pub fn new() -> Self {
        Self {
            huf_table: HufDTable::new(ZSTD_HUFFDTABLE_CAPACITY_LOG),
            lit_entropy: false,
            lit_extra_buffer: vec![0; ZSTD_LITBUFFEREXTRASIZE + WILDCOPY_OVERLENGTH],
            lits: Literals {
                location: LitLocation::NotInDst,
                buf: LitBuf::Extra,
                buffer: 0,
                buffer_end: 0,
                ptr: 0,
                size: 0,
            },
        }
    }

    /// ZSTD_decompressBegin's part: a frame starts with no entropy to repeat.
    pub fn begin(&mut self) {
        self.huf_table = HufDTable::new(ZSTD_HUFFDTABLE_CAPACITY_LOG);
        self.lit_entropy = false;
    }

    /// ZSTD_allocateLiteralsBuffer: places `lit_size` literals for a block whose room in `dst` starts at
    /// `op` and has `dst_capacity` bytes: after the block when a one-pass decode leaves room, else in the extra
    /// buffer when they fit, else split between the block's room and the extra buffer.
    #[allow(clippy::too_many_arguments)]
    fn allocate_literals_buffer(
        &mut self,
        op: usize,
        dst_capacity: usize,
        lit_size: usize,
        streaming: bool,
        expected_write_size: usize,
        split_immediately: bool,
        block_size_max: usize,
    ) {
        debug_assert!(
            lit_size <= block_size_max,
            "{lit_size} literals in a block of {block_size_max}"
        );
        let (location, buf, buffer, buffer_end) = if !streaming
            && dst_capacity > block_size_max + WILDCOPY_OVERLENGTH + lit_size + WILDCOPY_OVERLENGTH
        {
            let start = op + block_size_max + WILDCOPY_OVERLENGTH;
            (LitLocation::InDst, LitBuf::Dst, start, start + lit_size)
        } else if lit_size <= ZSTD_LITBUFFEREXTRASIZE {
            (LitLocation::NotInDst, LitBuf::Extra, 0, lit_size)
        } else if split_immediately {
            let start =
                op + expected_write_size - lit_size + ZSTD_LITBUFFEREXTRASIZE - WILDCOPY_OVERLENGTH;
            (
                LitLocation::Split,
                LitBuf::Dst,
                start,
                start + lit_size - ZSTD_LITBUFFEREXTRASIZE,
            )
        } else {
            // Decoded whole into the output, then partly moved to the extra buffer.
            (
                LitLocation::Split,
                LitBuf::Dst,
                op + expected_write_size - lit_size,
                op + expected_write_size,
            )
        };
        self.lits = Literals {
            location,
            buf,
            buffer,
            buffer_end,
            ptr: buffer,
            size: lit_size,
        };
    }

    /// ZSTD_decodeLiteralsBlock: decodes the Literals_Section `src` starts with (RFC 8878 §3.1.1.3.1
    /// Literals_Section_Header) and answers its size.
    fn decode_literals_block(
        &mut self,
        src: &[u8],
        dst: &mut [u8],
        op: usize,
        dst_capacity: usize,
        streaming: bool,
        block_size_max: usize,
    ) -> ZstdResult<usize> {
        if src.len() < MIN_CBLOCK_SIZE {
            return Err(ErrorCode::CorruptionDetected);
        }
        let lit_enc_type = src[0] & 3;
        let lhl_code = (src[0] >> 2) & 3;
        let expected_write_size = block_size_max.min(dst_capacity);
        match lit_enc_type {
            // Compressed_Literals_Block (2), or Treeless_Literals_Block (3) with the previous table.
            2 | 3 => {
                if lit_enc_type == 3 && !self.lit_entropy {
                    return Err(ErrorCode::DictionaryCorrupted);
                }
                if src.len() < 5 {
                    return Err(ErrorCode::CorruptionDetected);
                }
                let lhc = read_le32(src) as usize;
                let (lh_size, lit_size, lit_c_size, single_stream) = match lhl_code {
                    0 | 1 => (3, (lhc >> 4) & 0x3FF, (lhc >> 14) & 0x3FF, lhl_code == 0),
                    2 => (4, (lhc >> 4) & 0x3FFF, lhc >> 18, false),
                    _ => (
                        5,
                        (lhc >> 4) & 0x3FFFF,
                        (lhc >> 22) + (usize::from(src[4]) << 10),
                        false,
                    ),
                };
                if lit_size > block_size_max {
                    return Err(ErrorCode::CorruptionDetected);
                }
                if !single_stream && lit_size < MIN_LITERALS_FOR_4_STREAMS {
                    return Err(ErrorCode::LiteralsHeaderWrong);
                }
                if lit_c_size + lh_size > src.len() {
                    return Err(ErrorCode::CorruptionDetected);
                }
                if expected_write_size < lit_size {
                    return Err(ErrorCode::DstSizeTooSmall);
                }
                self.allocate_literals_buffer(
                    op,
                    dst_capacity,
                    lit_size,
                    streaming,
                    expected_write_size,
                    false,
                    block_size_max,
                );
                let lits = self.lits;
                let c_src = &src[lh_size..lh_size + lit_c_size];
                let out = match lits.buf {
                    LitBuf::Dst => &mut dst[lits.buffer..lits.buffer + lit_size],
                    LitBuf::Extra => &mut self.lit_extra_buffer[..lit_size],
                    LitBuf::Src => unreachable!("Huffman literals are decoded into a buffer"),
                };
                let huf_success = match (lit_enc_type == 3, single_stream) {
                    (true, true) => self.huf_table.decompress_1x1_using_dtable(out, c_src),
                    (true, false) => self.huf_table.decompress_4x1_using_dtable(out, c_src),
                    (false, true) => self.huf_table.decompress_1x1(out, c_src),
                    (false, false) => self.huf_table.decompress_4x_huf_only(out, c_src),
                };
                if lits.location == LitLocation::Split {
                    debug_assert!(
                        lit_size > ZSTD_LITBUFFEREXTRASIZE,
                        "split literals overflow the extra buffer"
                    );
                    self.lit_extra_buffer[..ZSTD_LITBUFFEREXTRASIZE].copy_from_slice(
                        &dst[lits.buffer_end - ZSTD_LITBUFFEREXTRASIZE..lits.buffer_end],
                    );
                    let moved = ZSTD_LITBUFFEREXTRASIZE - WILDCOPY_OVERLENGTH;
                    dst.copy_within(
                        lits.buffer..lits.buffer + lit_size - ZSTD_LITBUFFEREXTRASIZE,
                        lits.buffer + moved,
                    );
                    self.lits.buffer += moved;
                    self.lits.buffer_end -= WILDCOPY_OVERLENGTH;
                    debug_assert!(
                        self.lits.buffer_end <= op + block_size_max,
                        "split literals past the block"
                    );
                }
                if huf_success.is_err() {
                    return Err(ErrorCode::CorruptionDetected);
                }
                self.lits.ptr = self.lits.buffer;
                self.lits.size = lit_size;
                self.lit_entropy = true;
                Ok(lit_c_size + lh_size)
            }
            // Raw_Literals_Block.
            0 => {
                let (lh_size, lit_size) = match lhl_code {
                    0 | 2 => (1, usize::from(src[0] >> 3)),
                    1 => (2, read_le16(src) as usize >> 4),
                    _ => {
                        if src.len() < 3 {
                            return Err(ErrorCode::CorruptionDetected);
                        }
                        (3, read_le24(src) as usize >> 4)
                    }
                };
                if lit_size > block_size_max {
                    return Err(ErrorCode::CorruptionDetected);
                }
                if expected_write_size < lit_size {
                    return Err(ErrorCode::DstSizeTooSmall);
                }
                self.allocate_literals_buffer(
                    op,
                    dst_capacity,
                    lit_size,
                    streaming,
                    expected_write_size,
                    true,
                    block_size_max,
                );
                if lh_size + lit_size + WILDCOPY_OVERLENGTH > src.len() {
                    // Too close to the input's end to be read in place with wild copies: copied.
                    if lit_size + lh_size > src.len() {
                        return Err(ErrorCode::CorruptionDetected);
                    }
                    let lits = self.lits;
                    let body = &src[lh_size..lh_size + lit_size];
                    if lits.location == LitLocation::Split {
                        let head = lit_size - ZSTD_LITBUFFEREXTRASIZE;
                        dst[lits.buffer..lits.buffer + head].copy_from_slice(&body[..head]);
                        self.lit_extra_buffer[..ZSTD_LITBUFFEREXTRASIZE]
                            .copy_from_slice(&body[head..]);
                    } else {
                        self.lit_slice_mut(dst, lits.buf, lits.buffer, lit_size)
                            .copy_from_slice(body);
                    }
                    self.lits.ptr = self.lits.buffer;
                    self.lits.size = lit_size;
                    return Ok(lh_size + lit_size);
                }
                // Referenced in place.
                self.lits = Literals {
                    location: LitLocation::NotInDst,
                    buf: LitBuf::Src,
                    buffer: lh_size,
                    buffer_end: lh_size + lit_size,
                    ptr: lh_size,
                    size: lit_size,
                };
                Ok(lh_size + lit_size)
            }
            // RLE_Literals_Block.
            _ => {
                let (lh_size, lit_size) = match lhl_code {
                    0 | 2 => (1, usize::from(src[0] >> 3)),
                    1 => {
                        if src.len() < 3 {
                            return Err(ErrorCode::CorruptionDetected);
                        }
                        (2, read_le16(src) as usize >> 4)
                    }
                    _ => {
                        if src.len() < 4 {
                            return Err(ErrorCode::CorruptionDetected);
                        }
                        (3, read_le24(src) as usize >> 4)
                    }
                };
                if lit_size > block_size_max {
                    return Err(ErrorCode::CorruptionDetected);
                }
                if expected_write_size < lit_size {
                    return Err(ErrorCode::DstSizeTooSmall);
                }
                self.allocate_literals_buffer(
                    op,
                    dst_capacity,
                    lit_size,
                    streaming,
                    expected_write_size,
                    true,
                    block_size_max,
                );
                let lits = self.lits;
                let b = src[lh_size];
                if lits.location == LitLocation::Split {
                    let head = lit_size - ZSTD_LITBUFFEREXTRASIZE;
                    dst[lits.buffer..lits.buffer + head].fill(b);
                    self.lit_extra_buffer[..ZSTD_LITBUFFEREXTRASIZE].fill(b);
                } else {
                    self.lit_slice_mut(dst, lits.buf, lits.buffer, lit_size)
                        .fill(b);
                }
                self.lits.ptr = self.lits.buffer;
                self.lits.size = lit_size;
                Ok(lh_size + 1)
            }
        }
    }

    fn lit_slice_mut<'d>(
        &'d mut self,
        dst: &'d mut [u8],
        buf: LitBuf,
        at: usize,
        len: usize,
    ) -> &'d mut [u8] {
        match buf {
            LitBuf::Dst => &mut dst[at..at + len],
            LitBuf::Extra => &mut self.lit_extra_buffer[at..at + len],
            LitBuf::Src => unreachable!("literals in the input are not written"),
        }
    }

    /// Copies `len` literals from `buf` at `at` to `dst` at `op`; a copy within the output moves forward, as
    /// ZSTD_safecopyDstBeforeSrc and memmove do.
    fn copy_literals(
        &self,
        dst: &mut [u8],
        op: usize,
        src: &[u8],
        buf: LitBuf,
        at: usize,
        len: usize,
    ) {
        match buf {
            LitBuf::Dst => dst.copy_within(at..at + len, op),
            LitBuf::Extra => {
                dst[op..op + len].copy_from_slice(&self.lit_extra_buffer[at..at + len])
            }
            LitBuf::Src => dst[op..op + len].copy_from_slice(&src[at..at + len]),
        }
    }
}

/// ZSTD_decompressBlock_internal: decodes the compressed block `src` into `dst` from `op`, which has
/// `dst_capacity` bytes of room, against `history`, and answers the count. `streaming` when `dst` is the
/// stream's window, whose bytes past the block must not be used for literals.
#[allow(clippy::too_many_arguments)]
pub fn decompress_block_internal(
    bd: &mut BlockDecoder,
    history: &History,
    block_size_max: usize,
    dst: &mut [u8],
    op: usize,
    dst_capacity: usize,
    src: &[u8],
    streaming: bool,
) -> ZstdResult<usize> {
    let _ = history;
    // A compressed block may be as large as the block maximum.
    if src.len() > block_size_max {
        return Err(ErrorCode::SrcSizeWrong);
    }
    let lit_c_size =
        bd.decode_literals_block(src, dst, op, dst_capacity, streaming, block_size_max)?;
    let seq_src = &src[lit_c_size..];

    // ZSTD_decodeSeqHeaders' Number_of_Sequences (RFC 8878 §3.1.1.3.2.1 Sequences_Section_Header).
    if seq_src.is_empty() {
        return Err(ErrorCode::SrcSizeWrong);
    }
    let mut ip = 1;
    let mut nb_seq = usize::from(seq_src[0]);
    if nb_seq > 0x7F {
        if nb_seq == 0xFF {
            if ip + 2 > seq_src.len() {
                return Err(ErrorCode::SrcSizeWrong);
            }
            nb_seq = read_le16(&seq_src[ip..]) as usize + LONGNBSEQ;
            ip += 2;
        } else {
            if ip >= seq_src.len() {
                return Err(ErrorCode::SrcSizeWrong);
            }
            nb_seq = ((nb_seq - 0x80) << 8) + usize::from(seq_src[ip]);
            ip += 1;
        }
    }
    if nb_seq == 0 {
        if ip != seq_src.len() {
            return Err(ErrorCode::CorruptionDetected);
        }
    } else {
        // Named residual. Not covered: the Sequences_Section's sequences (RFC 8878 §3.1.1.3.2 Sequences_Section).
        // Next diff: the FSE tables and sequence execution. Its absence shows as every block with sequences
        // failing to decode.
        debug_assert!(
            false,
            "a block with {nb_seq} sequences reached a decoder without sequence execution; build it"
        );
        return Err(ErrorCode::Generic);
    }
    if dst_capacity == 0 && nb_seq > 0 {
        return Err(ErrorCode::DstSizeTooSmall);
    }
    decompress_sequences(bd, dst, op, dst_capacity, src)
}

/// ZSTD_decompressSequences_body and _bodySplitLitBuffer, the last literals after the sequences.
fn decompress_sequences(
    bd: &mut BlockDecoder,
    dst: &mut [u8],
    ostart: usize,
    max_dst_size: usize,
    src: &[u8],
) -> ZstdResult<usize> {
    let mut op = ostart;
    let lits = bd.lits;
    if lits.location == LitLocation::Split {
        let oend = ostart + max_dst_size;
        // The output's part of the literals, then the extra buffer's.
        let last_ll_size = lits.buffer_end - lits.ptr;
        if last_ll_size > oend - op {
            return Err(ErrorCode::DstSizeTooSmall);
        }
        bd.copy_literals(dst, op, src, LitBuf::Dst, lits.ptr, last_ll_size);
        op += last_ll_size;
        bd.lits.location = LitLocation::NotInDst;
        if ZSTD_LITBUFFEREXTRASIZE > oend - op {
            return Err(ErrorCode::DstSizeTooSmall);
        }
        bd.copy_literals(dst, op, src, LitBuf::Extra, 0, ZSTD_LITBUFFEREXTRASIZE);
        op += ZSTD_LITBUFFEREXTRASIZE;
        return Ok(op - ostart);
    }
    let oend = if lits.location == LitLocation::NotInDst {
        ostart + max_dst_size
    } else {
        lits.buffer
    };
    let last_ll_size = lits.size - (lits.ptr - lits.buffer);
    if last_ll_size > oend - op {
        return Err(ErrorCode::DstSizeTooSmall);
    }
    bd.copy_literals(dst, op, src, lits.buf, lits.ptr, last_ll_size);
    op += last_ll_size;
    Ok(op - ostart)
}
