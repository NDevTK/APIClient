//! CheckRevocationDateValid (BoringSSL pki/revocation_util.cc): whether a CRL's or OCSP response's validity
//! window covers the verification time.

use super::encode_values::encode_posix_time_as_generalized_time;
use super::parse_values::GeneralizedTime;
use super::posix_time::{MAX_POSIX_TIME, MIN_POSIX_TIME};

/// CheckRevocationDateValid: `this_update <= verify_time < next_update`, and with `max_age_seconds`,
/// `this_update >= verify_time - max_age`. A verification time outside years 0000 to 9999, or a maximum age
/// that is negative or past that range's end, is never valid.
pub fn check_revocation_date_valid(
    this_update: &GeneralizedTime,
    next_update: Option<&GeneralizedTime>,
    verify_time_epoch_seconds: i64,
    max_age_seconds: Option<i64>,
) -> bool {
    if !(MIN_POSIX_TIME..=MAX_POSIX_TIME).contains(&verify_time_epoch_seconds)
        || max_age_seconds.is_some_and(|max_age| !(0..=MAX_POSIX_TIME).contains(&max_age))
    {
        return false;
    }
    let Some(verify_time) = encode_posix_time_as_generalized_time(verify_time_epoch_seconds) else {
        return false;
    };
    if *this_update > verify_time {
        // Not yet valid.
        return false;
    }
    if next_update.is_some_and(|next_update| *next_update <= verify_time) {
        // No longer valid.
        return false;
    }
    if let Some(max_age_seconds) = max_age_seconds {
        let Some(earliest_this_update) =
            encode_posix_time_as_generalized_time(verify_time_epoch_seconds - max_age_seconds)
        else {
            return false;
        };
        if *this_update < earliest_this_update {
            // Too old.
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn time(year: u16, month: u8, day: u8) -> GeneralizedTime {
        GeneralizedTime {
            year,
            month,
            day,
            hours: 0,
            minutes: 0,
            seconds: 0,
        }
    }

    /// thisUpdate <= verify time < nextUpdate, within the maximum age; and the inputs refused outright.
    #[test]
    fn window() {
        // 2017-03-09 00:00:00 UTC.
        const VERIFY_TIME: i64 = 1489017600;
        const DAY: i64 = 24 * 60 * 60;
        let (this_update, next_update) = (time(2017, 3, 8), time(2017, 3, 10));
        assert!(check_revocation_date_valid(
            &this_update,
            Some(&next_update),
            VERIFY_TIME,
            Some(DAY)
        ));
        assert!(check_revocation_date_valid(
            &time(2017, 3, 9),
            None,
            VERIFY_TIME,
            None
        ));
        assert!(!check_revocation_date_valid(
            &time(2017, 3, 10),
            None,
            VERIFY_TIME,
            None
        ));
        assert!(!check_revocation_date_valid(
            &this_update,
            Some(&time(2017, 3, 9)),
            VERIFY_TIME,
            None
        ));
        assert!(!check_revocation_date_valid(
            &this_update,
            None,
            VERIFY_TIME,
            Some(DAY - 1)
        ));
        assert!(!check_revocation_date_valid(
            &this_update,
            None,
            VERIFY_TIME,
            Some(-1)
        ));
        assert!(!check_revocation_date_valid(
            &this_update,
            None,
            VERIFY_TIME,
            Some(MAX_POSIX_TIME + 1)
        ));
        assert!(!check_revocation_date_valid(
            &this_update,
            None,
            MAX_POSIX_TIME + 1,
            None
        ));
        assert!(!check_revocation_date_valid(
            &this_update,
            None,
            MIN_POSIX_TIME - 1,
            None
        ));
        // The earliest thisUpdate falls before year 0000.
        assert!(!check_revocation_date_valid(
            &time(0, 1, 1),
            None,
            MIN_POSIX_TIME,
            Some(1)
        ));
    }
}
