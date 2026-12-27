//! brotli dec/state.h and state.c: the decoder's state, which persists between calls so a stream decodes in any
//! split of its input and output.
//!
//! The running state follows state.h's graph: the stream header, then per meta-block its header, then either
//! metadata, an uncompressed block, or the compressed header (block type codes, context modes, context maps,
//! the three tree groups) and the command loop, whose write states flush the ring buffer.

use std::rc::Rc;

use super::bit_reader::BitReader;
use super::huffman::{
    BROTLI_HUFFMAN_MAX_CODE_LENGTH, BROTLI_HUFFMAN_MAX_SIZE_26, BROTLI_HUFFMAN_MAX_SIZE_258,
    BROTLI_HUFFMAN_MAX_SIZE_272, HuffmanCode, HuffmanTreeGroup,
};
use crate::brotli::common::constants::{BROTLI_CODE_LENGTH_CODES, BROTLI_NUM_COMMAND_SYMBOLS};
use crate::brotli::common::dictionary::SHARED_BROTLI_MAX_COMPOUND_DICTS;

/// BrotliRunningState, less BROTLI_STATE_LARGE_WINDOW_BITS: Chrome never sets BROTLI_DECODER_PARAM_LARGE_WINDOW.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RunningState {
    Uninited,
    Initialize,
    MetablockBegin,
    MetablockHeader,
    MetablockHeader2,
    ContextModes,
    CommandBegin,
    CommandInner,
    CommandPostDecodeLiterals,
    CommandPostWrapCopy,
    Uncompressed,
    Metadata,
    CommandInnerWrite,
    MetablockDone,
    CommandPostWrite1,
    CommandPostWrite2,
    BeforeCompressedMetablockHeader,
    HuffmanCode0,
    HuffmanCode1,
    HuffmanCode2,
    HuffmanCode3,
    ContextMap1,
    ContextMap2,
    TreeGroup,
    BeforeCompressedMetablockBody,
    Done,
}

/// BrotliRunningMetablockHeaderState.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MetablockHeaderState {
    None,
    Empty,
    Nibbles,
    Size,
    Uncompressed,
    Reserved,
    Bytes,
    Metadata,
}

/// BrotliRunningUncompressedState.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UncompressedState {
    None,
    Write,
}

/// BrotliRunningTreeGroupState.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TreeGroupState {
    None,
    Loop,
}

/// BrotliRunningContextMapState.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ContextMapState {
    None,
    ReadPrefix,
    Huffman,
    Decode,
    Transform,
}

/// BrotliRunningHuffmanState.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HuffmanState {
    None,
    SimpleSize,
    SimpleRead,
    SimpleBuild,
    Complex,
    LengthSymbols,
}

/// BrotliRunningDecodeUint8State.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DecodeUint8State {
    None,
    Short,
    Long,
}

/// BrotliRunningReadBlockLengthState.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ReadBlockLengthState {
    None,
    Suffix,
}

/// BrotliDecoderCompoundDictionary: the raw prefixes attached before decoding, as one address space that a
/// backward reference past the window and the static dictionary's span reads, and the copy in progress.
pub struct CompoundDictionary {
    pub num_chunks: usize,
    pub total_size: i32,
    pub br_index: usize,
    pub br_offset: i32,
    pub br_length: i32,
    pub br_copied: i32,
    /// Each prefix, shared with its owner, who keeps it for the decoder's life as C's caller does.
    pub chunks: [Rc<[u8]>; SHARED_BROTLI_MAX_COMPOUND_DICTS],
    pub chunk_offsets: [i32; SHARED_BROTLI_MAX_COMPOUND_DICTS + 1],
    /// -1 until EnsureCompoundDictionaryInitialized builds `block_map`.
    pub block_bits: i32,
    pub block_map: [u8; 256],
}

/// BrotliMetablockHeaderArena: the state of reading a compressed meta-block's header. C keeps it in a union with
/// the body's arena; here both are fields, and every member is written before it is read in each meta-block.
pub struct MetablockHeaderArena {
    pub substate_tree_group: TreeGroupState,
    pub substate_context_map: ContextMapState,
    pub substate_huffman: HuffmanState,

    pub sub_loop_counter: u64,

    pub repeat_code_len: u64,
    pub prev_code_len: u64,

    /// For ReadHuffmanCode.
    pub symbol: u64,
    pub repeat: u64,
    pub space: u64,

    /// The table of the code length code.
    pub table: [HuffmanCode; 32],
    /// symbol_lists, at SYMBOL_LISTS_OFFSET: the heads of the code lengths' symbol chains, then the chains.
    pub symbols_lists_array: [u16; BROTLI_HUFFMAN_MAX_CODE_LENGTH + 1 + BROTLI_NUM_COMMAND_SYMBOLS],
    /// The tails of the symbol chains, as offsets from symbol_lists.
    pub next_symbol: [i32; 32],
    pub code_length_code_lengths: [u8; BROTLI_CODE_LENGTH_CODES],
    /// The population counts of the code lengths.
    pub code_length_histo: [u16; 16],

    /// For HuffmanTreeGroupDecode: the tree being read and the offset of its table in the group's codes.
    pub htree_index: usize,
    pub next: usize,

    /// For DecodeContextMap.
    pub context_index: u64,
    pub max_run_length_prefix: u64,
    pub code: u64,
}

/// BrotliMetablockBodyArena: the distance lookup table of the meta-block's NPOSTFIX and NDIRECT.
pub struct MetablockBodyArena {
    pub dist_extra_bits: [u8; 544],
    pub dist_offset: [u64; 544],
}

/// BrotliDecoderState.
pub struct BrotliDecoderState {
    pub(super) state: RunningState,

    /// A counter reused by several disjoint loops.
    pub(super) loop_counter: i32,

    pub(super) br: BitReader,

    /// The input a read that ran out of it left, which the next call extends a byte at a time: 64 bits always
    /// suffice for the decoder to progress.
    pub(super) buffer: [u8; 8],
    pub(super) buffer_length: usize,

    pub(super) pos: i32,
    pub(super) max_backward_distance: i32,
    pub(super) max_distance: i32,
    pub(super) ringbuffer_size: i32,
    pub(super) ringbuffer_mask: i32,
    /// Only its value modulo 4 is read, so it wraps.
    pub(super) dist_rb_idx: i32,
    /// The last four distances, which the short distance codes refer to.
    pub(super) dist_rb: [i32; 4],
    pub(super) error_code: super::decode::BrotliDecoderErrorCode,
    pub(super) meta_block_remaining_len: i32,

    /// Empty until the first meta-block that writes; then ringbuffer_size bytes and the write-ahead slack.
    pub(super) ringbuffer: Vec<u8>,
    /// The offset of the current command tree in insert_copy_hgroup's codes.
    pub(super) htree_command: usize,
    /// The offset of the current literal context mode's entries in BROTLI_CONTEXT_LOOKUP_TABLE.
    pub(super) context_lookup: usize,
    /// The offsets of the current block type's maps in context_map and dist_context_map.
    pub(super) context_map_slice: usize,
    pub(super) dist_context_map_slice: usize,

    pub(super) literal_hgroup: HuffmanTreeGroup,
    pub(super) insert_copy_hgroup: HuffmanTreeGroup,
    pub(super) distance_hgroup: HuffmanTreeGroup,
    /// The block type trees of the three categories at BROTLI_HUFFMAN_MAX_SIZE_258 entries each, then their
    /// block length trees at BROTLI_HUFFMAN_MAX_SIZE_26 each (block_len_trees).
    pub(super) block_type_trees: Vec<HuffmanCode>,
    /// Whether the literal context map gives one tree for the whole block type, so no context is computed.
    pub(super) trivial_literal_context: bool,
    /// The distance context between a command's decoding and its distance's; a temporary after that.
    pub(super) distance_context: i32,
    pub(super) block_length: [u64; 3],
    pub(super) block_length_index: u64,
    pub(super) num_block_types: [u64; 3],
    pub(super) block_type_rb: [u64; 6],
    pub(super) distance_postfix_bits: u64,
    pub(super) num_direct_distance_codes: u64,
    pub(super) num_dist_htrees: u64,
    pub(super) dist_context_map: Vec<u8>,
    /// The offset of the current block type's literal tree in literal_hgroup's codes, when trivial.
    pub(super) literal_htree: usize,

    /// How many times the position went round the ring buffer, and how much output has been written.
    pub(super) rb_roundtrips: usize,
    pub(super) partial_pos_out: usize,

    /// For InverseMoveToFrontTransform: the list, at offset 4 so the byte before it is addressable, and the
    /// number of its 4-byte groups the last transform could have changed.
    pub(super) mtf_upper_bound: u64,
    pub(super) mtf: [u8; 4 + 256],

    pub(super) copy_length: i32,
    pub(super) distance_code: i32,

    pub(super) dist_htree_index: u8,

    pub(super) substate_metablock_header: MetablockHeaderState,
    pub(super) substate_uncompressed: UncompressedState,
    pub(super) substate_decode_uint8: DecodeUint8State,
    pub(super) substate_read_block_length: ReadBlockLengthState,

    pub(super) new_ringbuffer_size: i32,

    pub(super) is_last_metablock: bool,
    pub(super) is_uncompressed: bool,
    pub(super) is_metadata: bool,
    pub(super) should_wrap_ringbuffer: bool,
    pub(super) window_bits: u32,
    pub(super) size_nibbles: u8,

    pub(super) num_literal_htrees: u64,
    pub(super) context_map: Vec<u8>,
    pub(super) context_modes: Vec<u8>,

    /// The raw prefixes BrotliDecoderAttachDictionary attached, borrowed for the decoder's life as Chrome's
    /// BrotliSourceStream keeps its dictionary buffer alive.
    pub(super) compound_dictionary: Option<CompoundDictionary>,

    /// A bit per literal block type: whether its context map is trivial.
    pub(super) trivial_literal_contexts: [u32; 8],

    pub(super) header: MetablockHeaderArena,
    /// The context map's prefix code table, a member of the header arena in C, apart so ReadHuffmanCode can
    /// write it while it reads the arena.
    pub(super) context_map_table: [HuffmanCode; BROTLI_HUFFMAN_MAX_SIZE_272],
    pub(super) body: MetablockBodyArena,
}

/// The offset of block_len_trees in block_type_trees.
pub const BLOCK_LEN_TREES: usize = 3 * BROTLI_HUFFMAN_MAX_SIZE_258;

/// BROTLI_BLOCK_SIZE_CAP: the most a block or a meta-block holds; the block length without block switching.
pub const BROTLI_BLOCK_SIZE_CAP: u64 = 1 << 24;

impl BrotliDecoderState {
    /// BrotliDecoderCreateInstance and BrotliDecoderStateInit, with no parameter set.
    pub fn new() -> Self {
        BrotliDecoderState {
            state: RunningState::Uninited,
            loop_counter: 0,
            br: BitReader::default(),
            buffer: [0; 8],
            buffer_length: 0,
            pos: 0,
            max_backward_distance: 0,
            max_distance: 0,
            ringbuffer_size: 0,
            ringbuffer_mask: 0,
            dist_rb_idx: 0,
            dist_rb: [16, 15, 11, 4],
            error_code: super::decode::BrotliDecoderErrorCode::NoError,
            meta_block_remaining_len: 0,
            ringbuffer: Vec::new(),
            htree_command: 0,
            context_lookup: 0,
            context_map_slice: 0,
            dist_context_map_slice: 0,
            literal_hgroup: HuffmanTreeGroup::default(),
            insert_copy_hgroup: HuffmanTreeGroup::default(),
            distance_hgroup: HuffmanTreeGroup::default(),
            block_type_trees: Vec::new(),
            trivial_literal_context: false,
            distance_context: 0,
            block_length: [0; 3],
            block_length_index: 0,
            num_block_types: [0; 3],
            block_type_rb: [0; 6],
            distance_postfix_bits: 0,
            num_direct_distance_codes: 0,
            num_dist_htrees: 0,
            dist_context_map: Vec::new(),
            literal_htree: 0,
            rb_roundtrips: 0,
            partial_pos_out: 0,
            mtf_upper_bound: 63,
            mtf: [0; 4 + 256],
            copy_length: 0,
            distance_code: 0,
            dist_htree_index: 0,
            substate_metablock_header: MetablockHeaderState::None,
            substate_uncompressed: UncompressedState::None,
            substate_decode_uint8: DecodeUint8State::None,
            substate_read_block_length: ReadBlockLengthState::None,
            new_ringbuffer_size: 0,
            is_last_metablock: false,
            is_uncompressed: false,
            is_metadata: false,
            should_wrap_ringbuffer: false,
            window_bits: 0,
            size_nibbles: 0,
            num_literal_htrees: 0,
            context_map: Vec::new(),
            context_modes: Vec::new(),
            compound_dictionary: None,
            trivial_literal_contexts: [0; 8],
            header: MetablockHeaderArena {
                substate_tree_group: TreeGroupState::None,
                substate_context_map: ContextMapState::None,
                substate_huffman: HuffmanState::None,
                sub_loop_counter: 0,
                repeat_code_len: 0,
                prev_code_len: 0,
                symbol: 0,
                repeat: 0,
                space: 0,
                table: [HuffmanCode::default(); 32],
                symbols_lists_array: [0; BROTLI_HUFFMAN_MAX_CODE_LENGTH
                    + 1
                    + BROTLI_NUM_COMMAND_SYMBOLS],
                next_symbol: [0; 32],
                code_length_code_lengths: [0; BROTLI_CODE_LENGTH_CODES],
                code_length_histo: [0; 16],
                htree_index: 0,
                next: 0,
                context_index: 0,
                max_run_length_prefix: 0,
                code: 0,
            },
            context_map_table: [HuffmanCode::default(); BROTLI_HUFFMAN_MAX_SIZE_272],
            body: MetablockBodyArena {
                dist_extra_bits: [0; 544],
                dist_offset: [0; 544],
            },
        }
    }

    /// BrotliDecoderStateMetablockBegin.
    pub(super) fn metablock_begin(&mut self) {
        self.meta_block_remaining_len = 0;
        self.block_length = [BROTLI_BLOCK_SIZE_CAP; 3];
        self.num_block_types = [1; 3];
        self.block_type_rb = [1, 0, 1, 0, 1, 0];
        self.context_map = Vec::new();
        self.context_modes = Vec::new();
        self.dist_context_map = Vec::new();
        self.context_map_slice = 0;
        self.literal_htree = 0;
        self.dist_context_map_slice = 0;
        self.dist_htree_index = 0;
        self.context_lookup = 0;
        self.literal_hgroup = HuffmanTreeGroup::default();
        self.insert_copy_hgroup = HuffmanTreeGroup::default();
        self.distance_hgroup = HuffmanTreeGroup::default();
    }

    /// BrotliDecoderStateCleanupAfterMetablock.
    pub(super) fn cleanup_after_metablock(&mut self) {
        self.context_modes = Vec::new();
        self.context_map = Vec::new();
        self.dist_context_map = Vec::new();
        self.literal_hgroup = HuffmanTreeGroup::default();
        self.insert_copy_hgroup = HuffmanTreeGroup::default();
        self.distance_hgroup = HuffmanTreeGroup::default();
    }
}

impl Default for BrotliDecoderState {
    fn default() -> Self {
        Self::new()
    }
}

/// BrotliDecoderHuffmanTreeGroupInit: room for `ntrees` tables of an alphabet of `alphabet_size_limit` symbols,
/// each at most the alphabet plus 376 entries (256 root, and 4 + 7 + 15 + 31 + 63 in second-level tables).
pub fn huffman_tree_group_init(
    alphabet_size_max: u64,
    alphabet_size_limit: u64,
    ntrees: u64,
) -> HuffmanTreeGroup {
    let max_table_size = alphabet_size_limit as usize + 376;
    HuffmanTreeGroup {
        htrees: vec![0; ntrees as usize],
        codes: vec![HuffmanCode::default(); ntrees as usize * max_table_size],
        alphabet_size_max: alphabet_size_max as u16,
        alphabet_size_limit: alphabet_size_limit as u16,
        num_htrees: ntrees as u16,
    }
}

/// The block type trees and block length trees of the three categories, allocated at BROTLI_STATE_INITIALIZE.
pub fn block_type_trees() -> Vec<HuffmanCode> {
    vec![HuffmanCode::default(); 3 * (BROTLI_HUFFMAN_MAX_SIZE_258 + BROTLI_HUFFMAN_MAX_SIZE_26)]
}
