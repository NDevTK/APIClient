//! quiche/http2/decoder/http2_structure_decoder.cc at ac027f30: decodes a fixed-size structure of
//! core/http2_structures from one buffer when it is whole there, and otherwise gathers its bytes across buffers
//! until it is.
//!
//! The caller tracks whether to call `start` or `resume`. When `start` finds the whole structure in the buffer it
//! decodes it in place and leaves the decoder untouched, since no `resume` follows.

use super::decode_buffer::DecodeBuffer;
use super::decode_http2_structures::{DoDecode, do_decode};
use super::decode_status::DecodeStatus;
use crate::quiche::http2::core::http2_structures::{Http2FrameHeader, Http2Structure};

/// The bytes of the largest structure, the frame header.
const BUFFER_SIZE: usize = Http2FrameHeader::ENCODED_SIZE;

#[derive(Default)]
pub struct Http2StructureDecoder {
    pub(in crate::quiche::http2) offset: u32,
    pub(in crate::quiche::http2) buffer: [u8; BUFFER_SIZE],
}

impl Http2StructureDecoder {
    /// Decodes `out` from `db` and returns true when `db` holds all of it; otherwise copies what `db` holds and
    /// returns false, after which `resume` completes it.
    pub fn start<S: DoDecode>(&mut self, out: &mut S, db: &mut DecodeBuffer<'_>) -> bool {
        const { assert!(S::ENCODED_SIZE <= BUFFER_SIZE, "buffer_ is too small") };
        if db.remaining() >= S::ENCODED_SIZE {
            do_decode(out, db);
            return true;
        }
        self.incomplete_start(db, S::ENCODED_SIZE as u32);
        false
    }

    pub fn resume<S: DoDecode>(&mut self, out: &mut S, db: &mut DecodeBuffer<'_>) -> bool {
        if self.resume_filling_buffer(db, S::ENCODED_SIZE as u32) {
            let mut buffer_db = DecodeBuffer::new(&self.buffer[..S::ENCODED_SIZE]);
            do_decode(out, &mut buffer_db);
            return true;
        }
        debug_assert!(
            (self.offset as usize) < S::ENCODED_SIZE,
            "offset_ {} < EncodedSize() {}",
            self.offset,
            S::ENCODED_SIZE
        );
        false
    }

    /// As `start`, where `remaining_payload` bounds the bytes that belong to the structure (the buffer may run
    /// on into padding) and is reduced by what is consumed. Returns DecodeError when the payload ends before the
    /// structure does.
    pub fn start_with_remaining_payload<S: DoDecode>(
        &mut self,
        out: &mut S,
        db: &mut DecodeBuffer<'_>,
        remaining_payload: &mut u32,
    ) -> DecodeStatus {
        const { assert!(S::ENCODED_SIZE <= BUFFER_SIZE, "buffer_ is too small") };
        if db.min_length_remaining(*remaining_payload as usize) >= S::ENCODED_SIZE {
            do_decode(out, db);
            *remaining_payload -= S::ENCODED_SIZE as u32;
            return DecodeStatus::DecodeDone;
        }
        self.incomplete_start_with_remaining_payload(db, remaining_payload, S::ENCODED_SIZE as u32)
    }

    pub fn resume_with_remaining_payload<S: DoDecode>(
        &mut self,
        out: &mut S,
        db: &mut DecodeBuffer<'_>,
        remaining_payload: &mut u32,
    ) -> bool {
        if self.resume_filling_buffer_with_remaining_payload(
            db,
            remaining_payload,
            S::ENCODED_SIZE as u32,
        ) {
            let mut buffer_db = DecodeBuffer::new(&self.buffer[..S::ENCODED_SIZE]);
            do_decode(out, &mut buffer_db);
            return true;
        }
        debug_assert!(
            (self.offset as usize) < S::ENCODED_SIZE,
            "offset_ {} < EncodedSize() {}",
            self.offset,
            S::ENCODED_SIZE
        );
        false
    }

    pub fn offset(&self) -> u32 {
        self.offset
    }

    fn incomplete_start(&mut self, db: &mut DecodeBuffer<'_>, target_size: u32) -> u32 {
        let num_to_copy = db.min_length_remaining(target_size as usize);
        self.buffer[..num_to_copy].copy_from_slice(&db.cursor()[..num_to_copy]);
        self.offset = num_to_copy as u32;
        db.advance_cursor(num_to_copy);
        num_to_copy as u32
    }

    fn incomplete_start_with_remaining_payload(
        &mut self,
        db: &mut DecodeBuffer<'_>,
        remaining_payload: &mut u32,
        target_size: u32,
    ) -> DecodeStatus {
        *remaining_payload -= self.incomplete_start(db, target_size.min(*remaining_payload));
        if *remaining_payload > 0 && db.empty() {
            return DecodeStatus::DecodeInProgress;
        }
        DecodeStatus::DecodeError
    }

    /// Copies into the buffer what `db` holds of the structure's remaining bytes; true when it is complete. The
    /// release arm of a filled buffer copies nothing, as quiche's QUICHE_BUG arm does.
    fn resume_filling_buffer(&mut self, db: &mut DecodeBuffer<'_>, target_size: u32) -> bool {
        debug_assert!(
            target_size >= self.offset,
            "Already filled buffer_! target_size={target_size} offset_={}",
            self.offset
        );
        if target_size < self.offset {
            return false;
        }
        let needed = target_size - self.offset;
        let num_to_copy = db.min_length_remaining(needed as usize);
        let at = self.offset as usize;
        self.buffer[at..at + num_to_copy].copy_from_slice(&db.cursor()[..num_to_copy]);
        db.advance_cursor(num_to_copy);
        self.offset += num_to_copy as u32;
        needed as usize == num_to_copy
    }

    fn resume_filling_buffer_with_remaining_payload(
        &mut self,
        db: &mut DecodeBuffer<'_>,
        remaining_payload: &mut u32,
        target_size: u32,
    ) -> bool {
        debug_assert!(
            target_size >= self.offset,
            "Already filled buffer_! target_size={target_size} offset_={}",
            self.offset
        );
        if target_size < self.offset {
            return false;
        }
        let needed = target_size - self.offset;
        let num_to_copy = db.min_length_remaining(needed.min(*remaining_payload) as usize);
        let at = self.offset as usize;
        self.buffer[at..at + num_to_copy].copy_from_slice(&db.cursor()[..num_to_copy]);
        db.advance_cursor(num_to_copy);
        self.offset += num_to_copy as u32;
        *remaining_payload -= num_to_copy as u32;
        needed as usize == num_to_copy
    }
}
