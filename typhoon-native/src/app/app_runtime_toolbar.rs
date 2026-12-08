use super::app_runtime_support::kraken_xstocks_session_status_now;
use super::*;

fn shows_us_equity_exchange_schedule(source: &str, symbol: &str) -> bool {
    matches!(source, "alpaca" | "yahoo-chart" | "merged")
        && !symbol.is_empty()
        && symbol
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-'))
        && !symbol
            .rsplit_once('.')
            .is_some_and(|(_, suffix)| suffix.eq_ignore_ascii_case("EQ"))
        && !typhoon_engine::core::news::is_crypto_symbol(symbol)
}

/// Colour for a market-session status string, shared by the Alpaca US-equities
/// clock, exchange reference and Kraken xStocks session.
/// Extended hours (pre-market / after-hours / overnight) trade with
/// reduced liquidity — amber, distinct from a full regular session (green) and a
/// hard CLOSED (red).
///
/// Only the state phrase BEFORE the `·` is matched: the countdown label after it
/// ("· next after-hours in …", "· opens in …") leaks session keywords that would
/// otherwise mis-colour the row (e.g. a CORE row whose countdown says
/// "after-hours"). Alpaca uses OPEN/PRE-MARKET/AFTER-HOURS/CLOSED; Kraken xStocks
/// uses CORE/PRE/AFTER/OVERNIGHT/CLOSED — both vocabularies are covered.
pub(super) fn session_status_color(session: &str) -> egui::Color32 {
    const EXTENDED: egui::Color32 = egui::Color32::from_rgb(255, 190, 60);
    let state = session
        .split('·')
        .next()
        .unwrap_or(session)
        .to_ascii_uppercase();
    if state.contains("CLOSED") {
        DOWN
    } else if state.contains("PRE")
        || state.contains("AFTER")
        || state.contains("OVERNIGHT")
        || state.contains("EXTENDED")
    {
        EXTENDED
    } else if state.contains("OPEN") || state.contains("CORE") || state.contains("24/7") {
        UP
    } else {
        AXIS_TEXT
    }
}

/// egui's default compact monospace font has no visibly distinct bold face, so
/// `RichText::strong()` alone is effectively invisible in the crowded broker
/// status row. Paint the primary account a second time with a tiny x-offset to
/// make the selected account read as genuinely bold without adding marker glyph
/// clutter.
fn render_account_chip(ui: &mut egui::Ui, text: String, color: egui::Color32, is_primary: bool) {
    let mut rich = egui::RichText::new(text.clone()).color(color).small();
    if is_primary {
        rich = rich.strong();
    }
    let response = ui.label(rich);
    if is_primary {
        ui.painter().text(
            response.rect.left_top() + egui::vec2(0.45, 0.0),
            egui::Align2::LEFT_TOP,
            text,
            egui::FontId::new(10.0, egui::FontFamily::Monospace),
            color,
        );
    }
}

/// Reserve a separate full-width status row. Right-to-left preserves the status
/// and account ordering; wrapping lets the panel grow instead of overprinting
/// the controls or the chart tabs when connections/accounts fill the row.
fn render_toolbar_status_row<R>(
    ui: &mut egui::Ui,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let size = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(
        size,
        egui::Layout::right_to_left(egui::Align::Center).with_main_wrap(true),
        add_contents,
    )
}

#[allow(deprecated)]
impl TyphooNApp {
    pub(super) fn render_symbol_timeframe_toolbar(&mut self, root_ui: &mut egui::Ui) {
        let ctx = &root_ui.ctx().clone();
        // ── symbol + timeframe toolbar ───────────────────────────────────────
        egui::Panel::top("toolbar").show(root_ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Symbol:").color(AXIS_TEXT).small());
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut self.symbol_input)
                                .desired_width(180.0)
                                .font(egui::FontId::monospace(13.0)),
                        );

                        // Update autocomplete suggestions when text changes
                        if resp.changed() {
                            let query = self.symbol_input.trim().to_uppercase();
                            if query.len() >= 1 {
                                self.symbol_ac_visible = true;
                                self.symbol_ac_selected = 0;
                                // Build suggestions from cache keys + fundamentals
                                let mut suggestions = Vec::new();
                                let mut suggestion_keys = std::collections::HashSet::new();
                                // From fundamentals (has company name + sector).
                                // f.symbol is guaranteed uppercase (parse_yahoo_data), so skip the alloc.
                                for f in &self.bg.all_fundamentals {
                                    if f.symbol.contains(&query)
                                        || f.company_name.to_uppercase().contains(&query)
                                    {
                                        suggestion_keys.insert(f.symbol.replace('/', "").to_ascii_uppercase());
                                        suggestions.push((
                                            f.symbol.clone(),
                                            f.company_name.clone(),
                                            f.sector.clone(),
                                        ));
                                    }
                                }
                                // From already-known active/cached symbols. This avoids a synchronous
                                // SQLite all_keys() scan on every keystroke.
                                let query_norm = query.replace('/', "");
                                for sym in self.cached_active_symbols.iter() {
                                    let sym_norm = sym.replace('/', "").to_uppercase();
                                    if sym_norm.contains(&query_norm)
                                        && suggestion_keys.insert(sym_norm.clone())
                                    {
                                        let class = if sym_norm.ends_with("USD")
                                            && !sym_norm.contains('.')
                                            && sym_norm.len() <= 10
                                        {
                                            "crypto".to_string()
                                        } else {
                                            String::new()
                                        };
                                        suggestions.push((sym_norm, String::new(), class));
                                    }
                                }

                                // From enabled broker universes, even before bars are cached.
                                // This is the light-mode path: symbol metadata resolves immediately,
                                // and opening the chart queues on-demand bar sync.
                                if self.kraken_enabled && self.kraken_scrape_xstocks {
                                    for sym in &self.kraken_equity_universe_symbols {
                                        let sym_key = sym.replace('/', "").to_ascii_uppercase();
                                        if sym.contains(&query) && suggestion_keys.insert(sym_key) {
                                            suggestions.push((
                                                sym.clone(),
                                                "Kraken Securities".to_string(),
                                                "Kraken xStock".to_string(),
                                            ));
                                        }
                                    }
                                }
                                // From Kraken tradeable pairs (if loaded)
                                for (pair_name, display_name) in &self.kraken_pairs {
                                    let pn = pair_name.to_uppercase();
                                    let dn = display_name.to_uppercase();
                                    if pn.contains(&query) || dn.contains(&query) {
                                        if suggestion_keys.insert(pn.clone()) {
                                            suggestions.push((
                                                display_name.clone(),
                                                pair_name.clone(),
                                                kraken_pair_asset_class(pair_name, display_name)
                                                    .to_string(),
                                            ));
                                        }
                                    }
                                }
                                suggestions.sort_by(|a, b| {
                                    // Exact prefix match first, then alphabetical
                                    let a_starts = a.0.to_uppercase().starts_with(&query);
                                    let b_starts = b.0.to_uppercase().starts_with(&query);
                                    b_starts.cmp(&a_starts).then(a.0.cmp(&b.0))
                                });
                                suggestions.truncate(12);
                                self.symbol_suggestions = suggestions;
                                // If few local results and query >= 2 chars, also search Alpaca
                                if self.symbol_suggestions.len() < 5 && query.len() >= 2 {
                                    let _ = self.broker_tx.send(BrokerCmd::SearchSymbols {
                                        query: query.clone(),
                                    });
                                }
                            } else {
                                self.symbol_ac_visible = false;
                            }
                        }

                        // Handle Enter: load symbol or select from autocomplete
                        if resp.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                            if self.symbol_ac_visible
                                && self.symbol_ac_selected < self.symbol_suggestions.len()
                            {
                                self.symbol_input =
                                    self.symbol_suggestions[self.symbol_ac_selected].0.clone();
                            }
                            let sym = self.symbol_input.trim().to_string();
                            let tf = self
                                .charts
                                .get(self.active_tab)
                                .map(|c| c.timeframe)
                                .unwrap_or(Timeframe::H4);
                            self.reload_symbol(&sym, tf);
                            self.symbol_ac_visible = false;
                        }

                        // Arrow keys to navigate suggestions
                        if self.symbol_ac_visible && resp.has_focus() {
                            if ctx.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
                                self.symbol_ac_selected = (self.symbol_ac_selected + 1)
                                    .min(self.symbol_suggestions.len().saturating_sub(1));
                            }
                            if ctx.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
                                self.symbol_ac_selected = self.symbol_ac_selected.saturating_sub(1);
                            }
                            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                                self.symbol_ac_visible = false;
                            }
                        }

                        // Hide autocomplete when input loses focus
                        if !resp.has_focus() && !ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                            // Delay hide slightly so clicks on suggestions register
                            // (egui processes click after focus loss)
                        }

                        ui.separator();

                        // Timeframe dropdown (ComboBox — type to search, e.g. "H4")
                        let cur_tf = self
                            .charts
                            .get(self.active_tab)
                            .map(|c| c.timeframe)
                            .unwrap_or(Timeframe::H4);
                        let mut new_tf = cur_tf;
                        egui::ComboBox::from_id_salt("tf_combo")
                            .selected_text(
                                egui::RichText::new(cur_tf.label())
                                    .color(ACCENT)
                                    .strong()
                                    .small(),
                            )
                            .width(55.0)
                            .show_ui(ui, |ui| {
                                for &tf in Timeframe::all() {
                                    ui.selectable_value(&mut new_tf, tf, tf.label());
                                }
                            });
                        if new_tf != cur_tf {
                            let sym = self
                                .charts
                                .get(self.active_tab)
                                .map(|c| c.symbol.clone())
                                .unwrap_or_else(|| self.symbol_input.trim().to_string());
                            self.reload_symbol(&sym, new_tf);
                        }

                        let source_state = self
                            .charts
                            .get(self.active_tab)
                            .map(|c| (c.symbol.clone(), c.primary_source, c.source_override))
                            .unwrap_or_else(|| (self.symbol_input.trim().to_string(), "", ""));
                        let mut selected_source = source_state.2;
                        let source_label = if selected_source.is_empty() {
                            if source_state.1.is_empty() {
                                "Auto".to_string()
                            } else {
                                format!("Auto → {}", cache_source_label(source_state.1))
                            }
                        } else if selected_source == "merged" {
                            "Merged".to_string()
                        } else {
                            cache_source_label(selected_source).to_string()
                        };
                        egui::ComboBox::from_id_salt("chart_source_combo")
                            .selected_text(
                                egui::RichText::new(source_label)
                                    .color(AXIS_TEXT)
                                    .monospace()
                                    .small(),
                            )
                            .width(120.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut selected_source, "", "Auto");
                                ui.separator();
                                ui.selectable_value(&mut selected_source, "merged", "Merged");
                                for (source, label) in CHART_SOURCE_ORDER {
                                    ui.selectable_value(&mut selected_source, source, label);
                                }
                            });
                        if selected_source != source_state.2 {
                            if let Some(chart) = self.charts.get_mut(self.active_tab) {
                                chart.source_override = selected_source;
                            }
                            self.reload_symbol_auto(&source_state.0, cur_tf);
                            self.log.push_back(LogEntry::info(format!(
                                "Chart source {} for {} {}",
                                if selected_source.is_empty() {
                                    "set to Auto".to_string()
                                } else {
                                    format!(
                                        "forced to {}",
                                        if selected_source == "merged" {
                                            "Merged"
                                        } else {
                                            cache_source_label(selected_source)
                                        }
                                    )
                                },
                                source_state.0,
                                cur_tf.label()
                            )));
                        }

                        let orderbook_symbol = bare_symbol_from_key(&source_state.0)
                            .trim_end_matches(".EQ")
                            .to_ascii_uppercase();
                        let orderbook_symbol_is_public_kraken = kraken_depth_stream_supported(
                            &orderbook_symbol,
                            &self.kraken_pairs_normalized,
                            self.kraken_pairs.is_empty(),
                        );
                        let show_kraken_l2 = self.kraken_enabled && orderbook_symbol_is_public_kraken;
                        if show_kraken_l2 {
                            let is_streaming = self
                                .kraken_orderbook_ws_symbol
                                .eq_ignore_ascii_case(&orderbook_symbol);
                            let label = if is_streaming { "L2 LIVE" } else { "L2" };
                            let color = if is_streaming { ACCENT } else { AXIS_TEXT };
                            if ui
                                .small_button(egui::RichText::new(label).color(color).monospace())
                                .on_hover_text("Open Kraken WebSocket v2 Level 2 DOM for the active symbol; validates CRC32 book checksums and stops on drift")
                                .clicked()
                            {
                                self.show_orderbook_window = true;
                                if !is_streaming {
                                    self.orderbook_result.clear();
                                    self.kraken_orderbook_ws_symbol = orderbook_symbol.clone();
                                    let _ = self.broker_tx.send(BrokerCmd::KrakenStartOrderbookWs {
                                        symbol: orderbook_symbol.clone(),
                                        depth: self.dom_depth,
                                        publish_dom: true,
                                    });
                                }
                            }
                        }

                        ui.separator();

                        // MTF toggle
                        let mtf_txt = if self.mtf_enabled {
                            egui::RichText::new("MTF ON").color(ACCENT).small().strong()
                        } else {
                            egui::RichText::new("MTF").color(AXIS_TEXT).small()
                        };
                        if ui.small_button(mtf_txt).clicked() {
                            self.mtf_enabled = !self.mtf_enabled;
                        }
                        // The per-tab grid-visibility toggles moved onto the tab strip
                        // itself (click a tab in MTF mode to include/exclude it), so the
                        // inline checkboxes that used to crowd the toolbar are gone.

                        ui.separator();

                        // Bar count + active-position entry price
                        if let Some(c) = self.charts.get(self.active_tab) {
                            ui.label(
                                egui::RichText::new(format!("{} bars", c.bars.len()))
                                    .color(AXIS_TEXT)
                                    .small(),
                            );
                            let active_symbol = bare_symbol_from_key(&c.symbol).to_ascii_uppercase();
                            let key = active_symbol.clone();
                            let active_entry = self.live_positions_by_symbol.get(&key)
                                .and_then(|pos| {
                                    if pos.avg_entry_price.is_finite() && pos.avg_entry_price > 0.0 {
                                        Some(pos.avg_entry_price)
                                    } else { None }
                                })
                                .or_else(|| {
                                    self.kr_positions_by_symbol.get(&key)
                                        .and_then(|pos| {
                                            if pos.avg_entry_price.is_finite() && pos.avg_entry_price > 0.0 {
                                                Some(pos.avg_entry_price)
                                            } else {
                                                self.kraken_position_avg_price(&pos.symbol)
                                            }
                                        })
                                });
                            if let Some(entry) = active_entry {
                                ui.label(
                                    egui::RichText::new(format!("Entry {}", format_price(entry)))
                                        .color(AXIS_TEXT)
                                        .small(),
                                );
                            }
                        }

                        if self.cache.is_none() {
                            ui.label(
                                egui::RichText::new("NO CACHE")
                                    .color(egui::Color32::from_rgb(255, 80, 80))
                                    .small()
                                    .strong(),
                            );
                        }

                    });

                    render_toolbar_status_row(ui, |ui| {
                            ui.label(egui::RichText::new("~").color(AXIS_TEXT).small());
                            ui.separator();
                            // Determine if we have any data source (broker, API keys, cache)
                            let has_broker = self.broker_connected || self.kraken_connected;
                            let has_api = !self.finnhub_key.is_empty()
                                || !self.fred_key.is_empty()
                                || !self.fmp_key.is_empty()
                                || !self.marketaux_key.is_empty()
                                || !self.alpha_vantage_key.is_empty()
                                || !self.cryptopanic_key.is_empty();
                            let has_cache = self.cache.is_some()
                                && self
                                    .bg
                                    .cache_stats
                                    .map(|(bars, _, _)| bars > 0)
                                    .unwrap_or(false);
                            if has_broker || has_api || has_cache {
                                // Show every active data connection with its protocol(s). Alpaca's
                                // mode (Paper/Live) is on the account chip further left; here we name
                                // the data protocol instead so the two aren't redundant. Keyless
                                // sources (Yahoo quotes/charts, GDELT/CoinDesk news) are listed when
                                // online; keyed providers when their API key is configured.
                                let online = self.broker_connected || self.kraken_connected;
                                let mut sources: Vec<String> = Vec::new();
                                if self.broker_connected {
                                    let alpaca_data_accounts = self.alpaca_data_account_count();
                                    let suffix = if alpaca_data_accounts > 1 {
                                        format!(" x{alpaca_data_accounts}")
                                    } else {
                                        String::new()
                                    };
                                    sources.push(format!("Alpaca (REST + WS){suffix}"));
                                }
                                if self.kraken_connected {
                                    sources.push("Kraken (REST + WS)".into());
                                }
                                if online {
                                    sources.push("Yahoo".into());
                                }
                                if !self.finnhub_key.is_empty() {
                                    sources.push("Finnhub".into());
                                }
                                if !self.fmp_key.is_empty() {
                                    sources.push("FMP".into());
                                }
                                if !self.marketaux_key.is_empty() {
                                    sources.push("Marketaux".into());
                                }
                                if !self.alpha_vantage_key.is_empty() {
                                    sources.push("Alpha Vantage".into());
                                }
                                if !self.cryptopanic_key.is_empty() {
                                    sources.push("CryptoPanic".into());
                                }
                                if !self.fred_key.is_empty() {
                                    sources.push("FRED".into());
                                }
                                if online {
                                    sources.push("GDELT".into());
                                    sources.push("CoinDesk".into());
                                }
                                // Any data source connected = Connected. OFFLINE only when nothing connected.
                                // Market hours per-symbol can be refined later using symbol specs.
                                let (status, color) = ("Connected", UP);
                                let status_text = if sources.is_empty() {
                                    format!("\u{25CF} {}", status)
                                } else {
                                    format!("\u{25CF} {} [{}]", status, sources.join(" + "))
                                };
                                ui.label(egui::RichText::new(status_text).color(color).small());
                                let active_session = self.charts.get(self.active_tab).and_then(|chart| {
                                    let chart_source = chart.primary_source;
                                    let symbol = bare_symbol_from_key(&chart.symbol);
                                    let normalized_symbol = normalize_market_data_symbol(&symbol);
                                    let normalized_upper = normalized_symbol.to_ascii_uppercase();
                                    let bare_equity_symbol = normalized_upper
                                        .replace('/', "")
                                        .trim_end_matches(".EQ")
                                        .to_string();
                                    let kraken_equity_pair = self.kraken_scrape_xstocks
                                        && (chart_source == "kraken-equities"
                                            || symbol.rsplit_once('.').is_some_and(|(_, suffix)| suffix.eq_ignore_ascii_case("EQ"))
                                            || self
                                                .kraken_equity_universe_symbols
                                                .iter()
                                                .any(|candidate| candidate.as_str() == bare_equity_symbol.as_str()));
                                    let kraken_crypto_pair = chart_source == "kraken"
                                        && !kraken_equity_pair
                                        && typhoon_engine::core::kraken::to_kraken_pair_lossy(
                                            &normalized_symbol,
                                        )
                                        .is_some();
                                    if self.kraken_connected
                                        && kraken_equity_pair
                                        && matches!(self.primary_broker, OrderBroker::Alpaca)
                                        && self.broker_connected
                                        && !self.market_clock_status.is_empty()
                                    {
                                        // Show the primary Alpaca broker schedule, not
                                        // the tokenized product's schedule.
                                        Some(self.market_clock_status.clone())
                                    } else if self.kraken_connected && kraken_equity_pair {
                                        // Kraken primary (or Alpaca clock unavailable):
                                        // per-symbol xStocks session. Symbols without
                                        // overnight support (catalog `overnight_trading_support`)
                                        // close 8 PM–4 AM ET instead of trading 24/5.
                                        let overnight_enabled = !self
                                            .kraken_equity_no_overnight
                                            .contains(&bare_equity_symbol);
                                        Some(kraken_xstocks_session_status_now(overnight_enabled))
                                    } else if self.kraken_connected && kraken_crypto_pair {
                                        Some("24/7".to_string())
                                    } else if self.broker_connected && !self.market_clock_status.is_empty()
                                        && shows_us_equity_exchange_schedule(chart_source, &symbol)
                                    {
                                        Some(self.market_clock_status.clone())
                                    } else {
                                        None
                                    }
                                });
                                if let Some(session) = active_session {
                                    let session_color = session_status_color(&session);
                                    let alpaca = session.strip_prefix("US equities ");
                                    let label = match alpaca {
                                        Some(status) => format!("[Alpaca 24/5 {status}]"),
                                        None => format!("[{session}]"),
                                    };
                                    let chip = ui.label(
                                        egui::RichText::new(label)
                                            .color(session_color)
                                            .small(),
                                    );
                                    if alpaca.is_some() {
                                        chip.on_hover_text("Indicative schedule for eligible Alpaca equities. Overnight orders require account and asset eligibility; ATS and exchange market data are separate.");
                                    }
                                }
                                if self.charts.get(self.active_tab).is_some_and(|chart| {
                                    shows_us_equity_exchange_schedule(chart.primary_source, &bare_symbol_from_key(&chart.symbol))
                                }) {
                                    let status = typhoon_engine::core::market_session::UsEquitySchedule::NyseArca23x5
                                        .status_at(::time::OffsetDateTime::now_utc());
                                    ui.label(egui::RichText::new(format!("[{status}]")).color(session_status_color(&status)).small())
                                        .on_hover_text("Exchange reference schedule, not order availability. The NYSE Arca overnight session opens at 9 p.m. ET on eligible nights; the exchange pauses 8–9 p.m. ET Monday–Thursday.");
                                }
                                if self.kraken_connected {
                                    let kraken_balance = self.kraken_usd_equivalent_balance();
                                    render_account_chip(
                                        ui,
                                        format!("[Kraken (Live) ${:.0}]", kraken_balance),
                                        UP,
                                        matches!(self.primary_broker, OrderBroker::Kraken),
                                    );
                                }
                                if self.broker_connected && !self.alpaca_account_roster.is_empty() {
                                    // Show every enabled Alpaca account explicitly. The old
                                    // "primary +2" chip hid per-account balances/status, which
                                    // made multi-account sync/trading state look opaque.
                                    let mut accounts: Vec<_> = self
                                        .alpaca_account_roster
                                        .iter()
                                        .filter(|a| a.trade_enabled || a.data_sync_enabled || a.connected)
                                        .collect();
                                    accounts.sort_by(|a, b| a.id.cmp(&b.id));
                                    for account in accounts.into_iter().rev() {
                                        let (text, color) = if account.connected {
                                            (
                                                format!("[{} ${:.0}]", account.label, account.equity),
                                                if account.paper { egui::Color32::WHITE } else { UP },
                                            )
                                        } else {
                                            let detail = if account.detail.trim().is_empty() {
                                                "offline"
                                            } else {
                                                account.detail.trim()
                                            };
                                            (
                                                format!("[{} {}]", account.label, detail),
                                                egui::Color32::from_rgb(255, 80, 80),
                                            )
                                        };
                                        let is_selected_primary = account.is_primary
                                            && matches!(self.primary_broker, OrderBroker::Alpaca);
                                        render_account_chip(ui, text, color, is_selected_primary);
                                    }
                                } else if let Some(ref acct) = self.live_account {
                                    // Fallback while the pooled roster message is still in flight.
                                    let primary_paper = self.alpaca_primary_is_paper();
                                    let mode = if primary_paper { "Paper" } else { "Live" };
                                    let color = if primary_paper { egui::Color32::WHITE } else { UP };
                                    render_account_chip(
                                        ui,
                                        format!("[Alpaca 1 ({}) ${:.0}]", mode, acct.equity),
                                        color,
                                        matches!(self.primary_broker, OrderBroker::Alpaca),
                                    );
                                }
                            } else {
                                let offline_sources: Vec<&str> = Vec::new();
                                let src = if offline_sources.is_empty() {
                                    "no sources".to_string()
                                } else {
                                    offline_sources.join(" + ")
                                };
                                ui.label(
                                    egui::RichText::new(format!("\u{25CB} OFFLINE [{}]", src))
                                        .color(AXIS_TEXT)
                                        .small(),
                                );
                            }
                    });
                });
    }

    pub(super) fn render_symbol_autocomplete_dropdown(&mut self, ctx: &egui::Context) {
        // ── Symbol autocomplete dropdown ─────────────────────────────────────
        if self.symbol_ac_visible && !self.symbol_suggestions.is_empty() {
            let ac_cyan = egui::Color32::from_rgb(26, 188, 156);
            let ac_dim = egui::Color32::from_rgb(100, 100, 120);
            let ac_bg = egui::Color32::from_rgb(20, 22, 35);
            let ac_sel = egui::Color32::from_rgb(30, 40, 65);

            egui::Area::new(egui::Id::unique("symbol_autocomplete"))
                .fixed_pos(egui::pos2(80.0, 45.0)) // below symbol input
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::NONE
                        .fill(ac_bg)
                        .inner_margin(4.0)
                        .corner_radius(4.0)
                        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(50, 50, 70)))
                        .show(ui, |ui| {
                            // Fixed row width so the company name has a bound to
                            // truncate against — otherwise a long name (e.g.
                            // "Direxion Shares ETF Trust …") overruns and overprints
                            // the right-aligned exchange/class label.
                            const AC_ROW_W: f32 = 480.0;
                            ui.set_min_width(AC_ROW_W);
                            let suggestions: Vec<_> = self.symbol_suggestions.clone();
                            let mut clicked_sym: Option<String> = None;
                            for (idx, (sym, company, sector)) in suggestions.iter().enumerate() {
                                let selected = idx == self.symbol_ac_selected;
                                let bg = if selected { ac_sel } else { ac_bg };
                                egui::Frame::NONE.fill(bg).inner_margin(4.0).show(ui, |ui| {
                                    ui.set_min_width(AC_ROW_W);
                                    ui.set_max_width(AC_ROW_W);
                                    let resp = ui
                                        .horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new(sym)
                                                    .strong()
                                                    .color(ac_cyan)
                                                    .monospace(),
                                            );
                                            // Pin the exchange/class to the far right,
                                            // then let the company name fill the gap and
                                            // truncate so the two never overlap.
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if !sector.is_empty() {
                                                        ui.label(
                                                            egui::RichText::new(sector)
                                                                .small()
                                                                .color(ac_dim),
                                                        );
                                                    }
                                                    if !company.is_empty() {
                                                        ui.add(
                                                            egui::Label::new(
                                                                egui::RichText::new(company)
                                                                    .small()
                                                                    .color(
                                                                        egui::Color32::from_rgb(
                                                                            180, 180, 190,
                                                                        ),
                                                                    ),
                                                            )
                                                            .truncate(),
                                                        );
                                                    }
                                                },
                                            );
                                        })
                                        .response;
                                    if resp.clicked() {
                                        clicked_sym = Some(sym.clone());
                                    }
                                    if resp.hovered() {
                                        self.symbol_ac_selected = idx;
                                    }
                                });
                            }
                            if let Some(sym) = clicked_sym {
                                self.symbol_input = sym.clone();
                                let tf = self
                                    .charts
                                    .get(self.active_tab)
                                    .map(|c| c.timeframe)
                                    .unwrap_or(Timeframe::H4);
                                self.reload_symbol(&sym, tf);
                                self.symbol_ac_visible = false;
                            }
                        });
                });
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod session_colour_tests {
    use super::*;
    const EXTENDED: egui::Color32 = egui::Color32::from_rgb(255, 190, 60);

    #[test]
    fn exchange_reference_is_not_shown_for_other_market_types() {
        assert!(shows_us_equity_exchange_schedule("alpaca", "AAPL"));
        assert!(shows_us_equity_exchange_schedule("merged", "BRK.B"));
        assert!(!shows_us_equity_exchange_schedule(
            "kraken-equities",
            "AAPL"
        ));
        assert!(!shows_us_equity_exchange_schedule("alpaca", "AAPL.EQ"));
        assert!(!shows_us_equity_exchange_schedule("alpaca", "BTCUSD"));
        assert!(!shows_us_equity_exchange_schedule("yahoo-chart", "ES=F"));
    }

    #[test]
    fn session_colour_handles_alpaca_and_kraken_vocabularies() {
        // Alpaca US-equities clock.
        assert_eq!(session_status_color("US equities OPEN · closes in 3h"), UP);
        assert_eq!(
            session_status_color("US equities PRE-MARKET · Core in 1h"),
            EXTENDED
        );
        assert_eq!(
            session_status_color("US equities AFTER-HOURS · closes in 3h 19m"),
            EXTENDED
        );
        assert_eq!(
            session_status_color("US equities CLOSED · opens in 10h 30m"),
            DOWN
        );
        // Kraken xStocks — CORE is the open session; the "next after-hours"
        // countdown after the · must NOT pull it into the extended bucket.
        assert_eq!(
            session_status_color("Kraken xStocks CORE · next after-hours in 2h"),
            UP
        );
        assert_eq!(
            session_status_color("Kraken xStocks PRE · next core in 30m"),
            EXTENDED
        );
        assert_eq!(
            session_status_color("Kraken xStocks AFTER · next overnight in 3h 19m"),
            EXTENDED
        );
        assert_eq!(
            session_status_color("Kraken xStocks OVERNIGHT · next pre-market in 5h"),
            EXTENDED
        );
        assert_eq!(
            session_status_color("Kraken xStocks CLOSED · opens Sun 8:00 PM ET in 1d"),
            DOWN
        );
        assert_eq!(session_status_color("24/7"), UP);
    }
}
