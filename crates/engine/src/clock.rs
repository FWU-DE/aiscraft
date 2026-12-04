//! Local time for people: formatting and parsing with jiff (#109, replaces chrono).
//!
//! Every helper returns an empty string or `None` instead of panicking: jiff's `Display` for
//! `strftime` can fail, so formatting goes through [`jiff::fmt::strtime::format`].

use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};

/// A moment (ms since epoch) in the system's time zone; `None` outside jiff's range.
pub(crate) fn local(ms: i64) -> Option<ZonedDateTime> {
    Timestamp::from_millisecond(ms).ok().map(|t| t.to_zoned_datetime(TimeZone::system()))
}

/// `fmt` (strftime) of a zoned time; empty when it cannot be formatted.
pub(crate) fn format(fmt: &str, t: &ZonedDateTime) -> String {
    jiff::fmt::strtime::format(fmt, t).unwrap_or_default()
}

/// `fmt` (strftime) of a moment in local time; empty when out of range.
pub(crate) fn format_ms(fmt: &str, ms: i64) -> String {
    local(ms).map(|t| format(fmt, &t)).unwrap_or_default()
}

/// `fmt` (strftime) of now in local time.
pub(crate) fn now_fmt(fmt: &str) -> String {
    format(fmt, &ZonedDateTime::now())
}

/// An RFC 3339 time with offset ("2026-12-04T08:00:00+01:00", "…Z") as ms since epoch.
pub(crate) fn rfc3339_ms(s: &str) -> Option<i64> {
    s.parse::<Timestamp>().ok().map(|t| t.as_millisecond())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc3339_and_formats() {
        assert_eq!(rfc3339_ms("1970-01-01T00:00:01Z"), Some(1000));
        assert_eq!(rfc3339_ms("1970-01-01T01:00:01+01:00"), Some(1000));
        assert_eq!(rfc3339_ms("2026-12-04 08:00"), None, "no offset, not RFC 3339");
        assert_eq!(rfc3339_ms("kaputt"), None);
        let utc = Timestamp::from_millisecond(0).unwrap().to_zoned_datetime(TimeZone::UTC);
        assert_eq!(format("%A, %d.%m.%Y %H:%M", &utc), "Thursday, 01.01.1970 00:00");
        assert_eq!(format_ms("%Y", i64::MAX), "");
    }
}
