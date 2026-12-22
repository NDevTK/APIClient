//! Chromium net/cert/time_conversions.cc at 159.0.8154.112: base::Time to and from GeneralizedTime.

use crate::base::time::Time;
use crate::pki::encode_values::{
    encode_posix_time_as_generalized_time, generalized_time_to_posix_time,
};
use crate::pki::parse_values::GeneralizedTime;

/// EncodeTimeAsGeneralizedTime: `time`, floored to the second; None outside GeneralizedTime's years.
pub fn encode_time_as_generalized_time(time: Time) -> Option<GeneralizedTime> {
    encode_posix_time_as_generalized_time((time - Time::UNIX_EPOCH).in_seconds_floored())
}

/// GeneralizedTimeToTime.
pub fn generalized_time_to_time(generalized: &GeneralizedTime) -> Option<Time> {
    generalized_time_to_posix_time(generalized).map(Time::from_time_t)
}
