//! Shared date/time boundaries for broker payloads, stored bars and exports.
//!
//! Use `time`'s native types for arithmetic. Keep the existing timestamp text
//! and Unix units at I/O boundaries, independent of the library's Display.

use std::fmt::Write as _;
use time::error::{Parse, ParseFromDescription};
use time::format_description::well_known::Rfc3339;
use time::macros::format_description;
use time::{Date, Month, OffsetDateTime, PlainDateTime, UtcOffset};

pub fn parse_rfc3339(input: &str) -> Result<OffsetDateTime, Parse> {
    // The upstream parser accepts any one-byte separator. Broker and cache
    // readers historically accept only T/t and a space.
    if !matches!(input.as_bytes().get(10), Some(b'T' | b't' | b' ')) {
        return Err(Parse::ParseFromDescription(
            ParseFromDescription::InvalidComponent("date-time separator"),
        ));
    }
    OffsetDateTime::parse(input, &Rfc3339)
}

pub fn parse_iso_date(input: &str) -> Result<Date, Parse> {
    Date::parse(
        input,
        format_description!("[year]-[month padding:none]-[day padding:none]"),
    )
}

pub fn date_from_ymd(year: i32, month: u32, day: u32) -> Option<Date> {
    let month = Month::try_from(u8::try_from(month).ok()?).ok()?;
    Date::from_calendar_date(year, month, u8::try_from(day).ok()?).ok()
}

pub fn from_unix_millis(ms: i64) -> Option<OffsetDateTime> {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000).ok()
}

pub fn utc_wall_time(timestamp: OffsetDateTime) -> PlainDateTime {
    let utc = timestamp.to_utc();
    PlainDateTime::new(utc.date(), utc.time())
}

/// Storage/broker timestamp text and the workspace's signed Unix units.
pub trait TimestampExt {
    fn unix_millis(self) -> i64;
    fn unix_nanos_i64(self) -> Option<i64>;
    fn to_rfc3339(self) -> String;
    fn to_rfc3339_z(self) -> String;
    fn to_rfc3339_seconds_z(self) -> String;
}

impl TimestampExt for OffsetDateTime {
    fn unix_millis(self) -> i64 {
        self.unix_timestamp() * 1_000 + i64::from(self.millisecond())
    }

    fn unix_nanos_i64(self) -> Option<i64> {
        i64::try_from(self.unix_timestamp_nanos()).ok()
    }

    fn to_rfc3339(self) -> String {
        timestamp_text(self, false, true)
    }

    fn to_rfc3339_z(self) -> String {
        timestamp_text(self, true, true)
    }

    fn to_rfc3339_seconds_z(self) -> String {
        timestamp_text(self, true, false)
    }
}

fn timestamp_text(timestamp: OffsetDateTime, use_z: bool, subseconds: bool) -> String {
    let mut text = String::with_capacity(35);
    let (hour, minute, second) = timestamp.time().as_hms();
    let _ = write!(
        text,
        "{}T{hour:02}:{minute:02}:{second:02}",
        timestamp.date()
    );
    // Storage and broker text uses 0/3/6/9 fractional digits, not the shortest
    // representation. Keep identical keys for identical regular timestamps.
    let nanos = timestamp.nanosecond();
    if subseconds && nanos != 0 {
        if nanos.is_multiple_of(1_000_000) {
            let _ = write!(text, ".{:03}", nanos / 1_000_000);
        } else if nanos.is_multiple_of(1_000) {
            let _ = write!(text, ".{:06}", nanos / 1_000);
        } else {
            let _ = write!(text, ".{nanos:09}");
        }
    }
    if use_z && timestamp.offset() == UtcOffset::UTC {
        text.push('Z');
    } else {
        let offset = timestamp.offset();
        let minutes = offset.whole_minutes().unsigned_abs();
        let sign = if offset.is_negative() { '-' } else { '+' };
        let _ = write!(text, "{sign}{:02}:{:02}", minutes / 60, minutes % 60);
    }
    text
}

/// Keep previously persisted civil dates as ISO calendar strings in both
/// human-readable and binary Serde formats; do not use `time`'s tuple format.
pub(crate) mod serde_date {
    use super::{Date, parse_iso_date};
    use serde::de::{Error, Visitor};
    use serde::{Deserializer, Serializer};

    pub(crate) fn serialize<S: Serializer>(date: &Date, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(date)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Date, D::Error> {
        struct IsoDate;
        impl Visitor<'_> for IsoDate {
            type Value = Date;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("an ISO calendar date")
            }

            fn visit_str<E: Error>(self, input: &str) -> Result<Date, E> {
                parse_iso_date(input).map_err(E::custom)
            }
        }
        deserializer.deserialize_str(IsoDate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_wire_text_preserves_offsets_and_fraction_width() {
        for (wire, normalized) in [
            ("2026-06-15T12:34:56Z", "2026-06-15T12:34:56+00:00"),
            ("2026-06-15 12:34:56.1z", "2026-06-15T12:34:56.100+00:00"),
            (
                "2026-06-15t12:34:56.1234+05:30",
                "2026-06-15T12:34:56.123400+05:30",
            ),
            (
                "1969-12-31T23:59:59.9999999999Z",
                "1969-12-31T23:59:59.999999999+00:00",
            ),
        ] {
            assert_eq!(parse_rfc3339(wire).unwrap().to_rfc3339(), normalized);
        }
        let offset = parse_rfc3339("2026-06-15T00:15:00.1+05:30").unwrap();
        let utc = offset.to_offset(UtcOffset::UTC);
        assert_eq!(utc.to_rfc3339_z(), "2026-06-14T18:45:00.100Z");
        assert_eq!(utc.to_rfc3339_seconds_z(), "2026-06-14T18:45:00Z");
        assert_eq!(offset.unix_millis(), utc.unix_millis());
        assert_eq!(utc_wall_time(offset), utc.date().with_time(utc.time()));
    }

    #[test]
    fn timestamp_parser_keeps_invalid_inputs_out() {
        for input in [
            "2026-06-15X12:34:56Z",
            "2026-02-29T12:34:56Z",
            "2026-06-15T12:34:56",
            "2026-06-15T12:34:56+24:00",
            "2026-06-15T12:34:56Zjunk",
            "",
        ] {
            assert!(parse_rfc3339(input).is_err(), "{input:?}");
        }
        // `time` represents an RFC3339 leap second as the last nanosecond of
        // the minute instead of rolling it into the following market bar.
        let leap = parse_rfc3339("2016-12-31T23:59:60Z").unwrap();
        assert_eq!(leap.to_rfc3339_z(), "2016-12-31T23:59:59.999999999Z");
    }

    #[test]
    fn unix_units_floor_negative_values_and_keep_overflow_fallible() {
        let instant = parse_rfc3339("1969-12-31T23:59:59.999999999Z").unwrap();
        assert_eq!(
            (
                instant.unix_timestamp(),
                instant.unix_millis(),
                instant.unix_nanos_i64()
            ),
            (-1, -1, Some(-1))
        );
        for ms in [-1_001, -1_000, -1, 0, 1, 1_000, 1_001] {
            assert_eq!(from_unix_millis(ms).unwrap().unix_millis(), ms);
        }
        assert!(from_unix_millis(i64::MAX).is_none());
        assert!(
            parse_rfc3339("2500-01-01T00:00:00Z")
                .unwrap()
                .unix_nanos_i64()
                .is_none()
        );
    }

    #[test]
    fn json_civil_date_keeps_previous_storage_shape() {
        #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
        struct Day {
            #[serde(with = "super::serde_date")]
            day: Date,
        }
        let old = r#"{"day":"2024-02-29"}"#;
        let decoded: Day = serde_json::from_str(old).unwrap();
        assert_eq!(decoded.day, date_from_ymd(2024, 2, 29).unwrap());
        assert_eq!(serde_json::to_string(&decoded).unwrap(), old);
        assert!(serde_json::from_str::<Day>(r#"{"day":[2024,60]}"#).is_err());
        assert!(serde_json::from_str::<Day>(r#"{"day":"2026-02-29"}"#).is_err());
    }

    #[test]
    fn iso_date_keeps_checked_calendar_components() {
        assert_eq!(
            parse_iso_date("2024-2-9").unwrap().to_string(),
            "2024-02-09"
        );
        assert_eq!(
            parse_iso_date("2024-02-29").ok(),
            date_from_ymd(2024, 2, 29)
        );
        assert!(parse_iso_date("2026-02-29").is_err());
        assert!(date_from_ymd(2024, 258, 9).is_none());
    }
}
