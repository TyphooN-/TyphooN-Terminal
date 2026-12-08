use super::*;

/// Watchlist cache-key prefixes the SSR rule applies to — US equities only.
/// Crypto (`kraken:`) and futures (`kraken-futures:`) are out of scope for
/// SEC Rule 201.
fn ssr_equity_cache_key(cache_key: &str) -> bool {
    ["alpaca:", "kraken-equities:", "merged:", "yahoo-chart:"]
        .iter()
        .any(|p| cache_key.starts_with(p))
}

fn ssr_scan_window(now: ::time::OffsetDateTime) -> (Option<::time::Date>, bool) {
    use typhoon_engine::core::market_session::{
        UsEquityPhase, UsEquitySchedule, us_equity_trade_date,
    };
    (
        us_equity_trade_date(now),
        UsEquitySchedule::NyseArca23x5
            .session_at(now)
            .is_some_and(|session| session.phase == UsEquityPhase::Core),
    )
}

fn ssr_row_has_core_price(
    row: &WatchlistRow,
    now: ::time::OffsetDateTime,
    date: ::time::Date,
) -> bool {
    row.last_price_at()
        .is_some_and(|at| at <= now && ssr_scan_window(at) == (Some(date), true))
}

impl TyphooNApp {
    /// Computed SSR (Short Sale Restriction, SEC Rule 201) state machine —
    /// ADR-120's "next free extension". Every ~30s wall clock:
    ///
    /// - once per ET trade date, purge estimates whose restriction window ended
    ///   (trigger day + next trading day, holiday-aware);
    /// - during regular US hours, flag a possible restriction when a US-equity
    ///   row trades ≥10% below its prior close. The listing market, not this
    ///   estimate, determines whether Rule 201 is actually triggered.
    ///
    /// Writes run on a blocking worker (never the render thread); the BG
    /// regulatory refresh re-reads the table each cycle, so chart-header and
    /// watchlist badges pick new flags up without extra plumbing.
    pub(super) fn tick_ssr_scan(&mut self) {
        let now_utc = ::time::OffsetDateTime::now_utc();
        let now_s = now_utc.unix_timestamp();
        if now_s - self.last_ssr_scan_s < 30 {
            return;
        }
        self.last_ssr_scan_s = now_s;
        let Some(cache) = self.cache.clone() else {
            return;
        };
        let (Some(trade_date), core_session_possible) = ssr_scan_window(now_utc) else {
            return;
        };
        let today = trade_date.to_string();
        let run_purge = self.ssr_purge_done_for != today;

        let mut triggered: Vec<(String, f64, f64)> = Vec::new();
        if core_session_possible {
            for row in &self.watchlist_rows {
                if !ssr_equity_cache_key(&row.cache_key)
                    || !ssr_row_has_core_price(row, now_utc, trade_date)
                {
                    continue;
                }
                if !typhoon_engine::core::regulatory_alerts::ssr_triggered(row.last, row.prev_close)
                {
                    continue;
                }
                let symbol = typhoon_engine::core::regulatory_alerts::normalize_regulatory_symbol(
                    &row.symbol,
                );
                if symbol.is_empty() {
                    continue;
                }
                // A restriction may be retriggered on its continuation day.
                // Skip only estimates already refreshed on this trade date.
                let already = self
                    .bg
                    .regulatory_alerts_by_symbol
                    .get(&symbol)
                    .is_some_and(|alerts| {
                        alerts.iter().any(|a| a.kind == "ssr" && a.as_of == today)
                    });
                if already {
                    continue;
                }
                let drop_pct = (row.last / row.prev_close - 1.0) * 100.0;
                triggered.push((symbol, drop_pct, row.prev_close));
            }
            triggered.sort_by(|a, b| a.0.cmp(&b.0));
            triggered.dedup_by(|a, b| a.0 == b.0);
        }

        if !run_purge && triggered.is_empty() {
            return;
        }
        if run_purge {
            self.ssr_purge_done_for = today.clone();
        }
        for (symbol, drop_pct, _) in &triggered {
            self.log.push_back(LogEntry::warn(format!(
                "Possible SSR: {} {:.1}% below prior close — confirm the restriction with the venue",
                symbol, drop_pct
            )));
        }
        self.rt_handle.spawn_blocking(move || {
            let Ok(conn) = cache.connection() else {
                return;
            };
            if run_purge {
                let _ = typhoon_engine::core::regulatory_alerts::purge_expired_ssr_alerts(
                    &conn, &today,
                );
            }
            for (symbol, drop_pct, prev_close) in triggered {
                let _ = typhoon_engine::core::regulatory_alerts::upsert_ssr_alert(
                    &conn, &symbol, &today, drop_pct, prev_close,
                );
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ssr_scan_rolls_expiry_at_trade_date_end_but_only_triggers_in_core() {
        use typhoon_engine::core::datetime::{parse_iso_date, parse_rfc3339};
        for (instant, date, can_trigger) in [
            ("2026-12-07T02:05:00Z", "2026-12-07", false), // Sunday overnight
            ("2026-12-07T14:29:59Z", "2026-12-07", false),
            ("2026-12-07T14:30:00Z", "2026-12-07", true),
            ("2026-12-07T21:00:00Z", "2026-12-07", false),
            ("2026-12-08T00:59:59Z", "2026-12-07", false),
            ("2026-12-08T01:00:00Z", "2026-12-08", false),
            ("2026-12-08T02:00:00Z", "2026-12-08", false),
            ("2026-12-24T18:00:00Z", "2026-12-24", false), // 13:00 ET early close
        ] {
            assert_eq!(
                ssr_scan_window(parse_rfc3339(instant).unwrap()),
                (Some(parse_iso_date(date).unwrap()), can_trigger),
                "{instant}"
            );
        }
    }

    #[test]
    fn ssr_scope_is_us_equity_sources_only() {
        assert!(ssr_equity_cache_key("alpaca:AAPL:1Day"));
        assert!(ssr_equity_cache_key("kraken-equities:WOK:1Day"));
        assert!(ssr_equity_cache_key("merged:HUBC:1Day"));
        assert!(ssr_equity_cache_key("yahoo-chart:TSLA:1Day"));
        assert!(!ssr_equity_cache_key("kraken:BTCUSD:1Day"));
        assert!(!ssr_equity_cache_key("kraken-futures:PI_XBTUSD:1Day"));
    }

    #[test]
    fn ssr_does_not_reuse_an_overnight_or_untimed_price_after_the_bell() {
        use typhoon_engine::core::datetime::{TimestampExt, parse_rfc3339};
        let at = |utc| parse_rfc3339(utc).unwrap();
        let now = at("2026-12-08T14:31:00Z");
        let (date, true) = ssr_scan_window(now) else {
            panic!("core fixture")
        };
        let date = date.unwrap();
        let mut row = typhoon_engine::core::watchlist::empty_watchlist_row("AAPL");
        assert!(!ssr_row_has_core_price(&row, now, date));
        for invalid in [
            "2026-12-07T20:59:00Z",
            "2026-12-08T02:30:00Z",
            "2026-12-08T14:29:59Z",
            "2026-12-08T14:31:00.001Z",
        ] {
            row.last_price_at_ns = at(invalid).unix_nanos_i64();
            assert!(!ssr_row_has_core_price(&row, now, date));
        }
        row.last_price_at_ns = at("2026-12-08T14:30:00Z").unix_nanos_i64();
        assert!(ssr_row_has_core_price(&row, now, date));
    }
}
