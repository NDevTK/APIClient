//! Numbers that follow from a size alone and that more than one node asks for.

use crate::fft::Fft;
use crate::shaper::Kernels;

#[derive(Default)]
pub struct Tools {
    pub kernels: Kernels,
    /// By the logarithm of their size.
    ffts: Vec<Option<Fft>>,
}

impl Tools {
    pub fn fft(&mut self, size: usize) -> &Fft {
        let place = size.ilog2() as usize;
        if self.ffts.len() <= place {
            self.ffts.resize_with(place + 1, || None);
        }
        self.ffts[place].get_or_insert_with(|| Fft::new(size))
    }
}
