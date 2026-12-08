use crate::core::datetime::{TimestampExt, parse_rfc3339};
use crate::core::strategy_calendar::{TradingCalendar, TradingCalendarSpec};
use crate::core::strategy_corporate::{
    CashInLieuPricing, CorporateAction, CorporateActionKind, CorporateActionSchedule,
    FractionalUnitPolicy,
};
use crate::core::strategy_financing::{
    AccrualInterval, DayCount, FinancingModel, FinancingPolicy, RateProvenance, RateSource,
};
use crate::core::strategy_instrument::{InstrumentRegistry, InstrumentSpec};
use crate::core::strategy_ir::{OutsideSessionPolicy, ParticipationModel};

fn declared_rate(percent: f64) -> RateSource {
    RateSource::Declared {
        percent,
        provenance: RateProvenance::OperatorAssumption {
            note: "richer execution invariant test".into(),
        },
    }
}

#[test]
fn participation_cap_partially_fills_and_preserves_remainder() {
    let settings = ExecutionSettings {
        participation: ParticipationModel::BarVolumeFraction { fraction: 0.005 },
        ..free_settings()
    };
    let report = run(
        settings,
        &[ramp("aaa", 4)],
        &mut ScriptedStrategy::new(vec![(0, OrderSide::Buy, 12.0)]),
    )
    .expect("run succeeds");

    assert_eq!(
        report
            .fills
            .iter()
            .map(|fill| fill.quantity)
            .collect::<Vec<_>>(),
        vec![5.0, 5.0, 2.0]
    );
    assert_eq!(
        report
            .fills
            .iter()
            .map(|fill| fill.remaining_quantity)
            .collect::<Vec<_>>(),
        vec![7.0, 2.0, 0.0]
    );
    assert_eq!(
        report
            .events
            .iter()
            .filter(|event| event.kind == SimEventKind::PartialFill)
            .count(),
        2
    );
    assert!(report.pending_orders.is_empty());
    assert_close(report.positions[0].units, 12.0, "filled position");
}

#[test]
fn fill_deserialization_defaults_legacy_currency_fields_to_parity() {
    let report = run(
        free_settings(),
        &[ramp("aaa", 3)],
        &mut ScriptedStrategy::new(vec![(0, OrderSide::Buy, 1.0)]),
    )
    .unwrap();
    let mut value = serde_json::to_value(&report.fills[0]).unwrap();
    let object = value.as_object_mut().unwrap();
    object.remove("remaining_quantity");
    object.remove("conversion_rate");
    object.remove("conversion_cost");
    let legacy: FillRecord = serde_json::from_value(value).unwrap();
    assert_eq!(legacy.remaining_quantity, 0.0);
    assert_eq!(legacy.conversion_rate, 1.0);
    assert_eq!(legacy.conversion_cost, 0.0);
}

#[test]
fn replay_queues_at_the_arca_pause_but_fills_on_the_alpaca_calendar() {
    let minute = |utc| parse_rfc3339(utc).unwrap().unix_nanos_i64().unwrap();
    let during_pause = minute("2026-12-08T01:01:00Z");
    let exchange_reopen = minute("2026-12-08T02:00:00Z");
    let stream = SymbolStream {
        symbol: "aaa".into(),
        bars: [during_pause - MINUTE_NS, during_pause, exchange_reopen]
            .into_iter()
            .map(|ns| SimBar {
                open_time_ns: ns,
                close_time_ns: ns + MINUTE_NS - 1,
                open: 100.0,
                high: 101.0,
                low: 99.0,
                close: 100.5,
                volume: 1_000.0,
            })
            .collect(),
    };
    for (spec, expected) in [
        (TradingCalendarSpec::nyse_arca_23x5(), exchange_reopen),
        (TradingCalendarSpec::alpaca_equity_24x5(), during_pause),
    ] {
        let calendar = TradingCalendar::build(&spec).unwrap();
        let instruments = InstrumentRegistry::build(&[
            InstrumentSpec::plain("aaa", "USD").with_calendar(calendar)
        ])
        .unwrap();
        let report = run(
            ExecutionSettings {
                instruments,
                outside_session: OutsideSessionPolicy::Queue,
                ..free_settings()
            },
            std::slice::from_ref(&stream),
            &mut ScriptedStrategy::new(vec![(0, OrderSide::Buy, 1.0)]),
        )
        .unwrap();
        assert!(report.rejections.is_empty());
        assert_eq!(report.fills.len(), 1);
        assert_eq!(report.fills[0].time_ns, expected);
    }
}

#[test]
fn closed_session_rejects_or_queues_without_an_out_of_session_fill() {
    let monday_open_ns = parse_rfc3339("2026-03-09T13:29:00Z")
        .unwrap()
        .unix_nanos_i64()
        .unwrap();
    let bars = (0..3)
        .map(|index| SimBar {
            open_time_ns: monday_open_ns + index * MINUTE_NS,
            close_time_ns: monday_open_ns + (index + 1) * MINUTE_NS - 1,
            open: 100.0 + index as f64,
            high: 101.0 + index as f64,
            low: 99.0 + index as f64,
            close: 100.5 + index as f64,
            volume: 1_000.0,
        })
        .collect();
    let stream = SymbolStream {
        symbol: "aaa".into(),
        bars,
    };
    let calendar = TradingCalendar::build(&TradingCalendarSpec::us_equity_regular()).unwrap();
    let instruments =
        InstrumentRegistry::build(&[InstrumentSpec::plain("aaa", "USD").with_calendar(calendar)])
            .unwrap();

    let rejected = run(
        ExecutionSettings {
            instruments: instruments.clone(),
            outside_session: OutsideSessionPolicy::Reject,
            ..free_settings()
        },
        std::slice::from_ref(&stream),
        &mut ScriptedStrategy::new(vec![(0, OrderSide::Buy, 1.0)]),
    )
    .unwrap();
    assert!(rejected.fills.is_empty());
    assert!(matches!(
        rejected.rejections.as_slice(),
        [RejectionRecord {
            reason: RejectionReason::SessionClosed { reason },
            ..
        }] if reason == "outside_window"
    ));

    let queued = run(
        ExecutionSettings {
            instruments,
            outside_session: OutsideSessionPolicy::Queue,
            ..free_settings()
        },
        &[stream],
        &mut ScriptedStrategy::new(vec![(0, OrderSide::Buy, 1.0)]),
    )
    .unwrap();
    assert_eq!(queued.rejections, vec![]);
    assert_eq!(queued.fills.len(), 1);
    assert_eq!(queued.fills[0].time_ns, monday_open_ns + MINUTE_NS);
    assert_eq!(queued.fills[0].fill_price, 101.0);
}

#[test]
fn split_then_dividend_adjusts_live_position_and_cash_in_canonical_order() {
    let actions = CorporateActionSchedule::build(&[
        CorporateAction {
            symbol: "aaa".into(),
            effective_time_ns: 2 * MINUTE_NS,
            kind: CorporateActionKind::CashDividend {
                amount_per_unit: 1.0,
            },
        },
        CorporateAction {
            symbol: "aaa".into(),
            effective_time_ns: 2 * MINUTE_NS,
            kind: CorporateActionKind::Split {
                numerator: 2,
                denominator: 1,
            },
        },
    ])
    .unwrap();
    let report = run(
        ExecutionSettings {
            corporate_actions: actions,
            ..free_settings()
        },
        &[ramp("aaa", 4)],
        &mut ScriptedStrategy::new(vec![(0, OrderSide::Buy, 1.0)]),
    )
    .unwrap();

    assert_eq!(
        report
            .corporate_actions
            .iter()
            .map(|record| record.kind.as_str())
            .collect::<Vec<_>>(),
        vec!["split", "cash_dividend"]
    );
    assert_close(
        report.corporate_actions[0].units_before,
        1.0,
        "pre-split units",
    );
    assert_close(
        report.corporate_actions[0].units_after,
        2.0,
        "post-split units",
    );
    assert_close(
        report.corporate_actions[0].avg_entry_after,
        50.5,
        "post-split basis",
    );
    assert_close(
        report.corporate_actions[1].cash_delta,
        2.0,
        "post-split dividend",
    );
    assert_close(report.positions[0].units, 2.0, "final split units");
    assert_close(
        report.final_cash,
        START_CAPITAL - 101.0 + 2.0,
        "cash ledger",
    );
}

#[test]
fn reverse_split_cash_in_lieu_settles_the_fraction_at_the_declared_post_split_mark() {
    let actions = CorporateActionSchedule::build(&[CorporateAction {
        symbol: "aaa".into(),
        effective_time_ns: 2 * MINUTE_NS,
        kind: CorporateActionKind::Split {
            numerator: 1,
            denominator: 2,
        },
    }])
    .unwrap();
    let stream = stream_from(
        "aaa",
        &[
            (100.0, 101.0, 99.0, 100.0),
            (101.0, 102.0, 100.0, 101.0),
            // The action applies after this open becomes the committed mark;
            // the reverse split then doubles it to 202 post-split dollars.
            (101.0, 102.0, 100.0, 101.0),
            (202.0, 203.0, 201.0, 202.0),
        ],
    );
    let report = run(
        ExecutionSettings {
            corporate_actions: actions,
            fractional_units: FractionalUnitPolicy::CashInLieu {
                pricing: CashInLieuPricing::LastCommittedMarkAssumption {
                    note: "test assumption: settle at the post-split committed mark".into(),
                },
            },
            ..free_settings()
        },
        &[stream],
        &mut ScriptedStrategy::new(vec![(0, OrderSide::Buy, 3.0)]),
    )
    .unwrap();

    let action = &report.corporate_actions[0];
    assert_close(action.units_before, 3.0, "pre-split units");
    assert_close(action.units_after, 1.0, "whole units retained");
    assert_close(action.avg_entry_after, 202.0, "post-split basis");
    assert_close(action.cash_delta, 101.0, "half-share cash in lieu");
    assert_close(report.positions[0].units, 1.0, "final whole units");
    assert_close(
        report.final_cash,
        START_CAPITAL - 3.0 * 101.0 + 101.0,
        "entry cash plus cash-in-lieu settlement",
    );
    assert_close(
        report.final_equity,
        START_CAPITAL,
        "economic value preserved",
    );
}

#[test]
fn reverse_split_refuses_an_unpriced_fraction_instead_of_guessing() {
    let actions = CorporateActionSchedule::build(&[CorporateAction {
        symbol: "aaa".into(),
        effective_time_ns: 2 * MINUTE_NS,
        kind: CorporateActionKind::Split {
            numerator: 1,
            denominator: 2,
        },
    }])
    .unwrap();
    let error = run(
        ExecutionSettings {
            corporate_actions: actions,
            fractional_units: FractionalUnitPolicy::Refuse,
            ..free_settings()
        },
        &[ramp("aaa", 4)],
        &mut ScriptedStrategy::new(vec![(0, OrderSide::Buy, 3.0)]),
    )
    .expect_err("a fractional remainder without a settlement rule must fail closed");

    assert!(matches!(
        error,
        SimulationError::FractionalUnitsRefused { symbol, units }
            if symbol == "aaa" && units == 1.5
    ));
}

#[test]
fn sub_bar_fidelity_uses_the_earlier_path_step_before_parent_ambiguity() {
    let stream = stream_from(
        "aaa",
        &[
            (100.0, 101.0, 99.0, 100.0),
            (100.0, 101.0, 99.0, 100.0),
            (100.0, 111.0, 94.0, 101.0),
        ],
    );
    let half = MINUTE_NS / 2;
    let sub_bar =
        |parent: i64, half_index: i64, open: f64, high: f64, low: f64, close: f64| SimBar {
            open_time_ns: parent * MINUTE_NS + half_index * half,
            close_time_ns: parent * MINUTE_NS + (half_index + 1) * half - 1,
            open,
            high,
            low,
            close,
            volume: 500.0,
        };
    let path = SubBarPath {
        symbol: "aaa".into(),
        bars: vec![
            sub_bar(0, 0, 100.0, 100.5, 99.0, 100.0),
            sub_bar(0, 1, 100.0, 101.0, 99.5, 100.0),
            sub_bar(1, 0, 100.0, 100.5, 99.0, 100.0),
            sub_bar(1, 1, 100.0, 101.0, 99.5, 100.0),
            // The target is reached before the stop. The parent bar reaches
            // both, so a stop-first parent-level ambiguity rule would choose
            // the opposite exit if level-3 sequencing were not actually used.
            sub_bar(2, 0, 100.0, 111.0, 99.0, 110.0),
            sub_bar(2, 1, 110.0, 110.0, 94.0, 101.0),
        ],
    };
    let mut strategy = OrderScript::new(vec![
        (0, OrderRequest::market(SymbolId(0), OrderSide::Buy, 1.0)),
        (
            1,
            OrderRequest::stop(SymbolId(0), OrderSide::Sell, 1.0, 95.0).with_oco(1),
        ),
        (
            1,
            OrderRequest::limit(SymbolId(0), OrderSide::Sell, 1.0, 110.0).with_oco(1),
        ),
    ]);
    let settings = ExecutionSettings {
        fidelity: FidelityLevel::SubBar {
            sub_bar_seconds: 30,
        },
        ambiguity: OhlcAmbiguityPolicy::StopFirst,
        ..free_settings()
    };
    let report = run_simulation_with_paths(
        &config(settings),
        &SimulationSetup::default(),
        &[stream],
        &[path],
        &mut strategy,
    )
    .expect("sub-bar path is complete and contained");

    assert_eq!(report.fills.len(), 2);
    assert_close(report.fills[1].fill_price, 110.0, "earlier sub-bar target");
    assert!(
        report
            .cancellations
            .iter()
            .any(|cancel| cancel.reason == CancelReason::OcoSibling)
    );
}

#[test]
fn sub_bar_path_requires_exact_causal_tiling_without_gaps_or_overlaps() {
    let stream = stream_from("aaa", &[(100.0, 101.0, 99.0, 100.0)]);
    let settings = ExecutionSettings {
        fidelity: FidelityLevel::SubBar {
            sub_bar_seconds: 30,
        },
        ..free_settings()
    };
    let run_path = |bars: Vec<SimBar>| {
        run_simulation_with_paths(
            &config(settings.clone()),
            &SimulationSetup::default(),
            std::slice::from_ref(&stream),
            &[SubBarPath {
                symbol: "aaa".into(),
                bars,
            }],
            &mut OrderScript::new(vec![]),
        )
    };
    let half = MINUTE_NS / 2;
    let sub = |open_time_ns, close_time_ns| SimBar {
        open_time_ns,
        close_time_ns,
        open: 100.0,
        high: 101.0,
        low: 99.0,
        close: 100.0,
        volume: 1.0,
    };

    run_path(vec![sub(0, half - 1), sub(half, MINUTE_NS - 1)])
        .expect("an exact contiguous tiling is valid");
    assert!(matches!(
        run_path(vec![sub(0, half - 1), sub(half + 1, MINUTE_NS - 1)]),
        Err(SimulationError::SubBarGap { .. })
    ));
    assert!(matches!(
        run_path(vec![sub(0, half), sub(half, MINUTE_NS - 1)]),
        Err(SimulationError::SubBarOverlap { .. })
    ));
    assert!(matches!(
        run_path(vec![sub(1, half - 1), sub(half, MINUTE_NS - 1)]),
        Err(SimulationError::SubBarGap { .. })
    ));
    assert!(matches!(
        run_path(vec![sub(0, half - 1)]),
        Err(SimulationError::SubBarGap { .. })
    ));
    assert!(matches!(
        run_path(vec![
            sub(0, half - 1),
            sub(half, MINUTE_NS - 1),
            sub(MINUTE_NS, MINUTE_NS + half - 1),
        ]),
        Err(SimulationError::SubBarNotContained { index: 2, .. })
    ));
    assert!(matches!(
        run_path(vec![sub(-half, -1), sub(0, half - 1)]),
        Err(SimulationError::SubBarNotContained { index: 0, .. })
    ));
    assert!(matches!(
        run_path(vec![sub(0, half - 2), sub(half - 1, MINUTE_NS - 1)]),
        Err(SimulationError::SubBarDurationMismatch { index: 0, .. })
    ));

    assert!(matches!(
        run_simulation_with_paths(
            &config(settings),
            &SimulationSetup::default(),
            &[stream],
            &[
                SubBarPath {
                    symbol: "aaa".into(),
                    bars: vec![sub(0, half - 1), sub(half, MINUTE_NS - 1)],
                },
                SubBarPath {
                    symbol: "aaa".into(),
                    bars: vec![sub(0, half - 1), sub(half, MINUTE_NS - 1)],
                },
            ],
            &mut OrderScript::new(vec![]),
        ),
        Err(SimulationError::DuplicateSubBarPath { .. })
    ));
}

#[test]
fn financing_uses_last_committed_mark_and_reconciles_report_totals() {
    let policy = FinancingPolicy {
        day_count: DayCount::Act365Fixed,
        accrual: AccrualInterval::FixedSeconds { seconds: 120 },
        long_financing_annual_percent: declared_rate(365.0),
        short_financing_annual_percent: RateSource::NotApplicable,
        short_borrow_annual_percent: RateSource::NotApplicable,
        funding_interval_percent: declared_rate(1.0),
    };
    let instruments = InstrumentRegistry::build(&[
        InstrumentSpec::plain("aaa", "USD").with_financing(FinancingModel::Accrued(policy))
    ])
    .unwrap();
    let report = run(
        ExecutionSettings {
            instruments,
            ..free_settings()
        },
        &[ramp("aaa", 4)],
        &mut ScriptedStrategy::new(vec![(0, OrderSide::Buy, 1.0)]),
    )
    .unwrap();

    assert_eq!(report.financing_charges.len(), 1);
    let charge = &report.financing_charges[0];
    assert_eq!(charge.time_ns, 2 * MINUTE_NS);
    assert_eq!(charge.seconds_accrued, 120);
    assert_close(charge.units, 1.0, "financed units");
    assert_close(charge.mark_price, 101.5, "last committed mark");
    let expected_financing = 101.5 * 365.0 / 100.0 * 120.0 / (365.0 * 86_400.0);
    let expected_funding = 101.5 * 1.0 / 100.0;
    assert_close(charge.financing, expected_financing, "financing debit");
    assert_close(charge.funding, expected_funding, "funding debit");
    assert_close(
        charge.total,
        charge.financing + charge.funding,
        "charge identity",
    );
    assert_close(
        report.total_financing_cost,
        charge.total,
        "report financing total",
    );
    assert_close(
        report.final_cash,
        START_CAPITAL - 101.0 - charge.total,
        "cash after financing",
    );
}
