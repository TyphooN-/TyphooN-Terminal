# TyphooN-Terminal

A native desktop trading terminal with full risk management and multi-timeframe charting — built in pure Rust with native GPU rendering (egui + wgpu) for Alpaca and Kraken market data.

**License:** [BUSL 1.1](LICENSE) ([Commercial](COMMERCIAL.md))

## At a Glance

| Metric | Value |
|---|---|
| **Build** | Native Rust workspace; binary size, memory, and startup time are build/workload dependent |
| **Codebase** | Six active crates: engine, broker runtime, native shell, chart UI, research UI, and transpiler |
| **Indicators** | 46+ chart indicators plus ~375 TA-Lib/Godel research surfaces |
| **Commands** | Research-only command palette (auto from COMMANDS registry) plus AI/research aliases; charting, drawing, indicator, timeframe, and screenshot controls are graphical UI only (ADR-133) |
| **Drawing Tools** | 89 drawing and annotation types |
| **Harmonic Patterns** | 10 (Gartley, Butterfly, Bat, Crab, Shark, Cypher, 5-0, Alt Bat, Deep Crab, Three Drives) |
| **Chart Types** | 5 (Candle, Heikin-Ashi, Line, OHLC Bars, Renko) |
| **Data Sources** | Alpaca, Kraken Spot/xStocks, Kraken Futures (+ Yahoo Chart corroborator) |
| **US Equity Sessions** | Separate [NYSE Arca 23/5 and Alpaca 24/5 schedules](docs/adr/110-market-session-status-xstocks-24-5-and-us-equities.md#us-equity-overnight-rollout), with explicit dataset and replay calendars. Feed coverage and order eligibility are separate. |
| **Cost** | Free for personal use ([commercial licensing](COMMERCIAL.md) available) |

---

## Features

| Feature | Description |
|---|---|
| **Charting** | Candlestick charts with 10K+ bar support, auto-load on timeframe change, multi-timeframe indicator overlays, separate indicator panes |
| **Risk Management** | 4 order modes: Standard (% risk), Fixed lots, Dynamic (min-balance scaling), VaR (percent/notional) |
| **Order Placement** | Draggable SL/TP lines, 6 order types (market/bracket/limit/stop/stop-limit/trailing), auto lot calculation |
| **Order Management** | Open positions panel with live P/L, trade history, cancel pending orders, smart partial close |
| **Price Alerts** | Persistent price/indicator alerts with in-app state and configured Discord/Pushover/ntfy delivery |
| **Backtester (first draft)** | 5 fixed bar-close strategies (SMA Cross, NNFX, KAMA Cross, Fisher Cross, RSI Mean-Rev), equity curve, trade ledger, and summary metrics; ADR-135 defines the StrategyQuant X + NNFX Algo Tester parity program |
| **WebSocket Streaming** | Real-time trades/quotes via Alpaca WebSocket, Time & Sales |
| **Options Chain** | Full Greeks, strike/expiry/bid/ask via Alpaca options API |
| **Stock Screener** | Filter by price, volume, sector, change%, tradable/shortable flags |
| **Command Palette** | ~ (tilde) research launcher: BACKTEST, RISK_CALC, SCREENER, SEC, NEWS, FRED, RESEARCH_PACKET |
| **Watchlist** | Multi-symbol quote monitor with live prices and daily change |
| **Storage Manager** | View, delete, compact (zstd-22), and schedule idle auto-compaction by symbol/source |
| **Multi-Window** | Open additional terminal windows (NEW_WINDOW/POPOUT) for multi-monitor setups |
| **Chart Templates** | Save/load indicator configs and order mode |
| **Workspace Profiles** | Save/load entire layout (tabs, indicators, pane sizes) |
| **Drawing Tools** | 89 types: trend, fib, ray, ruler, rectangle, channel, pitchfork, Elliott, Gann, regression, arrows, labels + GPU rendering |
| **Multi-Chart Layouts** | MTF grid (2-5 timeframes with full NNFX indicators per cell) |
| **Screenshot Export** | Graphical UI capture path for chart screenshots, with an in-app screenshots browser |
| **Push Notifications** | Pushover + ntfy.sh for mobile alerts |
| **CSV Export** | Export trade history as CSV |
| **Chart Types** | Candlestick, Heikin-Ashi, Line, OHLC Bar, and Renko chart rendering |
| **Risk/Reward Overlay** | Visual profit/loss zones on chart when SL/TP lines set |
| **Trade Journal** | Log trades with notes, review history (~ →JOURNAL) |
| **Position Calculator** | Risk-based sizing with R:R ratio (~ →CALC) |
| **Chart Annotations** | Text markers on chart bars through the graphical drawing controls |
| **Regime Detection** | ADX-based trending/ranging/choppy state in dashboard |
| **Pattern Recognition** | Harmonic pattern auto-detection plus manual H&S/triangle/pattern annotation tools; classic double-top/H&S auto-detection is deferred |
| **Sentiment Analysis** | Keyword-based bullish/bearish scoring from news (~ →SENTIMENT) |
| **Volatility Surface** | Options IV heatmap by strike×expiry (~ →VOLSURF) |
| **Portfolio Heat Map** | Finviz-style colored boxes by P&L (~ →HEATMAP) |
| **Bracket Order UI** | Visual OCO/bracket placement through the trading panel and chart trade lines |
| **Alert Dashboard** | Cross-watchlist alert monitoring (~ →ALERTBOARD) |
| **Renko Charts** | ATR-based Renko brick charting |
| **GUI Menu Bar** | File/View/Trading/Tools/Research/Analysis dropdown menus |
| **Draggable Tabs** | Drag-and-drop tab reordering (unique — no competitor has this) |
| **Ray / Ruler** | TradingView-style ray and measurement tools |
| **Bid/Ask Spread** | Real-time bid/ask/spread display from Alpaca quotes |
| **Time & Sales** | WebSocket trade stream in scrolling panel |
| **Account Activities** | Deposits, withdrawals, dividends, fills history |
| **Insider Trading** | SEC Form 4 filings via EDGAR (command palette: INSIDER) |
| **Context Menu** | Right-click chart for drawing tools, alerts, copy price |
| **Pending Orders on Chart** | Open orders visualized as colored price lines |
| **Data Window** | Fixed OHLCV + all indicator values at cursor position |
| **Multi-Condition Alerts** | RSI > 70, KAMA crosses SMA200, Fisher > 0, dividend alerts |
| **Walk-Forward Testing (first draft)** | Fixed SMA 70/30 in-sample/out-of-sample windows; general multi-OOS, walk-forward matrix, and cross-check workflows are roadmap work |
| **Monte Carlo Risk** | GPU portfolio-return simulations for risk-of-ruin/drawdown; strategy trade/data/execution perturbation tests are roadmap work in ADR-135 |
| **Correlation Matrix** | Pairwise Pearson correlation heatmap from cached bars |
| **Portfolio Breakdown** | Positions grouped by asset class with $ value/P&L |
| **Drawing Properties** | Right-click drawings: color picker, line width, delete |
| **Earnings Calendar** | Corporate actions table via command palette |
| **FRED Economic Data** | Fed Funds, CPI, GDP, Treasury yields, VIX, M2 Supply (free API key) |
| **AI Trading Assistant** | Claude / GPT / Gemini / Grok / Mistral / Perplexity / local Ollama-LM Studio with market context |
| **NNFX Strategy** | KAMA + Fisher Transform backtesting strategy — optimized for D1/W1/MN1 |
| **Options P&L Calc** | Multi-leg payoff diagram with canvas rendering (~ →OPTCALC) |
| **Sector Rotation** | S&P 500 sector ETF heatmap with daily/weekly % (~ →SECTORS) |
| **Options Strategy** | Live chain viewer, presets (spreads, condors), aggregate Greeks (~ →OPTSTRAT) |
| **Community Chat** | Matrix protocol chat via ~ (tilde) → CHAT, no server needed |
| **Broker Abstraction** | Typed protocol/capability model for adapters that reuse normalized chart, watchlist, depth, account, and execution surfaces |
| **Multi-Account** | 4 uniform Alpaca slots; successfully connected accounts round-robin historical requests/batches into one shared cache namespace (up to ~4× aggregate key budget, independent of Primary) + Kraken trading identities, explicit Broker / Account order targeting (default Primary), account-primary cycling, and opt-in TradeCopy (`TRADECOPY`) |
| **Indicators** | 46+ chart indicators: NNFX system, standard overlays/oscillators, Ehlers DSP, MTF overlays, volume/supply-demand, and GPU/CPU parity paths |
| **Security** | 21-pass audit (97 findings): OS-native keyring credentials, input validation, HTTP timeouts, path traversal, CSP, config bounds, zeroize, async lock optimization |
| **Analyst Ratings** | Finnhub consensus: stacked buy/hold/sell chart + price targets (~ →ANR) |
| **Fear & Greed** | Market sentiment gauge (0-100) + 30-day sparkline (~ →FEAR) |
| **Dark Pool** | FINRA RegSHO daily short volume with gauge visualization (~ →DARKPOOL) |
| **Congress Trading** | House Stock Watcher: congressional trades filterable by symbol/rep/party (~ →CONGRESS) |
| **Earnings Overlay** | Graphical E/D/S markers on chart for earnings, dividends, and splits |
| **World Indices** | 14 major indices across Americas/Europe/Asia-Pacific, auto-refresh (~ →WEI) |
| **Forex Dashboard** | ECB rates + 6×6 cross rate matrix (~ →FX) |
| **Crypto Market** | CoinGecko top 50 + trending + 7-day sparklines (~ →CRYPTO) |
| **Yield Curve** | Treasury rates with 2Y-10Y inversion detection (~ →YIELD) |
| **GPU Chart Engine** | Native egui-painted candlesticks, drawings, panes, lines, histograms, and fills on a wgpu-backed surface |
| **Draggable Panel Splitter** | Resize chart/sidebar panels by dragging the divider — layout persists across sessions |
| **Economic Calendar** | Finnhub economic events: FOMC, NFP, CPI, PMI with impact ratings (~ →ECON) |
| **Kraken Primary Market Data** | Public Spot/xStocks universe sync with no API key; async OHLCV queueing paced to Kraken's public limits with cooldown |
| **Kraken Futures Market Data** | Public futures instrument discovery + async OHLCV sync under `kraken-futures:SYMBOL:TF`; no API key needed |
| **Weekend Crypto Live** | Adaptive polling: 60s (M1), 2.5min (M15), 5min (H1+) — magenta-colored weekend candles |
| **Chart Right Margin** | 5-bar right margin (MT5 chart shift style) for price action breathing room |
| **Unusual Volume Scanner** | Detect abnormal volume spikes across symbols (~ →UNUSUAL_VOLUME) |
| **Multi-Signal Anomaly Scanner** | 4-dimensional scan: VaR + EV + ATR + SEC with tradability indicators (~ →ANOMALY) |
| **MTF Grid Visibility** | Per-tab checkboxes to show/hide individual timeframes in multi-timeframe grid |
| **Storage Pagination** | Paginated storage manager for large cache databases |
| **Command Console** | Quake-console palette with fuzzy search over registered commands (plus research-surface commands/aliases) |

---

## NNFX Indicator System

Ported from the [MQL5-NNFX-Risk_Management_System](https://github.com/TyphooN-/MQL5-NNFX-Risk_Management_System) with exact visual parity.

### Main Chart (enabled by default)

| Indicator | Source | Description |
|---|---|---|
| **MultiKAMA** (10/2/30) | KAMA.mqh / MultiKAMA.mqh | Kaufman Adaptive MA from multiple timeframes, white, width 2 |
| **200 SMA** | Standard | Yellow, width 1 |
| **MTF SMA** | Standard | H1/H4/D1/W1 200SMA + W1/MN1 100SMA — Tomato (H1), Magenta (H4+) |
| **Previous Candle Levels** | PreviousCandleLevels.mqh | MTF previous bar high/low — H1/H4/D1/W1/MN1 |
| **ATR Projection MTF** (14) | ATR_Projection.mqh | MTF open ± ATR bands (M15/H1/H4/D1/W1/MN1) — solid yellow, width 2 |
| **Supply/Demand Zones** | Custom | Filled rectangles at impulse move origins — green (demand), red (supply) |

### Separate Panes (enabled by default)

| Indicator | Source | Description |
|---|---|---|
| **Ehlers Fisher Transform** (32) | EhlersFisherTransform.mqh | Color-changing line (green bullish / red bearish) + gray signal line |
| **BetterVolume** | Custom | Volume histogram colored by price action (climax/churn/high/low) |

### MTF MA Grid

| Row | Description |
|---|---|
| SMA200 | Price above/below 200 SMA on H1/H4/D1/W1 — green/red dots |
| KAMA | Price above/below KAMA on each timeframe |
| Fisher | Fisher Transform bullish/bearish state per timeframe |

### Standard Indicators (disabled by default)

EMA (50/200), SMA (50), DEMA (21), RSI (14), MACD (12/26/9), Bollinger (20), ATR (14), VWAP, RVOL (10), Volume, Stochastic (14/3/3), CCI (20), ADX (14), Williams %R (14), Ichimoku Cloud, Parabolic SAR, OBV, Momentum (10), WMA (20), HMA (20)

---

## Risk Engine

Full port of TyphooN EA v1.420 risk management from MQL5 to Rust:

| Module | Description |
|---|---|
| **margin.rs** | Forward-looking TRIM, PROTECT urgency, spread tolerance, usable margin with buffer |
| **risk.rs** | All 4 order modes (Standard/Fixed/Dynamic/VaR), RiskLots calculation, lot normalization |
| **var.rs** | VaR calculation with inline StdDev, inverse cumulative normal, configurable confidence |
| **position.rs** | Broker position tracking, break-even detection, SL/TP P/L, risk/reward ratio |

Unit tests cover margin math, lot sizing, VaR, and broker position calculations.

---

## Keyboard Shortcuts

| Key | Action |
|---|---|
| `~` | Open the command console |
| `Ctrl+N` / `Ctrl+W` | New / close chart tab |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / previous tab |
| `Ctrl+1..9` | Jump to tab by number |
| `Alt+1..9` | Switch timeframe on the active chart |
| `Alt+T` / `Alt+F` / `Alt+H` / `Alt+V` / `Alt+R` | Draw trend line / Fibonacci / horizontal / vertical / rectangle |
| `Alt+E` | Eraser mode |
| `Alt+C` | Cycle chart type |
| `Alt+L` | Toggle log price scale |
| `Ctrl+Z` / `Ctrl+Shift+Z` | Undo / redo drawing |
| `Delete` / `Backspace` | Remove last drawing |
| `F5` | Refresh analytics |
| `Esc` | Close palette / cancel drawing / dismiss card |

See [KEYBOARD_SHORTCUTS.md](docs/KEYBOARD_SHORTCUTS.md) for the full reference.

---

## Architecture

**Pure Rust native GPU renderer** — egui + wgpu (Vulkan/Metal/DX12).

Chart path: SQLite TTBR cache → zstd decode → owned Rust bars → chart state and indicator computation → egui paint primitives on the wgpu-backed native surface. Provider ingestion and persistence boundaries may still serialize JSON; the render path has no browser IPC.

### Documentation

| Document | Purpose |
|---|---|
| [ARCHITECTURE.md](docs/ARCHITECTURE.md) | Native GPU architecture, data flow, project structure |
| [INDICATORS.md](docs/INDICATORS.md) | All 46+ chart indicators with parameters and colors |
| [KEYBOARD_SHORTCUTS.md](docs/KEYBOARD_SHORTCUTS.md) | Keybindings, commands, menu reference |
| [PERFORMANCE.md](docs/PERFORMANCE.md) | Benchmarks, data pipeline timing, cache format |
| [ROADMAP.md](docs/ROADMAP.md) | Current status and future plans |
| [DESIGN_PHILOSOPHY.md](docs/DESIGN_PHILOSOPHY.md) | Core design principles |
| [API_KEYS.md](docs/API_KEYS.md) | Data source API key setup |
| [docs/adr/](docs/adr/) | Architecture Decision Records |

### ADR Index

> Removed-feature ADRs (Darwin/MT5/Tastytrade/CryptoCompare, LAN sync, WASM web client) were deleted in the 2026-06 Kraken + Alpaca scope reduction. ADR numbers are permanent identifiers and are **not reused**, so gaps in the sequence below are expected.

| ADR | Topic |
|---|---|
| [001](docs/adr/001-native-gpu-architecture.md) | Native GPU Architecture |
| [002](docs/adr/002-chart-engine.md) | Chart Engine |
| [003](docs/adr/003-sqlite-bar-cache.md) | SQLite Bar Cache |
| [004](docs/adr/004-multi-timeframe-indicator-support.md) | Multi-Timeframe Indicator Support |
| [005](docs/adr/005-indicator-visual-parity-with-mt5.md) | Indicator Visual Parity with MT5 |
| [006](docs/adr/006-security-model.md) | Security Model |
| [007](docs/adr/007-multi-tab-charts.md) | Multi-Tab Charts |
| [008](docs/adr/008-centralized-rate-limiter.md) | Centralized Rate Limiter |
| [009](docs/adr/009-multi-broker-architecture.md) | Multi-Broker Architecture |
| [010](docs/adr/010-indicator-system-32-indicators.md) | Indicator System (32+ Indicators) |
| [011](docs/adr/011-news-earnings-and-dividend-data.md) | News, Earnings, and Dividend Data |
| [012](docs/adr/012-auto-load-on-timeframe-bar-count-change.md) | Auto-Load on Timeframe/Bar Count Change |
| [013](docs/adr/013-sl-tp-planning-lines.md) | SL/TP Planning Lines |
| [014](docs/adr/014-order-management.md) | Order Management |
| [015](docs/adr/015-price-alerts.md) | Price Alerts |
| [016](docs/adr/016-drawing-tools.md) | Drawing Tools |
| [017](docs/adr/017-multi-timeframe-grid.md) | Multi-Timeframe Grid |
| [019](docs/adr/019-ehlers-dsp-indicators.md) | Ehlers DSP Indicators |
| [020](docs/adr/020-free-api-expansion-data-sources-research.md) | Free API Expansion — Data Sources Research |
| [027](docs/adr/027-bookmap-style-depth-heatmap.md) | Bookmap-Style Depth Heatmap |
| [028](docs/adr/028-scott-carney-harmonic-pattern-detection.md) | Scott Carney Harmonic Pattern Detection |
| [029](docs/adr/029-broker-market-data-sync-scheduler-lifecycle.md) | Broker market-data sync scheduler lifecycle |
| [030](docs/adr/030-gpu-compute-architecture-wgpu-compute-shaders-for-all-numerical-work.md) | GPU Compute Architecture — wgpu Compute Shaders for All Numerical Work |
| [031](docs/adr/031-dependency-version-alignment.md) | Dependency Version Alignment |
| [032](docs/adr/032-performance-architecture-background-data-render-decoupling.md) | Performance Architecture — Background Data + Render Decoupling |
| [033](docs/adr/033-background-data-channels-zero-db-queries-on-ui-thread.md) | Background Data Channels (Zero DB Queries on UI Thread) |
| [034](docs/adr/034-fundamentals-engine-enterprise-value-earnings-dividends.md) | Fundamentals Engine (Enterprise Value, Earnings, Dividends) |
| [036](docs/adr/036-data-pipelines-and-rendering-architecture.md) | Data Pipelines & Rendering Architecture |
| [037](docs/adr/037-symbol-specs-tracking-and-radar-export.md) | Symbol Specs Tracking & Radar Export _(removed with MT5 by ADR-111)_ |
| [038](docs/adr/038-gpu-strategy-optimizer-and-mql5-export-pipeline.md) | GPU Strategy Optimizer & MQL5 Export Pipeline |
| [039](docs/adr/039-security-by-design-credential-and-data-protection.md) | Security by Design — Credential & Data Protection |
| [040](docs/adr/040-typhoon-transpiler-pipeline-source-to-gpu-cpu-execution.md) | TyphooN Transpiler Pipeline — Source to GPU/CPU Execution |
| [041](docs/adr/041-gpu-cpu-indicator-audit-parity-verification.md) | GPU/CPU Indicator Audit — Parity Verification _(→ merged into ADR-030)_ |
| [043](docs/adr/043-bettervolume-full-mql5-port-emini-watch-algorithm.md) | BetterVolume — Full MQL5 Port (Emini-Watch Algorithm) |
| [044](docs/adr/044-performance-and-security-audit.md) | Performance & Security Audit |
| [047](docs/adr/047-feature-audit-and-gap-closure-record.md) | Feature Audit and Gap-Closure Record |
| [048](docs/adr/048-drawing-tools-and-ux-parity-with-tradingview.md) | Drawing Tools & UX Parity with TradingView |
| [050](docs/adr/050-broker-bar-data-provider-maximum-history.md) | Broker Bar Data — Provider-Maximum History |
| [051](docs/adr/051-kraken-as-full-broker-data-trading.md) | Kraken as Full Broker (Data + Trading) |
| [053](docs/adr/053-notification-system-discord-pushover-ntfy-sh.md) | Notification System — Discord, Pushover, ntfy.sh |
| [056](docs/adr/056-screener-framework-ev-fundamentals-and-signal-scanning.md) | Screener Framework — EV, Fundamentals, and Signal Scanning |
| [057](docs/adr/057-yahoo-finance-extended-hours-watchlist.md) | Yahoo Finance Extended Hours Watchlist |
| [059](docs/adr/059-ssd-write-reduction-strategy.md) | SSD Write Reduction Strategy |
| [060](docs/adr/060-optimization-roadmap-2026-04-08.md) | Optimization Roadmap (2026-04-08) _(→ merged into ADR-098)_ |
| [061](docs/adr/061-no-unwrap-policy-production-error-handling.md) | No Unwrap Policy — Production Error Handling |
| [062](docs/adr/062-analytics-and-screening-expansion.md) | Analytics & Screening Expansion |
| [063](docs/adr/063-event-calendar-and-targeted-outlier-scanners.md) | Event Calendar & Targeted Outlier Scanners |
| [064](docs/adr/064-broker-scope-filter-forexfactory-calendar-perf-pass-unwrap-cleanup.md) | Broker Scope Filter, ForexFactory Calendar, Perf Pass, Unwrap Cleanup |
| [065](docs/adr/065-ux-pass-calendar-ui-staleness-alerts-help-order-entry-function-renames.md) | UX Pass: Calendar UI, Staleness, Alerts, Help, Order Entry, Function Renames |
| [066](docs/adr/066-easylanguage-thinkscript-compilers-phone-order-entry.md) | EasyLanguage + thinkScript Compilers; Phone Order Entry _(phone portion removed)_ |
| [067](docs/adr/067-multi-frontend-expansion-cross-language-transpiler.md) | Multi-Frontend Expansion + Cross-Language Transpiler |
| [068](docs/adr/068-transpiler-phase-2-full-cross-language-matrix.md) | Transpiler Phase 2: Full Cross-Language Matrix _(→ merged into ADR-067)_ |
| [069](docs/adr/069-ux-improvements-gpu-compute-expansion-and-client-parity.md) | UX/GPU Expansion; Client Parity _(partially superseded)_ |
| [071](docs/adr/071-gpu-parity-for-all-indicators-analytics-ux-overhaul.md) | GPU Parity for All Indicators + Analytics UX Overhaul _(→ merged into ADR-030)_ |
| [072](docs/adr/072-o-1-hot-path-optimizations-scope-regression-fix.md) | O(1) Hot-Path Optimizations + Scope Regression Fix _(→ merged into ADR-098)_ |
| [073](docs/adr/073-sec-filing-database-expansion.md) | SEC Filing Database Expansion |
| [074](docs/adr/074-comprehensive-performance-ux-memory-pass.md) | Comprehensive Performance / UX / Memory Pass _(→ merged into ADR-098)_ |
| [075](docs/adr/075-full-o-1-algorithmic-optimization-pass-ux-polish.md) | Full O(1) Algorithmic Optimization Pass + UX Polish _(→ merged into ADR-098)_ |
| [076](docs/adr/076-table-wiring-and-o-1-optimization-passes.md) | Table Wiring and O(1) Optimization Passes _(→ merged into ADR-098)_ |
| [077](docs/adr/077-mimalloc-custom-allocator-optimal-release-profile.md) | mimalloc Custom Allocator + Optimal Release Profile |
| [078](docs/adr/078-multi-source-news-ingest-pipeline.md) | Multi-source News Ingest Pipeline |
| [079](docs/adr/079-research-indicator-parity-program.md) | Research & Indicator Parity Program (Godel / TA-Lib) |
| [080](docs/adr/080-web-research-ingestion-from-ai-agents-research-packet-viewer.md) | Web Research Ingestion from AI Agents + RESEARCH_PACKET Viewer |
| [082](docs/adr/082-ai-chat-session-persistence-resume-slash-commands.md) | AI chat session persistence + resume slash commands |
| [083](docs/adr/083-cross-client-ai-response-cache.md) | Cross-Client AI Response Cache |
| [084](docs/adr/084-options-expiration-calendar-tier-1-market-tier-2-per-symbol.md) | Options Expiration Calendar — Tier 1 Market + Tier 2 Per-Symbol |
| [086](docs/adr/086-typhoon-native-app-rs-module-decomposition-for-compile-speed.md) | typhoon-native/app.rs Module Decomposition for Compile Speed |
| [087](docs/adr/087-alpaca-sync-autotuning-by-data-tier.md) | Alpaca Sync Autotuning by Data Tier |
| [088](docs/adr/088-dependency-audit-and-rustsec-advisory-closure.md) | Dependency Audit and RustSec Advisory Closure |
| [089](docs/adr/089-zstd-compression-level-policy-and-auto-compaction.md) | ZSTD Compression Level Policy and Auto-Compaction |
| [091](docs/adr/091-password-encrypted-cache-at-rest.md) | Password-Encrypted Cache at Rest |
| [092](docs/adr/092-xynth-feature-parity-target.md) | Xynth Feature Parity Target |
| [094](docs/adr/094-kraken-async-bar-sync-acceleration.md) | Kraken Async Bar Sync Acceleration |
| [095](docs/adr/095-kraken-rate-limit-pacing-and-cooldown.md) | Kraken Rate-Limit Pacing and Cooldown |
| [096](docs/adr/096-ai-return-path-auto-ingest.md) | AI Return Path Auto-Ingest |
| [098](docs/adr/098-per-frame-o-1-discipline-in-chart-and-sync-paths.md) | Performance & O(1) Optimization Program |
| [099](docs/adr/099-kraken-ws-full-universe-streaming-under-egui-responsiveness-budget.md) | Kraken WS Full-Universe Streaming Under egui Responsiveness Budget |
| [100](docs/adr/100-news-article-rendering-dom-aware-extractor-hero-images-commonmark-viewer.md) | News Article Rendering: DOM-aware extractor, hero images, CommonMark viewer; NO HTML/JS renderer |
| [101](docs/adr/101-kraken-iapi-aimd-rate-discovery-and-persistence.md) | Kraken iapi AIMD Rate Discovery and Persistence |
| [102](docs/adr/102-kraken-equities-gap-fill-via-alpaca-and-provider-fallback.md) | Kraken Equities Gap Fill via Alpaca and Provider Fallback |
| [103](docs/adr/103-dedicated-market-data-provider-lanes.md) | Dedicated Market-Data Provider Lanes for Deep/Fresh Bars |
| [104](docs/adr/104-async-multi-output-indicator-dispatch.md) | Async Multi-Output Indicator Dispatch |
| [105](docs/adr/105-performance-optimization-plan.md) | Performance Optimization Plan _(→ merged into ADR-098)_ |
| [107](docs/adr/107-no-user-interacting-sync-throttle.md) | No `user_interacting` Sync Throttle |
| [108](docs/adr/108-research-module-compile-time-modularization.md) | Research Module Compile-Time Modularization |
| [109](docs/adr/109-kraken-websocket-v2-market-depth-completion.md) | Kraken WebSocket v2 Market Depth Completion |
| [110](docs/adr/110-market-session-status-xstocks-24-5-and-us-equities.md) | Market Session Status Display (xStocks 24/5 + US Equities) |
| [111](docs/adr/111-broker-scope-reduction-kraken-alpaca-only.md) | Broker Scope Reduction — Kraken + Alpaca Only (Darwin/MT5/Tastytrade deprecated to branches) |
| [112](docs/adr/112-equities-bar-sync-demand-depth-vs-catalog-breadth.md) | Equities Bar Sync — Demand Depth vs Catalog Breadth |
| [113](docs/adr/113-cross-source-equity-bar-merge-data-integrity.md) | Cross-Source Equity Bar Merge & Data Integrity |
| [114](docs/adr/114-deprecate-martingale-live-trading.md) | Deprecate Martingale Live-Trading Support |
| [115](docs/adr/115-deprecate-cli-tui.md) | Deprecate CLI/TUI — Archive to `deprecated/cli-tui` |
| [116](docs/adr/116-finviz-stock-page-feature-parity-target.md) | Finviz Stock-Page Feature Parity Target |
| [117](docs/adr/117-stocktwits-social-sentiment-ingest.md) | StockTwits Social-Sentiment Ingest into Research Packet |
| [118](docs/adr/118-test-module-decomposition-convention.md) | Test Module Decomposition Convention (`include!`-tree + dir-module tests) |
| [119](docs/adr/119-live-forming-bar-overlay-source-policy.md) | Live Forming-Bar Overlay Source Policy |
| [120](docs/adr/120-regulatory-outlier-alerts.md) | Regulatory Outlier Alerts (Reg SHO + Halts) |
| [121](docs/adr/121-news-db-count-off-render-thread-and-corpus-retention.md) | News DB Count Off the Render Thread; News Corpus Retention Bounds |
| [122](docs/adr/122-curated-stock-split-fallback-for-equity-merge.md) | Curated Stock-Split Fallback for Equity-Merge Back-Adjustment |
| [123](docs/adr/123-mtf-overlay-price-scale-consistency.md) | MTF Overlay Price-Scale Consistency (MTF_MA / MultiKAMA) |
| [124](docs/adr/124-depth-era-promotion-must-not-redefine-price-scale.md) | Depth-Era Promotion Must Not Redefine the Price Scale |
| [125](docs/adr/125-native-crate-boundary-plan.md) | Native Crate Boundary Plan |
| [126](docs/adr/126-primary-assist-broker-selection.md) | Primary / Assist Broker Selection |
| [127](docs/adr/127-broker-message-protocol-decoupling.md) | Broker Message Protocol Decoupling |
| [128](docs/adr/128-sync-coverage-levers.md) | Sync Coverage Levers (Market-Closed Gate + Reachable %) |
| [129](docs/adr/129-l1-l2-l3-market-data-support.md) | L1 / L2 / L3 Market Data Support (Broker-Modular) |
| [130](docs/adr/130-multi-account-broker-support.md) | Multi-Account Broker Support (Pooled Sync Fan-Out, Account-Primary Cycling, TradeCopy) |
| [131](docs/adr/131-sma-outfit-intelligence.md) | SMA Outfit Intelligence Window _(partial foundation; correlation ranking deferred)_ |
| [132](docs/adr/132-sl-tp-lines-active-chart-scope.md) | SL/TP Trade Lines Are Active-Chart-Scoped (Exact-Geometry Dragging) |
| [133](docs/adr/133-command-palette-research-only.md) | Command Palette Is Research-Only |
| [134](docs/adr/134-render-independent-background-pump.md) | Render-Independent Background Pump (Hidden-Window Sync) |
| [135](docs/adr/135-strategyquant-feature-parity-program.md) | StrategyQuant X + NNFX Algo Tester Feature-Parity Program |

---

## Strategy Research Direction

TyphooN's current backtester and optimizer are a useful **first-draft
foundation**, not a mature strategy-generation lab. The target is practical
user-workflow parity with StrategyQuant X and NNFX Algo Tester where that
improves this native Kraken + Alpaca terminal. StrategyQuant X is the breadth
benchmark for generation, robustness, databanks, portfolio research, and
workflow automation. NNFX Algo Tester is the guided benchmark for indicator-role
assembly, visual/manual/hybrid replay, NNFX trade and exposure rules, and one
validated configuration across backtest, paper, assistant, and explicitly
enabled live operation.

Correctness comes before search throughput. A CPU reference simulator, golden
trade ledgers, no-look-ahead guarantees, explicit fill assumptions, and
versioned run manifests must land before broad strategy generation or GPU-scale
optimization is trusted. See
[ADR-135](docs/adr/135-strategyquant-feature-parity-program.md) and the detailed
[roadmap](docs/ROADMAP.md#phase-22-strategy-research-backtesting--generation-program).

---

## Competitive Comparison

| Feature | TyphooN Terminal | OpenBB | Godel | UnusualWhales | TradingView |
|---------|-----------------|--------|-------|---------------|-------------|
| **Native GPU Rendering** | Yes (wgpu) | No (Python) | No (Web) | No (Web) | No (Web) |
| **Trading Execution** | 2 brokers | No | No | No | 1 broker |
| **TyphooN Transpiler** | Yes | No | No | No | PineScript |
| **FRED Economic Data** | Yes | Yes | No | No | No |
| **SEC Filings** | Yes | Yes | Yes | No | No |
| **Congressional Trades** | Yes | Yes | No | Yes | No |
| **Harmonic Patterns** | 10 Carney | No | No | No | Community |
| **Walk-Forward Optimizer** | First-draft SMA 70/30; broad parity roadmap | No | No | No | No |
| **Weekend Crypto Live** | Yes (60s polling) | No | No | No | Yes |
| **Anomaly Scanner** | 4-dim (VaR+EV+ATR+SEC) | No | No | Options only | No |
| **Storage Cost** | Free (local SQLite) | Free | $80-118/mo | $30-60/mo | $0-60/mo |
| **Open Source** | BUSL 1.1 | AGPL | No | No | No |

---

## Building

### Prerequisites

- Rust (latest stable, edition 2024)
- Linux: Vulkan drivers (NVIDIA/AMD/Intel)

### Native GUI

```bash
./launch.sh          # release thin-LTO build + run
./launch.sh dev      # debug build + run (faster compile)
./launch.sh build    # release build only (binary: target/release/typhoon)
./launch.sh max      # release-max full-LTO build + run
# or directly:
cargo run -p typhoon-native --release
```

### Deprecated CLI / TUI

The standalone `typhoon-cli` / Ratatui interface has been removed from the active `master` workspace so GUI iteration and compile-time work stay focused on the native terminal. The last active CLI/TUI implementation is preserved on `deprecated/cli-tui` for later revival.

---

## Brokers

TyphooN-Terminal trades **Alpaca + Kraken**. The historical **MT5/Darwinex** (DARWIN portfolio + BarCacheWriter EA bridge), **tastytrade**, and **CryptoCompare** (deep crypto history) integrations have been deprecated and removed from the active codebase — see [ADR-111](docs/adr/111-broker-scope-reduction-kraken-alpaca-only.md). The standalone **CLI/TUI** has also been removed from active `master` and archived on `deprecated/cli-tui` — see [ADR-115](docs/adr/115-deprecate-cli-tui.md). Their full code is preserved on the relevant `deprecated/*` branches for possible future restoration; they are not built or maintained in the interim. The retained `typhoon-transpiler` is separate language tooling with ten source-language frontends and WASM/WGSL backends.

**Alpaca Markets** — stocks, ETFs, options, and crypto via REST market/account/trading APIs. IEX (free) or SIP (paid) market data.

**Kraken** — public Spot/xStocks and Futures market data without keys, plus authenticated Spot REST trading for crypto/xStocks accounts.

---

## License

[Business Source License 1.1](LICENSE)

---

## Disclaimer

This software is provided for educational and research purposes. Trading involves risk. Past performance does not guarantee future results. Always test with paper trading before using real funds.
