//! base/metrics/bucket_ranges.h at 159.0.8154.112, and histogram.cc's Histogram::InitializeBucketRanges: the
//! boundaries of a histogram's buckets. The checksum, which guards ranges in shared memory, is not ported.

/// HistogramBase::Sample32.
pub type Sample32 = i32;

/// BucketRanges: bucket `i` holds the samples from `range(i)` up to `range(i + 1)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BucketRanges {
    ranges: Vec<Sample32>,
}

impl BucketRanges {
    /// Histogram::InitializeBucketRanges over `bucket_count` buckets: an underflow bucket below `minimum`, buckets
    /// growing exponentially, and an overflow bucket from `maximum`.
    pub fn exponential(minimum: Sample32, maximum: Sample32, bucket_count: usize) -> Self {
        assert!(
            0 < minimum && minimum < maximum && bucket_count >= 3,
            "{bucket_count} buckets from {minimum} to {maximum}"
        );
        let log_max = f64::from(maximum).ln();
        let mut current = minimum;
        let mut ranges = Vec::with_capacity(bucket_count + 1);
        ranges.extend([0, current]);
        for bucket_index in 2..bucket_count {
            let log_current = f64::from(current).ln();
            // The count'th root of the range that remains.
            let log_ratio = (log_max - log_current) / (bucket_count - bucket_index) as f64;
            let next = (log_current + log_ratio).exp().round() as Sample32;
            // A narrow bucket where the next would not grow.
            current = next.max(current + 1);
            ranges.push(current);
        }
        ranges.push(Sample32::MAX);
        debug_assert!(
            ranges.windows(2).all(|pair| pair[0] < pair[1]),
            "bucket boundaries do not increase: {ranges:?}"
        );
        Self { ranges }
    }

    /// size: the boundaries, one more than the buckets.
    pub fn size(&self) -> usize {
        self.ranges.len()
    }

    pub fn range(&self, i: usize) -> Sample32 {
        self.ranges[i]
    }

    pub fn bucket_count(&self) -> usize {
        self.ranges.len() - 1
    }
}

#[cfg(test)]
mod tests {
    //! base/metrics/histogram_unittest.cc's ExponentialRangesTest, without its histograms made by FactoryGet, which is
    //! not ported.
    use super::*;

    #[test]
    fn exponential_ranges() {
        // Check that we got a nice exponential when there was enough room.
        let ranges = BucketRanges::exponential(1, 64, 8);
        assert_eq!(ranges.range(0), 0);
        let mut power_of_2 = 1;
        for i in 1..8 {
            assert_eq!(ranges.range(i), power_of_2);
            power_of_2 *= 2;
        }
        assert_eq!(ranges.range(8), Sample32::MAX);

        // When bucket count is limited, exponential ranges will partially look like linear.
        let ranges = BucketRanges::exponential(1, 32, 15);
        assert_eq!(
            (0..=15).map(|i| ranges.range(i)).collect::<Vec<_>>(),
            [
                0,
                1,
                2,
                3,
                4,
                5,
                6,
                7,
                9,
                11,
                14,
                17,
                21,
                26,
                32,
                Sample32::MAX
            ]
        );
    }
}
