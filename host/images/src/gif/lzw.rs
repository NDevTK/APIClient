//! GIF89a Appendix F "Variable-Length-Code LZW Compression".

/// The most codes there are, of twelve bits.
const CODES: usize = 4096;
const WIDEST: u32 = 12;

pub struct Lzw {
    /// How many letters there are, the number of the code that clears the table. The one behind it ends the data.
    letters: usize,
    /// How many bits a letter has.
    bits: u32,
    /// Those of the next code, the bits read of it, and how many they are.
    width: u32,
    read: u32,
    count: u32,
    /// Of each code behind those two, the code of all but its last letter, and that letter.
    before: Vec<u16>,
    last: Vec<u8>,
    /// The number that the next string gets, and the code of what it begins with.
    next: usize,
    previous: Option<u16>,
    is_ended: bool,
    /// The letters that were read and not taken.
    pub made: Vec<u8>,
}

impl Lzw {
    pub fn new(bits: u8) -> Lzw {
        // Of two colours the letters have two bits too, and a file may say less.
        let bits = u32::from(bits);
        let letters = 1 << bits;
        Lzw {
            letters,
            bits,
            width: bits + 1,
            read: 0,
            count: 0,
            before: vec![0; CODES],
            last: vec![0; CODES],
            next: letters + 2,
            previous: None,
            is_ended: false,
            made: Vec::new(),
        }
    }

    /// Reads the codes of these bytes, and says what is wrong with the first that is none.
    pub fn read(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
        for byte in bytes {
            if self.is_ended {
                break;
            }
            self.read |= u32::from(*byte) << self.count;
            self.count += 8;
            while self.count >= self.width && !self.is_ended {
                let code = self.read & ((1 << self.width) - 1);
                self.read >>= self.width;
                self.count -= self.width;
                self.code(code as usize)?;
            }
        }
        Ok(())
    }

    fn code(&mut self, code: usize) -> Result<(), &'static str> {
        if code == self.letters {
            (self.width, self.next, self.previous) = (self.bits + 1, self.letters + 2, None);
            return Ok(());
        }
        if code == self.letters + 1 {
            self.is_ended = true;
            return Ok(());
        }
        let is_known = code < self.letters || code < self.next && self.previous.is_some();
        // The string that this code makes: what was before, and its own first letter again.
        let is_next = code == self.next && self.next < CODES;
        let Some(previous) = self.previous else {
            if !is_known {
                return Err("a code before its string");
            }
            self.made.push(code as u8);
            self.previous = Some(code as u16);
            self.widen();
            return Ok(());
        };
        if !is_known && !is_next {
            return Err("a code before its string");
        }
        let from = self.made.len();
        let mut at = if is_known { code } else { previous.into() };
        while at > self.letters {
            self.made.push(self.last[at]);
            at = self.before[at].into();
        }
        let first = at as u8;
        self.made.push(first);
        self.made[from..].reverse();
        if is_next {
            self.made.push(first);
        }
        // A full table stands until it is cleared.
        if self.next < CODES {
            (self.before[self.next], self.last[self.next]) = (previous, first);
            self.next += 1;
            self.widen();
        }
        self.previous = Some(code as u16);
        Ok(())
    }

    /// Gives the codes one bit more where the next number has it.
    fn widen(&mut self) {
        if self.next == 1 << self.width && self.width < WIDEST {
            self.width += 1;
        }
    }
}
