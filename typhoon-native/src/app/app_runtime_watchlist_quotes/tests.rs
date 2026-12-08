use super::*;
use typhoon_engine::core::datetime::TimestampExt;

#[test]
fn empty_normalized_quote_symbol_never_matches_a_chart_alias() {
    let row_symbol = normalize_quote_symbol("/");
    assert!(row_symbol.is_empty());
    assert!(!quote_symbol_alias_matches("AAPL", &row_symbol));
    assert!(!quote_symbol_alias_matches("BTC/USD", &row_symbol));
}

#[test]
fn nonempty_quote_aliases_keep_supported_partial_matching() {
    assert!(quote_symbol_alias_matches("BTC/USD", "BTCUSD"));
    assert!(quote_symbol_alias_matches("BTCUSD", "BTC"));
    assert!(!quote_symbol_alias_matches("AAPL", "MSFT"));
}

#[test]
fn equity_watchlist_refresh_preserves_timed_last_independently_of_close() {
    use typhoon_engine::core::datetime::parse_rfc3339;
    use typhoon_engine::core::watchlist::{empty_watchlist_row, watchlist_row_from_raw_bars};

    let at = |value| parse_rfc3339(value).unwrap();
    let now = at("2026-12-08T02:16:00Z");
    let mut previous = empty_watchlist_row("AAPL");
    previous.last = 106.0;
    previous.last_price_at_ns = at("2026-12-08T02:15:00.900Z").unix_nanos_i64();
    previous.regular_close = 100.0;
    previous.ext_change_pct = 6.0;
    let mut cached = watchlist_row_from_raw_bars(
        "AAPL",
        "alpaca:AAPL:1Day",
        &[(1, 99.0, 101.0, 98.0, 100.0, 20.0)],
    )
    .unwrap();

    merge_watchlist_refresh_row(&mut cached, &previous, now, false, None);
    assert_eq!(cached.last, 106.0);
    assert_eq!(cached.last_price_at(), previous.last_price_at());
    assert_eq!(cached.prev_close, 0.0);
    assert_eq!(cached.regular_close, 0.0);
    assert_eq!(cached.extended_comparison_pct(), None);

    let mut older_snapshot = empty_watchlist_row("AAPL");
    older_snapshot.last = 103.5;
    older_snapshot.last_price_at_ns = at("2026-12-08T02:15:00.100Z").unix_nanos_i64();
    older_snapshot.regular_close = 104.0;
    older_snapshot.prev_close = 102.0;
    merge_watchlist_refresh_row(&mut older_snapshot, &previous, now, false, None);
    assert_eq!(older_snapshot.last, 106.0);
    assert_eq!(older_snapshot.last_price_at(), previous.last_price_at());
    assert_eq!(older_snapshot.regular_close, 104.0);
    assert_eq!(older_snapshot.change, 4.0);
    assert!((older_snapshot.ext_change_pct - (106.0 / 104.0 - 1.0) * 100.0).abs() < 1e-12);
}

#[test]
fn equity_watchlist_refresh_only_keeps_whole_rows_for_xstocks_on_the_weekend() {
    use typhoon_engine::core::datetime::parse_rfc3339;
    use typhoon_engine::core::watchlist::empty_watchlist_row;

    let now = parse_rfc3339("2026-12-05T19:00:00Z").unwrap();
    let time = parse_rfc3339("2026-12-05T00:30:00Z").unwrap();
    let mut previous = empty_watchlist_row("AAPL");
    previous.last = 106.0;
    previous.last_price_at_ns = time.unix_nanos_i64();
    previous.regular_close = 100.0;
    previous.ext_change_pct = 6.0;
    let mut refreshed = empty_watchlist_row("AAPL");
    refreshed.last = 107.0;
    refreshed.last_price_at_ns = time.unix_nanos_i64();
    merge_watchlist_refresh_row(&mut refreshed, &previous, now, false, None);
    assert_eq!(refreshed.last, 107.0);
    assert_eq!(refreshed.last_price_at(), Some(time));
    assert_eq!(refreshed.regular_close, 0.0);
    assert_eq!(refreshed.extended_comparison_pct(), None);

    // An xStock legitimately retains its Friday display when a weekend
    // response has no comparable execution/reference.
    let xstocks = HashSet::from(["AAPL".to_string()]);
    refreshed.last = 101.0;
    refreshed.last_price_at_ns = None;
    let mut disabled = refreshed.clone();
    merge_watchlist_refresh_row(&mut disabled, &previous, now, false, Some(&xstocks));
    assert_eq!(disabled.last, 106.0);
    assert_eq!(disabled.regular_close, 0.0);
    assert_eq!(disabled.extended_comparison_pct(), None);

    merge_watchlist_refresh_row(&mut refreshed, &previous, now, true, Some(&xstocks));
    assert_eq!(refreshed.last, 106.0);
    assert_eq!(refreshed.regular_close, 100.0);
    assert_eq!(refreshed.extended_comparison_pct(), Some(6.0));
}

#[test]
fn equity_watchlist_price_does_not_rewrite_a_regular_close_or_an_old_bucket() {
    use typhoon_engine::core::datetime::parse_rfc3339;

    let at = |utc| parse_rfc3339(utc).unwrap();
    let mut chart = ChartState::new("AAPL", Timeframe::D1);
    chart.primary_source = "alpaca";
    chart.bars.push(Bar {
        ts_ms: at("2026-12-07T05:00:00Z").unix_millis(),
        open: 100.0,
        high: 101.0,
        low: 99.0,
        close: 100.0,
        volume: 1.0,
    });
    let mut row = typhoon_engine::core::watchlist::empty_watchlist_row("AAPL");
    row.last = 110.0;
    let now = at("2026-12-08T02:15:04Z");
    apply_watchlist_row_to_chart(&mut chart, &row, false, now);
    assert_eq!(chart.bars[0].close, 100.0); // untimed cache/snapshot
    row.last_price_at_ns = at("2026-12-08T02:15:00Z").unix_nanos_i64();
    apply_watchlist_row_to_chart(&mut chart, &row, false, now);
    assert_eq!(chart.bars[0].close, 100.0); // no overnight mark in daily OHLC

    chart.timeframe = Timeframe::M1;
    chart.bars[0].ts_ms = at("2026-12-08T02:14:00Z").unix_millis();
    apply_watchlist_row_to_chart(&mut chart, &row, false, now);
    assert_eq!(chart.bars[0].close, 100.0); // timestamp at previous bucket's end
    chart.bars[0].ts_ms = at("2026-12-08T02:15:00Z").unix_millis();
    apply_watchlist_row_to_chart(&mut chart, &row, false, now);
    assert_eq!(chart.bars[0].close, 110.0);
}

#[test]
fn equity_watchlist_badge_requires_and_tracks_provider_regular_close() {
    use typhoon_engine::core::datetime::parse_rfc3339;

    let at = |utc| parse_rfc3339(utc).unwrap();
    let now = at("2026-12-08T02:15:04Z");
    let mut chart = ChartState::new("AAPL", Timeframe::H1);
    chart.primary_source = "alpaca";
    chart.bars.push(Bar {
        ts_ms: at("2026-12-08T02:00:00Z").unix_millis(),
        open: 109.0,
        high: 110.0,
        low: 108.0,
        close: 109.0,
        volume: 1.0,
    });
    let mut row = typhoon_engine::core::watchlist::empty_watchlist_row("AAPL");
    row.last = 110.0;
    row.ext_change_pct = 10.0; // Old or independently produced row; no reference.
    row.last_price_at_ns = now.unix_nanos_i64();
    apply_watchlist_row_to_chart(&mut chart, &row, false, now);
    assert!(!chart.ext_active);
    assert_eq!(chart.bars[0].close, 110.0);

    row.regular_close = 100.0;
    apply_watchlist_row_to_chart(&mut chart, &row, false, now);
    assert!(chart.ext_active);
    assert_eq!(chart.ext_open, 100.0);
    assert_eq!(chart.ext_close, 110.0);

    row.regular_close = 105.0;
    apply_watchlist_row_to_chart(&mut chart, &row, false, now);
    assert_eq!(chart.ext_open, 105.0);
    assert_eq!(chart.ext_low, 105.0);
    row.regular_close = 0.0;
    apply_watchlist_row_to_chart(&mut chart, &row, true, now);
    assert!(!chart.ext_active);
}
