use super::*;

#[allow(deprecated)]
impl TyphooNApp {
    pub(super) fn render_right_panel_watchlist_section(&mut self, ui: &mut egui::Ui) {
        // ── Watchlist Section ─────────────────────────────────
        let wl_count = self.user_watchlist.len();
        let (wl_stale_lbl, wl_stale_col) = self.staleness_badge(self.watchlist_last_update_ts);
        let wl_header = format!("☰ Watchlist ({})  •  {}", wl_count, wl_stale_lbl);
        let watchlist_section = egui::CollapsingHeader::new(
            egui::RichText::new(wl_header)
                .strong()
                .small()
                .color(wl_stale_col),
        )
        .id_salt("watchlist_section") // stable ID — don't reset on count change
        .default_open(self.right_watchlist_open)
        .show(ui, |ui| {
            // ── Watchlist: populate from cache for symbols not yet in rows ──
            // This can walk the user's watchlist plus cache metadata. Keep it
            // inside the open section so collapsed right-panel headers stay cheap
            // during full-universe sync stalls.
            {
                let have_syms: std::collections::HashSet<&str> = self
                    .watchlist_rows
                    .iter()
                    .filter(|r| r.last > 0.0)
                    .map(|r| r.symbol.as_str())
                    .collect();
                let missing: Vec<String> = self
                    .user_watchlist
                    .iter()
                    .filter(|s| !have_syms.contains(s.as_str()))
                    .cloned()
                    .collect();
                if !self.heavy_sync_in_progress
                    && !missing.is_empty()
                    && !self.watchlist_cache_tried
                {
                    self.watchlist_cache_tried = true;
                    if let Some(ref cache) = self.cache {
                        let primary_tf = self
                            .charts
                            .get(self.active_tab)
                            .map(|c| c.timeframe.cache_suffix().to_string())
                            .unwrap_or_else(|| "1Day".to_string());
                        let mut tfs = vec![primary_tf.clone()];
                        for fallback_tf in ["1Day", "4Hour", "1Hour"] {
                            if !tfs.iter().any(|tf| tf.eq_ignore_ascii_case(fallback_tf)) {
                                tfs.push(fallback_tf.to_string());
                            }
                        }
                        let mut rows: Vec<WatchlistRow> = self.watchlist_rows.clone();
                        let mut updated_from_cache = false;
                        // Lazily-built lowercased detailed_stats keys (parallel to
                        // self.bg.detailed_stats by index) so the fuzzy fallback below
                        // lowercases the ~tens-of-thousands of keys at most once per
                        // populate instead of once per (missing symbol × timeframe) —
                        // the cold-start chrome_panels stall (ADR-098).
                        let mut lowered_stats: Option<Vec<String>> = None;
                        for sym in &missing {
                            let mut found = false;
                            'tf_search: for tf in &tfs {
                                for source in ["alpaca", "kraken", "kraken-equities", "default"] {
                                    for key in chart_source_cache_keys(source, sym, tf) {
                                        if let Ok(Some(raw)) = cache.get_bars_raw(&key) {
                                            if let Some(row) =
                                                watchlist_row_from_raw_bars(sym, &key, &raw)
                                            {
                                                rows.retain(|existing| {
                                                    !existing.symbol.eq_ignore_ascii_case(sym)
                                                });
                                                rows.push(row);
                                                updated_from_cache = true;
                                                found = true;
                                                break 'tf_search;
                                            }
                                        }
                                    }
                                }
                            }
                            if !found {
                                let lowered_keys = lowered_stats.get_or_insert_with(|| {
                                    // Cache metadata keys (`<prefix>:__NAME__:…`) never hold
                                    // bar blobs; mark them empty so the contains-match can't
                                    // hit them for a symbol like "HEART" or a TF that equals
                                    // an account tag.
                                    self.bg
                                        .detailed_stats
                                        .iter()
                                        .map(|(k, _, _)| {
                                            if k.contains(":__") {
                                                String::new()
                                            } else {
                                                k.to_lowercase()
                                            }
                                        })
                                        .collect()
                                });
                                let stats = &self.bg.detailed_stats;
                                let sym_lower = sym.to_lowercase();
                                for tf in &tfs {
                                    let tf_lower = tf.to_lowercase();
                                    for (idx, (k, _, _)) in stats.iter().enumerate() {
                                        let kl = &lowered_keys[idx];
                                        if kl.is_empty() {
                                            continue;
                                        }
                                        if kl.contains(&sym_lower) && kl.ends_with(&tf_lower) {
                                            if let Ok(Some(raw)) = cache.get_bars_raw(k) {
                                                if let Some(row) =
                                                    watchlist_row_from_raw_bars(sym, k, &raw)
                                                {
                                                    rows.retain(|existing| {
                                                        !existing.symbol.eq_ignore_ascii_case(sym)
                                                    });
                                                    rows.push(row);
                                                    updated_from_cache = true;
                                                    found = true;
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                    if found {
                                        break;
                                    }
                                }
                            }
                        }
                        if updated_from_cache {
                            self.watchlist_rows = rows;
                            self.watchlist_last_update_ts =
                                ::time::OffsetDateTime::now_utc().unix_timestamp();
                            self.rebuild_watchlist_live_index();
                        }
                    }
                }
            }
            // ── Add symbol input ──────────────────────────
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let te = egui::TextEdit::singleline(&mut self.watchlist_input)
                    .desired_width(80.0)
                    .hint_text("Symbol")
                    .font(egui::TextStyle::Small)
                    .text_color(egui::Color32::WHITE);
                let te_resp = ui.add(te);
                let enter_pressed =
                    te_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (ui
                    .add(
                        egui::Button::new(egui::RichText::new("+").color(UP).small())
                            .min_size(egui::vec2(20.0, 18.0)),
                    )
                    .clicked()
                    || enter_pressed)
                    && !self.watchlist_input.trim().is_empty()
                {
                    let sym = self.watchlist_input.trim().to_uppercase();
                    if !self.user_watchlist_set.contains(&sym) {
                        self.user_watchlist.push(sym.clone());
                        self.user_watchlist_set.insert(sym);
                        // Retry cache lookup and trigger immediate refresh. The handler falls back
                        // to Yahoo/cache when broker snapshots are unavailable, so don't gate this
                        // on market-hours broker connectivity.
                        self.watchlist_cache_tried = false;
                        let _ = self.broker_tx.send(BrokerCmd::GetWatchlistQuotes {
                            symbols: self.user_watchlist.clone(),
                        });
                    }
                    self.watchlist_input.clear();
                }
            });
            ui.add_space(2.0);

            // Sort watchlist rows — cached indices so we pay the sort cost only when
            // the row set changes or the user clicks a different column/direction.
            // Invalidation via rebuild_live_indices on structural mutations.
            if self.watchlist_sorted_indices.len() != self.watchlist_rows.len()
                || self.watchlist_last_sorted_column != self.watchlist_sort.column
                || self.watchlist_last_sorted_ascending != self.watchlist_sort.ascending
            {
                let mut indices: Vec<usize> = (0..self.watchlist_rows.len()).collect();
                match self.watchlist_sort.column {
                    0 => indices.sort_by(|&ia, &ib| {
                        self.watchlist_rows[ia]
                            .symbol
                            .cmp(&self.watchlist_rows[ib].symbol)
                    }),
                    1 => indices.sort_by(|&ia, &ib| {
                        self.watchlist_rows[ia]
                            .last
                            .partial_cmp(&self.watchlist_rows[ib].last)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    }),
                    2 => indices.sort_by(|&ia, &ib| {
                        self.watchlist_rows[ia]
                            .change
                            .partial_cmp(&self.watchlist_rows[ib].change)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    }),
                    3 => indices.sort_by(|&ia, &ib| {
                        self.watchlist_rows[ia]
                            .change_pct
                            .partial_cmp(&self.watchlist_rows[ib].change_pct)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    }),
                    4 => indices.sort_by(|&ia, &ib| {
                        self.watchlist_rows[ia]
                            .volume
                            .partial_cmp(&self.watchlist_rows[ib].volume)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    }),
                    5 => indices.sort_by(|&ia, &ib| {
                        self.watchlist_rows[ia]
                            .ext_change_pct
                            .partial_cmp(&self.watchlist_rows[ib].ext_change_pct)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    }),
                    6 => indices.sort_by(|&ia, &ib| {
                        self.watchlist_rows[ia]
                            .regular_close
                            .partial_cmp(&self.watchlist_rows[ib].regular_close)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    }),
                    _ => {}
                }
                if !self.watchlist_sort.ascending {
                    indices.reverse();
                }
                self.watchlist_sorted_indices = indices;
                self.watchlist_last_sorted_column = self.watchlist_sort.column;
                self.watchlist_last_sorted_ascending = self.watchlist_sort.ascending;
            }

            if self.watchlist_rows.is_empty() && self.user_watchlist.is_empty() {
                ui.label(
                    egui::RichText::new("Add symbols above.")
                        .color(AXIS_TEXT)
                        .small(),
                );
            } else if self.watchlist_rows.is_empty() {
                // Call self.refresh_watchlist_fallback_prices() periodically from main loop
                // (recommended: every 5-10 minutes or when watchlist tab is opened)
                nav_muted(ui, "No cached data (Yahoo fallback available)");
                for sym in &self.user_watchlist {
                    if let Some((price, source, ts)) = self.watchlist_fallback_prices.get(sym) {
                        let age = ts.elapsed().as_secs() / 3600;
                        ui.label(
                            egui::RichText::new(format!(
                                "{} {:.2} ({} • {}h ago)",
                                sym, price, source, age
                            ))
                            .small()
                            .monospace(),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new(sym)
                                .color(egui::Color32::from_rgb(100, 100, 110))
                                .small()
                                .monospace(),
                        );
                    }
                }
            } else {
                let mut load_key: Option<String> = None;
                let mut remove_sym: Option<String> = None;
                let mut open_new_sym: Option<String> = None;
                let mut move_up_sym: Option<String> = None;
                let mut move_down_sym: Option<String> = None;
                let mut move_top_sym: Option<String> = None;
                let row_h = 18.0_f32;
                let font = egui::FontId::monospace(10.0);
                let hdr_font = egui::FontId::monospace(9.0);
                let avail_w = ui.available_width();

                // Column layout: Symbol | Last | Chg | Chg% | Ext% | Vol | + | x
                // Reg SHO status is shown inline (red ticker + "!!" badge) right
                // after the symbol — a dedicated column does not fit the packed
                // right panel without pushing Vol/buttons off the edge.
                // Show the Ext% + Close columns only when there is extended-hours
                // data. During pre/after/overnight the broker populates
                // ext_change_pct; during CORE every row resets to 0, so the columns
                // auto-hide and the value columns reclaim their space — matching the
                // original "hide during CORE" intent without session plumbing. When
                // shown, Close (regular-session close) sits beside Last so close vs
                // last is visible; the value columns compress to keep Vol off the
                // "+"/"x" buttons.
                let show_ext = self
                    .watchlist_sorted_indices
                    .iter()
                    .any(|&row_idx| self.watchlist_rows[row_idx].ext_change_pct.abs() > 0.001);
                // Extended-hours adds Close + Ext%, so a narrow panel used to
                // crush the symbol/Reg SHO badge into Last. Drop absolute Chg
                // first and keep Chg% when the user manually collapses.
                let show_chg = !(show_ext && avail_w < 430.0);
                let (col_last, col_chg, col_pct, col_close, col_ext, col_vol) = if show_ext {
                    if show_chg {
                        (
                            avail_w * 0.24,
                            avail_w * 0.38,
                            avail_w * 0.50,
                            avail_w * 0.63,
                            avail_w * 0.76,
                            avail_w * 0.86,
                        )
                    } else {
                        (
                            avail_w * 0.31,
                            0.0,
                            avail_w * 0.46,
                            avail_w * 0.61,
                            avail_w * 0.75,
                            avail_w * 0.86,
                        )
                    }
                } else {
                    // When panel is narrow, use more compact layout so symbol column stays usable
                    if avail_w < 260.0 {
                        (
                            avail_w * 0.22,
                            avail_w * 0.38,
                            avail_w * 0.52,
                            0.0,
                            0.0,
                            avail_w * 0.76,
                        )
                    } else {
                        (
                            avail_w * 0.25,
                            avail_w * 0.42,
                            avail_w * 0.55,
                            0.0,
                            0.0,
                            avail_w * 0.78,
                        )
                    }
                };
                let col_x = avail_w - 12.0;
                let col_plus = avail_w - 28.0; // "+" button (open new chart)

                // Sortable header row
                let (hdr_rect, hdr_resp) =
                    ui.allocate_exact_size(egui::vec2(avail_w, row_h), egui::Sense::click());
                let hp = ui.painter_at(hdr_rect);
                let hy = hdr_rect.center().y;
                let hdr_col = egui::Color32::from_rgb(120, 120, 140);
                let sort_arrow = |col: usize| -> &str {
                    if self.watchlist_sort.column == col {
                        if self.watchlist_sort.ascending {
                            " \u{25B2}"
                        } else {
                            " \u{25BC}"
                        }
                    } else {
                        ""
                    }
                };
                hp.text(
                    egui::pos2(hdr_rect.left() + 2.0, hy),
                    egui::Align2::LEFT_CENTER,
                    &format!("Symbol{}", sort_arrow(0)),
                    hdr_font.clone(),
                    hdr_col,
                );
                hp.text(
                    egui::pos2(hdr_rect.left() + col_last - 2.0, hy),
                    egui::Align2::RIGHT_CENTER,
                    &format!("Last{}", sort_arrow(1)),
                    hdr_font.clone(),
                    hdr_col,
                );
                if show_chg {
                    hp.text(
                        egui::pos2(hdr_rect.left() + col_chg - 2.0, hy),
                        egui::Align2::RIGHT_CENTER,
                        &format!("Chg{}", sort_arrow(2)),
                        hdr_font.clone(),
                        hdr_col,
                    );
                }
                hp.text(
                    egui::pos2(hdr_rect.left() + col_pct - 2.0, hy),
                    egui::Align2::RIGHT_CENTER,
                    &format!("Chg%{}", sort_arrow(3)),
                    hdr_font.clone(),
                    hdr_col,
                );
                if show_ext {
                    hp.text(
                        egui::pos2(hdr_rect.left() + col_close - 2.0, hy),
                        egui::Align2::RIGHT_CENTER,
                        &format!("Close{}", sort_arrow(6)),
                        hdr_font.clone(),
                        hdr_col,
                    );
                    hp.text(
                        egui::pos2(hdr_rect.left() + col_ext - 2.0, hy),
                        egui::Align2::RIGHT_CENTER,
                        &format!("Ext%{}", sort_arrow(5)),
                        hdr_font.clone(),
                        hdr_col,
                    );
                }
                hp.text(
                    egui::pos2(hdr_rect.left() + col_vol - 2.0, hy),
                    egui::Align2::RIGHT_CENTER,
                    &format!("Vol{}", sort_arrow(4)),
                    hdr_font.clone(),
                    hdr_col,
                );
                // Click header to sort
                if hdr_resp.clicked() {
                    if let Some(pos) = hdr_resp.interact_pointer_pos() {
                        let rx = pos.x - hdr_rect.left();
                        let col = if rx < col_last * 0.5 {
                            0
                        } else if show_chg && rx < (col_last + col_chg) * 0.5 {
                            1
                        } else if show_chg && rx < (col_chg + col_pct) * 0.5 {
                            2
                        } else if !show_chg && rx < (col_last + col_pct) * 0.5 {
                            1
                        } else if !show_ext {
                            // No Ext%/Close columns: Chg% | Vol split directly.
                            if rx < (col_pct + col_vol) * 0.5 { 3 } else { 4 }
                        } else if rx < (col_pct + col_close) * 0.5 {
                            3
                        } else if rx < (col_close + col_ext) * 0.5 {
                            6
                        } else if rx < (col_ext + col_vol) * 0.5 {
                            5
                        } else {
                            4
                        };
                        self.watchlist_sort.toggle(col);
                    }
                }
                // Separator
                let sep_y = hdr_rect.bottom();
                ui.painter().line_segment(
                    [
                        egui::pos2(hdr_rect.left(), sep_y),
                        egui::pos2(hdr_rect.right(), sep_y),
                    ],
                    egui::Stroke::new(1.0, egui::Color32::from_rgb(40, 40, 55)),
                );

                // Data rows
                for (idx, &row_idx) in self.watchlist_sorted_indices.iter().enumerate() {
                    let wl = &self.watchlist_rows[row_idx];
                    let (row_rect, row_resp) =
                        ui.allocate_exact_size(egui::vec2(avail_w, row_h), egui::Sense::click());
                    if !row_rect.intersects(ui.clip_rect()) {
                        continue;
                    }
                    let sym_color = WL_COLORS[idx % WL_COLORS.len()];
                    let chg_color = if wl.change >= 0.0 { UP } else { DOWN };
                    // Flags any regulatory alert (Reg SHO threshold OR trading halt)
                    // on the symbol. Match the chart-header lookup: normalize
                    // (.EQ/`/` stripped, upper-cased) so xStock/equity ticker
                    // variants resolve to the same key the map is built with — a
                    // plain to_ascii_uppercase() missed any suffixed symbol.
                    let has_regulatory_alert = self
                        .bg
                        .regulatory_alerts_by_symbol
                        .contains_key(&regulatory_alerts::normalize_regulatory_symbol(&wl.symbol));
                    let is_selected = self
                        .charts
                        .get(self.active_tab)
                        .map(|c| c.symbol == wl.cache_key || c.symbol.contains(&wl.symbol))
                        .unwrap_or(false);
                    // Rich L1 tooltip polish. Match the chart's 30s live freshness rule;
                    // stale bid/ask sizes must not masquerade as current tape.
                    let live_quote_fresh = wl
                        .live_quote_at
                        .is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(30));
                    let tip = if live_quote_fresh && (wl.live_bid > 0.0 || wl.live_ask > 0.0) {
                        let bsz = if wl.live_bid_size > 0.0 {
                            format!(" x {}", format_price(wl.live_bid_size))
                        } else {
                            String::new()
                        };
                        let asz = if wl.live_ask_size > 0.0 {
                            format!(" x {}", format_price(wl.live_ask_size))
                        } else {
                            String::new()
                        };
                        format!(
                            "Bid: {}{}\nAsk: {}{}\n(WS L1 sizes when available)",
                            format_price(wl.live_bid),
                            bsz,
                            format_price(wl.live_ask),
                            asz
                        )
                    } else {
                        "No fresh live WS quote".to_string()
                    };
                    row_resp.clone().on_hover_text(tip);
                    let rp = ui.painter_at(row_rect);

                    // ADR-092: Row background with P&L heatmap intensity
                    let heat = (wl.change_pct.abs() * 8.0).min(40.0) as u8;
                    let row_bg = if is_selected {
                        egui::Color32::from_rgb(15, 25, 45)
                    } else if heat > 0 {
                        if wl.change_pct >= 0.0 {
                            egui::Color32::from_rgb(0, heat / 2, 0)
                        } else {
                            egui::Color32::from_rgb(heat / 2, 0, 0)
                        }
                    } else if idx % 2 == 1 {
                        egui::Color32::from_rgb(8, 8, 14)
                    } else {
                        egui::Color32::TRANSPARENT
                    };
                    rp.rect_filled(row_rect, 0.0, row_bg);

                    let ry = row_rect.center().y;
                    let rx = row_rect.left();

                    // Symbol with colored dot. Reg SHO names render in red; the
                    // "!!" badge itself is drawn after the value columns (below) so
                    // the right-aligned Last/Chg text can never overpaint it.
                    rp.text(
                        egui::pos2(rx + 2.0, ry),
                        egui::Align2::LEFT_CENTER,
                        "\u{25CF}",
                        font.clone(),
                        sym_color,
                    );
                    let sym_rect = rp.text(
                        egui::pos2(rx + 14.0, ry),
                        egui::Align2::LEFT_CENTER,
                        &wl.symbol,
                        font.clone(),
                        if has_regulatory_alert {
                            egui::Color32::from_rgb(255, 90, 90)
                        } else {
                            egui::Color32::WHITE
                        },
                    );

                    // Last / Change / Change% — show extended hours price if available
                    let (disp_last, disp_chg, disp_pct, disp_color) = if wl.ext_change_pct.abs()
                        > 0.001
                        && wl.prev_close > 0.0
                        && wl.last > 0.0
                    {
                        // row.last is already the actual extended-hours
                        // price when ext_change_pct is populated. Do not
                        // reconstruct it from prev_close: Yahoo reports
                        // ext_change_pct versus the regular close/price,
                        // not necessarily versus previous close.
                        let ext_chg = wl.last - wl.prev_close;
                        let ext_pct = (wl.last / wl.prev_close - 1.0) * 100.0;
                        let c = if ext_chg >= 0.0 { UP } else { DOWN };
                        (wl.last, ext_chg, ext_pct, c)
                    } else {
                        (wl.last, wl.change, wl.change_pct, chg_color)
                    };
                    let last_str =
                        if live_quote_fresh && (wl.live_bid_size > 0.0 || wl.live_ask_size > 0.0) {
                            let bsz = if wl.live_bid_size > 0.0 {
                                format!("b{:.2} ", wl.live_bid_size)
                            } else {
                                "".to_string()
                            };
                            let asz = if wl.live_ask_size > 0.0 {
                                format!("a{:.2}", wl.live_ask_size)
                            } else {
                                "".to_string()
                            };
                            format!("{} {}{}", format_price(disp_last), bsz, asz)
                        } else {
                            format_price(disp_last)
                        };
                    rp.text(
                        egui::pos2(rx + col_last - 2.0, ry),
                        egui::Align2::RIGHT_CENTER,
                        &last_str,
                        font.clone(),
                        egui::Color32::WHITE,
                    );

                    let chg_str = if disp_chg >= 0.0 {
                        format_price(disp_chg)
                    } else {
                        format!("-{}", format_price(disp_chg.abs()))
                    };
                    if show_chg {
                        rp.text(
                            egui::pos2(rx + col_chg - 2.0, ry),
                            egui::Align2::RIGHT_CENTER,
                            &chg_str,
                            font.clone(),
                            disp_color,
                        );
                    }

                    rp.text(
                        egui::pos2(rx + col_pct - 2.0, ry),
                        egui::Align2::RIGHT_CENTER,
                        &format!("{:.2}%", disp_pct),
                        font.clone(),
                        disp_color,
                    );

                    // Regular-session Close — only drawn during extended hours, so
                    // close vs the (extended) Last is visible. Neutral/dimmed to set
                    // it apart from the colored Last/Chg cells; "-" when unknown.
                    if show_ext {
                        let close_str = if wl.regular_close > 0.0 {
                            format_price(wl.regular_close)
                        } else {
                            "-".to_string()
                        };
                        rp.text(
                            egui::pos2(rx + col_close - 2.0, ry),
                            egui::Align2::RIGHT_CENTER,
                            &close_str,
                            font.clone(),
                            AXIS_TEXT,
                        );
                    }

                    // Extended hours change % — only drawn when the Ext% column is
                    // visible (extended session). Dimmed "-" for rows with no move.
                    if show_ext {
                        if wl.ext_change_pct.abs() > 0.001 {
                            let ext_color = if wl.ext_change_pct >= 0.0 { UP } else { DOWN };
                            rp.text(
                                egui::pos2(rx + col_ext - 2.0, ry),
                                egui::Align2::RIGHT_CENTER,
                                &format!("{:+.2}%", wl.ext_change_pct),
                                font.clone(),
                                ext_color,
                            );
                        } else {
                            rp.text(
                                egui::pos2(rx + col_ext - 2.0, ry),
                                egui::Align2::RIGHT_CENTER,
                                "-",
                                font.clone(),
                                egui::Color32::from_rgb(60, 60, 70),
                            );
                        }
                    }

                    // Volume (right-aligned, dimmed)
                    let vol_str = if wl.volume >= 1_000_000.0 {
                        format!("{:.2}M", wl.volume / 1_000_000.0)
                    } else if wl.volume >= 1_000.0 {
                        format!("{:.1}K", wl.volume / 1_000.0)
                    } else {
                        format!("{:.0}", wl.volume)
                    };
                    rp.text(
                        egui::pos2(rx + col_vol - 2.0, ry),
                        egui::Align2::RIGHT_CENTER,
                        &vol_str,
                        font.clone(),
                        AXIS_TEXT,
                    );

                    // Regulatory "!!" badge (Reg SHO or trading halt) — drawn last
                    // (on top of the value columns) so the right-aligned Last/Chg
                    // text never covers it. Sits just after the ticker; bright red.
                    if has_regulatory_alert {
                        rp.text(
                            egui::pos2(sym_rect.right() + 4.0, ry),
                            egui::Align2::LEFT_CENTER,
                            "!!",
                            egui::FontId::monospace(10.0),
                            egui::Color32::from_rgb(255, 70, 70),
                        );
                    }

                    // "+" button (open new chart tab)
                    rp.text(
                        egui::pos2(rx + col_plus, ry),
                        egui::Align2::CENTER_CENTER,
                        "+",
                        egui::FontId::monospace(10.0),
                        egui::Color32::from_rgb(80, 180, 80),
                    );
                    // Remove button (x)
                    rp.text(
                        egui::pos2(rx + col_x, ry),
                        egui::Align2::CENTER_CENTER,
                        "x",
                        egui::FontId::monospace(9.0),
                        egui::Color32::from_rgb(100, 50, 50),
                    );

                    // Interactions
                    if row_resp.clicked() {
                        if let Some(pos) = row_resp.interact_pointer_pos() {
                            let rel_x = pos.x - rx;
                            if rel_x >= col_x - 8.0 {
                                remove_sym = Some(wl.symbol.clone()); // clicked x
                            } else if rel_x >= col_plus - 8.0 && rel_x < col_plus + 8.0 {
                                open_new_sym = Some(wl.symbol.clone()); // clicked +
                            } else {
                                load_key = Some(wl.cache_key.clone()); // clicked row
                            }
                        }
                    }
                    row_resp.context_menu(|ui| {
                        if ui.button(format!("Chart {}", wl.symbol)).clicked() {
                            load_key = Some(wl.cache_key.clone());
                            ui.close();
                        }
                        if ui.button("View fundamentals").clicked() {
                            self.show_fundamentals = true;
                            ui.close();
                        }
                        if ui.button("View SEC filings").clicked() {
                            self.show_sec = true;
                            self.sec_search_query = wl.symbol.clone();
                            ui.close();
                        }
                        if ui.button("View insider trades").clicked() {
                            self.show_insider = true;
                            ui.close();
                        }
                        ui.separator();
                        if ui.button(format!("Move Up  {}", wl.symbol)).clicked() {
                            move_up_sym = Some(wl.symbol.clone());
                            ui.close();
                        }
                        if ui.button(format!("Move Down  {}", wl.symbol)).clicked() {
                            move_down_sym = Some(wl.symbol.clone());
                            ui.close();
                        }
                        if ui.button(format!("Move to Top  {}", wl.symbol)).clicked() {
                            move_top_sym = Some(wl.symbol.clone());
                            ui.close();
                        }
                        if ui.button(format!("Remove {}", wl.symbol)).clicked() {
                            remove_sym = Some(wl.symbol.clone());
                            ui.close();
                        }
                        ui.separator();
                        if ui.button("Command Palette…").clicked() {
                            self.palette_context = PaletteContext::Watchlist;
                            self.command_open = true;
                            self.command_input.clear();
                            ui.close();
                        }
                    });
                }
                // Handle reorder — one-step neighbour swap or jump-to-top
                let watchlist_index_by_symbol: std::collections::HashMap<String, usize> = self
                    .user_watchlist
                    .iter()
                    .enumerate()
                    .map(|(idx, symbol)| (symbol.clone(), idx))
                    .collect();
                if let Some(ref sym) = move_up_sym {
                    if let Some(&idx) = watchlist_index_by_symbol.get(sym.as_str()) {
                        if idx > 0 {
                            self.user_watchlist.swap(idx, idx - 1);
                            // Also reorder the displayed rows — O(1) via existing watchlist_by_bare map
                            let bare = bare_symbol_from_key(sym)
                                .replace("/", "")
                                .trim_end_matches(".EQ")
                                .trim_end_matches(".eq")
                                .to_ascii_uppercase();
                            if let Some(&row_idx) = self.watchlist_by_bare.get(&bare) {
                                self.watchlist_rows.swap(row_idx, row_idx - 1);
                                self.rebuild_watchlist_live_index();
                            }
                        }
                    }
                }
                if let Some(ref sym) = move_down_sym {
                    if let Some(&idx) = watchlist_index_by_symbol.get(sym.as_str()) {
                        if idx + 1 < self.user_watchlist.len() {
                            self.user_watchlist.swap(idx, idx + 1);
                            let bare = bare_symbol_from_key(sym)
                                .replace("/", "")
                                .trim_end_matches(".EQ")
                                .trim_end_matches(".eq")
                                .to_ascii_uppercase();
                            if let Some(&row_idx) = self.watchlist_by_bare.get(&bare) {
                                self.watchlist_rows.swap(row_idx, row_idx + 1);
                                self.rebuild_watchlist_live_index();
                            }
                        }
                    }
                }
                if let Some(ref sym) = move_top_sym {
                    if let Some(&idx) = watchlist_index_by_symbol.get(sym.as_str()) {
                        if idx > 0 {
                            let item = self.user_watchlist.remove(idx);
                            self.user_watchlist.insert(0, item);
                            let bare = bare_symbol_from_key(sym)
                                .replace("/", "")
                                .trim_end_matches(".EQ")
                                .trim_end_matches(".eq")
                                .to_ascii_uppercase();
                            if let Some(&row_idx) = self.watchlist_by_bare.get(&bare) {
                                let row = self.watchlist_rows.remove(row_idx);
                                self.watchlist_rows.insert(0, row);
                                self.rebuild_watchlist_live_index();
                            }
                        }
                    }
                }
                // Handle remove
                if let Some(ref sym) = remove_sym {
                    self.user_watchlist.retain(|s| s != sym);
                    self.user_watchlist_set.remove(sym);
                    self.watchlist_rows.retain(|r| &r.symbol != sym);
                    self.rebuild_watchlist_live_index();
                }
                // Handle + button → open new chart tab
                if let Some(sym) = open_new_sym {
                    self.deferred_symbol_action = SymbolAction::OpenChart(sym);
                }
                // Handle load
                if let Some(key) = load_key {
                    // First try loading from cache
                    let mut loaded = false;
                    if let Some(ref cache) = self.cache {
                        if let Some(chart) = self.charts.get_mut(self.active_tab) {
                            match cache.get_bars_raw(&key) {
                                Ok(Some(raw)) if !raw.is_empty() => {
                                    chart.bars = raw
                                        .into_iter()
                                        .map(|(ts, o, h, l, c, v)| Bar {
                                            ts_ms: ts,
                                            open: o,
                                            high: h,
                                            low: l,
                                            close: c,
                                            volume: v,
                                        })
                                        .collect();
                                    chart.mark_bars_mutated();
                                    chart.view_offset =
                                        chart.bars.len().saturating_sub(1) + CHART_RIGHT_MARGIN;
                                    chart.switch_symbol(bare_symbol_from_key(&key));
                                    chart.compute_indicators();
                                    self.log.push_back(LogEntry::info(format!(
                                        "Loaded {} bars from {}",
                                        chart.bars.len(),
                                        key
                                    )));
                                    loaded = true;
                                }
                                Ok(_) => {
                                    // Key not found or empty — will try Alpaca below
                                }
                                Err(e) => {
                                    self.log
                                        .push_back(LogEntry::err(format!("Load error: {}", e)));
                                }
                            }
                        }
                    }
                    if loaded {
                        self.rebuild_chart_live_index();
                    }
                    // Fetch from Alpaca if no cached data and broker is connected
                    if !loaded && self.broker_connected {
                        let tf = self
                            .charts
                            .get(self.active_tab)
                            .map(|c| c.timeframe.cache_suffix().to_string())
                            .unwrap_or_else(|| "1Day".to_string());
                        if self.sync_timeframe_enabled(&tf) {
                            self.queue_alpaca_fetch(&key, &tf);
                            self.log.push_back(LogEntry::info(format!(
                                "Fetching {} from Alpaca...",
                                key
                            )));
                        } else {
                            self.log.push_back(LogEntry::warn(format!(
                                "Skipped {} fetch — sync for {} is disabled",
                                key,
                                sync_timeframe_short_label(&tf)
                            )));
                        }
                    }
                }
            }
        });
        self.right_watchlist_open = watchlist_section.fully_open();
        self.handle_right_panel_section_drag(
            ui,
            RightPanelSectionId::Watchlist,
            &watchlist_section.header_response,
        );
    }
}
