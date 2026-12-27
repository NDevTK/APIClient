//! Chromium net/filter/gzip_header.cc at 159.0.8154.112: a gzip member's header (RFC 1952 §2.3), read across any
//! number of pieces and skipped, so the deflate data after it can be inflated raw. The header's CRC, its
//! modification time, flags other than its optional fields', and reserved bits are not checked.

/// FLG's bits for the optional fields.
const FLAG_FHCRC: u8 = 0x02;
const FLAG_FEXTRA: u8 = 0x04;
const FLAG_FNAME: u8 = 0x08;
const FLAG_FCOMMENT: u8 = 0x10;

/// GZipHeader::Status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    IncompleteHeader,
    CompleteHeader,
    InvalidHeader,
}

/// GZipHeader::State, in the header's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum State {
    HeaderId1,
    HeaderId2,
    HeaderCm,
    HeaderFlg,
    HeaderMtimeByte0,
    HeaderMtimeByte1,
    HeaderMtimeByte2,
    HeaderMtimeByte3,
    HeaderXfl,
    HeaderOs,
    XlenByte0,
    XlenByte1,
    Fextra,
    Fname,
    Fcomment,
    FhcrcByte0,
    FhcrcByte1,
    Done,
}

impl State {
    /// state_++.
    fn next(self) -> Self {
        use State::*;
        match self {
            HeaderId1 => HeaderId2,
            HeaderId2 => HeaderCm,
            HeaderCm => HeaderFlg,
            HeaderFlg => HeaderMtimeByte0,
            HeaderMtimeByte0 => HeaderMtimeByte1,
            HeaderMtimeByte1 => HeaderMtimeByte2,
            HeaderMtimeByte2 => HeaderMtimeByte3,
            HeaderMtimeByte3 => HeaderXfl,
            HeaderXfl => HeaderOs,
            HeaderOs => XlenByte0,
            XlenByte0 => XlenByte1,
            XlenByte1 => Fextra,
            Fextra => Fname,
            Fname => Fcomment,
            Fcomment => FhcrcByte0,
            FhcrcByte0 => FhcrcByte1,
            FhcrcByte1 | Done => Done,
        }
    }
}

/// GZipHeader.
pub struct GZipHeader {
    state: State,
    /// FLG's optional-field bits not yet read past.
    flags: u8,
    /// The extra field's bytes still to skip.
    extra_length: u16,
}

impl Default for GZipHeader {
    fn default() -> Self {
        Self::new()
    }
}

impl GZipHeader {
    pub fn new() -> Self {
        Self {
            state: State::HeaderId1,
            flags: 0,
            extra_length: 0,
        }
    }

    /// Reset: ready for a new header.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// ReadMore: reads the next bytes of the header from `inbuf`. CompleteHeader sets `header_end` to the index
    /// of `inbuf`'s first byte after the header; IncompleteHeader means every byte was header and more is
    /// needed.
    pub fn read_more(&mut self, inbuf: &[u8], header_end: &mut usize) -> Status {
        let mut pos = 0;
        while pos < inbuf.len() {
            match self.state {
                State::HeaderId1 | State::HeaderId2 => {
                    let magic = if self.state == State::HeaderId1 {
                        0x1f
                    } else {
                        0x8b
                    };
                    if inbuf[pos] != magic {
                        return Status::InvalidHeader;
                    }
                    pos += 1;
                    self.state = self.state.next();
                }
                State::HeaderCm => {
                    if u32::from(inbuf[pos]) != apiclient_compression::zlib::Z_DEFLATED {
                        return Status::InvalidHeader;
                    }
                    pos += 1;
                    self.state = self.state.next();
                }
                State::HeaderFlg => {
                    self.flags =
                        inbuf[pos] & (FLAG_FHCRC | FLAG_FEXTRA | FLAG_FNAME | FLAG_FCOMMENT);
                    pos += 1;
                    self.state = self.state.next();
                }
                State::HeaderMtimeByte0
                | State::HeaderMtimeByte1
                | State::HeaderMtimeByte2
                | State::HeaderMtimeByte3
                | State::HeaderXfl
                | State::HeaderOs => {
                    pos += 1;
                    self.state = self.state.next();
                }
                State::XlenByte0 => {
                    if self.flags & FLAG_FEXTRA == 0 {
                        self.state = State::Fname;
                        continue;
                    }
                    // A two-byte little-endian length, then a field of that length.
                    self.extra_length = u16::from(inbuf[pos]);
                    pos += 1;
                    self.state = self.state.next();
                }
                State::XlenByte1 | State::Fextra => {
                    if self.state == State::XlenByte1 {
                        self.extra_length += u16::from(inbuf[pos]) << 8;
                        pos += 1;
                        self.state = State::Fextra;
                    }
                    // A zero-length field is done here too, before the loop can end.
                    let num_extra_bytes = usize::from(self.extra_length).min(inbuf.len() - pos);
                    pos += num_extra_bytes;
                    self.extra_length -= num_extra_bytes as u16;
                    if self.extra_length == 0 {
                        self.state = State::Fname;
                        self.flags &= !FLAG_FEXTRA;
                    }
                }
                State::Fname | State::Fcomment => {
                    let (flag, after) = if self.state == State::Fname {
                        (FLAG_FNAME, State::Fcomment)
                    } else {
                        (FLAG_FCOMMENT, State::FhcrcByte0)
                    };
                    if self.flags & flag == 0 {
                        self.state = after;
                        continue;
                    }
                    // A NUL-terminated field; without its NUL, everything so far is part of it.
                    match inbuf[pos..].iter().position(|&b| b == 0) {
                        Some(nul) => {
                            pos += nul + 1;
                            self.flags &= !flag;
                            self.state = after;
                        }
                        None => pos = inbuf.len(),
                    }
                }
                State::FhcrcByte0 => {
                    if self.flags & FLAG_FHCRC == 0 {
                        self.state = State::Done;
                        continue;
                    }
                    pos += 1;
                    self.state = self.state.next();
                }
                State::FhcrcByte1 => {
                    pos += 1;
                    self.flags &= !FLAG_FHCRC;
                    self.state = self.state.next();
                }
                State::Done => {
                    *header_end = pos;
                    return Status::CompleteHeader;
                }
            }
        }
        if self.state > State::HeaderOs && self.flags == 0 {
            *header_end = pos;
            Status::CompleteHeader
        } else {
            Status::IncompleteHeader
        }
    }

    /// HasGZipHeader: whether `inbuf` starts with a complete gzip header.
    pub fn has_gzip_header(inbuf: &[u8]) -> bool {
        let mut ignored_header_end = 0;
        GZipHeader::new().read_more(inbuf, &mut ignored_header_end) == Status::CompleteHeader
    }
}
