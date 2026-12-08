//! Watchlist row DTO and cache-row builders.
//!
//! `WatchlistRow` is the per-symbol quote row shown in the watchlist panel and carried
//! by the broker message protocol (`BrokerMsg::WatchlistQuotes`). It lives in the engine
//! (ADR-127) so the protocol depends only on engine/std — a pure `serde` data type, no UI
//! or runtime coupling. The row builders and quote/fallback predicates live here too so
//! broker-runtime code can build cache-backed watchlist rows without depending on
//! `typhoon-native`.

use serde::{Deserialize, Serialize};

/// Watchlist row data (TradingView-style).
#[derive(Clone, Serialize, Deserialize)]
pub struct WatchlistRow {
    /// Display symbol name (e.g. "BTCUSD", "SLV", "CC").
    pub symbol: String,
    /// Full cache key for loading.
    pub cache_key: String,
    /// Last display price, which may be from outside the regular session.
    pub last: f64,
    /// Provider time of `last` in Unix nanoseconds, not a receipt time or bar label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_price_at_ns: Option<i64>,
    /// Previous close (for change calculation).
    pub prev_close: f64,
    /// Current-day regular-session close (authoritative daily close, e.g.
    /// Alpaca `dailyBar.c` / Yahoo `regularMarketPrice`). Timeframe-independent,
    /// unlike a chart's own last-bar close, which differs between H1/H4/W1.
    /// `0.0` when unknown. Used to drive the extended-hours "Daily Close" badge.
    #[serde(default)]
    pub regular_close: f64,
    /// Absolute change.
    pub change: f64,
    /// Percentage change.
    pub change_pct: f64,
    /// Last bar volume.
    pub volume: f64,
    /// Extended-hours change against `regular_close`, or zero if unavailable.
    pub ext_change_pct: f64,
    /// Live bid from WS (0.0 when none or stale >30s).
    #[serde(default, skip)]
    pub live_bid: f64,
    /// Live ask from WS (0.0 when none or stale >30s).
    #[serde(default, skip)]
    pub live_ask: f64,
    /// Live bid size (rich L1 from Alpaca quotes or Kraken book/ticker).
    #[serde(default, skip)]
    pub live_bid_size: f64,
    /// Live ask size (rich L1).
    #[serde(default, skip)]
    pub live_ask_size: f64,
    /// When the live quote arrived (for freshness check, same rule as charts).
    #[serde(default, skip)]
    pub live_quote_at: Option<std::time::Instant>,
}

impl WatchlistRow {
    pub fn last_price_at(&self) -> Option<::time::OffsetDateTime> {
        ::time::OffsetDateTime::from_unix_timestamp_nanos(i128::from(self.last_price_at_ns?)).ok()
    }

    pub fn regular_close_price(&self) -> Option<f64> {
        (self.regular_close.is_finite() && self.regular_close > 0.0).then_some(self.regular_close)
    }

    /// A displayable extended move backed by an actual regular-session reference.
    pub fn extended_comparison_pct(&self) -> Option<f64> {
        self.regular_close_price()?;
        (self.last.is_finite()
            && self.last > 0.0
            && self.ext_change_pct.is_finite()
            && self.ext_change_pct.abs() > 0.001)
            .then_some(self.ext_change_pct)
    }
}

/// Calculate the watchlist's off-hours comparison, or zero when unavailable.
pub fn extended_watchlist_change_pct(last: f64, close: f64, regular_session_open: bool) -> f64 {
    if regular_session_open || !(last.is_finite() && last > 0.0 && close.is_finite() && close > 0.0)
    {
        return 0.0;
    }
    let pct = (last / close - 1.0) * 100.0;
    if pct.is_finite() { pct } else { 0.0 }
}

pub fn watchlist_row_from_raw_bars(
    symbol: &str,
    cache_key: &str,
    raw: &[(i64, f64, f64, f64, f64, f64)],
) -> Option<WatchlistRow> {
    let mut valid = raw.iter().filter(|(ts, o, h, l, c, _v)| {
        *ts > 0
            && *o > 0.0
            && *h > 0.0
            && *l > 0.0
            && *c > 0.0
            && o.is_finite()
            && h.is_finite()
            && l.is_finite()
            && c.is_finite()
            && *h >= *l
    });
    let last_bar = valid.next_back()?;
    let prev_bar = valid.next_back().unwrap_or(last_bar);
    let change = last_bar.4 - prev_bar.4;
    let change_pct = if prev_bar.4 > 0.0 {
        change / prev_bar.4 * 100.0
    } else {
        0.0
    };
    Some(WatchlistRow {
        symbol: symbol.to_string(),
        cache_key: cache_key.to_string(),
        last: last_bar.4,
        last_price_at_ns: None,
        prev_close: prev_bar.4,
        // Offline cache fallback has no separate regular-session close.
        regular_close: 0.0,
        change,
        change_pct,
        volume: last_bar.5,
        ext_change_pct: 0.0,
        live_bid: 0.0,
        live_ask: 0.0,
        live_bid_size: 0.0,
        live_ask_size: 0.0,
        live_quote_at: None,
    })
}

pub fn empty_watchlist_row(symbol: &str) -> WatchlistRow {
    WatchlistRow {
        symbol: symbol.to_string(),
        cache_key: symbol.to_string(),
        last: 0.0,
        last_price_at_ns: None,
        prev_close: 0.0,
        regular_close: 0.0,
        change: 0.0,
        change_pct: 0.0,
        volume: 0.0,
        ext_change_pct: 0.0,
        live_bid: 0.0,
        live_ask: 0.0,
        live_bid_size: 0.0,
        live_ask_size: 0.0,
        live_quote_at: None,
    }
}

pub fn watchlist_cache_fallback_sources(symbol: &str) -> &'static [&'static str] {
    let symbol = symbol.trim().replace('/', "").to_ascii_uppercase();
    let equity_like = !symbol.contains('/')
        && !(symbol.ends_with("USD") && symbol.len() > 5)
        && !symbol.ends_with("USDT")
        && !symbol.ends_with("USDC");
    if equity_like {
        &["kraken-equities", "alpaca", "default"]
    } else {
        &["kraken", "kraken-futures", "default"]
    }
}

pub fn yahoo_market_state_allows_extended_quote(market_state: &str) -> bool {
    matches!(
        market_state.trim().to_ascii_uppercase().as_str(),
        "PRE" | "PREPRE" | "POST" | "POSTPOST"
    )
}

pub fn yahoo_extended_quote_time_is_fresh(ext_time: i64, regular_time: i64) -> bool {
    ext_time > 0 && (regular_time <= 0 || ext_time >= regular_time)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watchlist_row_from_raw_bars_uses_last_two_valid_closes() {
        let raw = vec![
            (1, 10.0, 12.0, 9.0, 10.0, 100.0),
            (2, 10.0, 13.0, 9.0, 12.0, 200.0),
        ];
        let row = watchlist_row_from_raw_bars("TEST", "alpaca:TEST:1Day", &raw).unwrap();
        assert_eq!(row.symbol, "TEST");
        assert_eq!(row.cache_key, "alpaca:TEST:1Day");
        assert_eq!(row.last, 12.0);
        assert_eq!(row.prev_close, 10.0);
        assert_eq!(row.change, 2.0);
        assert_eq!(row.change_pct, 20.0);
    }

    #[test]
    fn empty_watchlist_row_has_zero_quote_fields() {
        let row = empty_watchlist_row("AAPL");
        assert_eq!(row.symbol, "AAPL");
        assert_eq!(row.cache_key, "AAPL");
        assert_eq!(row.last, 0.0);
        assert_eq!(row.live_bid, 0.0);
        assert!(row.live_quote_at.is_none());
    }

    #[test]
    fn extended_comparison_requires_a_valid_regular_close() {
        let mut row = empty_watchlist_row("AAPL");
        row.last = 106.0;
        row.ext_change_pct = 6.0;
        assert_eq!(row.extended_comparison_pct(), None);
        row.regular_close = f64::INFINITY;
        assert_eq!(row.extended_comparison_pct(), None);
        row.regular_close = 100.0;
        assert_eq!(row.extended_comparison_pct(), Some(6.0));
        row.ext_change_pct = 0.0;
        assert_eq!(row.extended_comparison_pct(), None);
    }

    #[test]
    fn watchlist_fallback_sources_split_equity_and_crypto() {
        assert_eq!(
            watchlist_cache_fallback_sources("AAPL"),
            &["kraken-equities", "alpaca", "default"]
        );
        assert_eq!(
            watchlist_cache_fallback_sources("BTC/USD"),
            &["kraken", "kraken-futures", "default"]
        );
        assert_eq!(
            watchlist_cache_fallback_sources("BTCUSD"),
            &["kraken", "kraken-futures", "default"]
        );
    }

    #[test]
    fn yahoo_extended_quote_rules_are_session_aware() {
        assert!(yahoo_market_state_allows_extended_quote("PRE"));
        assert!(yahoo_market_state_allows_extended_quote("postpost"));
        assert!(!yahoo_market_state_allows_extended_quote("REGULAR"));
        assert!(yahoo_extended_quote_time_is_fresh(20, 10));
        assert!(!yahoo_extended_quote_time_is_fresh(5, 10));
    }
}
