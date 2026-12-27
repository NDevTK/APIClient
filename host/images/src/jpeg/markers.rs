//! ITU-T T.81 §B.2 "General sequential and progressive syntax": what stands between the coded data, as libjpeg-turbo's jdmarker.c reads
//! it, with the tables it keeps for the scans.

use std::sync::Arc;

/// Why a decode goes no further.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// The bytes ended first, where libjpeg suspends.
    Ended,
    /// They are no JPEG that libjpeg decodes.
    Failed(&'static str),
}

pub type Read<T> = Result<T, Stop>;

/// Table K.? of the zigzag order, §A.3.6: where in a block the coefficient of each place in it is. A place past the last is the last.
pub const NATURAL: [u8; 80] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63,
    63, 63, 63, 63, 63, 63,
];

const SOF0: u8 = 0xc0;
const DHT: u8 = 0xc4;
const DAC: u8 = 0xcc;
const RST0: u8 = 0xd0;
const RST7: u8 = 0xd7;
const SOI: u8 = 0xd8;
const EOI: u8 = 0xd9;
const SOS: u8 = 0xda;
const DQT: u8 = 0xdb;
const DNL: u8 = 0xdc;
const DRI: u8 = 0xdd;
const APP0: u8 = 0xe0;
const APP15: u8 = 0xef;
const COM: u8 = 0xfe;
const TEM: u8 = 0x01;

/// A Huffman table as a DHT states it: how many codes of each length, and what they stand for.
#[derive(Clone, Debug)]
pub struct Codes {
    pub counts: [u8; 17],
    pub symbols: [u8; 256],
}

#[derive(Clone, Debug)]
pub struct Component {
    pub id: u8,
    /// Its sampling factors.
    pub h: usize,
    pub v: usize,
    pub quant: u8,
}

/// What an SOFn states.
#[derive(Clone, Debug)]
pub struct Frame {
    pub progressive: bool,
    pub lossless: bool,
    /// Coded arithmetically, which Chromium's libjpeg-turbo is built without.
    pub arithmetic: bool,
    pub precision: u8,
    pub width: u16,
    pub height: u16,
    pub components: Vec<Component>,
}

/// What an SOS states of one of its components: its place in the frame and its tables.
#[derive(Clone, Copy, Debug)]
pub struct Coded {
    pub component: usize,
    pub dc: u8,
    pub ac: u8,
}

/// What an SOS states.
#[derive(Clone, Debug, Default)]
pub struct Scan {
    pub coded: Vec<Coded>,
    pub first: u8,
    pub last: u8,
    pub high: u8,
    pub low: u8,
}

/// What a marker was.
pub enum Reached {
    Marker,
    Scan(Scan),
    End,
}

/// The datastream, and what the markers read so far left standing.
pub struct Markers {
    bytes: Arc<[u8]>,
    pub at: usize,
    /// A marker that was met and not taken, 0 for none.
    pub unread: u8,
    /// Bytes passed over since the last marker.
    pub discarded: usize,
    restart: u8,
    started: bool,
    /// The band's first coefficient that the last SOS states, which stands though the bytes end behind it.
    pub first: u8,
    pub frame: Option<Frame>,
    pub jfif: bool,
    /// The transform an Adobe APP14 states.
    pub adobe: Option<u8>,
    /// The MCUs between restarts, 0 for no restarts.
    pub interval: u16,
    pub quants: [Option<[u16; 64]>; 4],
    pub dc: [Option<Codes>; 4],
    pub ac: [Option<Codes>; 4],
    /// Each APP1 and APP2 with its data, in order.
    pub kept: Vec<(u8, std::ops::Range<usize>)>,
    /// How often libjpeg has warned of corrupt data.
    pub corrupt: u32,
}

impl Markers {
    pub fn new(bytes: Arc<[u8]>) -> Markers {
        Markers {
            bytes,
            at: 0,
            unread: 0,
            discarded: 0,
            restart: 0,
            started: false,
            first: 0,
            frame: None,
            jfif: false,
            adobe: None,
            interval: 0,
            quants: [None; 4],
            dc: [const { None }; 4],
            ac: [const { None }; 4],
            kept: Vec::new(),
            corrupt: 0,
        }
    }

    pub fn rest(&self) -> &[u8] {
        &self.bytes[self.at..]
    }

    pub fn slice(&self, at: std::ops::Range<usize>) -> &[u8] {
        &self.bytes[at]
    }

    pub fn u8(&mut self) -> Read<u8> {
        let b = *self.bytes.get(self.at).ok_or(Stop::Ended)?;
        self.at += 1;
        Ok(b)
    }

    fn u16(&mut self) -> Read<u16> {
        Ok(u16::from_be_bytes([self.u8()?, self.u8()?]))
    }

    /// A segment's length without its own two bytes. One of less than them is as none.
    fn length(&mut self) -> Read<usize> {
        Ok(usize::from(self.u16()?).saturating_sub(2))
    }

    fn skip(&mut self, n: usize) {
        self.at = self.bytes.len().min(self.at + n);
    }

    /// The code of the next marker, whatever stands before it.
    fn next(&mut self) -> Read<u8> {
        let code = loop {
            while self.u8()? != 0xff {
                self.discarded += 1;
            }
            let code = loop {
                match self.u8()? {
                    0xff => (),
                    code => break code,
                }
            };
            if code != 0 {
                break code;
            }
            self.discarded += 2;
        };
        if self.discarded != 0 {
            self.corrupt += 1;
            self.discarded = 0;
        }
        self.unread = code;
        Ok(code)
    }

    /// read_markers, of the next marker alone.
    pub fn read(&mut self) -> Read<Reached> {
        if self.unread == 0 {
            if self.started {
                self.next()?;
            } else if [self.u8()?, self.u8()?] == [0xff, SOI] {
                self.unread = SOI;
            } else {
                return Err(Stop::Failed("no SOI"));
            }
        }
        match self.unread {
            SOI if self.started => return Err(Stop::Failed("two SOIs")),
            SOI => self.started = true,
            0xc0..=0xc3 | 0xc9..=0xcb => self.frame()?,
            0xc5..=0xc8 | 0xcd..=0xcf => return Err(Stop::Failed("a frame of another kind")),
            SOS => {
                let scan = self.scan()?;
                self.unread = 0;
                return Ok(Reached::Scan(scan));
            }
            EOI => {
                self.unread = 0;
                return Ok(Reached::End);
            }
            DHT => self.huffman()?,
            DQT => self.quantization()?,
            DRI => {
                if self.u16()? != 4 {
                    return Err(Stop::Failed("a DRI of another length"));
                }
                self.interval = self.u16()?;
            }
            APP0..=APP15 => self.application()?,
            COM | DNL | DAC => {
                let n = self.length()?;
                self.skip(n);
            }
            RST0..=RST7 | TEM => (),
            _ => return Err(Stop::Failed("a marker of no kind known")),
        }
        self.unread = 0;
        Ok(Reached::Marker)
    }

    fn frame(&mut self) -> Read<()> {
        let kind = self.unread - SOF0;
        if self.frame.is_some() {
            return Err(Stop::Failed("two frames"));
        }
        let length = usize::from(self.u16()?);
        let (precision, height, width) = (self.u8()?, self.u16()?, self.u16()?);
        let count = usize::from(self.u8()?);
        if height == 0 || width == 0 || count == 0 {
            return Err(Stop::Failed("an empty image"));
        }
        if length != 8 + 3 * count {
            return Err(Stop::Failed("a frame's header of another length"));
        }
        let mut components = Vec::with_capacity(count);
        for _ in 0..count {
            let (id, factors, quant) = (self.u8()?, self.u8()?, self.u8()?);
            components.push(Component {
                id,
                h: usize::from(factors >> 4),
                v: usize::from(factors & 15),
                quant,
            });
        }
        self.frame = Some(Frame {
            progressive: kind & 3 == 2,
            lossless: kind & 3 == 3,
            arithmetic: kind >= 8,
            precision,
            width,
            height,
            components,
        });
        Ok(())
    }

    fn scan(&mut self) -> Read<Scan> {
        const LENGTH: Stop = Stop::Failed("a scan's header of another length");
        const COMPONENT: Stop = Stop::Failed("a scan of no component of the frame");
        if self.frame.is_none() {
            return Err(Stop::Failed("a scan before the frame"));
        }
        let length = usize::from(self.u16()?);
        let count = usize::from(self.u8()?);
        if length != 6 + 2 * count || !(1..=4).contains(&count) {
            return Err(LENGTH);
        }
        let mut scan = Scan::default();
        for _ in 0..count {
            let (id, tables) = (self.u8()?, self.u8()?);
            let of = &self.frame.as_ref().expect("a frame").components;
            // As libjpeg looks: a component is passed over where the scan has one at that place already.
            let component = (0..of.len().min(4))
                .find(|&i| of[i].id == id && i >= scan.coded.len())
                .ok_or(COMPONENT)?;
            if scan.coded.iter().any(|c| c.component == component) {
                return Err(COMPONENT);
            }
            scan.coded.push(Coded {
                component,
                dc: tables >> 4,
                ac: tables & 15,
            });
        }
        self.first = self.u8()?;
        (scan.first, scan.last) = (self.first, self.u8()?);
        let bits = self.u8()?;
        (scan.high, scan.low) = (bits >> 4, bits & 15);
        self.restart = 0;
        Ok(scan)
    }

    fn huffman(&mut self) -> Read<()> {
        const BAD: Stop = Stop::Failed("a Huffman table of no codes");
        let mut left = i32::from(self.u16()?) - 2;
        while left > 16 {
            let index = usize::from(self.u8()?);
            let mut codes = Codes {
                counts: [0; 17],
                symbols: [0; 256],
            };
            for n in &mut codes.counts[1..] {
                *n = self.u8()?;
            }
            left -= 17;
            let count = codes.counts.iter().map(|n| usize::from(*n)).sum::<usize>();
            if count > 256 || count as i32 > left {
                return Err(BAD);
            }
            for symbol in &mut codes.symbols[..count] {
                *symbol = self.u8()?;
            }
            left -= count as i32;
            let tables = if index & 0x10 != 0 {
                &mut self.ac
            } else {
                &mut self.dc
            };
            let at = if index & 0x10 != 0 {
                index - 0x10
            } else {
                index
            };
            *tables.get_mut(at).ok_or(BAD)? = Some(codes);
        }
        if left == 0 { Ok(()) } else { Err(BAD) }
    }

    fn quantization(&mut self) -> Read<()> {
        const BAD: Stop = Stop::Failed("a quantization table of another length");
        let mut left = i32::from(self.u16()?) - 2;
        while left > 0 {
            let of = self.u8()?;
            let wide = of >> 4 != 0;
            let at = usize::from(of & 15);
            if at >= 4 {
                return Err(BAD);
            }
            /* libjpeg writes into the table that stands, so one cut short leaves both. */
            self.quants[at].get_or_insert([0; 64]);
            for place in NATURAL[..64].iter() {
                let q = if wide { self.u16()? } else { self.u8()?.into() };
                self.quants[at].as_mut().expect("a table")[usize::from(*place)] = q;
            }
            left -= if wide { 129 } else { 65 };
        }
        if left == 0 { Ok(()) } else { Err(BAD) }
    }

    /// An APPn. APP1 and APP2 are kept for what they say of the image.
    fn application(&mut self) -> Read<()> {
        let marker = self.unread;
        let n = self.length()?;
        let kept = matches!(marker - APP0, 1 | 2 | 11);
        let read = match marker - APP0 {
            0 | 14 => n.min(14),
            _ if kept => n,
            _ => 0,
        };
        let data = self.at..self.at + read;
        if data.end > self.bytes.len() {
            self.at = self.bytes.len();
            return Err(Stop::Ended);
        }
        if kept {
            self.kept.push((marker - APP0, data.clone()));
        }
        let of = &self.bytes[data];
        if marker == APP0 {
            self.jfif |= of.len() == 14 && of.starts_with(b"JFIF\0");
        } else if marker == APP0 + 14 && of.len() >= 12 && of.starts_with(b"Adobe") {
            self.adobe = Some(of[11]);
        }
        self.skip(n);
        Ok(())
    }

    /// read_restart_marker with jpeg_resync_to_restart: the restart the coded data stands before. One that is not there is told apart
    /// from one that comes too early or late, and `unread` stays where the data up to it is lost.
    pub fn restart(&mut self) -> Read<()> {
        if self.unread == 0 {
            self.next()?;
        }
        let desired = self.restart;
        if self.unread == RST0 + desired {
            self.unread = 0;
        } else {
            self.corrupt += 1;
            loop {
                let ahead = (self.unread.wrapping_sub(RST0).wrapping_sub(desired)) & 7;
                match self.unread {
                    ..SOF0 => (),
                    RST0..=RST7 if matches!(ahead, 1 | 2) => break,
                    RST0..=RST7 if matches!(ahead, 6 | 7) => (),
                    RST0..=RST7 => {
                        self.unread = 0;
                        break;
                    }
                    _ => break,
                }
                self.next()?;
            }
        }
        self.restart = (desired + 1) & 7;
        Ok(())
    }
}
