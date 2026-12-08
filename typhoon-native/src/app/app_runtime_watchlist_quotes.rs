use super::*;
use std::collections::{HashMap, HashSet};

#[cfg(test)]
mod tests;

fn normalize_quote_symbol(symbol: &str) -> String {
    let mut out = String::with_capacity(symbol.len());
    for b in symbol.bytes() {
        if b != b'/' {
            out.push(b.to_ascii_uppercase() as char);
        }
    }
    out.trim_end_matches(".EQ").to_string()
}

fn bare_chart_symbol(symbol: &str) -> String {
    let mut s = symbol.replace('/', "");
    s.make_ascii_uppercase();
    let mut it = s.rsplit(':');
    let last = it.next().unwrap_or("");
    let is_tf = matches!(
        last,
        "1MIN" | "5MIN" | "15MIN" | "30MIN" | "1HOUR" | "4HOUR" | "1DAY" | "1WEEK" | "1MONTH"
    );
    if is_tf {
        it.next()
            .unwrap_or(last)
            .trim_end_matches(".EQ")
            .to_string()
    } else {
        s.trim_end_matches(".EQ").to_string()
    }
}

fn quote_symbol_alias_matches(chart_symbol: &str, row_symbol: &str) -> bool {
    if row_symbol.is_empty() {
        return false;
    }
    let bare = bare_chart_symbol(chart_symbol);
    !bare.is_empty() && (bare.contains(row_symbol) || row_symbol.contains(bare.as_str()))
}

fn merge_watchlist_refresh_row(
    row: &mut WatchlistRow,
    previous: &WatchlistRow,
    now: ::time::OffsetDateTime,
    kraken_enabled: bool,
    xstock_universe: Option<&HashSet<String>>,
) {
    use typhoon_engine::core::market_session::{
        UsEquityPhase, UsEquitySchedule, us_equity_trade_date,
    };
    use typhoon_engine::core::watchlist::extended_watchlist_change_pct;

    let has_last = row.last.is_finite() && row.last > 0.0;
    let last_at = row.last_price_at();
    let previous_at = previous.last_price_at();
    if kraken_enabled
        && (!has_last || last_at.is_none() || last_at < previous_at)
        && row.extended_comparison_pct().is_none()
        && previous.extended_comparison_pct().is_some()
        && super::app_runtime_support::kraken_xstocks_weekend_closed_at(now)
        && (row.symbol.to_ascii_uppercase().ends_with(".EQ")
            || xstock_universe
                .is_some_and(|symbols| symbols.contains(&row.symbol.to_ascii_uppercase())))
    {
        *row = previous.clone();
        return;
    }

    if !has_last || last_at < previous_at {
        // Keep the newer execution together with its provider timestamp, but
        // use the refresh's own reference prices. A missing reference stays
        // missing rather than resurrecting the previous extended-hours badge.
        row.last = previous.last;
        row.last_price_at_ns = previous.last_price_at_ns;
        if previous_at.is_some() && last_at.is_none() && row.regular_close_price().is_none() {
            // A cache row's previous candle is not a provider's prior daily
            // close and must not be used with the retained execution (SSR).
            row.prev_close = 0.0;
        }
        (row.change, row.change_pct) = if row.prev_close.is_finite() && row.prev_close > 0.0 {
            let change = row.last - row.prev_close;
            (change, change / row.prev_close * 100.0)
        } else {
            (0.0, 0.0)
        };
        let in_core = UsEquitySchedule::NyseArca23x5
            .session_at(now)
            .is_some_and(|session| session.phase == UsEquityPhase::Core);
        let same_trade_date =
            previous_at.is_some_and(|at| us_equity_trade_date(at) == us_equity_trade_date(now));
        row.ext_change_pct = if same_trade_date {
            extended_watchlist_change_pct(row.last, row.regular_close, in_core)
        } else {
            0.0
        };
    }

    if previous.live_quote_at > row.live_quote_at {
        row.live_bid = previous.live_bid;
        row.live_ask = previous.live_ask;
        row.live_bid_size = previous.live_bid_size;
        row.live_ask_size = previous.live_ask_size;
        row.live_quote_at = previous.live_quote_at;
    }
}

fn apply_watchlist_row_to_chart(
    chart: &mut ChartState,
    row: &WatchlistRow,
    weekend_closed: bool,
    now: ::time::OffsetDateTime,
) {
    if row.prev_close > 0.0 {
        chart.prev_daily_close = row.prev_close;
    }
    let us_equity = chart.uses_us_equity_bars();
    let provider_close = row.regular_close_price();
    let show_extended_move = if us_equity {
        row.extended_comparison_pct().is_some()
    } else {
        row.ext_change_pct.is_finite() && row.ext_change_pct.abs() > 0.001
    };
    if show_extended_move && row.last.is_finite() && row.last > 0.0 {
        let ext_price = row.last;
        if !chart.ext_active || (us_equity && provider_close != Some(chart.ext_open)) {
            // Only a legacy non-NMS overlay may synthesize its anchor
            // from cached bars. An NMS overnight print is not a regular close.
            let regular_close = provider_close
                .unwrap_or_else(|| chart.bars.last().map(|bar| bar.close).unwrap_or(ext_price));
            chart.ext_open = regular_close;
            chart.ext_high = ext_price.max(regular_close);
            chart.ext_low = ext_price.min(regular_close);
            chart.ext_close = ext_price;
            chart.ext_active = true;
        } else {
            chart.ext_close = ext_price;
            chart.ext_high = chart.ext_high.max(ext_price);
            chart.ext_low = chart.ext_low.min(ext_price);
        }
    } else if us_equity || !weekend_closed {
        chart.ext_active = false;
    }

    if chart.fresh_live_quote_mid_at(now).is_none() {
        if us_equity {
            if let Some(at) = row.last_price_at() {
                chart.apply_equity_forming_price_update(row.last, at, now);
            }
        } else if !chart.ext_active {
            chart.apply_forming_price_update(row.last);
        }
    }
}

impl TyphooNApp {
    pub(super) fn tick_watchlist_quote_refresh(&mut self, now_instant: std::time::Instant) {
        // Watchlist quotes used to be fetched only when the user manually added a
        // symbol, so a session-restored watchlist sat empty ("No cached data …
        // never") until poked. Refresh once on startup (auto_refresh_at == None)
        // and every 30s after. The GetWatchlistQuotes handler enriches from Yahoo
        // even with no broker connected, so this also works offline / on weekends.
        if self.cache_loaded && !self.user_watchlist.is_empty() {
            // Intraday: refresh every 30s. While the xStocks market is closed for the
            // weekend, watchlist quotes are static (no new prints), so stop re-polling
            // Yahoo every 30s — refresh only on a slow safety heartbeat or when the
            // watchlist set itself changes (symbol added/removed). Friday's last
            // after-hours snapshot is retained for display in the meantime.
            let interval = if super::app_runtime_support::kraken_xstocks_weekend_closed_now() {
                std::time::Duration::from_secs(300)
            } else {
                std::time::Duration::from_secs(30)
            };
            let watchlist_changed =
                self.watchlist_quotes_fetched_count != self.user_watchlist.len();
            let due = watchlist_changed
                || self
                    .watchlist_auto_refresh_at
                    .map(|t| now_instant.duration_since(t) >= interval)
                    .unwrap_or(true);
            if due {
                self.watchlist_auto_refresh_at = Some(now_instant);
                self.watchlist_quotes_fetched_count = self.user_watchlist.len();
                let _ = self.broker_tx.send(BrokerCmd::GetWatchlistQuotes {
                    symbols: self.user_watchlist.clone(),
                });
            }
        }
    }

    pub(super) fn handle_watchlist_quotes(&mut self, mut rows: Vec<WatchlistRow>) {
        // Use the full watchlist symbol for price reconciliation: the chart alias
        // index deliberately equates symbols like AAPL and AAPL.EQ, but a snapshot
        // from one must not inherit the other instrument's previous price.
        let existing_good: HashMap<String, &WatchlistRow> = self
            .watchlist_rows
            .iter()
            .filter(|row| row.last.is_finite() && row.last > 0.0)
            .map(|row| (row.symbol.to_ascii_uppercase(), row))
            .collect();
        let now = ::time::OffsetDateTime::now_utc();
        self.watchlist_last_update_ts = now.unix_timestamp();

        // Note: previous KV persist attempt here cloned rows + spawned blocking to_string,
        // but the actual put_kv_dedup was never called (commented). Removed to eliminate
        // unnecessary clone/alloc on every live watchlist quote update. Re-add via cmd
        // channel if real persistence needed.

        let kraken_weekend_closed = self.kraken_enabled
            && super::app_runtime_support::kraken_xstocks_weekend_closed_at(now);
        let xstock_universe = self
            .kraken_scrape_xstocks
            .then_some(&self.kraken_equity_universe_set);

        for row in &mut rows {
            if let Some(existing) = existing_good.get(&row.symbol.to_ascii_uppercase()) {
                merge_watchlist_refresh_row(
                    row,
                    existing,
                    now,
                    self.kraken_enabled,
                    xstock_universe,
                );
            }
        }

        // Exact chart dispatch reuses the maintained O(1) index. The partial
        // contains fallback scans only for rare aliases such as BTC/BTCUSD.
        let mut row_symbols: HashSet<String> = HashSet::with_capacity(rows.len());
        for row in &rows {
            if row.last <= 0.0 {
                continue;
            }
            let row_symbol = normalize_quote_symbol(&row.symbol);
            if row_symbol.is_empty() {
                continue;
            }
            row_symbols.insert(row_symbol.clone());

            if let Some(indices) = self.chart_by_bare.get(&row_symbol) {
                for &chart_index in indices {
                    if let Some(chart) = self.charts.get_mut(chart_index) {
                        apply_watchlist_row_to_chart(chart, row, kraken_weekend_closed, now);
                    }
                }
            } else {
                for chart in &mut self.charts {
                    if quote_symbol_alias_matches(&chart.symbol, &row_symbol) {
                        apply_watchlist_row_to_chart(chart, row, kraken_weekend_closed, now);
                    }
                }
            }
        }

        // Route to world indices / forex windows if open. The old disabled block rebuilt vectors
        // with per-row uppercase allocation; keep this path cheap and single-pass when visible.
        if self.show_world_indices || self.show_forex_matrix {
            static INDICES: std::sync::LazyLock<HashSet<&'static str>> =
                std::sync::LazyLock::new(|| {
                    [
                        "DIA", "SPY", "QQQ", "IWM", "EFA", "EEM", "VGK", "EWJ", "FXI", "EWZ",
                        "GLD", "SLV", "USO", "TLT", "UUP", "BTCUSD",
                    ]
                    .into_iter()
                    .collect()
                });
            static FOREX: std::sync::LazyLock<HashSet<&'static str>> =
                std::sync::LazyLock::new(|| {
                    [
                        "EURUSD", "GBPUSD", "USDJPY", "USDCHF", "AUDUSD", "NZDUSD", "USDCAD",
                        "EURGBP", "EURJPY", "GBPJPY",
                    ]
                    .into_iter()
                    .collect()
                });
            let mut idx_rows: Vec<WatchlistRow> = Vec::new();
            let mut fx_rows: Vec<WatchlistRow> = Vec::new();
            for row in &rows {
                let sym_upper = normalize_quote_symbol(&row.symbol);
                if self.show_world_indices && INDICES.contains(sym_upper.as_str()) {
                    idx_rows.push(row.clone());
                }
                if self.show_forex_matrix && FOREX.contains(sym_upper.as_str()) {
                    fx_rows.push(row.clone());
                }
            }
            if !idx_rows.is_empty() {
                self.world_indices_data = idx_rows;
            }
            if !fx_rows.is_empty() {
                self.forex_pairs_data = fx_rows;
            }
        }

        // Reuse the maintained O(1) position indices instead of cloning all map
        // keys and rebuilding normalized asset tails on every quote snapshot.
        let watchlist_updates_position = row_symbols.iter().any(|symbol| {
            self.kr_positions_by_symbol.contains_key(symbol)
                || self.kr_position_asset_tails.contains(symbol)
        });
        self.watchlist_rows = rows;
        self.rebuild_watchlist_live_index();

        // Watchlist quotes are the freshest equity valuation input during extended hours. Reprice
        // Kraken Securities balances from them so Positions/Cur does not lag by iapi's delayed feed.
        self.refresh_kraken_position_costs();
        if watchlist_updates_position {
            self.positions_last_update_ts = ::time::OffsetDateTime::now_utc().unix_timestamp();
        }
    }
}
