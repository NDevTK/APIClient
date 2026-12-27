//! zstd's common/zstd_internal.h and the format constants zstd.h publishes, as the decoder uses them (RFC 8878
//! §3.1 Frames).

/// ZSTD_MAGICNUMBER: a Zstandard frame's Magic_Number (RFC 8878 §3.1.1 Zstandard Frames).
pub const ZSTD_MAGICNUMBER: u32 = 0xFD2F_B528;
/// ZSTD_MAGIC_SKIPPABLE_START and _MASK: the sixteen skippable-frame magic numbers (RFC 8878 §3.1.2 Skippable
/// Frames).
pub const ZSTD_MAGIC_SKIPPABLE_START: u32 = 0x184D_2A50;
pub const ZSTD_MAGIC_SKIPPABLE_MASK: u32 = 0xFFFF_FFF0;

/// ZSTD_BLOCKSIZE_MAX: Block_Maximum_Size's ceiling, 128 KiB.
pub const ZSTD_BLOCKSIZE_MAX: usize = 1 << 17;

/// ZSTD_FRAMEIDSIZE: the magic number's size.
pub const ZSTD_FRAMEIDSIZE: usize = 4;
/// ZSTD_FRAMEHEADERSIZE_PREFIX and _MIN for ZSTD_f_zstd1: the bytes that tell the header's size, and the
/// smallest header.
pub const ZSTD_FRAMEHEADERSIZE_PREFIX: usize = 5;
pub const ZSTD_FRAMEHEADERSIZE_MIN: usize = 6;
pub const ZSTD_FRAMEHEADERSIZE_MAX: usize = 18;
pub const ZSTD_SKIPPABLEHEADERSIZE: usize = 8;
/// ZSTD_blockHeaderSize.
pub const ZSTD_BLOCKHEADERSIZE: usize = 3;

/// ZSTD_WINDOWLOG_MAX on a 64-bit build, and the smallest window a descriptor can name.
pub const ZSTD_WINDOWLOG_MAX: u32 = 31;
pub const ZSTD_WINDOWLOG_ABSOLUTEMIN: u32 = 10;
/// ZSTD_WINDOWLOG_LIMIT_DEFAULT: ZSTD_d_windowLogMax's value when set to 0.
pub const ZSTD_WINDOWLOG_LIMIT_DEFAULT: u32 = 27;

/// ZSTD_CONTENTSIZE_UNKNOWN: a header that does not state Frame_Content_Size.
pub const ZSTD_CONTENTSIZE_UNKNOWN: u64 = u64::MAX;

/// ZSTD_did_fieldSize and ZSTD_fcs_fieldSize: Dictionary_ID and Frame_Content_Size's sizes by flag.
pub const ZSTD_DID_FIELDSIZE: [usize; 4] = [0, 1, 2, 4];
pub const ZSTD_FCS_FIELDSIZE: [usize; 4] = [0, 2, 4, 8];

/// WILDCOPY_OVERLENGTH and WILDCOPY_VECLEN: how far a wild copy may run past its end, and its step.
pub const WILDCOPY_OVERLENGTH: usize = 32;
pub const WILDCOPY_VECLEN: usize = 16;

/// ZSTD_WORKSPACETOOLARGE_FACTOR and _MAXDURATION: buffers this many times larger than needed, for this many
/// frames, are reallocated.
pub const ZSTD_WORKSPACETOOLARGE_FACTOR: usize = 3;
pub const ZSTD_WORKSPACETOOLARGE_MAXDURATION: usize = 128;

/// Block_Type (RFC 8878 §3.1.1.2.2 Block_Type).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockType {
    Raw,
    Rle,
    Compressed,
    Reserved,
}

/// blockProperties_t: a block header's fields.
#[derive(Clone, Copy, Debug)]
pub struct BlockProperties {
    pub block_type: BlockType,
    pub last_block: bool,
    /// Block_Size, which an RLE block's regenerated size is.
    pub orig_size: u32,
}

/// MEM_readLE16, MEM_readLE24, MEM_readLE32 and MEM_readLE64 over the start of `p`.
pub fn read_le16(p: &[u8]) -> u32 {
    u32::from(u16::from_le_bytes([p[0], p[1]]))
}

pub fn read_le24(p: &[u8]) -> u32 {
    u32::from_le_bytes([p[0], p[1], p[2], 0])
}

pub fn read_le32(p: &[u8]) -> u32 {
    u32::from_le_bytes([p[0], p[1], p[2], p[3]])
}

pub fn read_le64(p: &[u8]) -> u64 {
    u64::from_le_bytes(p[..8].try_into().expect("eight bytes"))
}

/// ZSTD_highbit32 (common/bits.h): the index of `v`'s highest set bit. `v` is not 0.
pub fn highbit32(v: u32) -> u32 {
    debug_assert_ne!(v, 0, "highbit32 of 0");
    31 - v.leading_zeros()
}
