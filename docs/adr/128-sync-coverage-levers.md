# ADR-128: Sync-Coverage Levers (market-hours gate, reachable %, WS ceiling)

**Status:** Accepted / Implemented | **Date:** 2026-06-28

Builds on **ADR-112** (demand-depth vs catalog-breadth sync lanes), **ADR-113 /
ADR-124** (cross-source equity merge), and **ADR-126** (primary/assist broker).
Touches the sync scheduler (`app/market_data_sync.rs`), the Sync Status
computation/display (`app/sync_status.rs`, `app/bar_sync.rs`), the Yahoo fallback
error path (`app/app_runtime_errors.rs`, `app/app_runtime_support.rs`), and the
Kraken WS OHLC lane (`app/kraken_ohlc_ws.rs`).

## Context

Overnight bar-sync coverage is near-flat: across ~7.5h the per-broker healthy
counts moved by tens of cells against denominators of ~74k–87k, and Alpaca sat at
*exactly* its prior value. This reads as "sync is stuck," but most of it is
structural, not a bug:

- **The denominators are ~87k cells** (catalog × timeframes) and the provider
  rate walls are fixed — Alpaca ~200 req/min, Kraken iapi ~6 req/s (Cloudflare),
  Yahoo an unauthenticated throttle. A single full Alpaca pass of 87k cells is
  ~7h *if* every request succeeded and none needed refreshing, so high coverage of
  that denominator is mathematically unreachable.
- **US equities were closed overnight**, so the equity breadth lanes
  (Alpaca/Yahoo) had no new intraday bars to fetch and could not progress.
- **A large tail of the denominator is provider-no-data** — symbols/timeframes a
  source genuinely does not carry. These can never become healthy, yet they were
  counted in the coverage %, pinning it visually low.

Three levers were considered to make real, honest progress without pretending the
rate walls don't exist. (A separate change — ADR-less, same date — gave the Yahoo
lane an escalating/decaying 429 backoff so one rate-limit event no longer pins the
lane dark for a flat 5 minutes.)

## Decision

### Lever 1 — market-closed gate on intraday-equity incremental fetches

When the US equities session (including extended hours) is **fully CLOSED**, a
**backfill-complete intraday** equity cell cannot gain a newer bar, so re-probing
it only burns Alpaca RPM. `queue_alpaca_fetch` now skips such a fetch when **all**
hold:

- `us_equities_closed()` — the Alpaca clock string reports `CLOSED` (not OPEN /
  PRE-MARKET / AFTER-HOURS, which can still print extended-hours bars; an empty
  status fails open).
- `is_intraday_equity_sync_tf(tf)` — `5Min`/`15Min`/`30Min`/`1Hour`/`4Hour`.
  Daily-and-higher settle at the close and stay worth pulling.
- `backfill_complete` — the cell has no historical gap left to fill.
- `!focus` — the actively-viewed chart is never gated.

This is deliberately scoped to **Alpaca**. Crypto rides Kraken (24/7, never
gated); Kraken xStocks are 24/5 on their own clock; Yahoo is already
429-self-limited and its intraday is a full-history pull where closed-hours
backfill is still useful. Net: closed-market RPM is redirected to lanes that can
progress (historical backfill, daily settles, 24/7 crypto) instead of re-probing
cells that cannot move.

### Lever 2 — additive "reachable %" (no-data excluded)

Sync Status now distinguishes *permanent provider-no-data* from *not-yet-fetched*.
A new `SyncStatsRow.unreachable` overlay counts cells where **every applicable
provider has tombstoned** the (symbol, tf) as no-data (`MergedSyncStatus::Unreachable`).
The first overlay covered only **Merged**. Source rows now also show known
no-data for their own targets where provider classifications are available.

The reporting is **additive**: the raw `healthy / total` and `pct_healthy` are
unchanged; the header chip shows a second figure —
`X% reachable (N no-data)` — where `reachable = healthy / (total − unreachable)`.
No existing number or test semantics changed. The tombstone snapshot
(`no_data_keys_by_source`) mirrors the scheduler's view: the per-broker
unresolvable index plus the persisted Alpaca no-data set folded into `alpaca`.

### Lever 3 — bounded full-universe WS waves replace permanent catalog subscriptions

Permanent full-catalog WS subscription was tried and rejected because it caused connection churn
("reset without closing handshake") plus multi-second snapshot-write stalls on the
render thread. Current native WS planning is bounded rather than demand-only:
persistent live subscriptions prioritize the demand set, while rotating snapshot
waves cover the WS-tokenized catalog across enabled native timeframes from `1Week`
through `1Min`, strict high-timeframe-first. `1Month` is derived from daily. Queue,
subscription, and writer bounds—not catalog exclusion—are the safety mechanism.
Non-tokenized equities still depend on iapi demand repair and assist/merged lanes.

## Consequences

- Coverage % is now **honest**: a permanently-no-data tail no longer reads as
  "pending work," and the closed-market gate stops the scheduler from spending RPM
  on cells that cannot move.
- The raw source percentages can stay below 100% because they include no-data
  cells. Reachable coverage can approach 100%, but regular new bars and provider
  rate limits can keep work outstanding. Measure equity catch-up during market
  hours as well as after a quiet period.
- Lever 1 is Alpaca-only by design. If Alpaca crypto is ever enabled, the gate
  must grow a crypto exemption (crypto is 24/7); today crypto never reaches this
  path.
- Lever 2's overlay is best-effort: it depends on the unresolvable index being
  built (it is, early, by the scheduler). Before then the reachable % equals the
  raw %, which is a safe degradation.

## Non-goals

- Raising any provider's request rate. The limiters are the real ceiling; only
  request **reduction** (TF derivation) and **redirection** (Lever 1) help.
- Changing the raw coverage definition. Lever 2 is purely additive.

## Update 2026-07-24 — the last non-converging loop, and reading the gauge

An overnight log review (window hidden the whole time; the ADR-134 pump logged
123,511 passes / 373,855 broker messages, so nothing was frozen) showed sync
throughput oscillating between 1 and ~2,200 cells/min and never settling at
zero, with the Sync Status headline sitting at "98.8% synced · 885 reachable
cells still to sync · 17,983 unavailable (no-data)".

The 17,983 unavailable cells are excluded from the `Available data` headline,
but the raw per-TF `% Synced` column keeps them in its denominator. That is why a
lane like Alpaca 15Min reads 60.2% while having exactly **one** genuinely
unsynced cell (12,586 symbols, 5,002 no-data). Some reachable work recurs as new
bars become due; a lane with no completions and a fixed set of reachable cells
needs a separate dispatch check.

One genuine non-converging loop did surface. The Kraken xStock WS OHLC snapshot
sweep re-queued the *same* 8 / 32 / 22-pair batches every ~20 minutes all night.
`KRAKEN_WS_SNAPSHOT_SWEEP_RETRY_BACKOFF_MS` was a **flat** 20 minutes, and
freshness is only recorded on a non-empty commit, so a `{SYM}x/USD` interval
Kraken serves no bars for was re-probed ~72×/day forever — WS connects,
subscribes, commits nothing, and re-arms.

Fix: the per-pair retry backoff now escalates with consecutive empty sweeps —
`kraken_ws_snapshot_retry_backoff_ms(streak)` doubles the 20-minute base per
empty sweep, capped at `KRAKEN_WS_SNAPSHOT_SWEEP_MAX_BACKOFF_DOUBLINGS` (6, so
~21h). The streak lives in `kraken_ws_snapshot_empty_streak` and is **cleared
the moment the pair commits real bars** (`handle_kraken_ws_bars_committed`), so
a token that starts trading returns to the 20-minute cadence immediately. This
keeps the "it might list later" probe while removing the churn; it does not
change coverage numbers, because those pairs were never producing data.

Also fixed here: the broker summary line in Sync Status rendered every broker in
one `horizontal_wrapped` row, which split labels at arbitrary widths and made
the `reachable` / `no-data` qualifiers hard to attribute to a broker. It is one
broker per line now.

## Reading the current gauge

`Available data` sums healthy cells in Merged equities, Kraken Spot, and Kraken
Futures over their expected cells minus no-data. It does not add Alpaca, Yahoo,
or native Kraken equities on top of the Merged equity union. The headline can
reach 100% when no reachable cells are stale or empty; it measures coverage, not
bar count or historical depth. The raw percent and per-source reachable figures
are useful for finding which lane needs attention.

A discovered Futures catalog can still show 0% if dispatch never runs. In the
`1Month` regression, non-native candidates monopolized the high-timeframe-first
selector and every one was rejected at dispatch. The fix keeps Futures in the
gauge and excludes unsupported work before scheduling (ADR-029). No provider
request limits were raised.
