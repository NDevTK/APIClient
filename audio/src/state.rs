//! What a sound that rests keeps, as bytes: each kind of node names its numbers once, for the way out and the way back.

pub enum State<'a> {
    Out(&'a mut Vec<u8>),
    In(&'a [u8]),
}

impl State<'_> {
    fn part<const N: usize>(&mut self, own: [u8; N]) -> [u8; N] {
        match self {
            State::Out(to) => {
                to.extend(own);
                own
            }
            State::In(from) => {
                let (first, rest) = from.split_first_chunk().expect("it was kept by the same");
                *from = rest;
                *first
            }
        }
    }

    pub fn double(&mut self, v: &mut f64) {
        *v = f64::from_le_bytes(self.part(v.to_le_bytes()));
    }

    pub fn float(&mut self, v: &mut f32) {
        *v = f32::from_le_bytes(self.part(v.to_le_bytes()));
    }

    pub fn count(&mut self, v: &mut u64) {
        *v = u64::from_le_bytes(self.part(v.to_le_bytes()));
    }

    pub fn size(&mut self, v: &mut usize) {
        let mut count = *v as u64;
        self.count(&mut count);
        *v = count as usize;
    }

    pub fn flag(&mut self, v: &mut bool) {
        [*v] = self.part([u8::from(*v)]).map(|v| v != 0);
    }

    pub fn floats(&mut self, all: &mut Vec<f32>) {
        let mut count = all.len();
        self.size(&mut count);
        match self {
            State::Out(to) => to.extend(all.iter().flat_map(|v| v.to_le_bytes())),
            State::In(from) => {
                let (own, rest) = from.split_at(4 * count);
                *from = rest;
                *all = own
                    .as_chunks()
                    .0
                    .iter()
                    .map(|v| f32::from_le_bytes(*v))
                    .collect();
            }
        }
    }

    /// All bytes that are left.
    pub fn rest(&mut self, all: &mut Vec<u8>) {
        match self {
            State::Out(to) => to.extend(all.iter()),
            State::In(from) => *all = std::mem::take(from).to_vec(),
        }
    }

    /// Things of one kind, as many as there are, with what makes an empty one.
    pub fn all<T>(
        &mut self,
        all: &mut Vec<T>,
        new: impl FnMut() -> T,
        mut each: impl FnMut(&mut T, &mut Self),
    ) {
        let mut count = all.len();
        self.size(&mut count);
        all.resize_with(count, new);
        all.iter_mut().for_each(|own| each(own, self));
    }
}
