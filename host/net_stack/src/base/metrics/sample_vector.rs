//! base/metrics/sample_vector.h at 159.0.8154.112: how many samples fell in each bucket of a BucketRanges. The
//! single-sample form, persistent storage, iteration and the sum are not ported: ResolveContext adds samples and
//! reads counts.

use std::rc::Rc;

use super::bucket_ranges::{BucketRanges, Sample32};

/// SampleVector.
#[derive(Clone, Debug)]
pub struct SampleVector {
    bucket_ranges: Rc<BucketRanges>,
    counts: Vec<i32>,
    total_count: i32,
}

impl SampleVector {
    pub fn new(bucket_ranges: Rc<BucketRanges>) -> Self {
        Self {
            counts: vec![0; bucket_ranges.bucket_count()],
            bucket_ranges,
            total_count: 0,
        }
    }

    /// Accumulate: `count` samples of `value`. A count that would overflow wraps, as an atomic increment's does.
    pub fn accumulate(&mut self, value: Sample32, count: i32) {
        let bucket_index = self.get_bucket_index(value);
        self.counts[bucket_index] = self.counts[bucket_index].wrapping_add(count);
        self.total_count = self.total_count.wrapping_add(count);
    }

    pub fn total_count(&self) -> i32 {
        self.total_count
    }

    pub fn get_count_at_index(&self, bucket_index: usize) -> i32 {
        self.counts[bucket_index]
    }

    /// GetBucketIndex: the bucket `value` falls in.
    fn get_bucket_index(&self, value: Sample32) -> usize {
        let ranges = &self.bucket_ranges;
        let bucket_count = ranges.bucket_count();
        assert!(
            ranges.range(0) <= value && value < ranges.range(bucket_count),
            "a sample of {value} is outside the buckets"
        );
        let (mut under, mut over) = (0, bucket_count);
        while over - under > 1 {
            let mid = under + (over - under) / 2;
            if ranges.range(mid) <= value {
                under = mid;
            } else {
                over = mid;
            }
        }
        under
    }
}

#[cfg(test)]
mod tests {
    //! base/metrics/sample_vector_unittest.cc's Accumulate and BucketIndexDeath, over exponential buckets. Its other
    //! cases are the parts not ported.
    use super::*;

    /// Buckets 0, 1, 2, 4, 8, 16, 32 and 64.
    fn samples() -> SampleVector {
        SampleVector::new(Rc::new(BucketRanges::exponential(1, 64, 8)))
    }

    #[test]
    fn accumulate() {
        let mut samples = samples();
        samples.accumulate(1, 200);
        samples.accumulate(2, -300);
        assert_eq!(samples.get_count_at_index(1), 200);
        assert_eq!(samples.total_count(), -100);
        samples.accumulate(5, 200);
        assert_eq!(samples.total_count(), 100);
        assert_eq!(samples.get_count_at_index(3), 200);
    }

    #[test]
    fn bucket_index() {
        let samples = samples();
        for (value, bucket) in [
            (0, 0),
            (1, 1),
            (3, 2),
            (4, 3),
            (63, 6),
            (64, 7),
            (i32::MAX - 1, 7),
        ] {
            assert_eq!(samples.get_bucket_index(value), bucket, "of {value}");
        }
    }

    #[test]
    #[should_panic(expected = "a sample of -1 is outside the buckets")]
    fn bucket_index_death() {
        samples().accumulate(-1, 100);
    }
}
