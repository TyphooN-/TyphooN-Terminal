# ADR-029: Broker market-data sync scheduler lifecycle

> **Note (2026-06-10):** References to tastytrade in this document are historical.
> After ADR-111 the active brokers are Kraken + Alpaca only.

Status: Accepted
Date: 2026-05-20

## Context

TyphooN Terminal can sync large active broker universes: Alpaca equities, Kraken Spot, Kraken Securities/xStocks, and Kraken Futures. A naïve scheduler pass that scans every symbol/timeframe or releases queue slots on the first cache-write notification does not scale well:

- Kraken Spot's public AssetPairs universe is intentionally complete, including fiat-quoted crypto, crypto crosses, xStocks, and spot FX.
- Each logical broker fetch can emit multiple runtime messages: a cache-write `BarsFetched`, optional classification messages such as backfill-complete/no-data, then a terminal `FetchSettled` message.
- If a pending key is cleared on `BarsFetched`, the scheduler can refill the same symbol/timeframe before the terminal settlement and classification messages have landed.
- Scanning the full broker universe on every refill wastes UI-thread time while background network workers are the real bottleneck.

## Decision

The broker sync scheduler is rotating-window and high-timeframe-first for broad automated Kraken and Alpaca work.

1. Walk rotating windows of `(timeframe, symbol)` slots:
   - `1Month` across eligible symbols in lanes that schedule it,
   - then `1Week`,
   - then `1Day`,
   - continuing down to `1Min`.
2. Candidate construction uses bounded rotating scan windows and normalized
   pending/tombstone indexes. Strict broad equity coverage may advance through
   successive windows to locate actionable work at the highest incomplete
   timeframe, while returned batch size and in-flight work remain bounded.
   Match the workset to dispatch eligibility before taking a slot. Kraken Spot
   and Futures schedule native `1Week` through `1Min`, not `1Month`; a constructed
   timeframe would otherwise stay Missing and block the entire descent. Manual
   `BARDATA` uses the same timeframe eligibility when checking for missing bars.
   Both broker workers settle non-native requests without fetching or writing a
   native cache row. Kraken Futures also rejects non-Futures symbols from the
   shared focus set before selection so opening an equity chart cannot strand a
   Futures batch.
3. Select work by bucket in this order: `Missing`, `Stale`, `Backfill`.
4. Skip any `(symbol, timeframe)` whose normalized pending key already exists.
5. Alpaca retry-queue entries are also scheduler exclusions. Retry dispatch owns
   those keys until their backoff expires, preventing rate-limited partial
   results from being immediately requeued by the broad scheduler.
6. Use persisted no-data and backfill-complete markers to avoid repeating known unproductive backfills.
   Alpaca has app-side persisted no-data tombstones. A new tombstone cannot
   override a backfill-complete mark or non-empty cached sync state, including
   derived rows. Reconciliation still removes old conflicts and covers writes
   that have not yet landed in the snapshot. Kraken uses broker-unresolvable
   and provider-specific backfill-complete bookkeeping. Backfill-complete
   markers are stored under `{broker}:backfill_complete_pairs` and suppress
   repeat `Backfill` scheduling while still allowing Missing/Stale freshness sync.
   Persisted broker-unresolvable markers are kept in per-broker `HashSet`
   indexes (`broker -> SYMBOL:TF`) so each candidate suppression check is an
   O(1) membership lookup and the scheduler no longer rebuilds filtered
   tombstone sets on every refill.
7. Brokers with explicit terminal settlement messages keep their pending slot until settlement:
   - Alpaca: `AlpacaFetchSettled`
   - Kraken Spot: `KrakenFetchSettled`
   - Kraken Futures: `KrakenFuturesFetchSettled`
8. `BarsFetched` remains an intermediate UI/cache refresh signal for those brokers; it must not own scheduler release.
9. Settlement handlers release provider-specific pending keys and coalesce refill
   requests at the end of the broker-message drain. During saturated heavy sync
   (`pending > 200`), event-driven broad refill is deferred to the existing periodic
   full-tilt scheduler; settlement-driven refill resumes below that high-water mark.
   Alpaca failure/rate-limit settlements do not immediately refill; the retry queue
   or the next normal scheduler tick controls the next attempt.

## Consequences

- Scan windows and queued batches are bounded. Strict high-timeframe-first
  selection can still walk successive windows when a tier has no actionable work.
- Deprecated broker lanes were removed from master; the active rotating selectors are Kraken and Alpaca.
- Sync budgets live in `typhoon-native/src/app/sync_config.rs`; shared Kraken permit constants moved down to `typhoon_engine::broker::sync_config` for broker-runtime reuse.
- Async broker fetch workers now live in `typhoon_engine::broker::bar_fetch` and are routed by `typhoon-broker-runtime`, keeping network-response parsing and task dispatch out of the native app-shell integration file.
- High timeframes obtain broad initial coverage before low-timeframe backfills consume the queue.
- Manual/foreground and background fetches are deduplicated through the same normalized pending-key sets.
- Thin-history or provider-exhausted instruments converge instead of being requeued every few seconds after successful bounded responses.
- Recent successful writes are merged back into rebuilt sync-state maps so a `bg_rev` bump does not immediately make a just-settled pair look stale again. This applies both in scheduler entry points and in the app-frame cache refresh path.

## Verification

Use targeted tests before wider checks:

```bash
cargo test -p typhoon-native app::sync_workset::tests::select_alpaca_sync_workset_rotating
cargo test -p typhoon-native app::market_data_sync::tests::kraken_futures_
cargo test -p typhoon-native app::trade_ops::tests::alpaca_no_data_cannot_override_cached_bars_without_a_backfill_mark
```

Then run:

```bash
cargo fmt --all
cargo check -p typhoon-native
```


## Tiered Priority Model (2026-06-10)

To balance full-universe coverage with UI responsiveness, the scheduler classifies symbols into three priority tiers before applying the existing high-timeframe-first and bucket ordering:

### Tiers
- **Tier 1 – MTF Grid / Foreground**: Open or focused symbols in the MTF Grid + the currently visible single-chart symbol. These receive the highest priority.
- **Tier 2 – Active**: Watchlist symbols + current positions/holdings.
- **Tier 3 – Background**: Everything else in the Kraken + Alpaca universe.

### Ordering within tiers
Timeframes are processed high-to-low:
`1Month → 1Week → 1Day → 4Hour → 1Hour → 30Min → 15Min → 5Min → 1Min`

### Bounded concurrency
When Tier 1 or Tier 2 work is available, the effective batch size for pure Tier 3 (background) work is reduced to prevent foreground starvation.

### Rationale
This model ensures that research packets, outlier detection, and MTF Grid charts get fresh data first, while the broad universe continues to converge in the background without starving the UI.
