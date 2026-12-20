//! zstd's decompress/zstd_decompress_block.c: a block's header (RFC 8878 §3.1.1.2 Blocks) and a compressed
//! block's decoding into the frame's output, against the history the frame decoder tracks.

use std::sync::OnceLock;

use super::huf_decompress::HufDTable;
use crate::third_party::zstd::common::bitstream::BitDStream;
use crate::third_party::zstd::common::entropy_common::fse_read_ncount;
use crate::third_party::zstd::common::fse_decompress::fse_tablestep;
use crate::third_party::zstd::common::zstd_internal::{
    BlockProperties, BlockType, WILDCOPY_OVERLENGTH, WILDCOPY_VECLEN, ZSTD_BLOCKHEADERSIZE,
    highbit32, read_le16, read_le24, read_le32,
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

    /// The window a block written to buffer `which` with `dst_capacity` bytes of room matches against: the
    /// prefix there and the extDict, whose bytes are `dict`'s or `which`'s own. With no room
    /// ZSTD_checkContinuity starts no segment, and the block can execute no match, so there is no window.
    pub fn window<'a>(
        &self,
        which: Buf,
        dict: Option<&'a [u8]>,
        dst_capacity: usize,
    ) -> Window<'a> {
        if dst_capacity == 0 {
            return Window {
                prefix_start: None,
                ext: Ext::None,
            };
        }
        let prefix_start = self
            .prefix_start
            .expect("a block's output starts a segment first");
        assert_eq!(
            prefix_start.buf, which,
            "the prefix is in the buffer the block writes"
        );
        let ext = match self.dict_end {
            _ if self.ext_len == 0 => Ext::None,
            Some(Pos {
                buf: Buf::Dict,
                off,
            }) => Ext::Slice(
                &dict.expect("an extDict in the dictionary has one")[off - self.ext_len..off],
            ),
            Some(Pos { buf, off }) => {
                assert_eq!(
                    buf, which,
                    "an extDict in the output buffer is in the one being written"
                );
                Ext::InDst {
                    start: off - self.ext_len,
                    end: off,
                }
            }
            None => unreachable!("an extDict of {} bytes ends somewhere", self.ext_len),
        };
        Window {
            prefix_start: Some(prefix_start.off),
            ext,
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
    /// The DCtx's own LL, OF and ML tables, and which table each of LLTptr, OFTptr and MLTptr points at.
    seq_tables: [SeqTable; 3],
    table_ptr: [TableRef; 3],
    /// fseEntropy: sequence tables exist for Repeat_Mode.
    fse_entropy: bool,
    /// entropy.rep: the repeat offsets carried from block to block.
    rep: [u32; ZSTD_REP_NUM],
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
            seq_tables: std::array::from_fn(|_| SeqTable {
                table_log: 0,
                cells: vec![SeqSymbol::default()],
            }),
            table_ptr: [TableRef::Own; 3],
            fse_entropy: false,
            rep: REP_START_VALUE,
        }
    }

    /// ZSTD_decompressBegin's part: a frame starts with no entropy to repeat and the first repeat offsets.
    pub fn begin(&mut self) {
        self.huf_table = HufDTable::new(ZSTD_HUFFDTABLE_CAPACITY_LOG);
        self.lit_entropy = false;
        self.fse_entropy = false;
        self.rep = REP_START_VALUE;
        self.table_ptr = [TableRef::Own; 3];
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
}

/// MaxLL, MaxML, MaxOff, and the FSE accuracy logs of RFC 8878 §3.1.1.3.2.1.1.
const MAX_LL: u32 = 35;
const MAX_ML: u32 = 52;
const MAX_OFF: u32 = 31;
const LL_FSE_LOG: u32 = 9;
const ML_FSE_LOG: u32 = 9;
const OFF_FSE_LOG: u32 = 8;
const ZSTD_REP_NUM: usize = 3;
/// repStartValue: the repeat offsets a frame starts with (RFC 8878 §3.1.1.5 Repeat Offsets).
const REP_START_VALUE: [u32; ZSTD_REP_NUM] = [1, 4, 8];

/// LL_base and LL_bits: Literals_Length_Code's baseline and extra bits (RFC 8878 §3.1.1.3.2.1.1).
const LL_BASE: [u32; MAX_LL as usize + 1] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 20, 22, 24, 28, 32, 40, 48, 64,
    0x80, 0x100, 0x200, 0x400, 0x800, 0x1000, 0x2000, 0x4000, 0x8000, 0x10000,
];
const LL_BITS: [u8; MAX_LL as usize + 1] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 3, 3, 4, 6, 7, 8, 9, 10, 11,
    12, 13, 14, 15, 16,
];
/// ML_base and ML_bits: Match_Length_Code's.
const ML_BASE: [u32; MAX_ML as usize + 1] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27,
    28, 29, 30, 31, 32, 33, 34, 35, 37, 39, 41, 43, 47, 51, 59, 67, 83, 99, 0x83, 0x103, 0x203,
    0x403, 0x803, 0x1003, 0x2003, 0x4003, 0x8003, 0x10003,
];
const ML_BITS: [u8; MAX_ML as usize + 1] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    1, 1, 1, 1, 2, 2, 3, 3, 4, 4, 5, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16,
];
/// OF_base and OF_bits: Offset_Code's, as zstd's decoder stores them (the offset itself, repeat codes apart).
const OF_BASE: [u32; MAX_OFF as usize + 1] = [
    0, 1, 1, 5, 0xD, 0x1D, 0x3D, 0x7D, 0xFD, 0x1FD, 0x3FD, 0x7FD, 0xFFD, 0x1FFD, 0x3FFD, 0x7FFD,
    0xFFFD, 0x1FFFD, 0x3FFFD, 0x7FFFD, 0xFFFFD, 0x1FFFFD, 0x3FFFFD, 0x7FFFFD, 0xFFFFFD, 0x1FFFFFD,
    0x3FFFFFD, 0x7FFFFFD, 0xFFFFFFD, 0x1FFFFFFD, 0x3FFFFFFD, 0x7FFFFFFD,
];
const OF_BITS: [u8; MAX_OFF as usize + 1] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
    26, 27, 28, 29, 30, 31,
];
/// LL_defaultNorm, ML_defaultNorm and OF_defaultNorm: the Predefined_Mode distributions (RFC 8878
/// §3.1.1.3.2.2 Default Distributions).
const LL_DEFAULT_NORM: [i16; MAX_LL as usize + 1] = [
    4, 3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 3, 2, 1, 1, 1, 1, 1,
    -1, -1, -1, -1,
];
const ML_DEFAULT_NORM: [i16; MAX_ML as usize + 1] = [
    1, 4, 3, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, -1, -1, -1, -1, -1, -1, -1,
];
const OF_DEFAULT_NORM: [i16; 29] = [
    1, 1, 1, 1, 1, 1, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, -1, -1, -1, -1, -1,
];

/// ZSTD_seqSymbol: a decoding cell, its symbol already turned into a baseline and extra-bit count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct SeqSymbol {
    pub next_state: u16,
    pub nb_additional_bits: u8,
    pub nb_bits: u8,
    pub base_value: u32,
}

/// A sequence decoding table and its header's tableLog (fastMode only selects a speed path).
#[derive(Clone, Debug)]
pub(super) struct SeqTable {
    pub table_log: u32,
    pub cells: Vec<SeqSymbol>,
}

/// ZSTD_buildFSETable: the table for `normalized_counter` (symbols 0..=max_symbol_value) at `table_log`.
fn build_fse_table(
    normalized_counter: &[i16],
    max_symbol_value: u32,
    base_value: &[u32],
    nb_additional_bits: &[u8],
    table_log: u32,
) -> SeqTable {
    let max_sv1 = max_symbol_value as usize + 1;
    let table_size = 1u32 << table_log;
    let mut cells = vec![SeqSymbol::default(); table_size as usize];
    let mut symbol_next = [0u16; MAX_ML as usize + 1];
    let mut high_threshold = table_size - 1;
    // Each cell's symbol is kept in base_value until the last pass.
    for (s, &n) in normalized_counter[..max_sv1].iter().enumerate() {
        if n == -1 {
            cells[high_threshold as usize].base_value = s as u32;
            high_threshold = high_threshold.wrapping_sub(1);
            symbol_next[s] = 1;
        } else {
            debug_assert!(n >= 0, "a count of {n}");
            symbol_next[s] = n as u16;
        }
    }
    let table_mask = table_size - 1;
    let step = fse_tablestep(table_size);
    let mut position = 0u32;
    for (s, &n) in normalized_counter[..max_sv1].iter().enumerate() {
        for _ in 0..n.max(0) {
            cells[position as usize].base_value = s as u32;
            position = (position + step) & table_mask;
            while position > high_threshold {
                position = (position + step) & table_mask;
            }
        }
    }
    debug_assert_eq!(
        position, 0,
        "counts read by FSE_readNCount fill the table once"
    );
    for cell in &mut cells {
        let symbol = cell.base_value as usize;
        let next_state = u32::from(symbol_next[symbol]);
        symbol_next[symbol] += 1;
        cell.nb_bits = (table_log - highbit32(next_state)) as u8;
        cell.next_state = ((next_state << cell.nb_bits) - table_size) as u16;
        cell.nb_additional_bits = nb_additional_bits[symbol];
        cell.base_value = base_value[symbol];
    }
    SeqTable { table_log, cells }
}

/// LL_defaultDTable, OF_defaultDTable and ML_defaultDTable, which zstd prints from ZSTD_buildFSETable over the
/// default distributions; built here the same way.
pub(super) fn default_tables() -> &'static [SeqTable; 3] {
    static TABLES: OnceLock<[SeqTable; 3]> = OnceLock::new();
    TABLES.get_or_init(|| {
        [
            build_fse_table(&LL_DEFAULT_NORM, MAX_LL, &LL_BASE, &LL_BITS, 6),
            build_fse_table(&OF_DEFAULT_NORM, 28, &OF_BASE, &OF_BITS, 5),
            build_fse_table(&ML_DEFAULT_NORM, MAX_ML, &ML_BASE, &ML_BITS, 6),
        ]
    })
}

/// Which table LLTptr, OFTptr or MLTptr points at: the predefined one, or the DCtx's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TableRef {
    Default,
    Own,
}

/// The kinds of sequence table, indexing default_tables and BlockDecoder's own.
pub(super) const LL: usize = 0;
pub(super) const OF: usize = 1;
pub(super) const ML: usize = 2;

impl BlockDecoder {
    fn table(&self, kind: usize) -> &SeqTable {
        match self.table_ptr[kind] {
            TableRef::Default => &default_tables()[kind],
            TableRef::Own => &self.seq_tables[kind],
        }
    }

    /// ZSTD_buildSeqTable: the `kind` table as Symbol_Compression_Mode `ty` gives it (RFC 8878
    /// §3.1.1.3.2.1 Sequences_Section_Header); answers the description's size in `src`.
    fn build_seq_table(&mut self, kind: usize, ty: u8, src: &[u8]) -> ZstdResult<usize> {
        let (max, max_log, base, bits): (u32, u32, &[u32], &[u8]) = match kind {
            LL => (MAX_LL, LL_FSE_LOG, &LL_BASE, &LL_BITS),
            OF => (MAX_OFF, OFF_FSE_LOG, &OF_BASE, &OF_BITS),
            _ => (MAX_ML, ML_FSE_LOG, &ML_BASE, &ML_BITS),
        };
        match ty {
            // RLE_Mode: one symbol, read without bits (ZSTD_buildSeqTable_rle).
            1 => {
                if src.is_empty() {
                    return Err(ErrorCode::SrcSizeWrong);
                }
                let symbol = usize::from(src[0]);
                if symbol as u32 > max {
                    return Err(ErrorCode::CorruptionDetected);
                }
                self.seq_tables[kind] = SeqTable {
                    table_log: 0,
                    cells: vec![SeqSymbol {
                        next_state: 0,
                        nb_additional_bits: bits[symbol],
                        nb_bits: 0,
                        base_value: base[symbol],
                    }],
                };
                self.table_ptr[kind] = TableRef::Own;
                Ok(1)
            }
            // Predefined_Mode.
            0 => {
                self.table_ptr[kind] = TableRef::Default;
                Ok(0)
            }
            // Repeat_Mode: the previous block's table.
            3 => {
                if !self.fse_entropy {
                    return Err(ErrorCode::CorruptionDetected);
                }
                Ok(0)
            }
            // FSE_Compressed_Mode.
            _ => {
                let mut table_log = 0;
                let mut max_sv = max;
                let mut norm = [0i16; MAX_ML as usize + 1];
                let header_size = fse_read_ncount(&mut norm, &mut max_sv, &mut table_log, src)
                    .map_err(|_| ErrorCode::CorruptionDetected)?;
                if table_log > max_log {
                    return Err(ErrorCode::CorruptionDetected);
                }
                self.seq_tables[kind] = build_fse_table(&norm, max_sv, base, bits, table_log);
                self.table_ptr[kind] = TableRef::Own;
                Ok(header_size)
            }
        }
    }

    /// ZSTD_decodeSeqHeaders: Number_of_Sequences and the three tables; answers the count and the header's
    /// size.
    fn decode_seq_headers(&mut self, src: &[u8]) -> ZstdResult<(usize, usize)> {
        let iend = src.len();
        if iend < 1 {
            return Err(ErrorCode::SrcSizeWrong);
        }
        let mut ip = 1;
        let mut nb_seq = usize::from(src[0]);
        if nb_seq > 0x7F {
            if nb_seq == 0xFF {
                if ip + 2 > iend {
                    return Err(ErrorCode::SrcSizeWrong);
                }
                nb_seq = read_le16(&src[ip..]) as usize + LONGNBSEQ;
                ip += 2;
            } else {
                if ip >= iend {
                    return Err(ErrorCode::SrcSizeWrong);
                }
                nb_seq = ((nb_seq - 0x80) << 8) + usize::from(src[ip]);
                ip += 1;
            }
        }
        if nb_seq == 0 {
            if ip != iend {
                return Err(ErrorCode::CorruptionDetected);
            }
            return Ok((0, ip));
        }
        if ip + 1 > iend {
            return Err(ErrorCode::SrcSizeWrong);
        }
        // Symbol_Compression_Modes' Reserved field.
        if src[ip] & 3 != 0 {
            return Err(ErrorCode::CorruptionDetected);
        }
        let modes = [src[ip] >> 6, (src[ip] >> 4) & 3, (src[ip] >> 2) & 3];
        ip += 1;
        for (kind, ty) in [(LL, modes[0]), (OF, modes[1]), (ML, modes[2])] {
            let h_size = self
                .build_seq_table(kind, ty, &src[ip..])
                .map_err(|_| ErrorCode::CorruptionDetected)?;
            ip += h_size;
        }
        Ok((nb_seq, ip))
    }
}

/// seq_t.
#[derive(Clone, Copy, Debug, Default)]
struct Seq {
    lit_length: usize,
    match_length: usize,
    offset: usize,
}

/// seqState_t: the bitstream, the three FSE states and the repeat offsets.
struct SeqState<'a> {
    d_stream: BitDStream<'a>,
    state: [usize; 3],
    prev_offset: [usize; ZSTD_REP_NUM],
}

impl SeqState<'_> {
    /// ZSTD_decodeSequence for a 64-bit build: the three codes' values, then the states' updates unless this
    /// is the last sequence.
    fn decode_sequence(&mut self, tables: [&SeqTable; 3], is_last_seq: bool) -> Seq {
        let ll_d = tables[LL].cells[self.state[LL]];
        let ml_d = tables[ML].cells[self.state[ML]];
        let of_d = tables[OF].cells[self.state[OF]];
        let mut seq = Seq {
            match_length: ml_d.base_value as usize,
            lit_length: ll_d.base_value as usize,
            offset: 0,
        };
        let of_base = of_d.base_value as usize;
        let ll_bits = u32::from(ll_d.nb_additional_bits);
        let ml_bits = u32::from(ml_d.nb_additional_bits);
        let of_bits = u32::from(of_d.nb_additional_bits);
        let total_bits = ll_bits + ml_bits + of_bits;

        if of_bits > 1 {
            seq.offset = of_base + self.d_stream.read_bits_fast(of_bits) as usize;
            self.prev_offset[2] = self.prev_offset[1];
            self.prev_offset[1] = self.prev_offset[0];
            self.prev_offset[0] = seq.offset;
        } else {
            let ll0 = usize::from(ll_d.base_value == 0);
            if of_bits == 0 {
                seq.offset = self.prev_offset[ll0];
                self.prev_offset[1] = self.prev_offset[1 - ll0];
                self.prev_offset[0] = seq.offset;
            } else {
                let code = of_base + ll0 + self.d_stream.read_bits_fast(1) as usize;
                let mut temp = if code == 3 {
                    self.prev_offset[0].wrapping_sub(1)
                } else {
                    self.prev_offset[code]
                };
                // An offset of 0 means corrupt input: it becomes the largest, which execution refuses.
                temp = temp.wrapping_sub(usize::from(temp == 0));
                if code != 1 {
                    self.prev_offset[2] = self.prev_offset[1];
                }
                self.prev_offset[1] = self.prev_offset[0];
                self.prev_offset[0] = temp;
                seq.offset = temp;
            }
        }
        if ml_bits > 0 {
            seq.match_length += self.d_stream.read_bits_fast(ml_bits) as usize;
        }
        // STREAM_ACCUMULATOR_MIN_64 less the three states' bits.
        if total_bits >= 57 - (LL_FSE_LOG + ML_FSE_LOG + OFF_FSE_LOG) {
            self.d_stream.reload();
        }
        if ll_bits > 0 {
            seq.lit_length += self.d_stream.read_bits_fast(ll_bits) as usize;
        }
        if !is_last_seq {
            // ZSTD_updateFseStateWithDInfo for literal lengths, match lengths, then offsets.
            for (kind, d) in [(LL, ll_d), (ML, ml_d), (OF, of_d)] {
                let low_bits = self.d_stream.read_bits(u32::from(d.nb_bits)) as usize;
                self.state[kind] = usize::from(d.next_state) + low_bits;
            }
            self.d_stream.reload();
        }
        seq
    }
}

/// The extDict a block's matches may reach: none, the dictionary's bytes, or a region of the output buffer.
#[derive(Clone, Copy)]
pub enum Ext<'a> {
    None,
    Slice(&'a [u8]),
    InDst { start: usize, end: usize },
}

impl Ext<'_> {
    fn len(&self) -> usize {
        match self {
            Ext::None => 0,
            Ext::Slice(s) => s.len(),
            Ext::InDst { start, end } => end - start,
        }
    }

    /// memmove of `len` bytes from the extDict at `at` to `dst` at `op`.
    fn copy_to(&self, dst: &mut [u8], op: usize, at: usize, len: usize) {
        match self {
            Ext::None => unreachable!("a match into an absent extDict passed its bound check"),
            Ext::Slice(s) => dst[op..op + len].copy_from_slice(&s[at..at + len]),
            Ext::InDst { start, .. } => dst.copy_within(start + at..start + at + len, op),
        }
    }
}

/// Where a copy reads: the output itself, or another buffer.
#[derive(Clone, Copy)]
enum From<'a> {
    Dst,
    Other(&'a [u8]),
}

impl From<'_> {
    /// ZSTD_copy16, ZSTD_copy8 and memmove: `n` bytes as one move.
    fn mv(self, dst: &mut [u8], op: usize, ip: usize, n: usize) {
        match self {
            From::Dst => dst.copy_within(ip..ip + n, op),
            From::Other(s) => dst[op..op + n].copy_from_slice(&s[ip..ip + n]),
        }
    }

    /// `*op++ = *ip++` for `n` bytes, each read after the previous one is written.
    fn bytes(self, dst: &mut [u8], op: usize, ip: usize, n: usize) {
        for i in 0..n {
            dst[op + i] = match self {
                From::Dst => dst[ip + i],
                From::Other(s) => s[ip + i],
            };
        }
    }
}

/// ZSTD_wildcopy: copies `length` bytes in steps of 8 (an overlapping source less than 16 back) or 16, writing
/// up to WILDCOPY_OVERLENGTH bytes past the end, as zstd does; those bytes are later output or never read.
fn wildcopy(dst: &mut [u8], op: usize, from: From<'_>, ip: usize, length: usize, overlap: bool) {
    let oend = op + length;
    let (mut op, mut ip) = (op, ip);
    let diff = op as isize - ip as isize;
    if overlap && diff < WILDCOPY_VECLEN as isize {
        loop {
            from.mv(dst, op, ip, 8);
            op += 8;
            ip += 8;
            if op >= oend {
                break;
            }
        }
    } else {
        from.mv(dst, op, ip, 16);
        if length <= 16 {
            return;
        }
        op += 16;
        ip += 16;
        loop {
            from.mv(dst, op, ip, 16);
            from.mv(dst, op + 16, ip + 16, 16);
            op += 32;
            ip += 32;
            if op >= oend {
                break;
            }
        }
    }
}

/// ZSTD_overlapCopy8: copies 8 bytes from `ip`, `offset` before `op`, and spreads a short offset to at least 8.
fn overlap_copy8(dst: &mut [u8], op: &mut usize, ip: &mut usize, offset: usize) {
    if offset < 8 {
        const DEC32: [usize; 8] = [0, 1, 2, 1, 4, 4, 4, 4];
        const DEC64: [usize; 8] = [8, 8, 8, 7, 8, 9, 10, 11];
        let sub2 = DEC64[offset];
        From::Dst.bytes(dst, *op, *ip, 4);
        *ip += DEC32[offset];
        From::Dst.mv(dst, *op + 4, *ip, 4);
        // C steps ip back by sub2 and then on by 8; near the buffer's start the first step would go before it.
        *ip = *ip + 8 - sub2;
    } else {
        From::Dst.mv(dst, *op, *ip, 8);
        *ip += 8;
    }
    *op += 8;
}

/// ZSTD_safecopy: copies near the block's end, wild only up to `oend_w`.
fn safecopy(
    dst: &mut [u8],
    op: usize,
    oend_w: isize,
    from: From<'_>,
    ip: usize,
    length: usize,
    overlap: bool,
) {
    let oend = op + length;
    let (mut op, mut ip, mut length) = (op, ip, length);
    if length < 8 {
        from.bytes(dst, op, ip, length);
        return;
    }
    if overlap {
        let diff = op - ip;
        overlap_copy8(dst, &mut op, &mut ip, diff);
        length -= 8;
    }
    if oend as isize <= oend_w {
        wildcopy(dst, op, from, ip, length, overlap);
        return;
    }
    if op as isize <= oend_w {
        let n = (oend_w - op as isize) as usize;
        wildcopy(dst, op, from, ip, n, overlap);
        ip += n;
        op += n;
    }
    from.bytes(dst, op, ip, oend - op);
}

/// ZSTD_safecopyDstBeforeSrc: copies literals that lie ahead in the output, which the copy may catch up to.
fn safecopy_dst_before_src(dst: &mut [u8], op: usize, ip: usize, length: usize) {
    let diff = op as isize - ip as isize;
    let oend = op + length;
    let (mut op, mut ip) = (op, ip);
    if length < 8 || diff > -8 {
        From::Dst.bytes(dst, op, ip, length);
        return;
    }
    if op as isize <= oend as isize - WILDCOPY_OVERLENGTH as isize
        && diff < -(WILDCOPY_VECLEN as isize)
    {
        let n = oend - WILDCOPY_OVERLENGTH - op;
        wildcopy(dst, op, From::Dst, ip, n, false);
        ip += n;
        op += n;
    }
    From::Dst.bytes(dst, op, ip, oend - op);
}

/// What a match reads behind the output: the current segment from `prefix_start`, and the extDict before it.
pub struct Window<'a> {
    /// None when the block has no room, so no match runs.
    pub prefix_start: Option<usize>,
    pub ext: Ext<'a>,
}

impl Window<'_> {
    /// The match part of ZSTD_execSequence and its variants from `o_lit_end`: an offset past the prefix reads
    /// the extDict, and on into the prefix. Answers where the rest of the match is copied from, or None when it
    /// is done.
    fn match_from_ext(
        &self,
        dst: &mut [u8],
        o_lit_end: usize,
        seq: &mut Seq,
        op: &mut usize,
    ) -> ZstdResult<Option<usize>> {
        let prefix_start = self
            .prefix_start
            .expect("a block executing a match had room, so a segment");
        let prefix_len = o_lit_end - prefix_start;
        if seq.offset <= prefix_len {
            return Ok(Some(o_lit_end - seq.offset));
        }
        if seq.offset > prefix_len + self.ext.len() {
            return Err(ErrorCode::CorruptionDetected);
        }
        let at = self.ext.len() - (seq.offset - prefix_len);
        if at + seq.match_length <= self.ext.len() {
            self.ext.copy_to(dst, o_lit_end, at, seq.match_length);
            return Ok(None);
        }
        // The match spans the extDict's end and the prefix's start.
        let length1 = self.ext.len() - at;
        self.ext.copy_to(dst, o_lit_end, at, length1);
        *op = o_lit_end + length1;
        seq.match_length -= length1;
        Ok(Some(prefix_start))
    }
}

/// The literals a sequence reads: their buffer, the next one, and litLimit (or litBufferEnd).
struct LitCursor<'a> {
    from: From<'a>,
    ptr: usize,
    limit: usize,
}

/// ZSTD_execSequenceEnd and ZSTD_execSequenceEndSplitLitBuffer: a sequence near the output's end (or its
/// literals' limit), copied with bounds checks. `split` when the literals are still in the output ahead.
#[allow(clippy::too_many_arguments)]
fn exec_sequence_end(
    dst: &mut [u8],
    op: usize,
    oend: usize,
    oend_w: isize,
    mut seq: Seq,
    lit: &mut LitCursor<'_>,
    w: &Window<'_>,
    split: bool,
) -> ZstdResult<usize> {
    let o_lit_end = op + seq.lit_length;
    let sequence_length = seq.lit_length + seq.match_length;
    if sequence_length > oend - op {
        return Err(ErrorCode::DstSizeTooSmall);
    }
    if seq.lit_length > lit.limit - lit.ptr {
        return Err(ErrorCode::CorruptionDetected);
    }
    if split {
        // The output must not catch up with the literals it is copying.
        if op > lit.ptr && op < lit.ptr + seq.lit_length {
            return Err(ErrorCode::DstSizeTooSmall);
        }
        safecopy_dst_before_src(dst, op, lit.ptr, seq.lit_length);
    } else {
        safecopy(dst, op, oend_w, lit.from, lit.ptr, seq.lit_length, false);
    }
    let mut op = o_lit_end;
    lit.ptr += seq.lit_length;
    if let Some(m) = w.match_from_ext(dst, o_lit_end, &mut seq, &mut op)? {
        safecopy(dst, op, oend_w, From::Dst, m, seq.match_length, true);
    }
    Ok(sequence_length)
}

/// ZSTD_execSequence and ZSTD_execSequenceSplitLitBuffer: the literals then the match, with wild copies when
/// clear of `oend_w`.
#[allow(clippy::too_many_arguments)]
fn exec_sequence(
    dst: &mut [u8],
    op: usize,
    oend: usize,
    oend_w: isize,
    mut seq: Seq,
    lit: &mut LitCursor<'_>,
    w: &Window<'_>,
    split: bool,
) -> ZstdResult<usize> {
    let o_lit_end = op + seq.lit_length;
    let sequence_length = seq.lit_length + seq.match_length;
    let o_match_end = op + sequence_length;
    let i_lit_end = lit.ptr + seq.lit_length;
    if i_lit_end > lit.limit || o_match_end as isize > oend_w {
        // ZSTD_execSequenceEnd takes oend_w as oend - WILDCOPY_OVERLENGTH; the split variant is handed its own.
        let end_w = if split {
            oend_w
        } else {
            oend as isize - WILDCOPY_OVERLENGTH as isize
        };
        return exec_sequence_end(dst, op, oend, end_w, seq, lit, w, split);
    }
    // Literals: 16 bytes at once, wild past that.
    lit.from.mv(dst, op, lit.ptr, 16);
    if seq.lit_length > 16 {
        wildcopy(
            dst,
            op + 16,
            lit.from,
            lit.ptr + 16,
            seq.lit_length - 16,
            false,
        );
    }
    let mut op = o_lit_end;
    lit.ptr = i_lit_end;
    let Some(mut m) = w.match_from_ext(dst, o_lit_end, &mut seq, &mut op)? else {
        return Ok(sequence_length);
    };
    if seq.offset >= WILDCOPY_VECLEN {
        wildcopy(dst, op, From::Dst, m, seq.match_length, false);
        return Ok(sequence_length);
    }
    overlap_copy8(dst, &mut op, &mut m, seq.offset);
    if seq.match_length > 8 {
        wildcopy(dst, op, From::Dst, m, seq.match_length - 8, true);
    }
    Ok(sequence_length)
}

/// ZSTD_decompressBlock_internal: decodes the compressed block `src` into `dst` from `op`, which has
/// `dst_capacity` bytes of room, matches reaching back through `w`, and answers the count. `streaming` when
/// `dst` is the stream's window, whose bytes past the block must not hold literals.
#[allow(clippy::too_many_arguments)]
pub fn decompress_block_internal(
    bd: &mut BlockDecoder,
    w: &Window<'_>,
    block_size_max: usize,
    dst: &mut [u8],
    op: usize,
    dst_capacity: usize,
    src: &[u8],
    streaming: bool,
) -> ZstdResult<usize> {
    // A compressed block may be as large as the block maximum.
    if src.len() > block_size_max {
        return Err(ErrorCode::SrcSizeWrong);
    }
    let lit_c_size =
        bd.decode_literals_block(src, dst, op, dst_capacity, streaming, block_size_max)?;
    let (nb_seq, seq_h_size) = bd.decode_seq_headers(&src[lit_c_size..])?;
    if dst_capacity == 0 && nb_seq > 0 {
        return Err(ErrorCode::DstSizeTooSmall);
    }
    decompress_sequences(
        bd,
        dst,
        op,
        dst_capacity,
        src,
        lit_c_size + seq_h_size,
        nb_seq,
        w,
    )
}

/// ZSTD_decompressSequences_body and _bodySplitLitBuffer: decodes `nb_seq` sequences from `src[seq_start..]`
/// and executes them, then copies the last literals.
#[allow(clippy::too_many_arguments)]
fn decompress_sequences(
    bd: &mut BlockDecoder,
    dst: &mut [u8],
    ostart: usize,
    max_dst_size: usize,
    src: &[u8],
    seq_start: usize,
    mut nb_seq: usize,
    w: &Window<'_>,
) -> ZstdResult<usize> {
    let lits = bd.lits;
    let split = lits.location == LitLocation::Split;
    let oend = if lits.location == LitLocation::InDst {
        lits.buffer
    } else {
        ostart + max_dst_size
    };
    let mut op = ostart;
    let extra = &bd.lit_extra_buffer;
    let lit_from = |buf: LitBuf| match buf {
        LitBuf::Dst => From::Dst,
        LitBuf::Extra => From::Other(extra),
        LitBuf::Src => From::Other(src),
    };
    let mut lit = LitCursor {
        from: lit_from(lits.buf),
        ptr: lits.ptr,
        limit: if split {
            lits.buffer_end
        } else {
            lits.ptr + lits.size
        },
    };
    // The literals are still split between the output and the extra buffer.
    let mut in_dst_part = split;
    let mut new_reps = None;

    if nb_seq > 0 {
        let tables = [bd.table(LL), bd.table(OF), bd.table(ML)];
        let mut st = SeqState {
            d_stream: BitDStream::new(&src[seq_start..])
                .map_err(|_| ErrorCode::CorruptionDetected)?,
            state: [0; 3],
            prev_offset: bd.rep.map(|r| r as usize),
        };
        // ZSTD_initFseState for literal lengths, offsets, then match lengths.
        for kind in [LL, OF, ML] {
            st.state[kind] = st.d_stream.read_bits(tables[kind].table_log) as usize;
            st.d_stream.reload();
        }
        while nb_seq > 0 {
            let mut seq = st.decode_sequence(tables, nb_seq == 1);
            let oend_w = oend as isize - WILDCOPY_OVERLENGTH as isize;
            let one = if in_dst_part && lit.ptr + seq.lit_length > lits.buffer_end {
                // The output's part of the literals runs out: what is left of it is copied, and the rest of
                // this sequence's literals come from the extra buffer.
                let leftover = lits.buffer_end - lit.ptr;
                if leftover > 0 {
                    if leftover > oend - op {
                        return Err(ErrorCode::DstSizeTooSmall);
                    }
                    safecopy_dst_before_src(dst, op, lit.ptr, leftover);
                    seq.lit_length -= leftover;
                    op += leftover;
                }
                lit = LitCursor {
                    from: lit_from(LitBuf::Extra),
                    ptr: 0,
                    limit: ZSTD_LITBUFFEREXTRASIZE,
                };
                in_dst_part = false;
                exec_sequence(dst, op, oend, oend_w, seq, &mut lit, w, false)?
            } else if in_dst_part {
                let lit_w = (lit.ptr + seq.lit_length) as isize - WILDCOPY_OVERLENGTH as isize;
                exec_sequence(dst, op, oend, lit_w, seq, &mut lit, w, true)?
            } else {
                exec_sequence(dst, op, oend, oend_w, seq, &mut lit, w, false)?
            };
            op += one;
            nb_seq -= 1;
        }
        if !st.d_stream.end_of_stream() {
            return Err(ErrorCode::CorruptionDetected);
        }
        // The repeat offsets saved for the next block, as the DCtx's 32-bit rep holds them.
        new_reps = Some(st.prev_offset.map(|r| r as u32));
    }

    // The last literals: the output's part first when still split.
    if in_dst_part {
        let last_ll_size = lits.buffer_end - lit.ptr;
        if last_ll_size > oend - op {
            return Err(ErrorCode::DstSizeTooSmall);
        }
        dst.copy_within(lit.ptr..lit.ptr + last_ll_size, op);
        op += last_ll_size;
        lit = LitCursor {
            from: lit_from(LitBuf::Extra),
            ptr: 0,
            limit: ZSTD_LITBUFFEREXTRASIZE,
        };
    }
    let last_ll_size = lit.limit - lit.ptr;
    if last_ll_size > oend - op {
        return Err(ErrorCode::DstSizeTooSmall);
    }
    lit.from.mv(dst, op, lit.ptr, last_ll_size);
    op += last_ll_size;
    if let Some(reps) = new_reps {
        bd.rep = reps;
        bd.fse_entropy = true;
    }
    if split {
        bd.lits.location = LitLocation::NotInDst;
    }
    Ok(op - ostart)
}

#[cfg(test)]
mod tests {
    use super::{LL, ML, OF, default_tables};

    /// LL_defaultDTable, OF_defaultDTable and ML_defaultDTable as zstd_decompress_block.c prints them
    /// (nextState, nbAdditionalBits, nbBits, baseValue), header apart.
    const LL_DEFAULT: [(u16, u8, u8, u32); 64] = [
        (0, 0, 4, 0),
        (16, 0, 4, 0),
        (32, 0, 5, 1),
        (0, 0, 5, 3),
        (0, 0, 5, 4),
        (0, 0, 5, 6),
        (0, 0, 5, 7),
        (0, 0, 5, 9),
        (0, 0, 5, 10),
        (0, 0, 5, 12),
        (0, 0, 6, 14),
        (0, 1, 5, 16),
        (0, 1, 5, 20),
        (0, 1, 5, 22),
        (0, 2, 5, 28),
        (0, 3, 5, 32),
        (0, 4, 5, 48),
        (32, 6, 5, 64),
        (0, 7, 5, 128),
        (0, 8, 6, 256),
        (0, 10, 6, 1024),
        (0, 12, 6, 4096),
        (32, 0, 4, 0),
        (0, 0, 4, 1),
        (0, 0, 5, 2),
        (32, 0, 5, 4),
        (0, 0, 5, 5),
        (32, 0, 5, 7),
        (0, 0, 5, 8),
        (32, 0, 5, 10),
        (0, 0, 5, 11),
        (0, 0, 6, 13),
        (32, 1, 5, 16),
        (0, 1, 5, 18),
        (32, 1, 5, 22),
        (0, 2, 5, 24),
        (32, 3, 5, 32),
        (0, 3, 5, 40),
        (0, 6, 4, 64),
        (16, 6, 4, 64),
        (32, 7, 5, 128),
        (0, 9, 6, 512),
        (0, 11, 6, 2048),
        (48, 0, 4, 0),
        (16, 0, 4, 1),
        (32, 0, 5, 2),
        (32, 0, 5, 3),
        (32, 0, 5, 5),
        (32, 0, 5, 6),
        (32, 0, 5, 8),
        (32, 0, 5, 9),
        (32, 0, 5, 11),
        (32, 0, 5, 12),
        (0, 0, 6, 15),
        (32, 1, 5, 18),
        (32, 1, 5, 20),
        (32, 2, 5, 24),
        (32, 2, 5, 28),
        (32, 3, 5, 40),
        (32, 4, 5, 48),
        (0, 16, 6, 65536),
        (0, 15, 6, 32768),
        (0, 14, 6, 16384),
        (0, 13, 6, 8192),
    ];
    const OF_DEFAULT: [(u16, u8, u8, u32); 32] = [
        (0, 0, 5, 0),
        (0, 6, 4, 61),
        (0, 9, 5, 509),
        (0, 15, 5, 32765),
        (0, 21, 5, 2097149),
        (0, 3, 5, 5),
        (0, 7, 4, 125),
        (0, 12, 5, 4093),
        (0, 18, 5, 262141),
        (0, 23, 5, 8388605),
        (0, 5, 5, 29),
        (0, 8, 4, 253),
        (0, 14, 5, 16381),
        (0, 20, 5, 1048573),
        (0, 2, 5, 1),
        (16, 7, 4, 125),
        (0, 11, 5, 2045),
        (0, 17, 5, 131069),
        (0, 22, 5, 4194301),
        (0, 4, 5, 13),
        (16, 8, 4, 253),
        (0, 13, 5, 8189),
        (0, 19, 5, 524285),
        (0, 1, 5, 1),
        (16, 6, 4, 61),
        (0, 10, 5, 1021),
        (0, 16, 5, 65533),
        (0, 28, 5, 268435453),
        (0, 27, 5, 134217725),
        (0, 26, 5, 67108861),
        (0, 25, 5, 33554429),
        (0, 24, 5, 16777213),
    ];
    const ML_DEFAULT: [(u16, u8, u8, u32); 64] = [
        (0, 0, 6, 3),
        (0, 0, 4, 4),
        (32, 0, 5, 5),
        (0, 0, 5, 6),
        (0, 0, 5, 8),
        (0, 0, 5, 9),
        (0, 0, 5, 11),
        (0, 0, 6, 13),
        (0, 0, 6, 16),
        (0, 0, 6, 19),
        (0, 0, 6, 22),
        (0, 0, 6, 25),
        (0, 0, 6, 28),
        (0, 0, 6, 31),
        (0, 0, 6, 34),
        (0, 1, 6, 37),
        (0, 1, 6, 41),
        (0, 2, 6, 47),
        (0, 3, 6, 59),
        (0, 4, 6, 83),
        (0, 7, 6, 131),
        (0, 9, 6, 515),
        (16, 0, 4, 4),
        (0, 0, 4, 5),
        (32, 0, 5, 6),
        (0, 0, 5, 7),
        (32, 0, 5, 9),
        (0, 0, 5, 10),
        (0, 0, 6, 12),
        (0, 0, 6, 15),
        (0, 0, 6, 18),
        (0, 0, 6, 21),
        (0, 0, 6, 24),
        (0, 0, 6, 27),
        (0, 0, 6, 30),
        (0, 0, 6, 33),
        (0, 1, 6, 35),
        (0, 1, 6, 39),
        (0, 2, 6, 43),
        (0, 3, 6, 51),
        (0, 4, 6, 67),
        (0, 5, 6, 99),
        (0, 8, 6, 259),
        (32, 0, 4, 4),
        (48, 0, 4, 4),
        (16, 0, 4, 5),
        (32, 0, 5, 7),
        (32, 0, 5, 8),
        (32, 0, 5, 10),
        (32, 0, 5, 11),
        (0, 0, 6, 14),
        (0, 0, 6, 17),
        (0, 0, 6, 20),
        (0, 0, 6, 23),
        (0, 0, 6, 26),
        (0, 0, 6, 29),
        (0, 0, 6, 32),
        (0, 16, 6, 65539),
        (0, 15, 6, 32771),
        (0, 14, 6, 16387),
        (0, 13, 6, 8195),
        (0, 12, 6, 4099),
        (0, 11, 6, 2051),
        (0, 10, 6, 1027),
    ];

    #[test]
    fn default_tables_match_zstds_printout() {
        for (kind, log, want) in [
            (LL, 6, &LL_DEFAULT[..]),
            (OF, 5, &OF_DEFAULT[..]),
            (ML, 6, &ML_DEFAULT[..]),
        ] {
            let table = &default_tables()[kind];
            assert_eq!(table.table_log, log);
            let got: Vec<_> = table
                .cells
                .iter()
                .map(|c| (c.next_state, c.nb_additional_bits, c.nb_bits, c.base_value))
                .collect();
            assert_eq!(got, want, "table {kind}");
        }
    }
}
