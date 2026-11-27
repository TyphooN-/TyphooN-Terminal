use super::prelude::*;

pub(super) fn handle_return_distribution_stat_compute(
    cmd: BrokerCmd,
    broker_msg_tx_clone: tokio::sync::mpsc::UnboundedSender<BrokerMsg>,
    shared_cache_broker: Arc<std::sync::RwLock<Option<Arc<SqliteCache>>>>,
) {
    match cmd {
        BrokerCmd::ComputeRetskewSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_retskew_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::RetskewSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeRetkurtSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_retkurt_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::RetkurtSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeTailrSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_tailr_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::TailrSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeRunlenSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_runlen_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::RunlenSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeDayrangeSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_dayrange_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::DayrangeSnapshotMsg(symbol, snap));
            });
        }
        // Autocorrelation, Hurst, hit-rate, asymmetry, and volatility-ratio research
        BrokerCmd::ComputeAutocorSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_autocor_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::AutocorSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeHurstSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_hurst_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::HurstSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeHitrateSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_hitrate_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::HitrateSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeGlasymSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_glasym_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::GlasymSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeVolratioSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_volratio_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::VolratioSnapshotMsg(symbol, snap));
            });
        }
        // Draw-up, gap-statistics, volatility-cluster, close-position, and range-location research
        BrokerCmd::ComputeDrawupSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_drawup_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::DrawupSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeGapstatsSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_gapstats_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::GapstatsSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeVolclusterSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_volcluster_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::VolclusterSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeCloseplcSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_closeplc_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::CloseplcSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeMrhlSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_mrhl_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::MrhlSnapshotMsg(symbol, snap));
            });
        }
        // Downside-volatility, Sharpe, efficiency, wick-bias, and volatility-of-volatility research
        BrokerCmd::ComputeDownvolSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_downvol_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::DownvolSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeSharprSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_sharpr_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::SharprSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeEffratioSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_effratio_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::EffratioSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeWickbiasSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_wickbias_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::WickbiasSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeVolofvolSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_volofvol_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::VolofvolSnapshotMsg(symbol, snap));
            });
        }
        // Calmar, ulcer, variance-ratio, Amihud, and normality-test research
        BrokerCmd::ComputeCalmarSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_calmar_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::CalmarSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeUlcerSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_ulcer_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::UlcerSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeVarratioSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_varratio_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::VarratioSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeAmihudSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_amihud_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::AmihudSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeJbnormSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_jbnorm_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::JbnormSnapshotMsg(symbol, snap));
            });
        }
        // Omega, DFA, Burke, monthly-seasonality, and roll-spread research
        BrokerCmd::ComputeOmegaSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_omega_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::OmegaSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeDfaSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_dfa_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::DfaSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeBurkeSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_burke_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::BurkeSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeMonthseasSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_monthseas_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::MonthseasSnapshotMsg(symbol, snap));
            });
        }
        BrokerCmd::ComputeRollsprdSnapshot { symbol } => {
            use typhoon_engine::core::research;
            let msg_tx = broker_msg_tx_clone.clone();
            let shared_cache_broker = shared_cache_broker.clone();
            tokio::spawn(async move {
                let today = ::time::OffsetDateTime::now_utc().date().to_string();
                let bars =
                    if let Some(cache) = shared_cache_broker.read().ok().and_then(|g| g.clone()) {
                        if let Ok(conn) = cache.connection() {
                            research::get_historical_price(&conn, &symbol)
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                let snap = research::compute_rollsprd_snapshot(&symbol, &today, &bars);
                let _ = msg_tx.send(BrokerMsg::RollsprdSnapshotMsg(symbol, snap));
            });
        }
        _ => {}
    }
}
