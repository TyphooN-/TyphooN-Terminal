# ADR-110: Market Session Status Display (xStocks 24/5 + US Equities)

**Status:** Implemented with documented limitations | **Date:** 2026-06-08

## Context

The market-status chip in the toolbar was a binary OPEN/CLOSED label driven by
Alpaca's `/v2/clock` `is_open` flag. That flag is true **only** for the core
(regular) session, so during pre-market it read "US equities CLOSED · opens in
55m" even though the market is in pre-market with the core open ~55m out — Kraken
Pro shows "Open (Pre-market) · Core in …" for the same instant.

Kraken's tokenized stocks (xStocks) trade **24/5** — Sunday 8:00 PM ET →
Friday 8:00 PM ET — cycling four sessions each weekday: **overnight** (8 PM–4 AM,
Blue Ocean ATS), **pre-market** (4:00–9:30 ET), **core/regular** (9:30–16:00,
NASDAQ/NYSE), **after-hours** (16:00–20:00). A subset of ~10 popular xStocks
(TSLAx, SPYx, NVDAx, AAPLx, GOOGLx, QQQx, CRCLx, HOODx, MSTRx, GLDx) trade
**24/7** including weekends; most others are 24/5 and closed on US market
holidays.

This schedule is **published and deterministic** (Kraken support/docs), so the
session label does not require a live API. We separately asked whether Kraken's
API exposes the per-symbol schedule directly:

- **Public documented API** (`docs.kraken.com`): no. It is Spot / WebSocket /
  Futures / FIX (crypto). No equity/xStock trading hours, calendar, holidays, or
  session status, and no tokenized-stocks REST surface.
- **Internal iapi** (`iapi.kraken.com/api/internal`, already used for xStock
  prices/history): partial, and the useful part is already fetched. The catalog
  (`/markets/all/equities`) carries per-symbol **`overnight_trading_support`**
  (`enabled`/`disabled`), `vendor_attributes` (incl. `fractional_extended_hours_
  enabled`), and `has_tokenized`. The ticker carries `ext_trd_hrs`. The **full
  schedule panel** (weekly grid, holidays, listing exchange, timezone, "Core
  trading hours start in") is served by an undocumented iapi endpoint that could
  not be found by path-guessing (~26 candidates returned `Unknown method`); it
  must be captured from the Kraken Pro frontend (browser DevTools → Network).

## Decision

Keep tokenized xStock hours and US equity hours separate, and select the
appropriate labels for the active chart and broker:

1. **`kraken_xstocks_session_status_at(now, overnight_enabled)`** — the 24/5
   xStocks cycle (overnight / pre / core / after), weekend-closed Fri 8 PM →
   Sun 8 PM ET. Used for Kraken-equity charts.
2. **`us_equities_session_status_at(now, is_open, next_open, next_close)`** —
   Alpaca's core clock plus a separate scheduled 24/5 overlay for eligible US
   equities. The clock does not attest to overnight trading eligibility.
3. **`UsEquitySchedule::NyseArca23x5`** — scheduled exchange hours, shown as a
   reference for US equities independently of the Alpaca clock.

Data sources for correctness:

- **Eastern time** comes from `us_eastern_offset_seconds` (DST-aware: 2nd Sunday
  March → 1st Sunday November), not a tz database.
- **US-equities holidays and half-days** use the published recurring rules.
  Alpaca's `is_open`, `next_open`, and `next_close` refine its core-session
  display. A derived exchange schedule cannot attest to unscheduled closures.
- **Per-symbol overnight** comes from the catalog `overnight_trading_support`
  flag we already fetch: `Some(false)` symbols are CLOSED 8 PM–4 AM (pre/core/
  after only); unknown/`Some(true)` get the full 24/5 cycle. Threaded as
  `KrakenEquityMarket.overnight_trading` → `kraken_equity_no_overnight` set →
  the session calculator.

## Implemented (2026-06-08)

- Pre-market fix: `us_equities_session_status_at` replaces the binary label.
- Per-symbol overnight: `overnight_trading` plumbed engine→native; the toolbar
  passes `overnight_enabled` per symbol.

## Implemented (2026-07-03) — interim US-market holiday awareness

The "small hard-coded NYSE/NASDAQ holiday table" interim option shipped, as a
**rule-based** calendar rather than a maintained year list (no annual upkeep):
`typhoon_engine::core::market_session::us_market_holiday` computes New Year's
(with the Dec-31 observed case), MLK Day, Washington's Birthday, Good Friday
(Easter computus), Memorial Day, Juneteenth (≥2022), Independence Day, Labor
Day, Thanksgiving, and Christmas, applying the exchange Sat→Fri / Sun→Mon
observation rule; `is_us_market_trading_day` combines it with the weekday
check. The xStocks calculator (`kraken_xstocks_session_status_at`) now:

- labels a holiday ET date `CLOSED · US market holiday (<name>)` instead of a
  normal session, opening at the next trading day's 04:00 ET pre-market;
- skips the Sunday 20:00 ET weekend open when Monday is a holiday (e.g. Labor
  Day weekend opens Tuesday pre-market);
- refuses to promise an overnight session into a holiday (Thursday evening
  before Good Friday reads CLOSED; Thursday after-hours counts down to the
  8 PM close). Conservative by design — prefer CLOSED over falsely OPEN.

Unit-tested in engine (`us_market_holidays_cover_fixed_observed_and_rule_based_dates`)
and native (`kraken_xstocks_session_status_is_holiday_aware`). The Kraken
xStocks model does not infer early closes from the US equity calendars.

## US equity overnight rollout

All boundaries are Eastern time and half-open. On an ordinary trade date:

| Schedule | Overnight (prior evening through trade date) | Early / core / late |
| --- | --- | --- |
| NYSE Arca 23/5 | 21:00–04:00; 20:00–21:00 exchange pause Monday–Thursday | 04:00–09:30 / 09:30–16:00 / 16:00–20:00 |
| Alpaca equity 24/5 | 20:00–04:00; only ATS venues are available during the NMS pause | 04:00–09:30 / 09:30–16:00 / 16:00–20:00 |

Arca's first overnight session began Sunday, December 6, 2026 at 21:00 ET
for the December 7 trade date. Before launch, the Arca policy has no overnight
window. Each schedule closes for the weekend after Friday's late session and
starts again Sunday evening when Monday is a trade date. A full market holiday
suppresses the prior evening's session; the next valid trade date can open on
the holiday evening. A standard half-day retains the overnight session, ends
core at 13:00 ET, and ends late trading at 17:00 ET. The 20:00 ET trade-date
roll is separate from reopening, from the civil date, and from clearing or
settlement. For special closures or nonstandard hours, use published replay
exceptions rather than treating the recurring live schedule as authoritative.

**Dataset and replay.** Choose `NYSE Arca 23/5` or `Alpaca equities 24/5` in
Dataset Inspector for new US equity datasets. Intraday QA checks that a
start-stamped bar's interval overlaps a scheduled session. Daily and coarser
bars are session labels, not overnight execution timestamps. These policies
don't count every unprinted intraday slot as missing. Existing datasets and
their policy identities are unchanged. For strategy execution, bind the
matching `TradingCalendarSpec` to the instrument; the dataset's QA policy does
not silently change the execution calendar. A published closure applies to
the whole trade date, and a published early close changes daytime windows
without removing the prior evening's overnight session.

**Data coverage.** Alpaca's documented SIP feed carries overnight NMS data
from 21:00–04:00 ET with the appropriate subscription. The terminal retains its
existing SIP-first, IEX fallback paths. IEX is not equivalent to SIP; a Yahoo
regular, pre-, or post-market quote is a fallback, not proof of overnight
coverage. Alpaca documents separate BOATS and indicative/delayed `overnight`
feeds. This terminal does not automatically subscribe to an ATS feed or
combine ATS and SIP history into 24/5 OHLCV. The 20:00–21:00 ET exchange pause
can therefore have no new chart data even when Alpaca's schedule is open.
Provider timestamps, not local receipt time, gate equity price overlays and
the merged cache's live-price anchor. The regular reference close is separate
from the last extended-hours price. Without a valid provider regular close,
the last price can still display but the watchlist's Ext% comparison and the
US-equity chart's close badge are withheld. A watchlist refresh cannot replace
an execution with an older or untimed price, including when both trades fall
within one second. Only actively routed Kraken xStocks may retain their entire
Friday comparison for the weekend. Alpaca book updates and executions are
coalesced independently. Intraday equity chart VWAP groups
bars by the 20:00 ET trade-date boundary, not UTC midnight. Aggregated bars use
their start label; an already aggregated bar is not split across sessions.

**Orders and alerts.** Neither a scheduled window nor a live quote authorizes
an order. Alpaca controls account and symbol eligibility and supported order
parameters; the compact Alpaca ticket does not submit extended-hours orders.
Kraken and options schedules are not reclassified. The NMS schedule drives
halt polling and re-probe cadence; the local Rule 201 estimate still requires
a current trade date's regular-session price.

## Deferred — needs the real iapi schedule endpoint (plan later)

Capture the undocumented per-symbol schedule endpoint from Kraken Pro DevTools,
then wire it (cached, low-frequency) to provide:

1. ~~**Authoritative xStock holidays.**~~ Interim rule-based holiday table
   shipped 2026-07-03 (above); the endpoint would still be more authoritative
   for exchange-specific one-off closures (e.g. mourning days).
2. **24/7 tier.** The ~10 weekend-trading symbols are not distinguishable from
   the catalog flags, so they still show weekend-CLOSED. Needs the endpoint (or a
   maintained list) to flag them.
3. **Exact half-day / early-close times** (e.g. 1 PM ET closes), beyond what
   Alpaca's `next_close` already gives the US-equities label.

## Regression guards

- Do **not** regress the market chip to a binary OPEN/CLOSED — pre/after/overnight
  are distinct sessions, not "closed."
- Keep Kraken xStocks, the Arca exchange reference, Alpaca broker hours, and
  regular-session-only consumers distinct.
- Per-symbol overnight must come from the catalog `overnight_trading_support`
  flag, not be assumed uniform; unknown defaults to overnight-enabled.
- ET conversion stays in `us_eastern_offset_seconds` (DST-aware); don't hard-code
  a single UTC offset.

## Relationship to Other ADRs

- ADR-101 (Kraken iapi AIMD limiter) and ADR-102 (xStocks gap-fill) cover the
  same iapi surface; this ADR adds the trading-session view of it.
- ADR-057 (Yahoo extended-hours watchlist) is the related pre/post-market quote
  work.

## Sources

- Kraken xStocks: <https://www.kraken.com/xstocks>
- Market hours explained: <https://support.kraken.com/articles/market-hours-explained>
- 24/7 on Kraken Pro: <https://blog.kraken.com/product/xstocks/24-7-on-kraken-pro>
- SIFMA extended-hours recommendations: <https://www.sifma.org/issues/market-structure/extended-trading-hours>
- NYSE Arca launch and published holiday calendar: <https://www.nyse.com/publicdocs/nyse/NYSE_Extended_Hours_Trading_FAQ.pdf>, <https://www.nyse.com/trade/hours-calendars/>
- Alpaca NMS rollout and SIP/ATS feed scope: <https://docs.alpaca.markets/us/docs/nms-exchanges-235-overnight-dec-6-2026-faq>
- Alpaca 24/5 sessions and feed plans: <https://docs.alpaca.markets/us/docs/245-trading-for-trading-api>
- Alpaca daytime half-day hours: <https://alpaca.markets/blog/alpaca-introduces-stock-trading-from-4-am-to-8-pm-et/>
