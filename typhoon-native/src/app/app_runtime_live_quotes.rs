use super::*;
use typhoon_engine::core::datetime::TimestampExt;

enum WatchlistLivePrice {
    Mid,
    EquityTrade {
        price: Option<f64>,
        at: ::time::OffsetDateTime,
    },
}

fn apply_watchlist_live_price(row: &mut WatchlistRow, mid: f64, last: WatchlistLivePrice) {
    use typhoon_engine::core::market_session::{UsEquityPhase, UsEquitySchedule};
    use typhoon_engine::core::watchlist::extended_watchlist_change_pct;

    let (price, at_ns, equity_extended) = match last {
        WatchlistLivePrice::Mid => (mid, None, None),
        // A quote supplies book state but not a new equity execution.
        WatchlistLivePrice::EquityTrade { price: None, .. } => return,
        WatchlistLivePrice::EquityTrade {
            price: Some(price),
            at,
        } => {
            let Some(at_ns) = at.unix_nanos_i64() else {
                return;
            };
            if row
                .last_price_at_ns
                .is_some_and(|previous| previous > at_ns)
            {
                return;
            }
            let extended = UsEquitySchedule::NyseArca23x5
                .session_at(at)
                .is_some_and(|session| session.phase != UsEquityPhase::Core);
            (price, Some(at_ns), Some(extended))
        }
    };
    if !price.is_finite() || price <= 0.0 {
        return;
    }
    row.last = price;
    row.last_price_at_ns = at_ns;
    if row.prev_close.is_finite() && row.prev_close > 0.0 {
        row.change = price - row.prev_close;
        row.change_pct = row.change / row.prev_close * 100.0;
    }
    if let Some(extended) = equity_extended {
        row.ext_change_pct = extended_watchlist_change_pct(price, row.regular_close, !extended);
    }
}

#[cfg(test)]
#[test]
fn alpaca_watchlist_execution_updates_the_extended_comparison() {
    use typhoon_engine::core::datetime::parse_rfc3339;
    use typhoon_engine::core::watchlist::empty_watchlist_row;

    let at = parse_rfc3339("2026-12-08T02:15:00.900Z").unwrap();
    let mut row = empty_watchlist_row("AAPL");
    row.last = 106.0;
    row.prev_close = 99.0;
    row.regular_close = 100.0;
    row.ext_change_pct = 6.0;
    let tick = |price, at| WatchlistLivePrice::EquityTrade { price, at };

    apply_watchlist_live_price(&mut row, 98.0, tick(Some(98.0), at));
    apply_watchlist_live_price(&mut row, 106.0, tick(None, at));
    assert_eq!(row.last, 98.0);
    assert_eq!(row.regular_close, 100.0);
    assert!((row.extended_comparison_pct().unwrap() + 2.0).abs() < 1e-12);

    let older = parse_rfc3339("2026-12-08T02:15:00.100Z").unwrap();
    apply_watchlist_live_price(&mut row, 102.0, tick(Some(102.0), older));
    assert_eq!(row.last, 98.0);
    assert_eq!(row.last_price_at(), Some(at));

    let core = parse_rfc3339("2026-12-08T14:30:00Z").unwrap();
    apply_watchlist_live_price(&mut row, 105.0, tick(Some(105.0), core));
    assert_eq!(row.last, 105.0);
    assert_eq!(row.extended_comparison_pct(), None);
}

fn fresh_alpaca_event_time(
    now: ::time::OffsetDateTime,
    at: Option<::time::OffsetDateTime>,
) -> Option<::time::OffsetDateTime> {
    use ::time::SignedDuration;
    use typhoon_engine::core::market_session::UsEquitySchedule;
    let session = UsEquitySchedule::NyseArca23x5.session_at(now)?;
    at.filter(|event| {
        let age = now - *event;
        (-SignedDuration::seconds(2)..SignedDuration::seconds(30)).contains(&age)
            && session.opens_at <= *event
            && *event < session.closes_at
    })
}

#[cfg(test)]
#[test]
fn alpaca_live_price_requires_a_fresh_event_in_the_current_exchange_session() {
    use typhoon_engine::core::datetime::parse_rfc3339;
    let stamp = |utc| parse_rfc3339(utc).unwrap();
    let now = stamp("2026-12-08T02:00:04Z");
    assert!(fresh_alpaca_event_time(now, None).is_none());
    for invalid in [
        "2026-12-08T01:59:59Z",
        "2026-12-08T02:00:07Z",
        "2026-12-08T01:00:00Z",
    ] {
        assert!(
            fresh_alpaca_event_time(now, Some(stamp(invalid))).is_none(),
            "{invalid}"
        );
    }
    let open = stamp("2026-12-08T02:00:00Z");
    assert_eq!(fresh_alpaca_event_time(now, Some(open)), Some(open));
    let clock_skew = stamp("2026-12-08T02:00:06Z");
    assert_eq!(
        fresh_alpaca_event_time(now, Some(clock_skew)),
        Some(clock_skew)
    );
    let later = stamp("2026-12-08T02:00:30Z");
    assert!(fresh_alpaca_event_time(later, Some(open)).is_none());
}

impl TyphooNApp {
    pub(super) fn handle_broker_quote(
        &mut self,
        symbol: String,
        bid: f64,
        ask: f64,
        last: f64,
        event_at: Option<::time::OffsetDateTime>,
    ) {
        self.log.push_back(LogEntry::info(format!(
            "{}: bid {} ask {} last {}",
            symbol,
            format_price(bid),
            format_price(ask),
            format_price(last)
        )));
        if last <= 0.0 || !last.is_finite() {
            return;
        }

        let bare = bare_symbol_from_key(&symbol);
        let now = ::time::OffsetDateTime::now_utc();
        let at = fresh_alpaca_event_time(now, event_at);
        let apply = |chart: &mut ChartState| {
            if bare.contains('/') {
                chart.apply_forming_price_update(last);
            } else if let Some(at) = at {
                chart.apply_equity_forming_price_update(last, at, now);
            }
        };
        let wanted = bare
            .replace('/', "")
            .trim_end_matches(".EQ")
            .trim_end_matches(".eq")
            .to_ascii_uppercase();
        if let Some(idxs) = self.chart_by_bare.get(&wanted) {
            for &i in idxs {
                if let Some(chart) = self.charts.get_mut(i) {
                    apply(chart);
                }
            }
        } else {
            // fallback fuzzy for legacy keys (rare)
            for chart in &mut self.charts {
                let chart_sym = chart.symbol.replace('/', "").to_ascii_uppercase();
                if !wanted.is_empty()
                    && !chart_sym.is_empty()
                    && (chart_sym.contains(&wanted) || wanted.contains(&chart_sym))
                {
                    apply(chart);
                }
            }
        }
    }

    /// Real-time Alpaca market-data L1 (rich with sizes from WS).
    /// Updates charts and watchlist with bid/ask (sizes logged for richer view).
    pub(super) fn handle_alpaca_quote(
        &mut self,
        q: typhoon_engine::broker::protocol::AlpacaQuoteData,
    ) {
        let now = ::time::OffsetDateTime::now_utc();
        let Some(at) = fresh_alpaca_event_time(now, q.event_at) else {
            // Delayed/replayed prints and closed-bar confirmations are not a
            // fresh top of book. In particular, receipt after the pause does
            // not make an older execution part of the new forming bar.
            return;
        };
        if (q.bid <= 0.0 && q.ask <= 0.0) || (!q.bid.is_finite() && !q.ask.is_finite()) {
            return;
        }
        let bid = if q.bid > 0.0 { q.bid } else { q.ask };
        let ask = if q.ask > 0.0 { q.ask } else { q.bid };
        let wanted = bare_symbol_from_key(&q.symbol)
            .replace('/', "")
            .trim_end_matches(".EQ")
            .to_ascii_uppercase();
        // O(1) via index
        if let Some(idxs) = self.chart_by_bare.get(&wanted) {
            for &i in idxs {
                if let Some(chart) = self.charts.get_mut(i) {
                    chart.apply_equity_live_quote_update(bid, ask, q.bid_size, q.ask_size, at, now);
                    // Rich L1: could store sizes in chart state if extended
                }
            }
        }
        self.apply_live_quote_to_watchlist(
            &wanted,
            bid,
            ask,
            q.bid_size,
            q.ask_size,
            WatchlistLivePrice::EquityTrade { price: q.last, at },
        );
        // High-volume L1 updates are state, not user-log events. Logging every
        // quote floods the ring buffer during the open, increases broker-drain
        // work, and buries real sync/rate-limit signals.
    }

    pub(super) fn handle_kraken_book_quote_tick(
        &mut self,
        symbol: String,
        bid: f64,
        ask: f64,
        bid_size: f64,
        ask_size: f64,
    ) {
        if bid <= 0.0 || ask <= 0.0 {
            return;
        }
        let wanted = bare_symbol_from_key(&symbol);
        if let Some(idxs) = self.chart_by_bare.get(&wanted) {
            for &i in idxs {
                if let Some(chart) = self.charts.get_mut(i) {
                    chart.apply_live_quote_update(bid, ask, bid_size, ask_size, false);
                }
            }
        }
        self.apply_live_quote_to_watchlist(
            &wanted,
            bid,
            ask,
            bid_size,
            ask_size,
            WatchlistLivePrice::Mid,
        );
    }

    /// Rich L1 from Kraken WS v2 ticker. Uses bid/ask/sizes/last + 24h for richer view.
    pub(super) fn handle_kraken_ws_ticker(
        &mut self,
        t: typhoon_engine::broker::kraken::KrakenWsTicker,
    ) {
        let bid = t.bid.unwrap_or(0.0);
        let ask = t.ask.unwrap_or(0.0);
        let last = t.last.unwrap_or((bid + ask) * 0.5);
        if last <= 0.0 || !last.is_finite() {
            return;
        }
        let wanted = bare_symbol_from_key(&t.symbol)
            .replace('/', "")
            .trim_end_matches(".EQ")
            .to_ascii_uppercase();
        if let Some(idxs) = self.chart_by_bare.get(&wanted) {
            for &i in idxs {
                if let Some(chart) = self.charts.get_mut(i) {
                    chart.apply_live_quote_update(
                        bid,
                        ask,
                        t.bid_qty.unwrap_or(0.0),
                        t.ask_qty.unwrap_or(0.0),
                        false,
                    );
                    if t.bid.is_none() && t.ask.is_none() && t.volume_24h.unwrap_or(0.0) > 0.0 {
                        // Trade-driven ticker emission (from Kraken public trades): accumulate real volume
                        let vol = t.volume_24h.unwrap_or(0.0);
                        let _ = chart.apply_forming_trade(last, vol, t.ts_ms);
                        chart.live_trade_price = last;
                        chart.live_trade_vol = vol;
                        // Use real side from public trades if present, else heuristic
                        chart.live_trade_is_buy = match &t.last_trade_side {
                            Some(s) if s.eq_ignore_ascii_case("buy") => true,
                            Some(s) if s.eq_ignore_ascii_case("sell") => false,
                            _ => last >= chart.bars.last().map(|b| b.open).unwrap_or(last),
                        };
                        chart.mark_view_changed(); // ensure MTF + single cells repaint promptly for live trade updates (priority for foreground/MTF)
                    } else {
                        chart.apply_forming_price_update(last);
                    }
                }
            }
        }

        // Stronger MTF/foreground sync priority for live trades: mark WS-fresh for *exactly the TFs that have open charts for this symbol*
        // (not just hardcoded M1/M5). This keeps focused MTF cells fresh in the scheduler when trades arrive, reducing unnecessary REST.
        if t.bid.is_none() && t.ask.is_none() && t.volume_24h.unwrap_or(0.0) > 0.0 {
            let now_ms = ::time::OffsetDateTime::now_utc().unix_millis();
            if let Some(idxs) = self.chart_by_bare.get(&wanted) {
                for &i in idxs {
                    if let Some(chart) = self.charts.get(i) {
                        let tf = chart.timeframe.label().to_string();
                        // Only boost live low-TF (M1/M5) freshness from public trades.
                        // High-TF-first tiered snapshots (bounded, staggered highest-first in ohlc_pipeline)
                        // for full-universe remain untouched. This keeps tiered high-TF priority while
                        // live low-TF MTF cells get WS-fresh skips + merged-bar ts.
                        if !matches!(tf.as_str(), "1Min" | "5Min" | "M1" | "M5") {
                            continue;
                        }
                        // Use the (possibly trade-advanced) forming bar ts as the freshness anchor.
                        let bar_ts = chart.bars.last().map(|b| b.ts_ms).unwrap_or(0);
                        let ts = t.ts_ms.unwrap_or(now_ms).max(bar_ts);
                        self.kraken_ws_fresh_until
                            .insert((wanted.clone(), tf.clone()), now_ms.max(ts));

                        // Also advance the Kraken sync cache state ts. This lets the candidate
                        // scorer (classify + focus/score) treat the live-updated low-TF MTF bar
                        // as current, giving it effective priority/boost without disturbing the
                        // high-TF-first ring for full-universe.
                        let sync_key = (wanted.clone(), tf);
                        let entry = self
                            .cached_kraken_sync_state
                            .entry(sync_key)
                            .or_insert_with(Default::default);
                        entry.last_bar_ts_s = (now_ms.max(ts) / 1000) as i64;
                        entry.write_ts_s = (now_ms / 1000) as i64;
                    }
                }
            }
        }

        self.apply_live_quote_to_watchlist(
            &wanted,
            bid,
            ask,
            t.bid_qty.unwrap_or(0.0),
            t.ask_qty.unwrap_or(0.0),
            WatchlistLivePrice::Mid,
        );
        // Incremental trade volume from public Kraken trades to watchlist row (O(1))
        if t.volume_24h.unwrap_or(0.0) > 0.0 {
            if let Some(&idx) = self.watchlist_by_bare.get(&wanted) {
                if let Some(row) = self.watchlist_rows.get_mut(idx) {
                    row.volume += t.volume_24h.unwrap_or(0.0);
                }
            }
        }
        // Log richer L1 occasionally (volume etc.)
        if t.volume_24h.unwrap_or(0.0) > 0.0 {
            self.log.push_back(LogEntry::info(format!(
                "Kraken L1 ticker {}: last {} vol24h {}",
                wanted,
                format_price(last),
                format_price(t.volume_24h.unwrap_or(0.0))
            )));
        }
    }

    pub(super) fn handle_kraken_equity_quote(
        &mut self,
        ticker: typhoon_engine::broker::kraken::KrakenEquityTicker,
    ) {
        if !self.kraken_enabled {
            return;
        }
        let weekend_closed = super::app_runtime_support::kraken_xstocks_weekend_closed_now();
        let symbol = ticker.symbol.to_ascii_uppercase();
        let last = ticker.price;
        if last <= 0.0 || !last.is_finite() {
            return;
        }

        let received_at_ms = ::time::OffsetDateTime::now_utc().unix_millis();
        self.kraken_equity_quote_meta.insert(
            symbol.clone(),
            KrakenEquityQuoteMeta {
                received_at_ms,
                quote_time_ms: ticker.time_ms,
                delayed: ticker.delayed,
                price: last,
            },
        );

        let wanted = bare_symbol_from_key(&symbol)
            .replace('/', "")
            .trim_end_matches(".EQ")
            .to_ascii_uppercase();
        if let Some(idxs) = self.chart_by_bare.get(&wanted) {
            for &i in idxs {
                if let Some(chart) = self.charts.get_mut(i) {
                    let realtime_fresh = !chart.live_quote_delayed
                        && chart
                            .live_quote_at
                            .is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(30));
                    if !weekend_closed && !(ticker.delayed && realtime_fresh) {
                        chart.apply_live_quote_update(
                            ticker.bid,
                            ticker.ask,
                            0.0,
                            0.0,
                            ticker.delayed,
                        );
                    }
                }
            }
        } else {
            // fallback (rare norm diff)
            for chart in &mut self.charts {
                let chart_bare = chart.symbol.replace('/', "").to_ascii_uppercase();
                if chart_bare.contains(&wanted) {
                    let realtime_fresh = !chart.live_quote_delayed
                        && chart
                            .live_quote_at
                            .is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(30));
                    if !weekend_closed && !(ticker.delayed && realtime_fresh) {
                        chart.apply_live_quote_update(
                            ticker.bid,
                            ticker.ask,
                            0.0,
                            0.0,
                            ticker.delayed,
                        );
                    }
                }
            }
        }

        let key = bare_symbol_from_key(&symbol)
            .replace("/", "")
            .trim_end_matches(".EQ")
            .trim_end_matches(".eq")
            .to_ascii_uppercase();
        let quote_updates_position = self.kr_positions_by_symbol.contains_key(&key)
            || self.kr_position_asset_tails.contains(&key);
        if quote_updates_position {
            self.refresh_kraken_position_costs();
            self.positions_last_update_ts = ::time::OffsetDateTime::now_utc().unix_timestamp();
        }

        // Push live mid to the watchlist for instant reactivity — but only from a
        // real-time quote. The iapi equities feed is always delayed=true; letting it
        // overwrite a watchlist row's Last with a stale mid is what made the
        // watchlist disagree with the (consolidated) chart price. Delayed symbols
        // keep the watchlist's own consolidated quote (handle_watchlist_quotes);
        // real-time WS L2 book ticks still flow via handle_kraken_book_quote_tick.
        if !weekend_closed && !ticker.delayed {
            self.apply_live_quote_to_watchlist(
                &symbol,
                ticker.bid,
                ticker.ask,
                0.0,
                0.0,
                WatchlistLivePrice::Mid,
            );
        }

        tracing::debug!(
            "Kraken equities: {} bid {} ask {} last {}{}",
            symbol,
            format_price(ticker.bid),
            format_price(ticker.ask),
            format_price(last),
            if ticker.delayed { " (delayed)" } else { "" }
        );
    }

    /// Inject fresh live bid/ask (+ optional sizes) into matching watchlist row (O(1) via index).
    /// Rich L1 polish: stores sizes for display in watchlist/tooltip when available.
    fn apply_live_quote_to_watchlist(
        &mut self,
        bare_symbol: &str,
        bid: f64,
        ask: f64,
        bid_size: f64,
        ask_size: f64,
        last: WatchlistLivePrice,
    ) {
        if bid <= 0.0 || ask <= 0.0 || !bid.is_finite() || !ask.is_finite() {
            return;
        }
        let mid = (bid + ask) * 0.5;
        let now = std::time::Instant::now();

        if let Some(&idx) = self.watchlist_by_bare.get(bare_symbol) {
            if let Some(row) = self.watchlist_rows.get_mut(idx) {
                let row_sym = row
                    .symbol
                    .replace('/', "")
                    .trim_end_matches(".EQ")
                    .to_ascii_uppercase();
                if row_sym == bare_symbol
                    || row_sym.contains(bare_symbol)
                    || bare_symbol.contains(&row_sym)
                {
                    // Alpaca's trade payload has synthetic bid/ask fields.
                    // A print updates Last but does not replace the real book.
                    if !matches!(
                        &last,
                        WatchlistLivePrice::EquityTrade { price: Some(_), .. }
                    ) {
                        row.live_bid = bid;
                        row.live_ask = ask;
                        if bid_size > 0.0 {
                            row.live_bid_size = bid_size;
                        }
                        if ask_size > 0.0 {
                            row.live_ask_size = ask_size;
                        }
                        row.live_quote_at = Some(now);
                    }

                    apply_watchlist_live_price(row, mid, last);
                    self.watchlist_last_update_ts =
                        ::time::OffsetDateTime::now_utc().unix_timestamp();
                }
            }
        }
    }

    /// Rebuild the chart-side O(1) quote dispatch index after chart mutations.
    pub(super) fn rebuild_chart_live_index(&mut self) {
        self.chart_by_bare.clear();
        for (i, chart) in self.charts.iter().enumerate() {
            let bare = bare_symbol_from_key(&chart.symbol)
                .replace('/', "")
                .trim_end_matches(".EQ")
                .trim_end_matches(".eq")
                .to_ascii_uppercase();
            if !bare.is_empty() {
                self.chart_by_bare.entry(bare).or_default().push(i);
            }
        }
    }

    /// Rebuild the watchlist-side O(1) lookup after watchlist mutations.
    pub(super) fn rebuild_watchlist_live_index(&mut self) {
        self.watchlist_by_bare.clear();
        for (i, row) in self.watchlist_rows.iter().enumerate() {
            let bare = bare_symbol_from_key(&row.symbol)
                .replace('/', "")
                .trim_end_matches(".EQ")
                .trim_end_matches(".eq")
                .to_ascii_uppercase();
            if !bare.is_empty() {
                self.watchlist_by_bare.insert(bare, i);
            }
        }

        // Invalidate watchlist sort cache — structural change to rows order/len
        // means display sort order must be recomputed on next render.
        self.watchlist_sorted_indices.clear();
    }

    /// Rebuild both live indices after session restore or other combined mutations.
    pub(super) fn rebuild_live_indices(&mut self) {
        self.rebuild_chart_live_index();
        self.rebuild_watchlist_live_index();
    }
}
