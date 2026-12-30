//! Vorbis I §8 Residue setup and decode: the lines of a block before its floor makes them as loud as they are.

use super::book::Book;
use crate::low::Low;

/// How often it goes through a block, each time more exact.
const PASSES: usize = 8;

pub struct Residue {
    /// How the vectors lie in what is read: 0, 1 or 2.
    kind: u32,
    begin: usize,
    end: usize,
    size: usize,
    classes: usize,
    class_book: usize,
    /// Of each class the book of each pass.
    books: Vec<[Option<u8>; PASSES]>,
}

impl Residue {
    /// §8.6.1 header decode
    pub fn read(bits: &mut Low<'_>, books: &[Book]) -> Option<Residue> {
        let kind = bits.take(16).filter(|kind| *kind <= 2)?;
        let [begin, end] = [bits.take(24)? as usize, bits.take(24)? as usize];
        let size = bits.take(24)? as usize + 1;
        let classes = bits.take(6)? as usize + 1;
        let class_book = bits.take(8)? as usize;
        let own = books.get(class_book)?;
        let mut left = own.entries;
        for _ in 0..own.dimensions {
            // One class alone needs one entry, however many it says.
            left /= classes;
            if left == 0 {
                return None;
            }
            if classes == 1 {
                break;
            }
        }
        let mut cascade = Vec::with_capacity(classes);
        for _ in 0..classes {
            let low = bits.take(3)?;
            let high = if bits.flag()? { bits.take(5)? } else { 0 };
            cascade.push(high << 3 | low);
        }
        let mut all = vec![[None; PASSES]; classes];
        for (own, cascade) in all.iter_mut().zip(cascade) {
            for (pass, own) in own.iter_mut().enumerate() {
                if cascade >> pass & 1 == 1 {
                    let book = bits.take(8)?;
                    let there = books.get(book as usize)?;
                    // "the partition size must be an even multiple of the codebook dimension"
                    if !there.has_values() || !size.is_multiple_of(there.dimensions) {
                        return None;
                    }
                    *own = Some(book as u8);
                }
            }
        }
        Some(Residue {
            kind,
            begin,
            end,
            size,
            classes,
            class_book,
            books: all,
        })
    }

    /// The lines of these channels, `count` of each, of which one that is `None` is silent. It ends where the packet does.
    pub fn decode(&self, bits: &mut Low<'_>, books: &[Book], to: &mut [Option<Vec<f32>>]) {
        let Some(count) = to.iter().flatten().map(Vec::len).next() else {
            return;
        };
        if self.kind < 2 {
            // It has what came before the packet ended.
            _ = self.reads(bits, books, count, to);
            return;
        }
        // §8.6.5: the channels lie in one vector, a line of each after the other, the silent ones too.
        let channels = to.len();
        let mut all = [Some(vec![0.0; count * channels])];
        _ = self.reads(bits, books, count * channels, &mut all);
        let [Some(all)] = all else {
            unreachable!("it was just made");
        };
        for (channel, to) in to.iter_mut().enumerate() {
            if let Some(to) = to {
                let own = all[channel..].iter().step_by(channels);
                to.iter_mut().zip(own).for_each(|(to, own)| *to = *own);
            }
        }
    }

    /// §8.6.2 packet decode
    fn reads(
        &self,
        bits: &mut Low<'_>,
        books: &[Book],
        count: usize,
        to: &mut [Option<Vec<f32>>],
    ) -> Option<()> {
        let (begin, end) = (self.begin.min(count), self.end.min(count));
        let partitions = end.saturating_sub(begin) / self.size;
        let class_book = &books[self.class_book];
        let at_once = class_book.dimensions;
        let mut classes = vec![0u8; partitions * to.len()];
        for pass in 0..PASSES {
            for from in (0..partitions).step_by(at_once) {
                let own = from..(from + at_once).min(partitions);
                if pass == 0 {
                    for (channel, _) in to.iter().enumerate().filter(|(_, of)| of.is_some()) {
                        let mut entry = class_book.entry(bits)?;
                        for at in (from..from + at_once).rev() {
                            if at < partitions {
                                classes[channel * partitions + at] = (entry % self.classes) as u8;
                            }
                            entry /= self.classes;
                        }
                    }
                }
                for at in own {
                    for (channel, to) in to.iter_mut().enumerate() {
                        let Some(to) = to else { continue };
                        let class = classes[channel * partitions + at];
                        if let Some(book) = self.books[usize::from(class)][pass] {
                            let from = begin + at * self.size;
                            let to = &mut to[from..from + self.size];
                            self.partition(bits, &books[usize::from(book)], to)?;
                        }
                    }
                }
            }
        }
        Some(())
    }

    fn partition(&self, bits: &mut Low<'_>, book: &Book, to: &mut [f32]) -> Option<()> {
        if self.kind == 0 {
            // §8.6.3 format 0 specifics
            let step = to.len() / book.dimensions;
            for from in 0..step {
                book.vector(bits, |at, of| to[from + at * step] += of)?;
            }
        } else {
            // §8.6.4 format 1 specifics
            for own in to.chunks_exact_mut(book.dimensions) {
                book.vector(bits, |at, of| own[at] += of)?;
            }
        }
        Some(())
    }
}
