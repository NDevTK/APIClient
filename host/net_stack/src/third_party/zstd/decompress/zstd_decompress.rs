//! zstd's decompress/zstd_decompress.c: frames (RFC 8878 §3.1 Frames) decoded block by block through the
//! streaming API, ZSTD_decompressStream, which keeps a window of output in a buffer of its own and hands the
//! caller what fits.
//!
//! A frame whose whole input is at hand and whose content fits the caller's room is decoded straight into that
//! room (ZSTD_decompress_usingDDict); every other frame goes through ZSTD_decompressContinue, a header, a block
//! or a checksum at a time.

use std::rc::Rc;

use super::zstd_decompress_block::{
    BlockDecoder, Buf, History, Pos, decompress_block_internal, get_c_block_size,
};
use crate::third_party::zstd::common::xxhash::Xxh64State;
use crate::third_party::zstd::common::zstd_internal::{
    BlockType, WILDCOPY_OVERLENGTH, ZSTD_BLOCKHEADERSIZE, ZSTD_BLOCKSIZE_MAX,
    ZSTD_CONTENTSIZE_UNKNOWN, ZSTD_DID_FIELDSIZE, ZSTD_FCS_FIELDSIZE, ZSTD_FRAMEHEADERSIZE_MAX,
    ZSTD_FRAMEHEADERSIZE_MIN, ZSTD_FRAMEHEADERSIZE_PREFIX, ZSTD_FRAMEIDSIZE,
    ZSTD_MAGIC_SKIPPABLE_MASK, ZSTD_MAGIC_SKIPPABLE_START, ZSTD_MAGICNUMBER,
    ZSTD_SKIPPABLEHEADERSIZE, ZSTD_WINDOWLOG_ABSOLUTEMIN, ZSTD_WINDOWLOG_LIMIT_DEFAULT,
    ZSTD_WINDOWLOG_MAX, ZSTD_WORKSPACETOOLARGE_FACTOR, ZSTD_WORKSPACETOOLARGE_MAXDURATION,
    read_le16, read_le32, read_le64,
};
use crate::third_party::zstd::{ErrorCode, ZstdResult};

/// ZSTD_NO_FORWARD_PROGRESS_MAX: calls in a row that move neither input nor output before the stream fails.
const ZSTD_NO_FORWARD_PROGRESS_MAX: u32 = 16;

/// ZSTD_inBuffer: `src[pos..]` is the input not yet consumed.
pub struct InBuffer<'a> {
    pub src: &'a [u8],
    pub pos: usize,
}

/// ZSTD_outBuffer: `dst[pos..]` is the room not yet written.
pub struct OutBuffer<'a> {
    pub dst: &'a mut [u8],
    pub pos: usize,
}

/// ZSTD_FrameType_e.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameType {
    Frame,
    Skippable,
}

/// ZSTD_FrameHeader. For a skippable frame, `frame_content_size` is its Frame_Size and `dict_id` the magic
/// number's variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameHeader {
    pub frame_content_size: u64,
    pub window_size: u64,
    pub block_size_max: u32,
    pub frame_type: FrameType,
    pub header_size: u32,
    pub dict_id: u32,
    pub checksum_flag: bool,
}

impl FrameHeader {
    const ZERO: Self = Self {
        frame_content_size: 0,
        window_size: 0,
        block_size_max: 0,
        frame_type: FrameType::Frame,
        header_size: 0,
        dict_id: 0,
        checksum_flag: false,
    };
}

/// ZSTD_frameHeaderSize_internal: the size of the header whose first ZSTD_FRAMEHEADERSIZE_PREFIX bytes `src`
/// starts with (RFC 8878 §3.1.1.1 Frame Header).
fn frame_header_size_internal(src: &[u8]) -> ZstdResult<usize> {
    if src.len() < ZSTD_FRAMEHEADERSIZE_PREFIX {
        return Err(ErrorCode::SrcSizeWrong);
    }
    let fhd = src[ZSTD_FRAMEHEADERSIZE_PREFIX - 1];
    let dict_id = usize::from(fhd & 3);
    let single_segment = (fhd >> 5) & 1 != 0;
    let fcs_id = usize::from(fhd >> 6);
    Ok(ZSTD_FRAMEHEADERSIZE_PREFIX
        + usize::from(!single_segment)
        + ZSTD_DID_FIELDSIZE[dict_id]
        + ZSTD_FCS_FIELDSIZE[fcs_id]
        + usize::from(single_segment && fcs_id == 0))
}

/// ZSTD_getFrameHeader_advanced for ZSTD_f_zstd1: decodes the frame header `src` starts with into `zfh` and
/// answers 0, or answers the input size the header needs when `src` is shorter. Fewer bytes than a header's
/// prefix are checked against the magic numbers first, so a stream that is no frame fails early.
pub fn get_frame_header(zfh: &mut FrameHeader, src: &[u8]) -> ZstdResult<usize> {
    let min_input_size = ZSTD_FRAMEHEADERSIZE_PREFIX;
    if src.len() < min_input_size {
        if !src.is_empty() {
            let to_copy = src.len().min(4);
            let mut hbuf = ZSTD_MAGICNUMBER.to_le_bytes();
            hbuf[..to_copy].copy_from_slice(&src[..to_copy]);
            if u32::from_le_bytes(hbuf) != ZSTD_MAGICNUMBER {
                let mut hbuf = ZSTD_MAGIC_SKIPPABLE_START.to_le_bytes();
                hbuf[..to_copy].copy_from_slice(&src[..to_copy]);
                if u32::from_le_bytes(hbuf) & ZSTD_MAGIC_SKIPPABLE_MASK
                    != ZSTD_MAGIC_SKIPPABLE_START
                {
                    return Err(ErrorCode::PrefixUnknown);
                }
            }
        }
        return Ok(min_input_size);
    }

    *zfh = FrameHeader::ZERO;
    let magic = read_le32(src);
    if magic != ZSTD_MAGICNUMBER {
        if magic & ZSTD_MAGIC_SKIPPABLE_MASK == ZSTD_MAGIC_SKIPPABLE_START {
            if src.len() < ZSTD_SKIPPABLEHEADERSIZE {
                return Ok(ZSTD_SKIPPABLEHEADERSIZE);
            }
            zfh.frame_type = FrameType::Skippable;
            zfh.dict_id = magic - ZSTD_MAGIC_SKIPPABLE_START;
            zfh.header_size = ZSTD_SKIPPABLEHEADERSIZE as u32;
            zfh.frame_content_size = u64::from(read_le32(&src[ZSTD_FRAMEIDSIZE..]));
            return Ok(0);
        }
        return Err(ErrorCode::PrefixUnknown);
    }

    let fhsize = frame_header_size_internal(src)?;
    if src.len() < fhsize {
        return Ok(fhsize);
    }
    zfh.header_size = fhsize as u32;

    let fhd_byte = src[min_input_size - 1];
    let mut pos = min_input_size;
    let dict_id_size_code = fhd_byte & 3;
    let checksum_flag = (fhd_byte >> 2) & 1 != 0;
    let single_segment = (fhd_byte >> 5) & 1 != 0;
    let fcs_id = fhd_byte >> 6;
    let mut window_size = 0u64;
    let mut frame_content_size = ZSTD_CONTENTSIZE_UNKNOWN;
    // The Reserved bit (RFC 8878 §3.1.1.1.1.4 Reserved Bit).
    if fhd_byte & 0x08 != 0 {
        return Err(ErrorCode::FrameParameterUnsupported);
    }
    if !single_segment {
        let wl_byte = src[pos];
        pos += 1;
        let window_log = u32::from(wl_byte >> 3) + ZSTD_WINDOWLOG_ABSOLUTEMIN;
        if window_log > ZSTD_WINDOWLOG_MAX {
            return Err(ErrorCode::FrameParameterWindowTooLarge);
        }
        window_size = 1u64 << window_log;
        window_size += (window_size >> 3) * u64::from(wl_byte & 7);
    }
    let dict_id = match dict_id_size_code {
        0 => 0,
        1 => {
            pos += 1;
            u32::from(src[pos - 1])
        }
        2 => {
            pos += 2;
            read_le16(&src[pos - 2..])
        }
        _ => {
            pos += 4;
            read_le32(&src[pos - 4..])
        }
    };
    match fcs_id {
        0 => {
            if single_segment {
                frame_content_size = u64::from(src[pos]);
            }
        }
        1 => frame_content_size = u64::from(read_le16(&src[pos..])) + 256,
        2 => frame_content_size = u64::from(read_le32(&src[pos..])),
        _ => frame_content_size = read_le64(&src[pos..]),
    }
    if single_segment {
        window_size = frame_content_size;
    }

    zfh.frame_type = FrameType::Frame;
    zfh.frame_content_size = frame_content_size;
    zfh.window_size = window_size;
    zfh.block_size_max = window_size.min(ZSTD_BLOCKSIZE_MAX as u64) as u32;
    zfh.dict_id = dict_id;
    zfh.checksum_flag = checksum_flag;
    Ok(0)
}

/// readSkippableFrameSize: the whole size of the skippable frame `src` starts with.
fn read_skippable_frame_size(src: &[u8]) -> ZstdResult<usize> {
    if src.len() < ZSTD_SKIPPABLEHEADERSIZE {
        return Err(ErrorCode::SrcSizeWrong);
    }
    let size_u32 = read_le32(&src[ZSTD_FRAMEIDSIZE..]);
    if size_u32.wrapping_add(ZSTD_SKIPPABLEHEADERSIZE as u32) < size_u32 {
        return Err(ErrorCode::FrameParameterUnsupported);
    }
    let skippable_size = ZSTD_SKIPPABLEHEADERSIZE + size_u32 as usize;
    if skippable_size > src.len() {
        return Err(ErrorCode::SrcSizeWrong);
    }
    Ok(skippable_size)
}

/// ZSTD_findFrameCompressedSize_advanced for ZSTD_f_zstd1: the input size of the frame `src` starts with,
/// found by walking its block headers.
fn find_frame_compressed_size(src: &[u8]) -> ZstdResult<usize> {
    if src.len() >= ZSTD_SKIPPABLEHEADERSIZE
        && read_le32(src) & ZSTD_MAGIC_SKIPPABLE_MASK == ZSTD_MAGIC_SKIPPABLE_START
    {
        return read_skippable_frame_size(src);
    }
    let mut zfh = FrameHeader::ZERO;
    if get_frame_header(&mut zfh, src)? > 0 {
        return Err(ErrorCode::SrcSizeWrong);
    }
    let mut ip = zfh.header_size as usize;
    loop {
        let (c_block_size, bp) = get_c_block_size(&src[ip..])?;
        if ZSTD_BLOCKHEADERSIZE + c_block_size > src.len() - ip {
            return Err(ErrorCode::SrcSizeWrong);
        }
        ip += ZSTD_BLOCKHEADERSIZE + c_block_size;
        if bp.last_block {
            break;
        }
    }
    if zfh.checksum_flag {
        if src.len() - ip < 4 {
            return Err(ErrorCode::SrcSizeWrong);
        }
        ip += 4;
    }
    Ok(ip)
}

/// ZSTD_decodingBufferSize_internal: the output buffer a frame needs, a window and two blocks, or its whole
/// content when that is smaller.
fn decoding_buffer_size(
    window_size: u64,
    frame_content_size: u64,
    block_size_max: usize,
) -> ZstdResult<usize> {
    let block_size = window_size
        .min(ZSTD_BLOCKSIZE_MAX as u64)
        .min(block_size_max as u64);
    let needed_rb_size = window_size + block_size * 2 + (WILDCOPY_OVERLENGTH as u64) * 2;
    let needed_size = frame_content_size.min(needed_rb_size);
    usize::try_from(needed_size).map_err(|_| ErrorCode::FrameParameterWindowTooLarge)
}

/// ZSTD_dStage: what ZSTD_decompressContinue expects next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DStage {
    GetFrameHeaderSize,
    DecodeFrameHeader,
    DecodeBlockHeader,
    DecompressBlock,
    DecompressLastBlock,
    CheckChecksum,
    DecodeSkippableHeader,
    SkipFrame,
}

/// ZSTD_dStreamStage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StreamStage {
    Init,
    LoadHeader,
    Read,
    Load,
    Flush,
}

/// ZSTD_DCtx's frame and block decoding state, apart from the stream's buffers so a block can be decoded into
/// either the stream's buffer or the caller's.
struct FrameDecoder {
    expected: usize,
    processed_c_size: u64,
    decoded_size: u64,
    b_type: BlockType,
    stage: DStage,
    rle_size: u32,
    f_params: FrameHeader,
    header_size: usize,
    header_buffer: [u8; ZSTD_FRAMEHEADERSIZE_MAX],
    validate_checksum: bool,
    xxh_state: Xxh64State,
    dict_id: u32,
    history: History,
    block: BlockDecoder,
}

impl FrameDecoder {
    fn new() -> Self {
        Self {
            expected: 0,
            processed_c_size: 0,
            decoded_size: 0,
            b_type: BlockType::Reserved,
            stage: DStage::GetFrameHeaderSize,
            rle_size: 0,
            f_params: FrameHeader::ZERO,
            header_size: 0,
            header_buffer: [0; ZSTD_FRAMEHEADERSIZE_MAX],
            validate_checksum: false,
            xxh_state: Xxh64State::new(0),
            dict_id: 0,
            history: History::default(),
            block: BlockDecoder::new(),
        }
    }

    /// ZSTD_decompressBegin_usingDDict: a fresh frame, with the raw-content dictionary `dict` as its history.
    fn begin(&mut self, dict: Option<&[u8]>) {
        // ZSTD_decompressBegin.
        self.expected = ZSTD_FRAMEHEADERSIZE_PREFIX;
        self.stage = DStage::GetFrameHeaderSize;
        self.processed_c_size = 0;
        self.decoded_size = 0;
        self.history = History::default();
        self.dict_id = 0;
        self.b_type = BlockType::Reserved;
        self.block.begin();
        // ZSTD_copyDDictParameters for a dictionary of raw content: its dictID is 0, it carries no entropy
        // tables, and it is the segment the first block's output follows.
        if let Some(dict) = dict {
            let end = Pos {
                buf: Buf::Dict,
                off: dict.len(),
            };
            self.history = History {
                previous_dst_end: Some(end),
                prefix_start: Some(Pos {
                    buf: Buf::Dict,
                    off: 0,
                }),
                ext_len: 0,
                dict_end: Some(end),
            };
        }
    }

    /// ZSTD_decodeFrameHeader: takes the `header_size`-byte header `src` starts with as this frame's.
    fn decode_frame_header(&mut self, src: &[u8]) -> ZstdResult<()> {
        let header = &src[..self.header_size];
        if get_frame_header(&mut self.f_params, header)? > 0 {
            return Err(ErrorCode::SrcSizeWrong);
        }
        if self.f_params.dict_id != 0 && self.dict_id != self.f_params.dict_id {
            return Err(ErrorCode::DictionaryWrong);
        }
        self.validate_checksum = self.f_params.checksum_flag;
        if self.validate_checksum {
            self.xxh_state = Xxh64State::new(0);
        }
        self.processed_c_size += self.header_size as u64;
        Ok(())
    }

    /// ZSTD_nextSrcSizeToDecompressWithInputSize: a raw block streams in pieces of whatever input there is.
    fn next_src_size_with_input_size(&self, input_size: usize) -> usize {
        if !matches!(
            self.stage,
            DStage::DecompressBlock | DStage::DecompressLastBlock
        ) || self.b_type != BlockType::Raw
        {
            return self.expected;
        }
        input_size.clamp(1, self.expected)
    }

    /// ZSTD_decompressContinue: consumes `src_size` bytes of input, exactly what the stage expects, and writes
    /// what it decodes to `dst` from `op`, which has `dst_capacity` bytes of room. `which` names the buffer
    /// `dst` is, and `dict` holds the dictionary's bytes. `src` holds the input, except that a skipped frame's
    /// is never read and `src` is empty.
    #[allow(clippy::too_many_arguments)]
    fn decompress_continue(
        &mut self,
        dst: &mut [u8],
        which: Buf,
        op: usize,
        dst_capacity: usize,
        src: &[u8],
        src_size: usize,
        dict: Option<&[u8]>,
    ) -> ZstdResult<usize> {
        debug_assert!(
            src.len() == src_size || (self.stage == DStage::SkipFrame && src.is_empty()),
            "{} bytes handed for {src_size} in stage {:?}",
            src.len(),
            self.stage
        );
        if src_size != self.next_src_size_with_input_size(src_size) {
            return Err(ErrorCode::SrcSizeWrong);
        }
        self.history.check_continuity(
            Pos {
                buf: which,
                off: op,
            },
            dst_capacity,
        );
        self.processed_c_size += src_size as u64;

        match self.stage {
            DStage::GetFrameHeaderSize => {
                debug_assert!(
                    src.len() >= ZSTD_FRAMEIDSIZE,
                    "a frame's first read is its prefix"
                );
                if read_le32(src) & ZSTD_MAGIC_SKIPPABLE_MASK == ZSTD_MAGIC_SKIPPABLE_START {
                    self.header_buffer[..src.len()].copy_from_slice(src);
                    self.expected = ZSTD_SKIPPABLEHEADERSIZE - src.len();
                    self.stage = DStage::DecodeSkippableHeader;
                    return Ok(0);
                }
                self.header_size = frame_header_size_internal(src)?;
                self.header_buffer[..src.len()].copy_from_slice(src);
                self.expected = self.header_size - src.len();
                self.stage = DStage::DecodeFrameHeader;
                Ok(0)
            }
            DStage::DecodeFrameHeader => {
                let at = self.header_size - src.len();
                self.header_buffer[at..self.header_size].copy_from_slice(src);
                let header = self.header_buffer;
                self.decode_frame_header(&header)?;
                self.expected = ZSTD_BLOCKHEADERSIZE;
                self.stage = DStage::DecodeBlockHeader;
                Ok(0)
            }
            DStage::DecodeBlockHeader => {
                let (c_block_size, bp) = get_c_block_size(src)?;
                if c_block_size > self.f_params.block_size_max as usize {
                    return Err(ErrorCode::CorruptionDetected);
                }
                self.expected = c_block_size;
                self.b_type = bp.block_type;
                self.rle_size = bp.orig_size;
                if c_block_size != 0 {
                    self.stage = if bp.last_block {
                        DStage::DecompressLastBlock
                    } else {
                        DStage::DecompressBlock
                    };
                    return Ok(0);
                }
                // An empty block.
                if bp.last_block {
                    if self.f_params.checksum_flag {
                        self.expected = 4;
                        self.stage = DStage::CheckChecksum;
                    } else {
                        self.expected = 0;
                        self.stage = DStage::GetFrameHeaderSize;
                    }
                } else {
                    self.expected = ZSTD_BLOCKHEADERSIZE;
                    self.stage = DStage::DecodeBlockHeader;
                }
                Ok(0)
            }
            DStage::DecompressBlock | DStage::DecompressLastBlock => {
                let r_size = match self.b_type {
                    BlockType::Compressed => {
                        let w = self.history.window(which, dict, dst_capacity);
                        let r = decompress_block_internal(
                            &mut self.block,
                            &w,
                            self.f_params.block_size_max as usize,
                            dst,
                            op,
                            dst_capacity,
                            src,
                            true,
                        );
                        self.expected = 0;
                        r?
                    }
                    BlockType::Raw => {
                        debug_assert!(src.len() <= self.expected, "a raw piece within its block");
                        let r = copy_raw_block(&mut dst[op..op + dst_capacity], src)?;
                        self.expected -= r;
                        r
                    }
                    BlockType::Rle => {
                        let r = set_rle_block(
                            &mut dst[op..op + dst_capacity],
                            src[0],
                            self.rle_size as usize,
                        );
                        self.expected = 0;
                        r?
                    }
                    BlockType::Reserved => {
                        unreachable!("a reserved block type is refused with its header")
                    }
                };
                if r_size > self.f_params.block_size_max as usize {
                    return Err(ErrorCode::CorruptionDetected);
                }
                self.decoded_size += r_size as u64;
                if self.validate_checksum {
                    self.xxh_state.update(&dst[op..op + r_size]);
                }
                self.history.previous_dst_end = Some(Pos {
                    buf: which,
                    off: op + r_size,
                });

                // The stage stays until a streamed raw block is done.
                if self.expected > 0 {
                    return Ok(r_size);
                }
                if self.stage == DStage::DecompressLastBlock {
                    if self.f_params.frame_content_size != ZSTD_CONTENTSIZE_UNKNOWN
                        && self.decoded_size != self.f_params.frame_content_size
                    {
                        return Err(ErrorCode::CorruptionDetected);
                    }
                    if self.f_params.checksum_flag {
                        self.expected = 4;
                        self.stage = DStage::CheckChecksum;
                    } else {
                        self.expected = 0;
                        self.stage = DStage::GetFrameHeaderSize;
                    }
                } else {
                    self.stage = DStage::DecodeBlockHeader;
                    self.expected = ZSTD_BLOCKHEADERSIZE;
                }
                Ok(r_size)
            }
            DStage::CheckChecksum => {
                debug_assert_eq!(src.len(), 4, "a checksum is four bytes");
                if self.validate_checksum {
                    let h32 = self.xxh_state.digest() as u32;
                    if read_le32(src) != h32 {
                        return Err(ErrorCode::ChecksumWrong);
                    }
                }
                self.expected = 0;
                self.stage = DStage::GetFrameHeaderSize;
                Ok(0)
            }
            DStage::DecodeSkippableHeader => {
                let at = ZSTD_SKIPPABLEHEADERSIZE - src.len();
                self.header_buffer[at..ZSTD_SKIPPABLEHEADERSIZE].copy_from_slice(src);
                // Frame_Size may exceed any buffer; a skipped frame is never buffered.
                self.expected = read_le32(&self.header_buffer[ZSTD_FRAMEIDSIZE..]) as usize;
                self.stage = DStage::SkipFrame;
                Ok(0)
            }
            DStage::SkipFrame => {
                self.expected = 0;
                self.stage = DStage::GetFrameHeaderSize;
                Ok(0)
            }
        }
    }

    /// ZSTD_decompressFrame: decodes the frame `*src` starts with into `dst` in one pass and advances `*src`
    /// past it. `dst` is the caller's room (Buf::Dst).
    fn decompress_frame(
        &mut self,
        dst: &mut [u8],
        src: &mut &[u8],
        dict: Option<&[u8]>,
    ) -> ZstdResult<usize> {
        let input = *src;
        let mut ip = 0;
        let oend = dst.len();
        let mut op = 0;
        if input.len() < ZSTD_FRAMEHEADERSIZE_MIN + ZSTD_BLOCKHEADERSIZE {
            return Err(ErrorCode::SrcSizeWrong);
        }
        let frame_header_size = frame_header_size_internal(&input[..ZSTD_FRAMEHEADERSIZE_PREFIX])?;
        if input.len() < frame_header_size + ZSTD_BLOCKHEADERSIZE {
            return Err(ErrorCode::SrcSizeWrong);
        }
        self.header_size = frame_header_size;
        self.decode_frame_header(input)?;
        ip += frame_header_size;

        loop {
            let (c_block_size, bp) = get_c_block_size(&input[ip..])?;
            ip += ZSTD_BLOCKHEADERSIZE;
            if c_block_size > input.len() - ip {
                return Err(ErrorCode::SrcSizeWrong);
            }
            let block = &input[ip..ip + c_block_size];
            let decoded_size = match bp.block_type {
                BlockType::Compressed => decompress_block_internal(
                    &mut self.block,
                    &self.history.window(Buf::Dst, dict, oend - op),
                    self.f_params.block_size_max as usize,
                    dst,
                    op,
                    oend - op,
                    block,
                    false,
                )?,
                BlockType::Raw => copy_raw_block(&mut dst[op..oend], block)?,
                BlockType::Rle => {
                    set_rle_block(&mut dst[op..oend], block[0], bp.orig_size as usize)?
                }
                BlockType::Reserved => {
                    unreachable!("a reserved block type is refused with its header")
                }
            };
            if self.validate_checksum {
                self.xxh_state.update(&dst[op..op + decoded_size]);
            }
            op += decoded_size;
            ip += c_block_size;
            if bp.last_block {
                break;
            }
        }

        if self.f_params.frame_content_size != ZSTD_CONTENTSIZE_UNKNOWN
            && op as u64 != self.f_params.frame_content_size
        {
            return Err(ErrorCode::CorruptionDetected);
        }
        if self.f_params.checksum_flag {
            if input.len() - ip < 4 {
                return Err(ErrorCode::ChecksumWrong);
            }
            if read_le32(&input[ip..]) != self.xxh_state.digest() as u32 {
                return Err(ErrorCode::ChecksumWrong);
            }
            ip += 4;
        }
        *src = &input[ip..];
        Ok(op)
    }
}

/// ZSTD_copyRawBlock.
fn copy_raw_block(dst: &mut [u8], src: &[u8]) -> ZstdResult<usize> {
    if src.len() > dst.len() {
        return Err(ErrorCode::DstSizeTooSmall);
    }
    dst[..src.len()].copy_from_slice(src);
    Ok(src.len())
}

/// ZSTD_setRleBlock.
fn set_rle_block(dst: &mut [u8], b: u8, regen_size: usize) -> ZstdResult<usize> {
    if regen_size > dst.len() {
        return Err(ErrorCode::DstSizeTooSmall);
    }
    dst[..regen_size].fill(b);
    Ok(regen_size)
}

/// ZSTD_DCtx (ZSTD_DStream) as ZstdSourceStream drives it: ZSTD_d_windowLogMax set, perhaps a raw-content
/// dictionary loaded by reference, and frames decoded by ZSTD_decompressStream with its own output buffer
/// (ZSTD_bm_buffered).
pub struct DCtx {
    d: FrameDecoder,
    /// The dictionary, used for every frame (ZSTD_use_indefinitely).
    ddict: Option<Rc<[u8]>>,
    stream_stage: StreamStage,
    max_window_size: usize,
    /// The block or checksum being gathered from pieces of input; `in_buff.len()` is inBuffSize.
    in_buff: Vec<u8>,
    in_pos: usize,
    /// The output window; `out_buff.len()` is outBuffSize. Bytes `out_start..out_end` await the caller.
    out_buff: Vec<u8>,
    out_start: usize,
    out_end: usize,
    /// The frame header gathered so far, `lh_size` bytes of `d.header_buffer`.
    lh_size: usize,
    /// The frame's last input byte, held back until its output is all handed over.
    hostage_byte: bool,
    no_forward_progress: u32,
    oversized_duration: usize,
}

impl Default for DCtx {
    fn default() -> Self {
        Self::new()
    }
}

impl DCtx {
    /// ZSTD_createDCtx: no dictionary, and the default window limit (ZSTD_MAXWINDOWSIZE_DEFAULT).
    pub fn new() -> Self {
        Self {
            d: FrameDecoder::new(),
            ddict: None,
            stream_stage: StreamStage::Init,
            max_window_size: (1usize << ZSTD_WINDOWLOG_LIMIT_DEFAULT) + 1,
            in_buff: Vec::new(),
            in_pos: 0,
            out_buff: Vec::new(),
            out_start: 0,
            out_end: 0,
            lh_size: 0,
            hostage_byte: false,
            no_forward_progress: 0,
            oversized_duration: 0,
        }
    }

    /// ZSTD_DCtx_setParameter(ZSTD_d_windowLogMax, `value`): frames whose window exceeds 2^value are refused,
    /// unless decoded in one pass. 0 means ZSTD_WINDOWLOG_LIMIT_DEFAULT. Set before the first frame.
    pub fn set_window_log_max(&mut self, value: u32) -> ZstdResult<()> {
        debug_assert_eq!(
            self.stream_stage,
            StreamStage::Init,
            "parameters are set between frames"
        );
        let value = if value == 0 {
            ZSTD_WINDOWLOG_LIMIT_DEFAULT
        } else {
            value
        };
        // ZSTD_dParam_getBounds(ZSTD_d_windowLogMax): ZSTD_WINDOWLOG_ABSOLUTEMIN to ZSTD_WINDOWLOG_MAX.
        if !(ZSTD_WINDOWLOG_ABSOLUTEMIN..=ZSTD_WINDOWLOG_MAX).contains(&value) {
            return Err(ErrorCode::Generic);
        }
        self.max_window_size = 1usize << value;
        Ok(())
    }

    /// ZSTD_DCtx_loadDictionary_advanced(`dict`, ZSTD_dlm_byRef, ZSTD_dct_rawContent): every later frame's
    /// history starts with `dict`. An empty dictionary is none.
    pub fn load_dictionary_raw_content(&mut self, dict: Rc<[u8]>) {
        debug_assert_eq!(
            self.stream_stage,
            StreamStage::Init,
            "a dictionary is loaded between frames"
        );
        self.ddict = (!dict.is_empty()).then_some(dict);
    }

    /// ZSTD_decompressContinueStream for ZSTD_bm_buffered: decodes `src_size` bytes, `src`, from the input or
    /// from `in_buff`, into the output buffer, and moves to flushing what it wrote.
    fn decompress_continue_stream(&mut self, src: &[u8], src_size: usize) -> ZstdResult<()> {
        let is_skip_frame = self.d.stage == DStage::SkipFrame;
        let dst_size = if is_skip_frame {
            0
        } else {
            self.out_buff.len() - self.out_start
        };
        let decoded_size = self.d.decompress_continue(
            &mut self.out_buff,
            Buf::OutBuff,
            self.out_start,
            dst_size,
            src,
            src_size,
            self.ddict.as_deref(),
        )?;
        if decoded_size == 0 && !is_skip_frame {
            self.stream_stage = StreamStage::Read;
        } else {
            self.out_end = self.out_start + decoded_size;
            self.stream_stage = StreamStage::Flush;
        }
        Ok(())
    }

    /// ZSTD_decompressStream: decodes from `input` into `output`, advancing both. Answers 0 once a frame is
    /// decoded and all its output handed over, otherwise a hint of the input the next step wants. On an error
    /// neither position moves.
    pub fn decompress_stream(
        &mut self,
        output: &mut OutBuffer<'_>,
        input: &mut InBuffer<'_>,
    ) -> ZstdResult<usize> {
        let src = input.src;
        let istart = input.pos;
        let iend = src.len();
        let mut ip = istart;
        let ostart = output.pos;
        let oend = output.dst.len();
        let mut op = ostart;
        if input.pos > input.src.len() {
            return Err(ErrorCode::SrcSizeWrong);
        }
        if output.pos > output.dst.len() {
            return Err(ErrorCode::DstSizeTooSmall);
        }

        let mut some_more_work = true;
        while some_more_work {
            match self.stream_stage {
                StreamStage::Init => {
                    self.stream_stage = StreamStage::LoadHeader;
                    self.lh_size = 0;
                    self.in_pos = 0;
                    self.out_start = 0;
                    self.out_end = 0;
                    self.hostage_byte = false;
                    // Falls through to LoadHeader.
                }
                StreamStage::LoadHeader => {
                    let h_size = get_frame_header(
                        &mut self.d.f_params,
                        &self.d.header_buffer[..self.lh_size],
                    )?;
                    if h_size != 0 {
                        // More input is needed.
                        let to_load = h_size - self.lh_size;
                        let remaining_input = iend - ip;
                        if to_load > remaining_input {
                            if remaining_input > 0 {
                                self.d.header_buffer[self.lh_size..self.lh_size + remaining_input]
                                    .copy_from_slice(&src[ip..iend]);
                                self.lh_size += remaining_input;
                            }
                            input.pos = input.src.len();
                            // The first few bytes are checked against the magic numbers.
                            get_frame_header(
                                &mut self.d.f_params,
                                &self.d.header_buffer[..self.lh_size],
                            )?;
                            return Ok(ZSTD_FRAMEHEADERSIZE_MIN.max(h_size) - self.lh_size
                                + ZSTD_BLOCKHEADERSIZE);
                        }
                        self.d.header_buffer[self.lh_size..h_size]
                            .copy_from_slice(&src[ip..ip + to_load]);
                        self.lh_size = h_size;
                        ip += to_load;
                        continue;
                    }

                    // A frame wholly at hand whose content fits decodes in one pass, from the call's input
                    // start, as zstd does.
                    if self.d.f_params.frame_content_size != ZSTD_CONTENTSIZE_UNKNOWN
                        && self.d.f_params.frame_type != FrameType::Skippable
                        && (oend - op) as u64 >= self.d.f_params.frame_content_size
                        && let Ok(c_size) = find_frame_compressed_size(&src[istart..iend])
                        && c_size <= iend - istart
                    {
                        let dict = self.ddict.clone();
                        let decompressed_size = self.decompress_using_ddict(
                            &mut output.dst[op..oend],
                            &src[istart..istart + c_size],
                            dict.as_deref(),
                        )?;
                        ip = istart + c_size;
                        op += decompressed_size;
                        self.d.expected = 0;
                        self.stream_stage = StreamStage::Init;
                        some_more_work = false;
                        continue;
                    }

                    // Consume the header.
                    let dict = self.ddict.clone();
                    self.d.begin(dict.as_deref());
                    if read_le32(&self.d.header_buffer) & ZSTD_MAGIC_SKIPPABLE_MASK
                        == ZSTD_MAGIC_SKIPPABLE_START
                    {
                        self.d.expected =
                            read_le32(&self.d.header_buffer[ZSTD_FRAMEIDSIZE..]) as usize;
                        self.d.stage = DStage::SkipFrame;
                    } else {
                        self.d.header_size = self.lh_size;
                        let header = self.d.header_buffer;
                        self.d.decode_frame_header(&header)?;
                        self.d.expected = ZSTD_BLOCKHEADERSIZE;
                        self.d.stage = DStage::DecodeBlockHeader;
                    }

                    // The window limit.
                    self.d.f_params.window_size = self
                        .d
                        .f_params
                        .window_size
                        .max(1u64 << ZSTD_WINDOWLOG_ABSOLUTEMIN);
                    if self.d.f_params.window_size > self.max_window_size as u64 {
                        return Err(ErrorCode::FrameParameterWindowTooLarge);
                    }

                    // Buffers sized to the frame header's needs.
                    let needed_in_buff_size = (self.d.f_params.block_size_max as usize).max(4);
                    let needed_out_buff_size = decoding_buffer_size(
                        self.d.f_params.window_size,
                        self.d.f_params.frame_content_size,
                        self.d.f_params.block_size_max as usize,
                    )?;
                    // ZSTD_DCtx_updateOversizedDuration.
                    if self.in_buff.len() + self.out_buff.len()
                        >= (needed_in_buff_size + needed_out_buff_size)
                            * ZSTD_WORKSPACETOOLARGE_FACTOR
                    {
                        self.oversized_duration += 1;
                    } else {
                        self.oversized_duration = 0;
                    }
                    let too_small = self.in_buff.len() < needed_in_buff_size
                        || self.out_buff.len() < needed_out_buff_size;
                    let too_large = self.oversized_duration >= ZSTD_WORKSPACETOOLARGE_MAXDURATION;
                    if too_small || too_large {
                        self.in_buff = vec![0; needed_in_buff_size];
                        self.out_buff = vec![0; needed_out_buff_size];
                    }
                    self.stream_stage = StreamStage::Read;
                }
                StreamStage::Read => {
                    let needed_in_size = self.d.next_src_size_with_input_size(iend - ip);
                    if needed_in_size == 0 {
                        // The frame's end.
                        self.stream_stage = StreamStage::Init;
                        some_more_work = false;
                        continue;
                    }
                    if iend - ip >= needed_in_size {
                        // Decoded straight from the input.
                        self.decompress_continue_stream(
                            &src[ip..ip + needed_in_size],
                            needed_in_size,
                        )?;
                        ip += needed_in_size;
                        continue;
                    }
                    if ip == iend {
                        some_more_work = false;
                        continue;
                    }
                    self.stream_stage = StreamStage::Load;
                }
                StreamStage::Load => {
                    let needed_in_size = self.d.expected;
                    let to_load = needed_in_size - self.in_pos;
                    let is_skip_frame = self.d.stage == DStage::SkipFrame;
                    debug_assert_eq!(
                        needed_in_size,
                        self.d.next_src_size_with_input_size(iend - ip),
                        "a block that streams is never gathered"
                    );
                    let loaded_size = if is_skip_frame {
                        to_load.min(iend - ip)
                    } else {
                        if to_load > self.in_buff.len() - self.in_pos {
                            return Err(ErrorCode::CorruptionDetected);
                        }
                        // ZSTD_limitCopy.
                        let n = to_load.min(iend - ip);
                        self.in_buff[self.in_pos..self.in_pos + n]
                            .copy_from_slice(&src[ip..ip + n]);
                        n
                    };
                    ip += loaded_size;
                    self.in_pos += loaded_size;
                    if loaded_size < to_load {
                        some_more_work = false;
                        continue;
                    }
                    // The gathered input is decoded.
                    self.in_pos = 0;
                    if is_skip_frame {
                        self.decompress_continue_stream(&[], needed_in_size)?;
                    } else {
                        let in_buff = std::mem::take(&mut self.in_buff);
                        let result = self
                            .decompress_continue_stream(&in_buff[..needed_in_size], needed_in_size);
                        self.in_buff = in_buff;
                        result?;
                    }
                }
                StreamStage::Flush => {
                    let to_flush_size = self.out_end - self.out_start;
                    let flushed_size = to_flush_size.min(oend - op);
                    output.dst[op..op + flushed_size].copy_from_slice(
                        &self.out_buff[self.out_start..self.out_start + flushed_size],
                    );
                    op += flushed_size;
                    self.out_start += flushed_size;
                    if flushed_size == to_flush_size {
                        self.stream_stage = StreamStage::Read;
                        // Output wraps to the buffer's start once a block might not fit before its end.
                        if (self.out_buff.len() as u64) < self.d.f_params.frame_content_size
                            && self.out_start + self.d.f_params.block_size_max as usize
                                > self.out_buff.len()
                        {
                            self.out_start = 0;
                            self.out_end = 0;
                        }
                        continue;
                    }
                    some_more_work = false;
                }
            }
        }

        input.pos = ip;
        output.pos = op;

        if ip == istart && op == ostart {
            self.no_forward_progress += 1;
            if self.no_forward_progress >= ZSTD_NO_FORWARD_PROGRESS_MAX {
                if op == oend {
                    return Err(ErrorCode::NoForwardProgressDestFull);
                }
                if ip == iend {
                    return Err(ErrorCode::NoForwardProgressInputEmpty);
                }
                unreachable!("a call with input and room left made no progress");
            }
        } else {
            self.no_forward_progress = 0;
        }
        let mut next_src_size_hint = self.d.expected;
        if next_src_size_hint == 0 {
            // The frame is decoded.
            if self.out_end == self.out_start {
                // Its output is all handed over.
                if self.hostage_byte {
                    if input.pos >= input.src.len() {
                        // The hostage cannot be released, since it is not in this input.
                        self.stream_stage = StreamStage::Read;
                        return Ok(1);
                    }
                    input.pos += 1;
                }
                return Ok(0);
            }
            if !self.hostage_byte {
                // Output is pending: keep the last byte until it is all handed over.
                input.pos -= 1;
                self.hostage_byte = true;
            }
            return Ok(1);
        }
        // ZSTD_nextInputType is ZSTDnit_block in DecompressBlock: the next block's header is wanted too.
        if self.d.stage == DStage::DecompressBlock {
            next_src_size_hint += ZSTD_BLOCKHEADERSIZE;
        }
        debug_assert!(
            self.in_pos <= next_src_size_hint,
            "the part loaded is within the step"
        );
        Ok(next_src_size_hint - self.in_pos)
    }

    /// ZSTD_decompress_usingDDict (ZSTD_decompressMultiFrame with the stream's dictionary): decodes the frames
    /// of `src`, skipping skippable ones, into `dst` in one pass.
    fn decompress_using_ddict(
        &mut self,
        dst: &mut [u8],
        mut src: &[u8],
        dict: Option<&[u8]>,
    ) -> ZstdResult<usize> {
        let mut op = 0;
        let mut more_than_1_frame = false;
        while src.len() >= ZSTD_FRAMEHEADERSIZE_PREFIX {
            if read_le32(src) & ZSTD_MAGIC_SKIPPABLE_MASK == ZSTD_MAGIC_SKIPPABLE_START {
                let skippable_size = read_skippable_frame_size(src)?;
                src = &src[skippable_size..];
                continue;
            }
            self.d.begin(dict);
            let dst_capacity = dst.len() - op;
            self.d.history.check_continuity(
                Pos {
                    buf: Buf::Dst,
                    off: 0,
                },
                dst_capacity,
            );
            match self.d.decompress_frame(&mut dst[op..], &mut src, dict) {
                Err(ErrorCode::PrefixUnknown) if more_than_1_frame => {
                    return Err(ErrorCode::SrcSizeWrong);
                }
                Err(e) => return Err(e),
                Ok(res) => op += res,
            }
            more_than_1_frame = true;
        }
        if !src.is_empty() {
            return Err(ErrorCode::SrcSizeWrong);
        }
        Ok(op)
    }
}
