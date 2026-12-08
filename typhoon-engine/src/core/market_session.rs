//! Market-session status helpers shared by broker runtime and UI surfaces.

use crate::core::datetime::{date_from_ymd, utc_wall_time};
#[cfg(test)]
use crate::core::datetime::{parse_iso_date, parse_rfc3339};

fn format_session_countdown(duration: ::time::SignedDuration) -> String {
    let seconds = duration.whole_seconds().max(0);
    let hours = seconds / 3_600;
    let minutes = (seconds % 3_600) / 60;
    if hours >= 24 {
        format!("{}d {}h", hours / 24, hours % 24)
    } else if hours > 0 {
        format!("{}h {}m", hours, minutes)
    } else {
        format!("{}m", minutes.max(1))
    }
}

fn nth_sunday(year: i32, month: u32, nth: u32) -> Option<::time::Date> {
    let first = date_from_ymd(year, month, 1)?;
    let days_to_sunday = u32::from((7 - first.weekday().number_days_from_sunday()) % 7);
    first.checked_add(::time::SignedDuration::days(
        (days_to_sunday + (nth.saturating_sub(1)) * 7) as i64,
    ))
}

/// The US-Eastern wall-clock instant for a UTC instant (DST-aware). Callers
/// that need the date only should use [`us_eastern_date`]; this exists for the
/// rules that also depend on the ET time of day (session windows).
pub fn us_eastern_datetime(now_utc: ::time::OffsetDateTime) -> ::time::PlainDateTime {
    utc_wall_time(now_utc) + ::time::SignedDuration::seconds(us_eastern_offset_seconds(now_utc))
}

/// The US-Eastern civil date for a UTC instant (DST-aware). An evening session
/// can have a different trade date; use [`us_equity_trade_date`] for that.
pub fn us_eastern_date(now_utc: ::time::OffsetDateTime) -> ::time::Date {
    us_eastern_datetime(now_utc).date()
}

fn us_eastern_offset_seconds(now_utc: ::time::OffsetDateTime) -> i64 {
    let now_naive = utc_wall_time(now_utc);
    let year = now_naive.year();
    // US Eastern daylight time starts at 02:00 local / 07:00 UTC on the second
    // Sunday in March and ends at 02:00 local / 06:00 UTC on the first Sunday
    // in November.
    let Some(dst_start) = nth_sunday(year, 3, 2).and_then(|d| d.with_hms(7, 0, 0).ok()) else {
        return -5 * 3_600;
    };
    let Some(dst_end) = nth_sunday(year, 11, 1).and_then(|d| d.with_hms(6, 0, 0).ok()) else {
        return -5 * 3_600;
    };
    if now_naive >= dst_start && now_naive < dst_end {
        -4 * 3_600
    } else {
        -5 * 3_600
    }
}

/// Easter Sunday (Gregorian) via the anonymous computus algorithm. Needed for
/// Good Friday, the one US market holiday that is not a fixed date or an
/// nth-weekday rule.
fn easter_sunday(year: i32) -> Option<::time::Date> {
    let a = year % 19;
    let b = year / 100;
    let c = year % 100;
    let d = b / 4;
    let e = b % 4;
    let f = (b + 8) / 25;
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - d - g + 15) % 30;
    let i = c / 4;
    let k = c % 4;
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let month = (h + l - 7 * m + 114) / 31;
    let day = ((h + l - 7 * m + 114) % 31) + 1;
    date_from_ymd(year, month as u32, day as u32)
}

fn nth_weekday_of_month(
    year: i32,
    month: u32,
    weekday: ::time::Weekday,
    nth: u32,
) -> Option<::time::Date> {
    let first = date_from_ymd(year, month, 1)?;
    let offset = (7 + weekday.number_days_from_monday() as i64
        - first.weekday().number_days_from_monday() as i64)
        % 7;
    first.checked_add(::time::SignedDuration::days(offset + (nth as i64 - 1) * 7))
}

fn last_weekday_of_month(year: i32, month: u32, weekday: ::time::Weekday) -> Option<::time::Date> {
    let last_day = if month == 12 {
        date_from_ymd(year + 1, 1, 1)?
    } else {
        date_from_ymd(year, month + 1, 1)?
    }
    .previous_day()?;
    let offset = (7 + last_day.weekday().number_days_from_monday() as i64
        - weekday.number_days_from_monday() as i64)
        % 7;
    last_day.checked_sub(::time::SignedDuration::days(offset))
}

/// NYSE/NASDAQ full-day market holiday for the given ET calendar date, with the
/// exchange observation rule for fixed-date holidays (Saturday → the Friday
/// before, Sunday → the Monday after). Rule-based rather than a year table so
/// it needs no annual maintenance (ADR-110 interim holiday awareness for the
/// xStocks session calculator; the US-equities calculator stays driven by
/// Alpaca's authoritative clock). Early-close half days (Jul 3, day after
/// Thanksgiving, Christmas Eve) are deliberately not modeled here.
pub fn us_market_holiday(date: ::time::Date) -> Option<&'static str> {
    use ::time::Weekday;
    let year = date.year();
    // Observed date for a fixed-date holiday: Sat → Fri before, Sun → Mon after.
    let observed = |m: u32, d: u32| -> Option<::time::Date> {
        let actual = date_from_ymd(year, m, d)?;
        Some(match actual.weekday() {
            Weekday::Saturday => actual.previous_day()?,
            Weekday::Sunday => actual.next_day()?,
            _ => actual,
        })
    };
    // A Jan 1 that falls on Saturday is observed the prior Dec 31 — check the
    // *next* year's New Year against this date too.
    if let Some(ny) = date_from_ymd(year + 1, 1, 1) {
        if ny.weekday() == Weekday::Saturday && ny.previous_day() == Some(date) {
            return Some("New Year's Day (observed)");
        }
    }
    if observed(1, 1) == Some(date) {
        return Some("New Year's Day");
    }
    if nth_weekday_of_month(year, 1, Weekday::Monday, 3) == Some(date) {
        return Some("Martin Luther King Jr. Day");
    }
    if nth_weekday_of_month(year, 2, Weekday::Monday, 3) == Some(date) {
        return Some("Washington's Birthday");
    }
    if easter_sunday(year).and_then(|e| e.checked_sub(::time::SignedDuration::days(2)))
        == Some(date)
    {
        return Some("Good Friday");
    }
    if last_weekday_of_month(year, 5, Weekday::Monday) == Some(date) {
        return Some("Memorial Day");
    }
    if year >= 2022 && observed(6, 19) == Some(date) {
        return Some("Juneteenth");
    }
    if observed(7, 4) == Some(date) {
        return Some("Independence Day");
    }
    if nth_weekday_of_month(year, 9, Weekday::Monday, 1) == Some(date) {
        return Some("Labor Day");
    }
    if nth_weekday_of_month(year, 11, Weekday::Thursday, 4) == Some(date) {
        return Some("Thanksgiving Day");
    }
    if observed(12, 25) == Some(date) {
        return Some("Christmas Day");
    }
    None
}

/// True when the given ET calendar date is a regular US equities trading day
/// (weekday and not a full-day market holiday).
pub fn is_us_market_trading_day(date: ::time::Date) -> bool {
    use ::time::Weekday;
    !matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday)
        && us_market_holiday(date).is_none()
}

pub(super) const PRE: u32 = 4 * 60;
pub(super) const CORE: u32 = 9 * 60 + 30;
pub(super) const CORE_CLOSE: u32 = 16 * 60;
pub(super) const EARLY_CORE_CLOSE: u32 = 13 * 60;
const EARLY_LATE_CLOSE: u32 = 17 * 60;
pub(super) const TRADE_DATE_END: u32 = 20 * 60;
const ARCA_OVERNIGHT: u32 = 21 * 60;
const ARCA_FIRST_TRADE_DATE: ::time::Date = ::time::macros::date!(2026 - 12 - 07);

/// The scheduled windows for two different US-equity markets. This describes
/// hours, not a halt feed, an order permission or a market-data entitlement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsEquitySchedule {
    /// NYSE Arca's reference exchange schedule. Overnight was added for the
    /// Monday December 7, 2026 trade date, starting Sunday at 21:00 ET.
    NyseArca23x5,
    /// Eligible Alpaca equities: the ATS window bridges the 20:00–21:00 ET
    /// exchange pause. This is distinct from Kraken's tokenized equities.
    Alpaca24x5,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsEquityPhase {
    Overnight,
    PreMarket,
    Core,
    AfterHours,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsEquitySession {
    pub trade_date: ::time::Date,
    pub phase: UsEquityPhase,
    pub opens_at: ::time::OffsetDateTime,
    pub closes_at: ::time::OffsetDateTime,
    pub early_close: bool,
}

fn local_minute(local: ::time::PlainDateTime) -> u32 {
    u32::from(local.hour()) * 60 + u32::from(local.minute())
}

fn trade_date_of(local: ::time::PlainDateTime) -> Option<::time::Date> {
    if local_minute(local) >= TRADE_DATE_END {
        local.date().next_day()
    } else {
        Some(local.date())
    }
}

/// US-equities date bucket, rolling at 20:00 ET, not at UTC or ET midnight.
/// A bucket may be a weekend, a holiday or a maintenance interval; this alone
/// does not imply an open market. For an actual session use `session_at`.
pub fn us_equity_trade_date(now_utc: ::time::OffsetDateTime) -> Option<::time::Date> {
    trade_date_of(us_eastern_datetime(now_utc))
}

/// Holiday rule for the new schedules. Unlike the legacy dataset calendar,
/// NYSE does not observe a Saturday New Year's Day on the preceding Friday.
pub(super) fn extended_equity_holiday(date: ::time::Date) -> Option<&'static str> {
    if date.month() == ::time::Month::December
        && date.day() == 31
        && date.weekday() == ::time::Weekday::Friday
    {
        return None;
    }
    us_market_holiday(date)
}

pub(super) fn extended_trading_day(date: ::time::Date) -> bool {
    !matches!(
        date.weekday(),
        ::time::Weekday::Saturday | ::time::Weekday::Sunday
    ) && extended_equity_holiday(date).is_none()
}

/// Common published US equity half-days, excluding full holidays at the caller.
/// This is a recurring rule, not a feed of exceptional exchange closures.
pub(super) fn equity_early_core_close(date: ::time::Date) -> bool {
    use ::time::{Month, Weekday};
    match (date.month(), date.day()) {
        (Month::December, 24) => true,
        (Month::July, 3) => date
            .next_day()
            .is_some_and(|fourth| !matches!(fourth.weekday(), Weekday::Saturday | Weekday::Sunday)),
        (Month::November, 23..=29) => date.weekday() == Weekday::Friday,
        _ => false,
    }
}

fn eastern_boundary(date: ::time::Date, minute: u32) -> Option<::time::OffsetDateTime> {
    let local = date
        .with_hms((minute / 60) as u8, (minute % 60) as u8, 0)
        .ok()?;
    let guess = local.assume_utc();
    // These session boundaries are outside the repeated/skipped local hour.
    // Resolve each boundary in its own offset so a weekend countdown is elapsed time.
    let offset = us_eastern_offset_seconds(guess.checked_add(::time::SignedDuration::hours(5))?);
    guess.checked_sub(::time::SignedDuration::seconds(offset))
}

impl UsEquitySchedule {
    fn overnight_start(self, trade_date: ::time::Date) -> Option<u32> {
        match self {
            Self::NyseArca23x5 if trade_date >= ARCA_FIRST_TRADE_DATE => Some(ARCA_OVERNIGHT),
            Self::NyseArca23x5 => None,
            Self::Alpaca24x5 => Some(TRADE_DATE_END),
        }
    }

    /// Scheduled phase at an instant, using half-open windows in US Eastern.
    /// The overnight phase is one window across midnight and belongs to the
    /// following trade date, including when it opens on a holiday evening.
    pub fn session_at(self, utc: ::time::OffsetDateTime) -> Option<UsEquitySession> {
        use UsEquityPhase::{AfterHours, Core, Overnight, PreMarket};
        let local = us_eastern_datetime(utc);
        let minute = local_minute(local);
        let trade_date = trade_date_of(local)?;
        if !extended_trading_day(trade_date) {
            return None;
        }
        let early_close = equity_early_core_close(trade_date);
        let (core_close, day_close) = if early_close {
            (EARLY_CORE_CLOSE, EARLY_LATE_CLOSE)
        } else {
            (CORE_CLOSE, TRADE_DATE_END)
        };
        let (phase, open_date, open, close) = if !(PRE..TRADE_DATE_END).contains(&minute) {
            let open = self.overnight_start(trade_date)?;
            if minute >= TRADE_DATE_END && minute < open {
                return None;
            }
            (Overnight, trade_date.previous_day()?, open, PRE)
        } else if minute < CORE {
            (PreMarket, trade_date, PRE, CORE)
        } else if minute < core_close {
            (Core, trade_date, CORE, core_close)
        } else if minute < day_close {
            (AfterHours, trade_date, core_close, day_close)
        } else {
            return None;
        };
        Some(UsEquitySession {
            trade_date,
            phase,
            opens_at: eastern_boundary(open_date, open)?,
            closes_at: eastern_boundary(trade_date, close)?,
            early_close,
        })
    }

    fn first_open(self, trade_date: ::time::Date) -> Option<::time::OffsetDateTime> {
        match self.overnight_start(trade_date) {
            Some(minute) => eastern_boundary(trade_date.previous_day()?, minute),
            None => eastern_boundary(trade_date, PRE),
        }
    }

    /// First opening of a trade date after a closed instant. A broker's known
    /// next core date may rule out a locally scheduled day (e.g. a one-off closure).
    pub(super) fn next_open_after(
        self,
        utc: ::time::OffsetDateTime,
        earliest_trade_date: Option<::time::Date>,
    ) -> Option<::time::OffsetDateTime> {
        let mut date = us_eastern_date(utc);
        if let Some(earliest) = earliest_trade_date {
            date = date.max(earliest);
        }
        for _ in 0..14 {
            if extended_trading_day(date) {
                let first = self.first_open(date)?;
                if first > utc {
                    return Some(first);
                }
            }
            date = date.next_day()?;
        }
        None
    }

    /// Human-readable schedule for the exchange reference clock.
    pub fn status_at(self, utc: ::time::OffsetDateTime) -> String {
        let label = match self {
            Self::NyseArca23x5 => "NYSE Arca 23/5",
            Self::Alpaca24x5 => "Alpaca 24/5",
        };
        let session = self.session_at(utc);
        let next_open = if session.is_none() {
            self.next_open_after(utc, None)
        } else {
            None
        };
        format_equity_status(label, session, next_open, utc)
    }
}

fn format_equity_status(
    label: &str,
    session: Option<UsEquitySession>,
    next_open: Option<::time::OffsetDateTime>,
    now: ::time::OffsetDateTime,
) -> String {
    if let Some(session) = session {
        let description = match session.phase {
            UsEquityPhase::Overnight => "OVERNIGHT · next pre-market in",
            UsEquityPhase::PreMarket => "PRE-MARKET · Core in",
            UsEquityPhase::Core => "OPEN · closes in",
            UsEquityPhase::AfterHours => "AFTER-HOURS · closes in",
        };
        return format!(
            "{label} {description} {}",
            format_session_countdown(session.closes_at - now)
        );
    }
    match next_open {
        Some(open) => format!(
            "{label} CLOSED · opens in {}",
            format_session_countdown(open - now)
        ),
        None => format!("{label} CLOSED"),
    }
}

/// Can a US exchange session be active? Used for the regulatory halt/LULD
/// poll, not to infer a broker's 24/5 eligibility or a Rule 201 trigger.
pub fn us_equities_extended_session_possible(now_utc: ::time::OffsetDateTime) -> bool {
    UsEquitySchedule::NyseArca23x5.session_at(now_utc).is_some()
}

/// Alpaca's `/v2/clock` describes core hours. Overlay Alpaca's own 24/5
/// schedule for informational use without turning that clock into permission
/// to trade an individual security or conflating it with the 23/5 exchange.
pub fn us_equities_session_status_at(
    now_utc: ::time::OffsetDateTime,
    is_open: bool,
    next_open: Option<::time::OffsetDateTime>,
    next_close: Option<::time::OffsetDateTime>,
) -> String {
    let schedule = UsEquitySchedule::Alpaca24x5;
    let session = schedule.session_at(now_utc);
    if is_open {
        let close = next_close.filter(|close| *close > now_utc).or_else(|| {
            session
                .filter(|s| s.phase == UsEquityPhase::Core)
                .map(|s| s.closes_at)
        });
        return match close {
            Some(close) => format!(
                "US equities OPEN · closes in {}",
                format_session_countdown(close - now_utc)
            ),
            None => "US equities OPEN".to_string(),
        };
    }

    let next_open = next_open.filter(|open| *open > now_utc);
    let next_core_date = next_open.map(us_eastern_date);
    let session = session.and_then(|mut session| {
        match session.phase {
            UsEquityPhase::Core => return None, // the broker said core is closed
            UsEquityPhase::AfterHours => {
                if next_core_date == Some(session.trade_date) {
                    return None;
                }
            }
            UsEquityPhase::PreMarket | UsEquityPhase::Overnight => {
                if next_core_date.is_some_and(|date| date > session.trade_date) {
                    return None;
                }
                if session.phase == UsEquityPhase::PreMarket
                    && let Some(open) = next_open
                {
                    session.closes_at = open;
                }
            }
        }
        Some(session)
    });
    let reopen = session
        .is_none()
        .then(|| schedule.next_open_after(now_utc, next_core_date))
        .flatten();
    format_equity_status("US equities", session, reopen, now_utc)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ts: &str) -> ::time::OffsetDateTime {
        parse_rfc3339(ts).unwrap().to_offset(::time::UtcOffset::UTC)
    }

    fn d(s: &str) -> ::time::Date {
        parse_iso_date(s).unwrap()
    }

    #[test]
    fn us_market_holidays_cover_fixed_observed_and_rule_based_dates() {
        // 2026: Jul 4 is a Saturday → observed Friday Jul 3.
        assert_eq!(us_market_holiday(d("2026-07-03")), Some("Independence Day"));
        assert_eq!(us_market_holiday(d("2026-07-04")), None); // Saturday itself
        assert_eq!(
            us_market_holiday(d("2026-01-19")),
            Some("Martin Luther King Jr. Day")
        );
        assert_eq!(
            us_market_holiday(d("2026-02-16")),
            Some("Washington's Birthday")
        );
        assert_eq!(us_market_holiday(d("2026-04-03")), Some("Good Friday"));
        assert_eq!(us_market_holiday(d("2026-05-25")), Some("Memorial Day"));
        assert_eq!(us_market_holiday(d("2026-06-19")), Some("Juneteenth"));
        assert_eq!(us_market_holiday(d("2026-09-07")), Some("Labor Day"));
        assert_eq!(us_market_holiday(d("2026-11-26")), Some("Thanksgiving Day"));
        assert_eq!(us_market_holiday(d("2026-12-25")), Some("Christmas Day"));
        assert_eq!(us_market_holiday(d("2026-01-01")), Some("New Year's Day"));
        // Jan 1 2028 is a Saturday → observed Friday 2027-12-31.
        assert_eq!(
            us_market_holiday(d("2027-12-31")),
            Some("New Year's Day (observed)")
        );
        // Juneteenth predates observance before 2022.
        assert_eq!(us_market_holiday(d("2021-06-18")), None);
        // An ordinary Wednesday.
        assert_eq!(us_market_holiday(d("2026-06-10")), None);
    }

    #[test]
    fn trading_day_check_excludes_weekends_and_holidays() {
        assert!(is_us_market_trading_day(d("2026-06-10"))); // Wed
        assert!(!is_us_market_trading_day(d("2026-06-06"))); // Sat
        assert!(!is_us_market_trading_day(d("2026-09-07"))); // Labor Day
        assert!(!is_us_market_trading_day(d("2026-07-03"))); // observed Jul 4
    }

    #[test]
    fn equity_half_day_shortens_core_and_late_but_not_overnight() {
        for schedule in [UsEquitySchedule::NyseArca23x5, UsEquitySchedule::Alpaca24x5] {
            let session = |utc| schedule.session_at(at(utc));
            let night = session("2027-11-26T02:00:00Z").unwrap();
            assert_eq!(night.trade_date, d("2027-11-26"));
            assert_eq!(night.phase, UsEquityPhase::Overnight);
            assert_eq!(night.closes_at, at("2027-11-26T09:00:00Z"));
            assert_eq!(
                session("2027-11-26T17:59:59Z").unwrap().phase,
                UsEquityPhase::Core
            );
            let late = session("2027-11-26T18:00:00Z").unwrap();
            assert_eq!(late.phase, UsEquityPhase::AfterHours);
            assert_eq!(late.closes_at, at("2027-11-26T22:00:00Z"));
            assert!(session("2027-11-26T22:00:00Z").is_none());
        }
    }

    #[test]
    fn extended_session_possible_is_weekday_0400_to_2000_et() {
        // 2026-06-08 Mon (EDT, UTC-4). Window is 04:00–20:00 ET.
        assert!(!us_equities_extended_session_possible(at(
            "2026-06-08T07:59:00Z"
        ))); // 03:59 ET
        assert!(us_equities_extended_session_possible(at(
            "2026-06-08T08:00:00Z"
        ))); // 04:00 ET
        assert!(us_equities_extended_session_possible(at(
            "2026-06-08T17:00:00Z"
        ))); // 13:00 ET
        assert!(!us_equities_extended_session_possible(at(
            "2026-06-09T00:00:00Z"
        ))); // 20:00 ET
        // Saturday/Sunday are always closed regardless of hour.
        assert!(!us_equities_extended_session_possible(at(
            "2026-06-06T17:00:00Z"
        ))); // Sat 13:00 ET
        assert!(!us_equities_extended_session_possible(at(
            "2026-06-07T17:00:00Z"
        ))); // Sun 13:00 ET
    }

    #[test]
    fn exchange_halt_polling_tracks_the_23x5_rollout_and_pause() {
        for (utc, expected) in [
            ("2026-11-30T02:00:00Z", false), // Sunday 21:00 ET, before launch
            ("2026-12-07T01:59:59Z", false), // Sunday 20:59:59 ET
            ("2026-12-07T02:00:00Z", true),  // First Sunday 21:00 ET
            ("2026-12-07T08:59:59Z", true),  // Monday 03:59:59 ET
            ("2026-12-07T09:00:00Z", true),  // Monday 04:00 ET
            ("2026-12-08T00:59:59Z", true),  // Monday 19:59:59 ET
            ("2026-12-08T01:00:00Z", false), // Monday 20:00 ET
            ("2026-12-08T02:00:00Z", true),  // Monday 21:00 ET
            ("2026-12-12T01:00:00Z", false), // Friday 20:00 ET
            ("2027-01-18T02:00:00Z", false), // Sunday before MLK Day
            ("2027-01-19T02:00:00Z", true),  // Monday holiday evening into Tuesday
        ] {
            assert_eq!(
                us_equities_extended_session_possible(at(utc)),
                expected,
                "{utc}"
            );
        }
    }

    #[test]
    fn us_equities_session_status_labels_pre_core_after_and_closed() {
        // June 2026 is EDT (UTC-4); 2026-06-08 is a Monday. Alpaca next_open/
        // next_close are RFC3339 with the ET offset.
        let open_today = Some(at("2026-06-08T13:30:00Z")); // 09:30 ET Mon
        let close_today = Some(at("2026-06-08T20:00:00Z")); // 16:00 ET Mon
        let open_tomorrow = Some(at("2026-06-09T13:30:00Z")); // 09:30 ET Tue

        // 08:35 ET Monday — pre-market, core opens in 55m.
        assert_eq!(
            us_equities_session_status_at(
                at("2026-06-08T12:35:00Z"),
                false,
                open_today,
                close_today
            ),
            "US equities PRE-MARKET · Core in 55m"
        );
        // 11:00 ET Monday — core open, closes at 16:00 (5h).
        assert_eq!(
            us_equities_session_status_at(
                at("2026-06-08T15:00:00Z"),
                true,
                open_tomorrow,
                close_today
            ),
            "US equities OPEN · closes in 5h 0m"
        );
        // 17:00 ET Monday — after-hours, closes (8 PM) in 3h.
        assert_eq!(
            us_equities_session_status_at(at("2026-06-08T21:00:00Z"), false, open_tomorrow, None),
            "US equities AFTER-HOURS · closes in 3h 0m"
        );
        // 22:00 ET Monday — overnight (Blue Ocean) session, leads into Tuesday's
        // pre-market at 04:00 ET (6h out).
        assert_eq!(
            us_equities_session_status_at(at("2026-06-09T02:00:00Z"), false, open_tomorrow, None),
            "US equities OVERNIGHT · next pre-market in 6h 0m"
        );
    }

    #[test]
    fn us_equities_session_status_overnight_session_and_weekend_holiday_gaps() {
        // 2026-06-08 is Monday (EDT, UTC-4): 06-07 Sun, 06-12 Fri, 06-13 Sat.
        // The overnight branch reads the local trading-day calendar, not
        // next_open, so None is fine here.

        // Sunday 20:00 ET — the weekly reopen; overnight into Monday's 04:00
        // pre-market (8h). 06-07 20:00 EDT = 06-08 00:00 UTC.
        assert_eq!(
            us_equities_session_status_at(at("2026-06-08T00:00:00Z"), false, None, None),
            "US equities OVERNIGHT · next pre-market in 8h 0m"
        );
        // Tuesday 02:00 ET — early overnight into today's 04:00 pre-market (2h).
        assert_eq!(
            us_equities_session_status_at(at("2026-06-09T06:00:00Z"), false, None, None),
            "US equities OVERNIGHT · next pre-market in 2h 0m"
        );
        // Friday 22:00 ET — no Friday-night session (Saturday doesn't trade) ⇒
        // CLOSED, not OVERNIGHT. 06-12 22:00 EDT = 06-13 02:00 UTC.
        assert!(
            us_equities_session_status_at(at("2026-06-13T02:00:00Z"), false, None, None)
                .starts_with("US equities CLOSED")
        );
        // Saturday 02:00 ET — no Friday→Saturday session ⇒ CLOSED.
        assert!(
            us_equities_session_status_at(at("2026-06-13T06:00:00Z"), false, None, None)
                .starts_with("US equities CLOSED")
        );
        // Holiday eve: Thursday 22:00 ET before observed Independence Day
        // (Fri 2026-07-03) — the overnight session pauses with the US venues ⇒
        // CLOSED. 07-02 22:00 EDT = 07-03 02:00 UTC.
        assert!(
            us_equities_session_status_at(at("2026-07-03T02:00:00Z"), false, None, None)
                .starts_with("US equities CLOSED")
        );
    }

    #[test]
    fn us_equities_session_status_closed_on_weekend_and_holiday() {
        // Saturday noon ET — closed until Monday's pre-market; next_open is Monday.
        let saturday = us_equities_session_status_at(
            at("2026-06-06T16:00:00Z"),
            false,
            Some(at("2026-06-08T13:30:00Z")),
            None,
        );
        assert!(
            saturday.starts_with("US equities CLOSED · opens in 1d"),
            "got {saturday}"
        );

        // Holiday at noon ET (is_open=false, next_open is a *later* day) must read
        // CLOSED, not PRE-MARKET or AFTER-HOURS — the trading-day gate comes from
        // Alpaca's next_open, not a local clock.
        let holiday_noon = us_equities_session_status_at(
            at("2026-06-08T16:00:00Z"),
            false,
            Some(at("2026-06-09T13:30:00Z")),
            None,
        );
        assert!(
            holiday_noon.starts_with("US equities CLOSED"),
            "got {holiday_noon}"
        );
    }

    #[test]
    fn alpaca_countdown_targets_sunday_overnight_across_dst_change() {
        // Saturday noon EST to Sunday 20:00 EDT is 31 elapsed hours, not
        // 32 wall-clock hours and not the following Monday's pre-market.
        assert_eq!(
            us_equities_session_status_at(
                at("2027-03-13T17:00:00Z"),
                false,
                Some(at("2027-03-15T13:30:00Z")),
                None,
            ),
            "US equities CLOSED · opens in 1d 7h"
        );
    }

    #[test]
    fn alpaca_holiday_afternoon_is_closed_but_the_evening_can_trade() {
        let next_core = Some(at("2027-11-26T14:30:00Z"));
        assert_eq!(
            us_equities_session_status_at(at("2027-11-25T22:00:00Z"), false, next_core, None),
            "US equities CLOSED · opens in 3h 0m"
        );
        assert_eq!(
            us_equities_session_status_at(at("2027-11-26T01:00:00Z"), false, next_core, None),
            "US equities OVERNIGHT · next pre-market in 8h 0m"
        );
    }
}
