use super::*;
use typhoon_engine::core::datetime::{TimestampExt, from_unix_millis};

fn alpaca_position_groups_should_render(
    show_alpaca_positions: bool,
    groups: &[AccountPositions],
) -> bool {
    show_alpaca_positions && !groups.is_empty()
}

pub(super) fn position_unrealized_pl_from_price(
    pos: &PositionInfo,
    current_price: Option<f64>,
) -> f64 {
    current_price
        .filter(|price| price.is_finite() && *price > 0.0)
        .filter(|_| pos.avg_entry_price.is_finite() && pos.avg_entry_price > 0.0)
        .map(|price| {
            let dir = if pos.side.eq_ignore_ascii_case("short") {
                -1.0
            } else {
                1.0
            };
            (price - pos.avg_entry_price) * pos.qty * dir
        })
        .unwrap_or(pos.unrealized_pl)
}

pub(super) fn position_cost_basis(pos: &PositionInfo) -> f64 {
    if pos.avg_entry_price.is_finite() && pos.avg_entry_price > 0.0 {
        pos.avg_entry_price.abs() * pos.qty.abs()
    } else {
        (pos.market_value - pos.unrealized_pl).abs()
    }
}

fn position_unrealized_pl_pct(pos: &PositionInfo, display_pl: f64) -> f64 {
    let cost_basis = position_cost_basis(pos);
    if cost_basis > f64::EPSILON {
        display_pl / cost_basis * 100.0
    } else {
        0.0
    }
}

pub(super) fn position_unrealized_pl_pct_of_account(display_pl: f64, account_basis: f64) -> f64 {
    if account_basis.is_finite() && account_basis.abs() > f64::EPSILON {
        display_pl / account_basis.abs() * 100.0
    } else {
        0.0
    }
}

fn alpaca_account_pl_basis(account: &AccountPositions) -> f64 {
    if account.account_last_equity.is_finite() && account.account_last_equity > f64::EPSILON {
        account.account_last_equity
    } else {
        account.account_equity
    }
}

pub(super) fn single_kraken_account_label(label: &str, single_account: bool) -> &str {
    if single_account {
        "Kraken (Live)"
    } else {
        label
    }
}

pub(super) fn primary_marker(is_primary: bool, single_account: bool) -> &'static str {
    if is_primary && !single_account {
        " ★"
    } else {
        ""
    }
}

#[allow(deprecated)]
impl TyphooNApp {
    pub(super) fn render_right_panel_positions_section(&mut self, ui: &mut egui::Ui) {
        // ── Positions Section ─────────────────────────────────
        let alpaca_positions_available = self.alpaca_enabled;
        let kr_positions_available = self.kraken_enabled;
        let show_alpaca_positions = alpaca_positions_available && self.show_alpaca_positions;
        let show_kr_positions = kr_positions_available && self.show_kr_positions;
        let position_source_count = [alpaca_positions_available, kr_positions_available]
            .into_iter()
            .filter(|visible| *visible)
            .count();
        // Cheap counts from source data for the header title.
        // Full account snapshots are cloned only when the section body renders.
        let alpaca_count = if show_alpaca_positions {
            if !self.alpaca_account_positions.is_empty() {
                self.alpaca_account_positions
                    .iter()
                    .filter(|a| {
                        !self
                            .hidden_alpaca_position_account_ids
                            .contains(&a.account_id)
                    })
                    .map(|a| a.positions.len())
                    .sum::<usize>()
            } else {
                self.live_positions.len()
            }
        } else {
            0
        };
        let kr_count = if show_kr_positions {
            if !self.kraken_account_positions.is_empty() {
                self.kraken_account_positions
                    .iter()
                    .filter(|a| {
                        !self
                            .hidden_kraken_position_account_ids
                            .contains(&a.account_id)
                    })
                    .map(|a| a.positions.len())
                    .sum::<usize>()
            } else {
                self.kr_positions.len()
            }
        } else {
            0
        };
        let pos_count = alpaca_count + kr_count;
        let (pos_stale_lbl, pos_stale_col) = self.staleness_badge(self.positions_last_update_ts);
        let pos_header = format!("☰ Positions ({})  •  {}", pos_count, pos_stale_lbl);
        let positions_section = egui::CollapsingHeader::new(
            egui::RichText::new(pos_header)
                .strong()
                .small()
                .color(pos_stale_col),
        )
        .id_salt("positions_section")
        .default_open(self.right_positions_open)
        .show(ui, |ui| {
            let alpaca_position_groups: Vec<AccountPositions> = if show_alpaca_positions {
                if !self.alpaca_account_positions.is_empty() {
                    self.alpaca_account_positions.clone()
                } else if !self.live_positions.is_empty() {
                    vec![AccountPositions {
                        account_id: self.alpaca_primary_account_id.clone(),
                        label: self
                            .alpaca_roster_by_id
                            .get(&self.alpaca_primary_account_id)
                            .map(|account| account.label.clone())
                            .or_else(|| {
                                self.alpaca_account_roster
                                    .iter()
                                    .find(|account| account.is_primary)
                                    .map(|account| account.label.clone())
                            })
                            .unwrap_or_else(|| if self.broker_paper { "Alpaca 1 (Paper)".to_string() } else { "Alpaca 1 (Live)".to_string() }),
                        is_primary: true,
                        account_equity: self
                            .live_account
                            .as_ref()
                            .map(|acct| acct.equity)
                            .unwrap_or(0.0),
                        account_last_equity: self
                            .live_account
                            .as_ref()
                            .map(|acct| acct.last_equity)
                            .unwrap_or(0.0),
                        positions: self.live_positions.clone(),
                    }]
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            };
            let kraken_position_groups: Vec<KrakenAccountPositions> = if show_kr_positions {
                if !self.kraken_account_positions.is_empty() {
                    self.kraken_account_positions.clone()
                } else if !self.kr_positions.is_empty() {
                    vec![KrakenAccountPositions {
                        account_id: self.kraken_primary_account_id.clone(),
                        label: self
                            .kraken_roster_by_id
                            .get(&self.kraken_primary_account_id)
                            .map(|account| account.label.clone())
                            .or_else(|| {
                                self.kraken_account_roster
                                    .iter()
                                    .find(|account| account.is_primary)
                                    .map(|account| account.label.clone())
                            })
                            .unwrap_or_else(|| "Kraken (Live)".to_string()),
                        is_primary: true,
                        positions: self.kr_positions.clone(),
                    }]
                } else {
                    self.kraken_account_roster
                        .iter()
                        .filter(|account| account.connected)
                        .map(|account| KrakenAccountPositions {
                            account_id: account.id.clone(),
                            label: account.label.clone(),
                            is_primary: account.is_primary,
                            positions: Vec::new(),
                        })
                        .collect()
                }
            } else {
                Vec::new()
            };
            // Visibility toggles only matter when more than one eligible
            // position source exists. Do not show disabled brokers.
            if position_source_count > 1
                || alpaca_position_groups.len() > 1
                || kraken_position_groups.len() > 1
            {
                let alpaca_toggles: Vec<(String, String, usize, bool)> = alpaca_position_groups
                    .iter()
                    .map(|account| {
                        (
                            account.account_id.clone(),
                            account.label.clone(),
                            account.positions.len(),
                            account.is_primary,
                        )
                    })
                    .collect();
                ui.horizontal_wrapped(|ui| {
                    if alpaca_positions_available && alpaca_toggles.len() <= 1 {
                        let alpaca_slabel = if self.broker_paper { "Alpaca (Paper)" } else { "Alpaca (Live)" };
                        ui.checkbox(&mut self.show_alpaca_positions, egui::RichText::new(alpaca_slabel).small());
                    }
                    for (account_id, label, count, is_primary) in alpaca_toggles {
                        let mut shown = self.show_alpaca_positions
                            && !self.hidden_alpaca_position_account_ids.contains(&account_id);
                        if ui
                            .checkbox(
                                &mut shown,
                                egui::RichText::new(format!(
                                    "{}{} ({})",
                                    label,
                                    if is_primary { " ★" } else { "" },
                                    count
                                ))
                                .small(),
                            )
                            .on_hover_text(format!("Alpaca account id: {account_id}"))
                            .changed()
                        {
                            if shown {
                                self.hidden_alpaca_position_account_ids.remove(&account_id);
                                self.show_alpaca_positions = true;
                            } else {
                                self.hidden_alpaca_position_account_ids.insert(account_id);
                            }
                        }
                    }
                    let kraken_toggles: Vec<(String, String, usize, bool)> = kraken_position_groups
                        .iter()
                        .map(|account| {
                            (
                                account.account_id.clone(),
                                account.label.clone(),
                                account.positions.len(),
                                account.is_primary,
                            )
                        })
                        .collect();
                    if kr_positions_available && kraken_toggles.len() <= 1 {
                        let slabel = kraken_toggles.first().map(|(_, l, _, _)| l.clone()).unwrap_or_else(|| "Kraken (Live)".to_string());
                        ui.checkbox(&mut self.show_kr_positions, egui::RichText::new(slabel).small());
                    }
                    let single_kraken_account = kraken_toggles.len() <= 1;
                    if !single_kraken_account {
                        for (account_id, label, count, is_primary) in kraken_toggles {
                            let mut shown = self.show_kr_positions
                                && !self.hidden_kraken_position_account_ids.contains(&account_id);
                            if ui
                                .checkbox(
                                    &mut shown,
                                    egui::RichText::new(format!(
                                        "{}{} ({})",
                                        single_kraken_account_label(&label, single_kraken_account),
                                        primary_marker(is_primary, single_kraken_account),
                                        count
                                    ))
                                    .small(),
                                )
                                .on_hover_text(format!("Kraken account id: {account_id}"))
                                .changed()
                            {
                                if shown {
                                    self.hidden_kraken_position_account_ids.remove(&account_id);
                                    self.show_kr_positions = true;
                                } else {
                                    self.hidden_kraken_position_account_ids.insert(account_id);
                                }
                            }
                        }
                    }
                });
                ui.add_space(4.0);
            }
            let mut has_positions = false;
            // Live broker positions from Alpaca.
            if alpaca_position_groups_should_render(show_alpaca_positions, &alpaca_position_groups)
            {
                has_positions = true;
                let mut open_close: Option<(String, String, String, String, f64)> = None;
                let mut lp_action = SymbolAction::None;
                for account in &alpaca_position_groups {
                    if self.hidden_alpaca_position_account_ids.contains(&account.account_id) {
                        continue;
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "{}{} ({})",
                                account.label,
                                if account.is_primary { " ★" } else { "" },
                                account.positions.len()
                            ))
                            .small()
                            .strong()
                            .color(if account.is_primary { ACCENT } else { AXIS_TEXT }),
                        )
                        .on_hover_text(format!("Alpaca account id: {}", account.account_id));
                    });
                    if account.positions.is_empty() {
                        ui.label(
                            egui::RichText::new("no open positions")
                                .small()
                                .color(AXIS_TEXT),
                        );
                        ui.separator();
                        continue;
                    }
                    let account_pl_basis = alpaca_account_pl_basis(account);
                    for pos in &account.positions {
                        let side_c = if pos.side == "long" { UP } else { DOWN };
                        let side_label = if pos.side == "long" { "Long" } else { "Short" };
                        let current_price = self
                            .live_quote_mid_for_symbol(&pos.symbol)
                            .or_else(|| self.latest_cached_equity_price_for_symbol(&pos.symbol))
                            .or_else(|| {
                                if pos.qty.abs() > f64::EPSILON {
                                    Some(pos.market_value.abs() / pos.qty.abs())
                                } else {
                                    None
                                }
                            });
                        ui.horizontal_wrapped(|ui| {
                            ui.add_space(8.0);
                            let (_, act) = symbol_label_with_menu(
                                ui,
                                &pos.symbol,
                                egui::RichText::new(&pos.symbol).small().strong(),
                            );
                            if !matches!(act, SymbolAction::None) {
                                lp_action = act;
                            }
                            ui.label(egui::RichText::new(side_label).color(side_c).small());
                            ui.label(egui::RichText::new(format!("{:.2}", pos.qty)).small())
                                .on_hover_text(format!(
                                    "Alpaca qty available for closing: {:.9}",
                                    if pos.qty_available > 0.0 {
                                        pos.qty_available
                                    } else {
                                        pos.qty.abs()
                                    }
                                ));
                            let display_pl = position_unrealized_pl_from_price(pos, current_price);
                            let pl_c = if display_pl >= 0.0 { UP } else { DOWN };
                            let pl_pct = position_unrealized_pl_pct_of_account(display_pl, account_pl_basis);
                            ui.label(
                                egui::RichText::new(format!("${:.2} ({:+.1}%)", display_pl, pl_pct))
                                    .color(pl_c)
                                    .small(),
                            )
                            .on_hover_text(format!(
                                "P/L as account impact: ${:.2} / ${:.2}. Cost-basis return: {:+.1}%",
                                display_pl,
                                account_pl_basis,
                                position_unrealized_pl_pct(pos, display_pl)
                            ));
                            ui.label(
                                egui::RichText::new(format!(
                                    "entry {}  cur {}",
                                    format_price(pos.avg_entry_price),
                                    current_price
                                        .map(format_price)
                                        .unwrap_or_else(|| "—".to_string())
                                ))
                                .color(AXIS_TEXT)
                                .small(),
                            );
                            if self.broker_connected {
                                let is_long = pos.side == "long";
                                let (label, col) =
                                    if is_long { ("Sell…", DOWN) } else { ("Buy…", UP) };
                                if ui
                                    .small_button(egui::RichText::new(label).color(col))
                                    .on_hover_text(format!(
                                        "Close {} on {} — choose 1–100% with a slider",
                                        pos.symbol, account.label
                                    ))
                                    .clicked()
                                {
                                    open_close = Some((
                                        account.account_id.clone(),
                                        account.label.clone(),
                                        pos.symbol.clone(),
                                        pos.side.clone(),
                                        pos.qty.abs(),
                                    ));
                                }
                            }
                        });
                    }
                    ui.separator();
                }
                if let Some((account_id, account_label, sym, side, qty)) = open_close {
                    self.open_alpaca_close_dialog(account_id, account_label, sym, side, qty);
                }
                if !matches!(lp_action, SymbolAction::None) {
                    self.deferred_symbol_action = lp_action;
                }
            }
            if show_kr_positions {
                let mut close_sym: Option<String> = None;
                let mut kr_action = SymbolAction::None;
                let single_kraken_account = kraken_position_groups.len() <= 1;
                for account in &kraken_position_groups {
                    if self.hidden_kraken_position_account_ids.contains(&account.account_id) {
                        continue;
                    }
                    if account.positions.is_empty() {
                        continue;
                    }
                    ui.label(
                        egui::RichText::new(format!(
                            "{}{} ({})",
                            single_kraken_account_label(&account.label, single_kraken_account),
                            primary_marker(account.is_primary, single_kraken_account),
                            account.positions.len()
                        ))
                        .small()
                        .strong()
                        .color(if account.is_primary { ACCENT } else { AXIS_TEXT }),
                    )
                    .on_hover_text(format!("Kraken account id: {}", account.account_id));
                for pos in &account.positions {
                    // Kraken's OpenPositions endpoint also reports spot/funded
                    // trades (leverage=1) whose underlying sits in the wallet.
                    // When the matching balance covers the full position qty,
                    // the spot row in the balances section is the real exposure
                    // — rendering this row too double-counts it (and the Close
                    // button would try to close a non-existent margin position).
                    if let Some((_, bal_qty)) =
                        self.kraken_spot_balance_for_pair(&pos.symbol)
                    {
                        let tol = (pos.qty.abs() * 0.01).max(1e-9);
                        if (bal_qty - pos.qty).abs() <= tol {
                            continue;
                        }
                    }
                    has_positions = true;
                    let side_c = if pos.side == "long" { UP } else { DOWN };
                    let side_label = if pos.side == "long" { "Long" } else { "Short" };
                    let avg_entry = if pos.avg_entry_price > 0.0 {
                        Some(pos.avg_entry_price)
                    } else {
                        self.kraken_position_avg_price(&pos.symbol)
                    };
                    let current_price = self.live_quote_mid_for_symbol(&pos.symbol).or_else(|| {
                        if pos.asset_id.starts_with("equity_balance:")
                            || pos.asset_class.eq_ignore_ascii_case("stock")
                        {
                            self.latest_cached_equity_price_for_symbol(&pos.symbol)
                        } else {
                            self.latest_cached_price_for_symbol(&pos.symbol)
                        }
                    });
                    let quote_meta = self.kraken_equity_quote_meta_for_symbol(&pos.symbol);
                    let now_ms = ::time::OffsetDateTime::now_utc().unix_millis();
                    let (quote_label, quote_color) = if let Some(meta) = quote_meta {
                        let age_secs = ((now_ms - meta.received_at_ms).max(0) / 1000) as i64;
                        let delayed = if meta.delayed { " delayed" } else { "" };
                        let label = if age_secs < 60 {
                            format!("q {}s{}", age_secs, delayed)
                        } else {
                            format!("STALE q {}m{}", age_secs / 60, delayed)
                        };
                        let color = if age_secs <= 30 {
                            UP
                        } else if age_secs <= 60 {
                            egui::Color32::from_rgb(255, 200, 50)
                        } else {
                            DOWN
                        };
                        (label, color)
                    } else {
                        ("NO QUOTE".to_string(), DOWN)
                    };
                    let derived_unrealized_pl = avg_entry.zip(current_price).map(|(avg, cur)| {
                        let dir = if pos.side == "short" { -1.0 } else { 1.0 };
                        (cur - avg) * pos.qty * dir
                    });
                    let display_pl = derived_unrealized_pl.unwrap_or(pos.unrealized_pl);
                    ui.horizontal_wrapped(|ui| {
                        let (_, act) = symbol_label_with_menu(
                            ui,
                            &pos.symbol,
                            egui::RichText::new(&pos.symbol).small().strong(),
                        );
                        if !matches!(act, SymbolAction::None) {
                            kr_action = act;
                        }
                        ui.label(
                            egui::RichText::new(format!("[{}] {}", account.label, side_label))
                                .color(side_c)
                                .small(),
                        );
                        ui.label(
                            egui::RichText::new(format!("{:.6}", pos.qty)).small(),
                        );
                        let pl_c = if display_pl >= 0.0 { UP } else { DOWN };
                        ui.label(
                            egui::RichText::new(format!("${:.2}", display_pl))
                                .color(pl_c)
                                .small(),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "entry {}  cur {}",
                                avg_entry
                                    .map(format_price)
                                    .unwrap_or_else(|| "—".to_string()),
                                current_price
                                    .map(format_price)
                                    .unwrap_or_else(|| "—".to_string())
                            ))
                            .color(AXIS_TEXT)
                            .small(),
                        );
                        ui.label(
                            egui::RichText::new(&quote_label)
                                .color(quote_color)
                                .small(),
                        )
                        .on_hover_text(if let Some(meta) = quote_meta {
                            let quote_ts = from_unix_millis(
                                meta.quote_time_ms,
                            )
                            .map(|dt| dt.to_rfc3339())
                            .unwrap_or_else(|| "unknown".to_string());
                            format!(
                                "Kraken equity quote overlay: last={} quote_ts={} received_ts={}{}",
                                format_price(meta.price),
                                quote_ts,
                                from_unix_millis(
                                    meta.received_at_ms,
                                )
                                .map(|dt| dt.to_rfc3339())
                                .unwrap_or_else(|| "unknown".to_string()),
                                if meta.delayed { " delayed" } else { "" }
                            )
                        } else {
                            "No Kraken equity quote has landed for this open position yet".to_string()
                        });
                        if account.is_primary && ui
                            .small_button("Close")
                            .on_hover_text(format!(
                                "Close active Kraken position {} at market",
                                pos.symbol
                            ))
                            .clicked()
                        {
                            close_sym = Some(pos.symbol.clone());
                        }
                    });
                    ui.separator();
                }
                }
                if let Some(sym) = close_sym {
                    let _ = self.broker_tx.send(BrokerCmd::KrakenClosePosition {
                        pair: sym.clone(),
                        volume: None,
                    });
                    self.log.push_back(LogEntry::info(format!(
                        "Kraken: closing active position {sym} at market"
                    )));
                }
                if !matches!(kr_action, SymbolAction::None) {
                    self.deferred_symbol_action = kr_action;
                }
            }
            let kraken_sellable_balances: Vec<(String, f64)> = self
                .kraken_balances
                .iter()
                .filter(|(asset, qty)| {
                    qty.is_finite()
                        && *qty > 0.0
                        && !Self::kraken_is_cash_balance_asset(asset)
                })
                .cloned()
                .collect();
            if show_kr_positions && !kraken_sellable_balances.is_empty() {
                has_positions = true;
                let mut sell_balance: Option<(String, f64)> = None;
                for (asset, qty) in kraken_sellable_balances {
                    let display_asset = Self::kraken_display_asset(&asset);
                    let display_holding = display_asset
                        .strip_suffix(".EQ")
                        .unwrap_or(display_asset.as_str())
                        .to_string();
                    let pair = Self::kraken_spot_pair_for_balance_asset(&asset);
                    let avg_price = self.kraken_balance_avg_price(&asset);
                    let current_price = if Self::kraken_display_asset(&asset).ends_with(".EQ") {
                        self.latest_cached_equity_price_for_symbol(&pair)
                    } else {
                        self.latest_cached_price_for_symbol(&pair)
                    };
                    let pl = avg_price
                        .zip(current_price)
                        .map(|(avg, cur)| ((cur - avg) * qty, (cur - avg) / avg * 100.0));
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new("Long")
                                .color(UP)
                                .small()
                                .strong(),
                        );
                        let qty_text = if qty.fract().abs() < 1e-9 {
                            format!("{qty:.0}")
                        } else {
                            format!("{qty:.8}")
                                .trim_end_matches('0')
                                .trim_end_matches('.')
                                .to_string()
                        };
                        ui.label(
                            egui::RichText::new(format!("{qty_text} {display_holding}"))
                                .small()
                                .monospace(),
                        );
                        let fmt_bal_price = |p: f64| -> String {
                            if p.abs() >= 1.0 {
                                format!("{:.2}", p)
                            } else {
                                format!("{:.4}", p)
                            }
                        };
                        if let Some(avg) = avg_price {
                            ui.label(
                                egui::RichText::new(format!("avg {}", fmt_bal_price(avg)))
                                    .color(AXIS_TEXT)
                                    .small(),
                            );
                        }
                        if let Some(cur) = current_price {
                            ui.label(
                                egui::RichText::new(format!("cur {}", fmt_bal_price(cur)))
                                    .color(AXIS_TEXT)
                                    .small(),
                            );
                        }
                        if let Some((pl_value, pl_pct)) = pl {
                            let c = if pl_value >= 0.0 { UP } else { DOWN };
                            ui.label(
                                egui::RichText::new(format!(
                                    "P/L ${:+.2} ({:+.2}%)",
                                    pl_value, pl_pct
                                ))
                                .color(c)
                                .small(),
                            );
                        }
                        if ui
                            .small_button("Sell…")
                            .on_hover_text(format!(
                                "Open Kraken sell ticket for {display_asset}; choose lots with a slider"
                            ))
                            .clicked()
                        {
                            sell_balance = Some((asset.clone(), qty));
                        }
                    });
                }
                if let Some((asset, qty)) = sell_balance {
                    self.open_kraken_spot_sell_dialog(asset, qty);
                }
                ui.separator();
            }
            if !has_positions {
                ui.label(
                    egui::RichText::new("No open positions.")
                        .color(AXIS_TEXT)
                        .small(),
                );
            }
        });
        self.right_positions_open = positions_section.fully_open();
        self.handle_right_panel_section_drag(
            ui,
            RightPanelSectionId::Positions,
            &positions_section.header_response,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn position(symbol: &str) -> PositionInfo {
        PositionInfo {
            symbol: symbol.to_string(),
            qty: 1.0,
            qty_available: 1.0,
            side: "long".to_string(),
            avg_entry_price: 10.0,
            market_value: 10.0,
            unrealized_pl: 0.0,
            asset_class: "us_equity".to_string(),
            asset_id: format!("asset:{symbol}"),
        }
    }

    #[test]
    fn cached_alpaca_positions_render_even_when_broker_is_temporarily_disconnected() {
        let positions = vec![position("CC"), position("WEN")];

        let groups = vec![AccountPositions {
            account_id: "alpaca1".to_string(),
            label: "Alpaca 1".to_string(),
            is_primary: true,
            account_equity: 100_000.0,
            account_last_equity: 100_000.0,
            positions,
        }];

        assert!(alpaca_position_groups_should_render(true, &groups));
    }

    #[test]
    fn alpaca_position_pl_uses_current_price_when_snapshot_pl_is_stale() {
        let mut pos = position("CC");
        pos.qty = 2.0;
        pos.avg_entry_price = 10.0;
        pos.market_value = 20.0;
        pos.unrealized_pl = 0.0;

        let display_pl = position_unrealized_pl_from_price(&pos, Some(12.5));

        assert_eq!(display_pl, 5.0);
        assert_eq!(position_unrealized_pl_pct(&pos, display_pl), 25.0);
    }

    #[test]
    fn alpaca_position_pl_percent_can_use_account_basis_for_margin_sized_position() {
        let mut pos = position("WEN");
        pos.qty = 30_000.0;
        pos.avg_entry_price = 8.10;
        let display_pl = -6_900.0;

        assert_eq!(position_unrealized_pl_pct(&pos, display_pl).round(), -3.0);
        assert!((position_unrealized_pl_pct_of_account(display_pl, 100_000.0) + 6.9).abs() < 1e-9);
    }
}
