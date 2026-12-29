//! Known UTC timestamps for the stderr log.

use std::time::{Duration, UNIX_EPOCH};

use super::timestamp::utc;

/// Times either side of the epoch and the last milliseconds of February in century years.
#[test]
fn calendar() {
    let before = UNIX_EPOCH - Duration::from_micros(1);
    assert_eq!(utc(before), "1969-12-31 23:59:59.999Z");
    assert_eq!(utc(UNIX_EPOCH), "1970-01-01 00:00:00.000Z");

    let stamp = |ms| utc(UNIX_EPOCH + Duration::from_millis(ms));
    assert_eq!(stamp(951_782_400_000), "2000-02-29 00:00:00.000Z");
    assert_eq!(stamp(1_798_607_553_123), "2026-12-30 05:12:33.123Z");
    assert_eq!(stamp(4_107_542_399_999), "2100-02-28 23:59:59.999Z");
    assert_eq!(stamp(4_107_542_400_000), "2100-03-01 00:00:00.000Z");
    assert_eq!(stamp(13_574_563_200_000), "2400-02-29 00:00:00.000Z");
}
