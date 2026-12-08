use super::*;
use crate::app::app_runtime_support::is_routine_market_data_status;
use typhoon_engine::core::datetime::TimestampExt;

/// Normalise a raw symbol to the ticker to subscribe on Alpaca's market-data WS,
/// or `None` if it shouldn't be (Kraken xStock, crypto, or non-equity form).
/// Kraken xStocks (the `.EQ` form, or any universe member while scraping) ride
/// the Kraken quote feed — subscribing them to Alpaca too would pull a parallel,
/// possibly different-scale quote (e.g. WOK) into the same chart/watchlist row.
pub(super) fn alpaca_quote_symbol_eligible(
    raw: &str,
    scrape_xstocks: bool,
    xstock_universe: &std::collections::HashSet<String>,
) -> Option<String> {
    let bare = bare_symbol_from_key(raw)
        .replace('/', "")
        .to_ascii_uppercase();
    let s = bare.trim_end_matches(".EQ").to_string();
    if bare.ends_with(".EQ") || (scrape_xstocks && xstock_universe.contains(&s)) {
        return None;
    }
    // US-equity tickers: 1–5 letters (+ optional .CLASS); skip crypto (BTCUSD…)
    // and anything non-alphabetic.
    let base = s.split('.').next().unwrap_or(&s);
    let looks_equity = !base.is_empty()
        && base.len() <= 5
        && base.chars().all(|c| c.is_ascii_alphabetic())
        && !(s.ends_with("USD") && s.len() <= 8);
    looks_equity.then_some(s)
}

impl TyphooNApp {
    pub(super) fn tick_positions_orders_refresh(&mut self, now_instant: std::time::Instant) {
        // Positions/orders are trading-critical UI, not five-minute background
        // metadata. Reconcile them periodically without tying the cadence to the
        // broad cache refresh loop; the dispatch timestamp prevents per-frame spam
        // if a broker response is slow.
        let positions_due = self
            .positions_auto_refresh_at
            .map(|t| now_instant.duration_since(t) >= std::time::Duration::from_secs(30))
            .unwrap_or(true);
        if positions_due {
            let mut requested = false;
            if self.alpaca_enabled && self.broker_connected {
                let _ = self.broker_tx.send(BrokerCmd::GetPositions);
                let _ = self.broker_tx.send(BrokerCmd::GetOrders);
                // Recent fills were fetched only at connect, so a fill landing
                // mid-session never reached the Recent Fills panel or the chart
                // buy/sell arrows when the trade-updates WS was down. Reconcile
                // them on the same 30s cadence as positions/orders.
                let _ = self.broker_tx.send(BrokerCmd::GetActivities { limit: 100 });
                requested = true;
            }
            if self.kraken_enabled && self.kraken_connected {
                let _ = self.broker_tx.send(BrokerCmd::KrakenGetBalance);
                let _ = self.broker_tx.send(BrokerCmd::KrakenGetPositions);
                let _ = self.broker_tx.send(BrokerCmd::KrakenFetchOpenOrders);
                requested = true;
            }
            if requested {
                self.positions_auto_refresh_at = Some(now_instant);
            }
        }

        // Market clock: the US-equities session string ("PRE-MARKET · Core in 1h
        // 20m", "OPEN · closes in …", "CLOSED · opens in …") is formatted
        // broker-side with the countdown baked in at fetch time. Fetched only on
        // connect, it freezes — a status shown hours after connect counts down from
        // the connect-time snapshot (e.g. a stale "opens in 10h 30m" on a morning
        // when core open is ~1h away). Re-fetch on a 60s cadence so the minute-
        // granularity countdown stays within a minute of truth. Alpaca's /v2/clock
        // is a trivial endpoint, so 1 req/min is negligible.
        if self.alpaca_enabled && self.broker_connected {
            let clock_due = self
                .market_clock_refresh_at
                .map(|t| now_instant.duration_since(t) >= std::time::Duration::from_secs(60))
                .unwrap_or(true);
            if clock_due {
                let _ = self.broker_tx.send(BrokerCmd::GetMarketClock);
                self.market_clock_refresh_at = Some(now_instant);
            }
        }

        // Account snapshot: equity / buying power / margins were fetched only on
        // connect, so the headline Equity froze while the derived Open P/L kept
        // updating per-frame. Refresh on a 10s cadence so equity tracks fills and
        // mark-price moves. /v2/account is a trivial endpoint (~6 req/min).
        if self.alpaca_enabled && self.broker_connected {
            let account_due = self
                .account_refresh_at
                .map(|t| now_instant.duration_since(t) >= std::time::Duration::from_secs(10))
                .unwrap_or(true);
            if account_due {
                let _ = self.broker_tx.send(BrokerCmd::GetAccount);
                self.account_refresh_at = Some(now_instant);
            }
        }

        self.tick_alpaca_quote_subscription(now_instant);
    }

    /// Keep the Alpaca market-data WS subscribed to exactly the symbols on screen
    /// (positions + watchlist + active chart). Sends an updated set only when it
    /// changes, throttled to 2s, so re-subscription is cheap. The processor lazily
    /// opens the single WS on the first send.
    pub(super) fn tick_alpaca_quote_subscription(&mut self, now_instant: std::time::Instant) {
        if !self.alpaca_enabled || !self.broker_connected {
            return;
        }
        let base_throttle_s = if let Some(hit) = self.alpaca_sub_limit_hit_at {
            if now_instant.duration_since(hit) < std::time::Duration::from_secs(300) {
                10 // back off re-subs after limit hit
            } else {
                2
            }
        } else {
            2
        };
        let throttled = self.alpaca_quote_sub_at.is_some_and(|t| {
            now_instant.duration_since(t) < std::time::Duration::from_secs(base_throttle_s)
        });
        if throttled {
            return;
        }
        // Mark the check time up front so the set is only recomputed/hashed every
        // 2s while stable (not every frame).
        self.alpaca_quote_sub_at = Some(now_instant);
        let symbols = self.alpaca_quote_subscription_symbols();
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        std::hash::Hash::hash(&symbols, &mut hasher);
        let sig = std::hash::Hasher::finish(&hasher);
        if self.alpaca_quote_sub_sig == Some(sig) {
            return; // unchanged
        }
        let _ = self
            .broker_tx
            .send(BrokerCmd::AlpacaStreamQuotes { symbols });
        self.alpaca_quote_sub_sig = Some(sig);
    }

    /// The equity symbols that should have a live Alpaca quote: open positions +
    /// watchlist + the active chart, normalised to bare uppercase tickers, crypto
    /// excluded (that rides Kraken), deduped and sorted (stable signature), capped.
    fn alpaca_quote_subscription_symbols(&self) -> Vec<String> {
        let mut set: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        let scrape_xstocks = self.kraken_enabled && self.kraken_scrape_xstocks;
        let xstock_universe = &self.kraken_equity_universe_set;
        let mut push = |raw: &str| {
            if let Some(s) = alpaca_quote_symbol_eligible(raw, scrape_xstocks, xstock_universe) {
                set.insert(s);
            }
        };
        for p in &self.live_positions {
            push(&p.symbol);
        }
        for r in &self.watchlist_rows {
            push(&r.symbol);
        }
        if let Some(chart) = self.charts.get(self.active_tab) {
            push(&chart.symbol);
        }
        let base_cap = match self.alpaca_market_data_feed.as_deref() {
            Some("sip") | Some("SIP") => 100,
            Some("iex") | Some("IEX") | None => 30,
            _ => 30,
        };
        let cap = if let Some(hit) = self.alpaca_sub_limit_hit_at {
            if std::time::Instant::now().duration_since(hit) < std::time::Duration::from_secs(300) {
                base_cap.min(20) // temporarily tighter after recent limit hit
            } else {
                base_cap
            }
        } else {
            base_cap
        };
        set.into_iter().take(cap).collect()
    }

    pub(super) fn handle_order_result(&mut self, msg: String) {
        // Compact pass completion — manual or auto. Mark scheduler idle and
        // record the timestamp so the cadence gate counts this run.
        // The Compact handler also emits per-200-row progress lines starting
        // with "Compact: " — those are not completions.
        if msg.starts_with("Compact complete:") {
            self.auto_compact_in_progress = false;
            self.auto_compact_started_ms = 0;
            self.auto_compact_last_run_ms = ::time::OffsetDateTime::now_utc().unix_millis();
            self.sync_preferences_save();
        }

        // Only refresh positions after actual trade operations (not every log message).
        // OrderResult is used for many non-trade messages (backfill, etc.)
        // that would spam GetPositions → HTTP 429 Too Many Requests.
        let msg_lc = msg.to_ascii_lowercase();
        let is_trade = msg_lc.contains("filled")
            || msg_lc.contains("order")
            || msg_lc.contains("closed")
            || msg_lc.contains("cancelled");
        if is_trade && self.alpaca_enabled && self.broker_connected {
            let _ = self.broker_tx.send(BrokerCmd::GetPositions);
            let _ = self.broker_tx.send(BrokerCmd::GetOrders);
        }
        if is_trade && self.kraken_enabled && self.kraken_connected && msg_lc.contains("kraken") {
            let _ = self.broker_tx.send(BrokerCmd::KrakenGetPositions);
            let _ = self.broker_tx.send(BrokerCmd::KrakenGetBalance);
        }

        if msg_lc.starts_with("kraken l3:") || msg_lc.contains("kraken l3 streamer") {
            self.kraken_l3_status = msg.clone();
        }

        if msg_lc.contains("limit")
            || msg_lc.contains("406")
            || msg_lc.contains("subscription limit")
        {
            self.alpaca_sub_limit_hit_at = Some(std::time::Instant::now());
        }
        if msg.contains("subscribed") || msg.contains("subscription") {
            // Ack received: assume recovery possible
            if let Some(hit) = self.alpaca_sub_limit_hit_at {
                if std::time::Instant::now().duration_since(hit)
                    > std::time::Duration::from_secs(30)
                {
                    self.alpaca_sub_limit_hit_at = None;
                }
            }
        }

        // Track BARDATA progress.
        if msg.starts_with("BARDATA:") {
            self.bardata_log.push_back(msg.clone());
            while self.bardata_log.len() > 200 {
                self.bardata_log.pop_front();
            }
            // Count any finished fetch (success, error, or empty) as completed.
            if msg.contains("bars stored")
                || msg.contains("complete")
                || msg.contains("failed")
                || msg.contains("no bars")
            {
                self.bardata_completed += 1;
            }
        }

        // ADR-094: Use Trade log level and toast for fills.
        if is_trade {
            self.log.push_back(LogEntry::trade(&msg));
            self.push_toast(
                msg,
                egui::Color32::from_rgb(80, 220, 120),
                std::time::Duration::from_secs(5),
                false,
            );
        } else if is_routine_market_data_status(&msg) {
            tracing::debug!("{}", msg);
        } else {
            let lower = msg.to_ascii_lowercase();
            if lower.contains("stream connected")
                || lower.contains("ws connected")
                || lower.contains("auth ready")
            {
                self.push_connection_toast(msg.clone(), true);
            } else if lower.contains("stream disconnected")
                || lower.contains("stream failed")
                || lower.contains("ws error")
                || lower.contains("ws limit")
                || lower.contains("rejected")
            {
                self.push_connection_toast(msg.clone(), false);
            }
            self.log.push_back(LogEntry::info(msg));
        }
    }
}

#[cfg(test)]
mod alpaca_quote_eligibility_tests {
    use super::alpaca_quote_symbol_eligible;
    use std::collections::HashSet;

    #[test]
    fn excludes_xstocks_and_crypto_keeps_plain_equities() {
        let universe: HashSet<String> = ["WOK", "AAPL"].iter().map(|s| s.to_string()).collect();

        // Plain Alpaca equity Kraken doesn't tokenize ⇒ subscribe.
        assert_eq!(
            alpaca_quote_symbol_eligible("HKIT", true, &universe),
            Some("HKIT".to_string())
        );
        // Kraken xStock chart symbol (.EQ form) ⇒ excluded.
        assert_eq!(
            alpaca_quote_symbol_eligible("kraken:WOK.EQ:1Day", true, &universe),
            None
        );
        // Bare universe member while scraping ⇒ excluded (rides Kraken).
        assert_eq!(alpaca_quote_symbol_eligible("AAPL", true, &universe), None);
        // …but if xStock scraping is off, that ticker is a normal Alpaca equity.
        assert_eq!(
            alpaca_quote_symbol_eligible("AAPL", false, &universe),
            Some("AAPL".to_string())
        );
        // Crypto rides Kraken ⇒ excluded.
        assert_eq!(
            alpaca_quote_symbol_eligible("BTCUSD", true, &universe),
            None
        );
    }
}
