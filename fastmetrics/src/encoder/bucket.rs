/// The label that defines the upper bound of a bucket of a histogram (`"le"` -> "less or equal").
pub const BUCKET_LABEL: &str = "le";

/// A histogram bucket that tracks the count of observations within its bounds.
///
/// Each bucket is defined by an upper bound and maintains a count of observations
/// that fall into the range `(previous_bucket_upper_bound, current_bucket_upper_bound]`.
/// For the first bucket, the range starts at negative infinity.
#[derive(Copy, Clone, Debug)]
pub struct Bucket {
    upper_bound: f64,
    count: u64,
}

impl Bucket {
    /// Creates a new histogram bucket with the specified upper bound and initial count.
    ///
    /// # Arguments
    ///
    /// * `upper_bound` - The upper bound of this bucket
    /// * `count` - The initial count of observations in this bucket
    pub const fn new(upper_bound: f64, count: u64) -> Self {
        Self { upper_bound, count }
    }

    /// Increments the observation count in this bucket by one.
    ///
    /// This method is typically called when a new observation falls within this bucket's range.
    pub fn inc(&mut self) {
        self.count += 1;
    }

    /// Returns the upper bound of this bucket.
    ///
    /// The upper bound defines the maximum value that can be counted in this bucket.
    /// Values less than or equal to this bound (but greater than the previous bucket's
    /// upper bound) will be counted in this bucket.
    pub const fn upper_bound(&self) -> f64 {
        self.upper_bound
    }

    /// Returns the number of observations that fall within the range of this bucket **ONLY**.
    pub const fn count(&self) -> u64 {
        self.count
    }
}
