# ADR-031: Dependency Version Alignment

**Status:** Implemented
**Date:** 2026-03-25

## Context

Multiple crates in the workspace had version splits causing duplicate compilation, slower builds, and potential security exposure from outdated transitive dependencies.

## Decision

Align all direct dependencies to their latest stable versions across the entire workspace. Eliminate version splits where the same crate was pinned at different versions in different workspace members.

## Changes (2026-03-25)

| Crate | Before | After | Notes |
|-------|--------|-------|-------|
| wgpu | 24 | **29** | Match eframe 0.34 internal version — eliminates naga duplicate |
| rfd | 0.15 | **0.17** | Native file dialog |
| pest / pest_derive | 2.7 | **2.8** | Parser (typhoon-transpiler) |
| rusqlite (cli) | 0.34 | **0.39** | Match engine version — was 5 versions behind |
| ratatui | 0.29 | **0.30** | TUI framework (cli) |
| crossterm | 0.28 | **0.29** | Terminal backend (cli) |
| rand (cli) | 0.9 | **0.10** | Match engine version |

## Follow-up alignment (2026-05-20)

The dependency audit was repeated with `cargo tree -d` and the workspace manifests were normalized further:

- Added `[workspace.dependencies]` for shared first-party crates and repeated third-party dependencies (`serde`, `serde_json`, `tokio`, `reqwest`, `chrono`, `tracing`, `tracing-subscriber`, `rusqlite`, `zstd`, credential crypto crates, and WebDriver plumbing). This keeps workspace members from drifting onto different direct versions.
- Ran `cargo update` to pick up compatible patch-level security/bugfix releases in `Cargo.lock`.
- Changed `reqwest` direct usage to `default-features = false` plus the explicit feature set actually used by the terminal (`json`, `query`, `cookies` where needed, and `rustls`). This avoids compiling reqwest's default TLS stack for HTTP clients that do not need it.
- Changed direct `thirtyfour` usage to `default-features = false` plus `reqwest`/`rustls`, omitting its component macro feature because TyphooN only uses the async WebDriver client for Darwinex Zero scraping. The old local `[patch.crates-io]` vendor override was removed after upgrading to upstream `thirtyfour` 0.37 because keeping a stale unused patch produces a Cargo warning and defeats the dependency-freshness policy.
- Changed native `eframe` from default features to explicit Linux native features (`default_fonts`, `wayland`, `x11`, `wgpu_no_default_features`). The direct `wgpu` dependency now enables only `std`, `parking_lot`, `vulkan`, and `wgsl`, avoiding web, DX12, Metal, GLES, and WebGPU backend feature compilation in the Linux native terminal.
- Revisited the `keyring` 4.x migration. The umbrella `keyring` 4.0.1 crate pulled in the optional SQLite/Turso backend and conflicted with `typhoon-native`'s global allocator, so TyphooN now uses the keyring 4.x split crates directly: `keyring-core` for `Entry`/`Error` and `dbus-secret-service-keyring-store` for Linux/FreeBSD Secret Service. This preserves the existing libsecret credential namespace without compiling the unused `keyring` CLI/sample wrapper, SQLite store, or Turso stack.

At the time of this 2026-05 follow-up, `native-tls` / `openssl` remained because
LAN sync built a native-TLS acceptor/connector for local WSS. ADR-115 later
removed LAN sync; the 2026-07-22 dependency tree contains neither `native-tls`
nor `openssl`. `openssl-probe` remains as a distinct certificate-location helper.

Explicit non-upgrades / unresolved upstream constraints after this pass:

- The old `keyring` 3.x crate is removed. Do not re-add the `keyring` 4.x umbrella crate unless the global-allocator conflict with its SQLite/Turso backend is resolved; prefer direct `keyring-core` + platform backend crates.
- `generic-array` 0.14.7 and `matchit` 0.8.4 are transitive exact-version constraints from upstream (`crypto-common` and `axum` respectively). `cargo update --verbose` plus explicit `cargo update -p … --precise …` attempts are the verification source for these residual non-upgrades; they cannot be forced from TyphooN manifests without patching upstream crates.

## Remaining Transitive Duplicates

These duplicates come from upstream crates and cannot be resolved without upstream updates:

- `calloop` 0.13/0.14 — Wayland compositor bindings (smithay)
- `getrandom` 0.2/0.3/0.4 — rand ecosystem transition
- `rustix` 0.38/1.1 — smithay/calloop transition
- `block-buffer` / `digest` / `crypto-common` / `hmac` / `sha2` 0.10/0.11 families — TyphooN's direct crypto deps intentionally stay on the latest stable line (`sha2` 0.11, `hmac` 0.13, `pbkdf2` 0.13); Secret Service and TLS transitive crates still use the 0.10 line.
- `thiserror` 1/2 — ecosystem-wide migration
- `hashbrown` 0.14/0.15/0.16/0.17 — graphics, SQL, CLI TUI, and HTTP stacks depend on different upstream lines.
- `zip` 7/8 — `calamine` still depends on zip 7 while engine directly uses zip 8

## Consequences

- **Pro:** Eliminates naga duplicate (largest version split — 2 full wgpu implementations)
- **Pro:** All workspace crates on latest stable versions
- **Pro:** Reduced compile time from fewer duplicate builds
- **Pro:** Security: no known CVEs in outdated pinned versions
- **Con:** Remaining transitive duplicates are documented above; direct TyphooN dependencies should move forward, not backward, even when an older transitive line remains.

## Follow-up alignment (2026-06-10)

Security-first refresh:

- Bumped direct pins in `[workspace.dependencies]` and member manifests to latest stable patch/minor releases discoverable via `cargo search` (tokio 1.52, eframe/egui/egui_* 0.34.3, ratatui 0.30.1, zeroize 1.8, base64 0.22.1, etc.).
- `rusqlite` deliberately left at 0.39 (0.40 pulls libsqlite3-sys requiring unstable `cfg_select` on the current rustc 2026-01-25 toolchain; concrete compatibility blocker).
- `aes-gcm` left at 0.10 (0.11 is still rc).
- `winit` left at 0.30.x (0.31 is beta).
- `cargo check --workspace` clean after updates.
- `cargo update --workspace` applied; no new version splits introduced in direct deps.
- Remaining duplicates unchanged from prior ADR (transitive only).

This keeps the policy: latest possible without breaking the build or introducing known-unstable crates.

## Follow-up alignment (2026-07-02)

Latest-stable refresh; every blocker documented in the 2026-06-10 pass was
re-tested and cleared:

- **Toolchain**: `rustup update nightly` — rustc 1.95.0-nightly (2026-01-25)
  → 1.98.0-nightly (2026-07-01). The five-month-stale nightly was itself the
  `rusqlite 0.40` blocker (`libsqlite3-sys 0.38` uses the since-stabilized
  `cfg_select!` in its build script). The workspace intentionally has no
  `rust-toolchain.toml`; the default nightly channel is expected to be kept
  current as part of this policy.
- **`rusqlite` 0.39 → 0.40.1** — bundled SQLite 3.51.3 → **3.53.2** for the
  research cache / bar store / KV. No API breakage.
- **`aes-gcm` 0.10 → 0.11** — no longer rc; aligns the AEAD path with the
  RustCrypto hybrid-array line already in tree (`sha2` 0.11 / `hmac` 0.13).
  Two `Nonce::from_slice` call sites in `typhoon-engine/src/core/cache.rs`
  moved to `From<[u8; 12]>` / `TryFrom<&[u8]>`. `generic-array 0.14` now
  survives only under `dbus-secret-service` (Secret Service keyring), no
  longer under TyphooN's own crypto path.
- **egui stack 0.34.3 → 0.35.0** (`eframe`/`egui`/`egui_extras` 0.35,
  `egui_plot` 0.36, `egui_commonmark` 0.24) — eframe 0.35 removed the
  deprecated `App::update`; the native frame body moved to `App::ui` with
  chrome panels rendering through the root `Ui`. Deliberately kept as one
  body (no `logic()`/`ui()` split): eframe 0.34 already gated `update()`
  behind `is_visible`, so a hidden window pausing the pump is long-standing
  shipped behavior, and one body preserved it at that time. ADR-134 later added
  the vendored render-independent `logic()` pump and separate `ui()` rendering.
- **`wasm-encoder` 0.250 → 0.252** — transpiler codegen; no source edits.
- **Durable rule (new): the direct `wgpu` major must follow `egui-wgpu`'s,
  not crates.io latest.** wgpu 30 is published, but egui-wgpu 0.35 pins
  wgpu 29; bumping the direct dep ahead of eframe creates a dual-major wgpu
  tree whose types cannot unify with eframe's render state. wgpu 30 arrives
  with the egui release that adopts it.

Residual constraints after this pass: `generic-array 0.14.7` and
`matchit 0.8.4` remain transitive exact-version holds (unchanged owners);
`quick-xml 0.39.4` remains behind its 0.41 advisory fix pending a
wayland-scanner release — acceptance documented in `.cargo/audit.toml` and
ADR-088. `winit` stays 0.30.x with eframe 0.35.

`cargo audit` clean; full workspace suite 2403 passed / 0 failed.

## Lean sweep (2026-07-03) — minimal features, unused deps, framework removal

Full pass over every direct dependency's feature flags plus a
`cargo-udeps` scan. Lockfile: **609 → 580 crates**. Suite green (2404),
`cargo audit` clean.

Removed outright:

- **`axum` (and with it `axum-core`, `matchit`, `tower`, `tower-layer`,
  `serde_path_to_error`, …)** — the framework served exactly one GET route,
  the Prometheus `/metrics` text endpoint. Replaced by a ~60-line hand-rolled
  HTTP/1.1 responder on `tokio::net::TcpListener` (`typhoon-native/src/metrics.rs`,
  covered by an end-to-end socket test). This also retires the
  `matchit =0.8.4` exact-pin from the "behind latest" list — the crate is no
  longer in the tree. **Security tightening in the same change: the metrics
  server now binds `127.0.0.1` by default** (the payload names account equity
  and open-position counts); `TYPHOON_METRICS_BIND=0.0.0.0` opts back in to
  LAN scraping.
- **Unused dependencies (cargo-udeps verified by grep):** `typhoon-engine` no
  longer declares `tracing-subscriber` (only `tracing` is used; subscriber
  init lives in the binary) or `typhoon-transpiler` — dropping that edge also
  removes engine→transpiler from the build graph, so the two build in
  parallel. `typhoon-transpiler` drops unused `serde_json` and
  `pretty_assertions`.

Feature minimization (each verified against actual usage):

- **`egui_extras`**: `all_loaders` → `["image", "webp", "http"]`. Drops the
  svg loader (`resvg`/`usvg`/`tiny-skia`/`kurbo` + a duplicate `png 0.17`)
  and the gif decoder; finance-news imagery is raster over URLs. `http`
  (ehttp/ureq/ring) stays — it is what fetches article images.
- **`prometheus`**: `default-features = false` — text exposition only, drops
  `protobuf`/`protobuf-support`.
- **`zstd`**: `default-features = false, features = ["arrays"]` — cache blobs
  are modern zstd frames; the legacy v0.5–0.7 format support and the
  dictionary builder never compile.
- **`keyring-core`**: the `sample` (in-memory test store) feature moved to
  dev-dependencies; the shipped binary carries only Entry/Error + the Secret
  Service backend.

Kept deliberately, with reasons recorded at the declaration site:

- `serde_json` `preserve_order` — `indexmap` remains in-tree via wgpu/naga
  regardless, and dropping it would reorder every `Value` iteration
  (research-packet/session display order) for zero tree savings. `raw_value`
  is load-bearing (exact wire tokens for the Kraken book checksum).
- `reqwest` `cookies` — the Yahoo crumb/consent flow requires a cookie jar.
- `rfd` defaults (`xdg-portal` + `wayland`) — correct minimal set for this
  desktop; no gtk in tree.

Confirmed immovable (upstream-final):

- `wgpu` 30 — blocked by the egui-wgpu pairing rule above.
- `generic-array 0.14.7` — `crypto-common 0.1` pins `=0.14.7`; reached only
  through `dbus-secret-service 4.1.0`, which is the **latest** release and
  still builds on the old RustCrypto line. The whole old-line duplicate
  family (`aes` 0.8, `cipher` 0.4, `digest` 0.10, `hmac` 0.12, …) unifies
  only when that crate migrates.

## Lean sweep, round 2 (2026-07-03 pm)

Re-verified the whole surface a day after the first sweep, then took the
feature trims deliberately deferred from it. Version state: `cargo update
--dry-run --verbose` shows **zero** compatible updates pending — the tree is
at ceiling — and the three upstream blockers were re-checked against
crates.io and are unchanged (egui-wgpu 0.35.0 is still the latest and pins
wgpu 29; dbus-secret-service 4.1.0 is still the latest and still on the old
RustCrypto line; wayland-scanner 0.31.10 still pins quick-xml ^0.39).
`cargo audit` clean. Lockfile 580 → **579**.

- **`futures-util` declared minimal per crate** (was bare `"0.3"` with
  defaults in three crates): engine `["std", "sink"]` (StreamExt + SinkExt
  for the WS lanes — `sink` was previously enabled only transitively by
  tokio-tungstenite, i.e. one upstream feature change from a build break);
  broker-runtime `["alloc"]` (join_all only); **typhoon-native's dependency
  removed outright** — its only "futures" matches were the
  `core::kraken_futures` module. Drops the `futures-macro` proc-macro from
  the tree entirely.
- **`aes-gcm`**: `default-features = false, features = ["aes", "alloc"]` —
  backup-encryption nonces come from `rand::random`, so the AEAD's
  `getrandom` default was dead weight.
- **`zeroize`**: dropped the `derive` feature — the engine uses
  `Zeroizing<String>` and the `Zeroize` trait, no derives. (zeroize_derive
  remains in the tree via another dependent, but is out of the engine's
  build graph.)
- **`tokio`**: native drops `fs` (no `tokio::fs` use; broker-runtime owns
  async file I/O and keeps it).
- Checked and already minimal: `egui_plot` (default = []), `rand` 0.10
  defaults (exactly the `rand::random` requirements), rusqlite
  (`bundled` only), scraper/image/wgpu/eframe/reqwest per-crate sets from
  the first sweep.

## Follow-up alignment (2026-07-06)

Security-first refresh with the same "latest stable, minimum direct feature
surface, no workspace drift" rule:

- Ran `cargo upgrade`, `cargo update` against every lagging compatible package
  reported by Cargo, `cargo outdated --workspace --root-deps-only`,
  `cargo tree -d --workspace`, `cargo audit`, and a manifest drift scan over
  every workspace `Cargo.toml`.
- Direct requirement bumps: `zeroize` 1.8 → 1.9 in `[workspace.dependencies]`,
  `serial_test` 3.2.0 → 3.5.0 for engine tests. No direct dependency now has
  multiple explicit version requirements across workspace manifests.
- Lockfile-compatible refreshes: `cc` 1.2.66, `dbus` 0.9.12, `hashlink`
  0.12.1, `jobserver` 0.1.35, `num-bigint` 0.4.8, `pest`/`pest_derive`/
  `pest_generator`/`pest_meta` 2.8.7, `pxfm` 0.1.30, `quinn-proto` 0.11.16,
  `quinn-udp` 0.5.15.
- Removed the `num-bigint` 0.4.7 yanked-warning surface by moving to 0.4.8.
  `cargo audit` is clean with only the documented quick-xml advisory
  acceptances in `.cargo/audit.toml`.
- Feature surface remained intentionally minimal. No upstream default feature
  expansions were reintroduced; the lockfile shrink from the `quinn-udp`
  refresh removed the old `windows-sys 0.60` target package set.
- Confirmed blockers unchanged: `wgpu` 30 is still blocked by `egui-wgpu`
  0.35.0's wgpu 29 pairing, and `generic-array` 0.14.7 remains pinned through
  upstream `dbus-secret-service` / old RustCrypto transitive dependencies.

Direct `wgpu` follow-up after the refresh:

- GPU-compute code imports wgpu types through `eframe::wgpu`, because TyphooN
  gets its device/queue from eframe's `wgpu_render_state` and must stay ABI/API
  paired with `egui-wgpu`.
- Kept a direct `wgpu` manifest entry anyway, but only as a feature selector:
  `eframe`'s `wgpu_no_default_features` path intentionally does not enable any
  native backend. Without TyphooN selecting at least one backend, release startup
  panics with `No wgpu backend feature that is implemented for the target
  platform was enabled`.
- The direct `wgpu` entry must match the `egui-wgpu` major pinned by eframe and
  should stay minimal (`std`, `parking_lot`, Linux `vulkan`, `wgsl`) rather than
  using upstream `wgpu/default`.

Desktop-only Android-surface follow-up:

- Removed TyphooN's direct `chrono` clock/local-timezone requirement and the
  `keyring-core` sample test-store feature. Runtime scheduling, log labels, and
  generated filenames now use UTC timestamps; keyring tests use the built-in
  mock store. This removes TyphooN's direct chrono/keyring path to
  `android_system_properties`.
- Remaining Android-named lockfile packages are upstream transitive target
  support from `winit`/`eframe` (`android-activity`, `ndk`, `jni`),
  `webbrowser` via `egui-winit` links, and `rustls-platform-verifier` via
  `reqwest`'s secure platform verifier. They are absent from the current Linux
  dependency tree except for wgpu's cross-platform Linux support crates
  (`wgpu-core-deps-windows-linux-android`, `wgpu-hal`, and their target support
  such as `android_system_properties`). Do not fork these upstream crates or use
  reqwest private `__rustls*` features only to scrub lockfile names.

## Follow-up alignment (2026-07-07)

Security-first refresh with the same governing rules: latest compatible lockfile,
minimal direct feature declarations, no avoidable direct-version drift, and no
dual-major dependency trees just to chase a crates.io headline release.

- Lockfile-compatible refreshes: `crossbeam-utils` 0.8.21 → 0.8.22,
  `rustversion` 1.0.22 → 1.0.23, `tendril` 0.5.0 → 0.5.1, and
  `zerocopy`/`zerocopy-derive` 0.8.52 → 0.8.53. The `tendril` refresh removed
  `utf-8` 0.7.6 from the resolved tree.
- Direct manifest alignment: moved repeated `egui`, `futures-util`, and
  `keyring-core` declarations into `[workspace.dependencies]`. Member crates now
  select only the features they actually use (`egui/default_fonts` in the native
  binary, `futures-util/std+sink` in the engine WebSocket lanes,
  `futures-util/alloc` in broker-runtime fan-outs, and no `keyring-core` sample
  feature in the shipped dependency set).
- `cargo update --workspace --dry-run --verbose` now reports only the two
  intentional non-upgrades: `generic-array` 0.14.7 and `wgpu` 29.0.4.
- `wgpu` 30 remains intentionally blocked by the `egui-wgpu` 0.35.0 pairing
  rule. TyphooN still selects `wgpu` 29 directly only as the minimal native
  backend feature selector for eframe's `wgpu_no_default_features` path.
- `generic-array` 0.14.7 remains pinned by upstream old RustCrypto lines under
  `dbus-secret-service`/`tungstenite`; this is not fixable from TyphooN direct
  manifests without replacing those upstream crates.

Validation for this pass: `cargo check --workspace`, `cargo audit`, manifest
drift scan, duplicate tree inspection, and `git diff --check` all pass. Full
workspace tests were run after the manifest and lockfile changes.

## Follow-up alignment (2026-07-08)

Security-first upstream refresh with the same policy: latest compatible lockfile,
no avoidable direct-version drift, no feature-surface widening, and no dual-major
GPU tree just to chase crates.io latest.

- Direct requirement bump: `wasm-encoder` 0.252 → 0.253 in
  `typhoon-transpiler`. The public codegen API used by
  `typhoon-transpiler/src/codegen.rs` (`Module`, `TypeSection`, `Function`,
  `Instruction`, etc.) still compiles cleanly.
- Targeted compatible lockfile updates after `cargo update --workspace` left
  them behind: `bytes` 1.12.0 → 1.12.1, `memchr` 2.8.2 → 2.8.3,
  `num-iter` 0.1.45 → 0.1.46, plus the `wasmparser` 0.252 → 0.253 companion
  update. The `num-iter` refresh also drops its `autocfg` dependency edge;
  several Windows-target package edges moved from `windows-sys 0.59` to 0.61.
- Manifest drift scan found no duplicate direct version requirements across the
  workspace. Repeated direct dependencies are either first-party workspace
  crates or shared third-party dependencies routed through `[workspace.dependencies]`
  (`serde`, `tokio`, `reqwest`, `chrono`, `egui`, `futures-util`, etc.).
- `cargo update --workspace --dry-run --verbose` now reports only the two known
  intentional non-upgrades: `generic-array` 0.14.7 and `wgpu` 29.0.4.
- `wgpu` 30 remains blocked by the eframe/egui-wgpu 0.35 pairing rule. A forced
  `cargo update -p wgpu --precise 30.0.0 --dry-run` fails against TyphooN's
  direct `wgpu = "^29"` requirement; changing it alone would create the exact
  dual-major/type-split GPU tree this ADR forbids.
- `generic-array` 0.14.7 remains pinned by upstream `crypto-common =0.1.7`
  (`=0.14.7`) through the old RustCrypto lines under `tungstenite` and
  `dbus-secret-service`. A forced `cargo update -p generic-array --precise
  0.14.9 --dry-run` fails at that exact upstream pin, so this is not fixable
  from TyphooN direct manifests without replacing upstream crates.

Validation for this pass: `cargo check --workspace`, `cargo audit`, manifest
drift scan, duplicate tree inspection, and `git diff --check` all pass.

## Follow-up alignment (2026-07-12)

The workspace-wide security refresh advanced `tokio-tungstenite` to 0.30 and
every compatible package Cargo could resolve, then audited feature unification
and every duplicate family. Direct requirements remain aligned: dependencies
used by multiple TyphooN crates inherit one requirement and default-feature
policy from `[workspace.dependencies]`; member manifests add only call-site
features.

The final independent manifest review enforced that rule for Tokio and
serde_json rather than merely documenting it: the workspace roots now carry no
Tokio capabilities and only serde_json `std`; engine, broker-runtime, and native
select their own runtime/I/O capabilities, while only engine selects
`raw_value` and byte-stable `preserve_order`. The review also removed a repeated
`keyring-core` dev declaration and TyphooN's unused `bytemuck/derive` feature.

Feature minimization removed twelve resolved packages overall (563 → 551):
unused tracing attribute/log/ANSI support, serial-test async support,
rusqlite's desktop-irrelevant WASM VFS, rfd's redundant direct Wayland client,
wasm-encoder's unused component model, the old WebSocket rand 0.9 line, and the
`webpki-roots 0.26` compatibility wrapper. The WebSocket stack now shares
RustCrypto 0.11 primitives where upstream permits and uses the platform trust
store already selected by reqwest.

The two update blockers are unchanged in principle:

- `wgpu 30` cannot move independently of eframe/egui-wgpu 0.35's wgpu 29 type
  pairing. A direct bump would create two incompatible GPU type universes.
- `generic-array 0.14.7` remains exact-pinned by the latest Secret Service
  backend's RustCrypto 0.10 family. `tokio-tungstenite 0.30` no longer
  contributes to this blocker.

Remaining `cargo tree -d` entries were traced to current upstream owners and are
not workspace drift: Secret Service versus modern RustCrypto, winit versus
clipboard Smithay generations, and independent GPU/SQLite/HTML/TLS support
stacks. Removing them locally would require dropping supported behavior or
forking upstream. See ADR-088's 2026-07-12 audit for the exact update and feature
inventory.

## Follow-up alignment (2026-07-17)

Security-first workspace centralization + latest compatible refresh (per the
initiative documented across ADR-031 and ADR-088).

- Bumped direct workspace pin: `tokio 1.52 → 1.53` (pulls 1.53.0 on resolution).
- Centralized ~20 additional direct-dependency version pins + their minimal
  feature sets into `[workspace.dependencies]`:
  `async-trait`, `bytemuck`, `crc32fast`, `eframe`, `egui_commonmark`,
  `egui_extras`, `egui_plot`, `image`, `mimalloc`, `pest`/`pest_derive`,
  `prometheus`, `regex`, `rfd`, `rmp-serde`, `rustls`, `scraper`,
  `tokio-tungstenite`, `wasm-encoder`, `wgpu`, `windows-sys`.
- All consuming member manifests (`typhoon-engine`, `typhoon-native`,
  `typhoon-transpiler`) now inherit the common version and declare only the
  additional per-crate features they actually exercise. No repeated `version =`
  strings for these crates anywhere in the workspace.
- Feature surface remains the previously-audited minimal sets (documented in
  call-site comments and prior ADR sections): e.g. engine-only `serde_json`
  extras, native-only `egui_extras` loaders, tokio capability splits by crate,
  rustls `aws_lc_rs` selector, etc.
- Result: single source of truth for versions, guaranteed common version for
  any crate used by >1 member, easier future "latest" sweeps, no change to
  resolved duplicate families (still only upstream-owned).
- Validation: `cargo check --workspace` clean (resolved and pulled tokio 1.53),
  `cargo tree -d --workspace` shows no new direct-version drift, `cargo update
  --workspace --dry-run --verbose` lists only the known intentional blockers
  (wgpu 29 vs 30, generic-array 0.14.7, plus some patch-level behinds).
- `cargo audit` expectations unchanged (quick-xml acceptances in
  `.cargo/audit.toml`).

This pass keeps the policy: latest stable, minimal direct features, no
workspace version splits, document blockers.


## Follow-up alignment (2026-07-21)

Security-first comb-over per the initiative (ADR-031/088): update to latest
compatible upstream, centralize remaining, minimal features only, no direct
version drift.

- Bumped `wasm-encoder` 0.253 → 0.254 (typhoon-transpiler only). API surface
  used (Module, TypeSection, Function, Instruction, etc.) is compatible; no
  source edits required. Core WASM only (component-model disabled via
  default-features=false).
- Centralized `rand` and `serial_test` into `[workspace.dependencies]` (with
  their prior minimal feature sets). Engine now inherits; eliminates any future
  drift risk for these (even though single-consumer).
- Reviewed all feature declarations against call sites (grep + tree):
  - futures-util: engine ["std","sink"], broker ["alloc"] — exact usage
    (StreamExt/SinkExt for WS, join_all for fanouts).
  - rand: ["thread_rng"] for rand::random() in cache/backup path.
  - tokio, reqwest, rustls, egui_*, image, etc. splits and trims from prior
    passes re-verified; no unnecessary defaults pulled at direct level.
- `cargo update --workspace` applied (compatible patches within ranges; 0 new
  lock changes this pass as tree already at ceiling for declared).
- `cargo tree -d --workspace` — no new or direct-version duplicates introduced.
  Remaining splits are upstream-owned (aes 0.8/0.9, calloop 0.13/0.14,
  block-buffer/digest families via Secret Service vs our RustCrypto 0.11, etc.)
  as documented previously.
- `cargo check --workspace` clean. Full validation: manifests use workspace=
  everywhere for shared; only per-crate feature additions in members.
- `cargo audit` expectations unchanged (only the documented build-time
  quick-xml ignores).

Updated root comment and per-crate manifests to reflect the pass. This keeps
the single-source version + minimal surface rule for easy future refreshes.

## Follow-up alignment (2026-07-22)

Security-first lockfile refresh per the initiative (ADR-031/088):

- Targeted `cargo update -p` pulled latest compatible within ranges (serial to avoid index races):
  - async-trait 0.1.89 → 0.1.91 (pulls syn 3.x; upstream change, now documented dup alongside syn 2)
  - bytemuck 1.25.1 → 1.25.2
  - regex 1.13.0 → 1.13.1 + regex-automata 0.4.15 → 0.4.16
  - thiserror 2.0.18 → 2.0.19 + thiserror-impl
  - tokio 1.53.0 → 1.53.1
  - serde 1.0.228 → 1.0.229 + serde_core/derive
  - serde_json 1.0.150 → 1.0.151
- `cargo udeps --workspace`: "All deps seem to have been used."
- `cargo check --workspace` clean (1m04s).
- `cargo tree -d --workspace`: new syn v2/v3 dup from async-trait update; thiserror now unified on v2.0.19; all other dups are the documented upstream-owned families (aes 0.8/0.9, block-buffer/digest 0.10/0.12, calloop 0.13/0.14, smithay-client-toolkit 0.19/0.20, thiserror 1/2).
- `cargo audit`: clean (551 crates scanned; only the two build-time quick-xml RUSTSEC ignores in .cargo/audit.toml).
- `python .../cargo_manifest_drift.py`: drift_check=OK.
- No new direct version requirements or manifest feature expansions. Lockfile-only compatible security/bugfix refreshes.
- Blockers reconfirmed unchanged (cannot be fixed locally):
  - wgpu 29 (must track egui-wgpu 0.35 pin; 30 would create dual-major GPU tree)
  - generic-array 0.14.7 (exact pin from latest dbus-secret-service-keyring-store's old RustCrypto line)
- Updated root Cargo.toml comment + this ADR. Cargo.lock carries the patches.

Policy held: latest stable compatible, minimal direct features only, no workspace drift, upstream dups documented not removed locally.

## Follow-up verification comb-over (2026-07-22)

Security-first initiative verification pass after Claude-assisted centralization + refresh changes (ADR-031/088 policy):

- Verified no manifest or version changes needed: `cargo search` + declared pins confirm all at latest stable (or intentionally pinned per pairing rule); `cargo update --workspace` reports "Locking 0 packages" (tree at ceiling for declared ranges).
- No multiple versions of same crates declared: all repeated direct deps centralized in `[workspace.dependencies]`; grep shows zero repeated `version = ` strings for third-party crates in member manifests (only platform `dbus-secret-service-keyring-store = { version = "1" }` target-dep).
- Minimal features only: re-audited via call-site grep + `cargo tree --edges features`; every direct declaration uses `default-features = false` + exactly the exercised features (e.g. engine tokio rt+sync+time+macros+net+io-util + futures std+sink; native rt-multi-thread + egui_extras image+webp+http + rustls aws_lc_rs; broker futures alloc only; no unnecessary like derive on zeroize in engine, svg on egui_extras, etc.).
- `cargo check --workspace` clean (incremental 0.3s).
- `cargo udeps --workspace`: "All deps seem to have been used."
- `cargo tree -d --workspace`: 52 dup families, *all* upstream-owned (no direct TyphooN drift); same families as prior (aes 0.8/0.9 vs 0.9/0.11, block-buffer/digest 0.10/0.12, calloop 0.13/0.14 + smithay, syn 2/3 from async-trait, thiserror 1/2, generic-array 0.14.7, wgpu etc.).
- `python .../cargo_manifest_drift.py`: drift_check=OK.
- `cargo audit` expectations unchanged (clean except documented build-time quick-xml RUSTSEC-2026-0194/0195 ignores in .cargo/audit.toml).
- No regressions from recent Claude changes (centralize 20+ crates, wasm bump, feature normalizations, bare-string fixes): all verifications pass; call sites compile and use the inherited workspace versions/features without modification.
- Blockers unchanged and documented: wgpu@29 (egui-wgpu/eframe 0.35 pin; 30 would split GPU types), generic-array@0.14.7 (latest dbus-secret-service-keyring-store still on old RustCrypto line).
- Root Cargo.toml comment and per-crate rationale comments remain accurate.

Policy re-confirmed with zero edits required. Future "latest" sweeps remain one-place (workspace table) + documented non-upgrades.

## Upstream deduplication and advisory closure (2026-07-22)

A fresh security-first upstream pass did not trust `cargo update --workspace`
reporting `Locking 0 packages`: every one of its 42 reported newer packages was
probed serially with a targeted precise dry run. Thirty-eight were individually
compatible. Re-resolution then exposed four more compatible releases. The
lockfile now carries the complete compatible refresh, including:

- TLS/network/runtime: `aws-lc-rs` 1.17.1 → 1.17.3 (`aws-lc-sys` 0.42 →
  0.43), `rustls` 0.23.41 → 0.23.42, futures 0.3.32 → 0.3.33,
  `http-body` 1.0.1 → 1.1.0, `http-body-util` 0.1.3 → 0.1.4, `hyper`
  1.10.1 → 1.11.0, `mio` 1.2.1 → 1.2.2, and `socket2` 0.6.4 → 0.6.5.
- Parser/proc-macro/tooling: pest family 2.8.7 → 2.8.8, `proc-macro2`
  1.0.106 → 1.0.107, `quote` 1.0.46 → 1.0.47, `syn` 2.0.118 →
  2.0.119, `toml_edit` 0.25.12 → 0.25.13, `winnow` 1.0.3 → 1.0.4,
  and `foreign-types-macros` 0.2.3 → 0.2.4.
- Platform/data/crypto patches: `bitflags`, `cc`, `cfg_aliases`, `fastrand`,
  `libc`, `polyval`, `portable-atomic`, `self_cell`, `simd-adler32`,
  `simd_cesu8`, `time`/`time-macros`, `tokio-macros`, `uuid`, both
  webpki root packages, `zerocopy`/derive, and `zmij` moved to their latest
  compatible releases.
- Wayland moved coherently: `wayland-backend` 0.3.15 → 0.3.16,
  `wayland-client` 0.31.14 → 0.31.15, and `wayland-scanner` 0.31.10 →
  0.31.11. This advances quick-xml 0.39.4 → 0.41.0 and closes the two
  previously accepted build-time advisories (RUSTSEC-2026-0194/0195).

Resolved packages fell **551 → 550** and extra versions fell **44 → 43**:
the Wayland/platform refresh removed `windows-sys 0.59`, leaving only 0.52
(winit/ring/glutin compatibility) and current 0.61. The final graph has 507
unique names and 40 duplicate families. Every family was traced through Cargo
metadata reverse edges. None is direct TyphooN drift or locally removable
without dropping supported behavior or downgrading current security lines:

- latest Secret Service still owns RustCrypto 0.10-era aes/cipher/digest/hmac/
  sha2, while TyphooN uses current RustCrypto 0.11;
- winit 0.30 and clipboard/UI owners span Smithay/calloop, ObjC, CoreFoundation,
  rustix, and thiserror generations;
- independent GPU, HTML/mime, TLS, SQLite, and target-support owners retain
  their hashbrown/phf/getrandom/rand/bitflags/platform generations;
- syn 3 is used by current async-trait/serde/thiserror/foreign-types derives,
  while other current proc macros remain on syn 2.

Forty-four direct crate headlines were checked against crates.io. Stable direct
requirements are current; rustls 0.24 is prerelease only. The final compatible
dry run reports only the two established holds: `generic-array 0.14.7` is
exact-pinned by `crypto-common 0.1.7` under the latest Secret Service backend,
and wgpu 30 cannot move independently of eframe/egui-wgpu 0.35's wgpu 29 type
universe. Manifest drift remains clean and direct feature policy did not widen.

Validation: `cargo check --workspace --all-targets` is warning-free; the full
workspace suite passes 2,575 tests with 6 ignored; `cargo audit` is clean with
no ignores; the manifest drift scan and `git diff --check` pass.


## 2026-07-24 comb-over — one lockfile refresh, one new documented hold

Re-verified every direct requirement against crates.io and re-ran the audit
gates. Findings:

- **`rustls-pki-types` 1.15.0 → 1.15.1** (lockfile-only, targeted
  `cargo update -p rustls-pki-types`). This is the only in-range upgrade the
  tree was behind on. Deliberately targeted rather than a blanket
  `cargo update`: the blanket run also wanted to add `windows-sys` 0.59 **and**
  0.60 plus eleven `windows-*` target crates alongside the existing 0.52/0.61,
  which trades a patch bump for four concurrent Windows binding generations in
  the lockfile. The targeted update leaves the crate count unchanged at 550.
- **New hold — `base64` 0.22.1 (0.23.0 available).** `base64` is a single
  import site (`typhoon-engine/src/broker/kraken/mod.rs`, the `AddOrder`
  signer), but `hyper-util`, `reqwest`, and `ureq`/`ehttp`/`egui_extras` all
  still require 0.22. Moving TyphooN's direct requirement alone would put two
  `base64` majors in the tree for no security benefit — there is no advisory on
  0.22.1. Revisit when the HTTP stack moves. Note 0.23 also adds a
  `simd-unsafe` **default** feature; whenever this hold lifts, the existing
  `default-features = false, features = ["alloc"]` posture must be kept so the
  new unsafe SIMD path stays off.
- **Existing holds unchanged.** `wgpu` 29.0.4 (eframe/egui-wgpu 0.35 pins the
  wgpu 29 type universe; 30 cannot move independently) and `generic-array`
  0.14.7 (exact-pinned by `crypto-common 0.1.7` under the latest
  `dbus-secret-service-keyring-store`). `rustls` 0.24 remains prerelease
  (`0.24.0-dev.1`) — not a candidate.
- **Duplicate families re-traced, no direct drift.** Every duplicate resolves
  to an upstream owner: the RustCrypto 0.10-era `aes`/`cipher`/`digest`/
  `hmac`/`sha2`/`block-buffer` set comes in through
  `dbus-secret-service`, and the `calloop`/`smithay-client-toolkit`/`rustix`/
  `thiserror` 1-vs-2 split comes in through `winit` 0.30. No TyphooN manifest
  contributes a second version of anything.

Gates: `cargo audit` clean over 550 crates with `ignore = []` (no accepted
advisories — the 2026-07-22 `quick-xml` 0.41 move closed
RUSTSEC-2026-0194/0195 and nothing has re-opened); `cargo audit --deny warnings`
also clean, so there are no unmaintained/unsound informational advisories in the
tree; `cargo deny check advisories` and `cargo deny check bans` both pass.

## 2026-07-26 upstream surface reduction and duplicate gate

A fresh owner trace found one locally removable upstream island hidden behind
two convenience features. `egui_commonmark/load-images` enabled the unused local
file loader (`mime_guess2` → PHF 0.11 → rand 0.8), while
`egui_extras/http` enabled `ehttp`/`ureq` and selected rustls' ring provider in
the Linux build beside TyphooN's process-wide aws-lc-rs provider.

TyphooN now keeps egui's image/WebP decoders but supplies remote bytes through a
bounded reqwest loader: HTTP(S) on conventional ports only, 15-second timeout,
five redirects, 8 MiB per response, 32 MiB/64-entry cache limits, reserved
in-flight capacity, and repaint-on-completion. A filtering DNS resolver, matching
redirect policy, disabled proxy inheritance, and literal-address checks reject
loopback, link-local, private, metadata-service, reserved, and documentation
destinations. CommonMark still emits ordinary egui image URIs, so both hero and
inline remote images use that loader without the local-file feature.

The resulting lockfile reduction is **550 → 537 packages**, **507 → 500 unique
names**, and **40 → 34 duplicate families / 43 → 37 extra versions**. The six
eliminated families are PHF's 0.11 generation (`phf`, `phf_shared`,
`phf_generator`, `phf_macros`) plus rand 0.8 and rand_core 0.6. `ehttp`, `ureq`,
`ureq-proto`, `utf8-zero`, `webpki-roots`, and `mime_guess2` also leave the
active graph. `ring` remains as lockfile target/optional metadata, but
`cargo tree --target x86_64-unknown-linux-gnu -e features -i ring` now resolves
no active edge; the Linux binary has one selected rustls provider.

The prior `cargo deny check bans` claim used cargo-deny's default configuration,
where duplicates are warnings and cannot fail the gate. A checked-in
`deny.toml` now sets `multiple-versions = "deny"` and exact-version exceptions
with current upstream owners/unblocking events. Removing the `aes 0.8.4`
exception was verified to fail with exit 2, while the real configuration passes.
The full compatible dry run still reports only the established `base64 0.23`,
`generic-array 0.14.9`, and wgpu 30 holds; there is no safe additional local
unification at this ceiling. During final re-resolution, newly published
`cc` 1.4.0 and `either` 1.17.0 were individually compatible and applied;
the dev-only `serial_test` requirement moved 3.5 → 4.0.1 with default features
still disabled.

## 2026-07-26 upstream owner re-trace

A fresh lockfile and target-feature audit found no additional safe local
unification after the image-stack reduction. The graph remains at **537
packages / 500 unique names / 34 true multi-version families / 37 extra
versions**. `cargo update --workspace --dry-run --verbose` reports only the
documented `base64` 0.22.1→0.23.0, `generic-array` 0.14.7→0.14.9, and wgpu
29.0.4→30.0.0 holds; the manifest
drift scan remains clean.

The audit did correct two exception-owner records in `deny.toml`. `getrandom`
0.3 is not retained by `tempfile` (which already uses 0.4): winit 0.30.13's
Unix `ahash` declaration asks for `no-rng` but leaves ahash defaults enabled,
which re-enables `runtime-rng` and `getrandom` 0.3. That same edge owns the
`r-efi` 5 target-support line. No downstream feature can subtract an upstream
default, so local removal would require dropping Wayland support or adding a
winit fork; both are worse than retaining the current reviewed exception. The
runtime-seeded hash path is security-neutral-to-positive; the cost here is the
extra dependency generation, not weaker hash seeding. Revisit on a winit
0.30.x patch that disables ahash defaults or an egui-stack winit upgrade.
`redox_syscall` 0.5.18 was also re-attributed precisely to
`parking_lot_core` 0.9.12 rather than winit.

Repeated single-version nodes such as `pest` in `cargo tree -d` are Cargo
resolver host/target units with different feature sets, not duplicate lockfile
packages. Cargo metadata remains the source for the true-family metric above.

## 2026-08-31 upstream crate security refresh

The audit boundary was the 2026-07-26 upstream owner re-trace above. A serial
workspace and targeted resolver sweep refreshed 86 crate names across the
crypto, TLS, HTTP, async, parser, ICU, SQLite, WebAssembly, and platform-support
stacks. `wasm-encoder` moved from 0.254 to 0.258 after its core-module-only API
compiled and tested with `component-model` and all default features still off.
The remaining updates are lockfile-compatible patch/minor releases; no direct
feature was widened.

The graph remains **537 packages / 500 unique names / 34 true duplicate
families / 37 extra versions**. Every `deny.toml` exception still names a
present exact version. The normal duplicate gate passes, while removing the
`aes 0.8.4` exception produces a JSON `duplicate` diagnostic and exit 2, so the
gate remains load-bearing. No new locally removable duplicate family was found.

The unresolved upstream holds are:

- `base64` 0.22.1 versus 0.23.1 remains an HTTP-stack semver boundary;
- `generic-array` 0.14.7 remains exact-pinned by `crypto-common` 0.1.7 under
  the current Secret Service backend;
- wgpu 29 remains paired with the vendored eframe/egui-wgpu 0.35 stack; the
  egui/commonmark/plot majors require one coordinated GUI migration;
- `flate2` 1.1.10 is individually resolvable but would add
  `miniz_oxide` 0.9.1 and `zlib-rs` 0.6.7 for no advisory closure, increasing
  the supply-chain surface over the clean 1.1.9 graph.

`cargo audit --deny warnings`, `cargo deny check advisories`, the normal and
negative-control duplicate gates, manifest drift, target/workspace duplicate
trees, compatible-update dry run, and the workspace check/test/build gates are
the acceptance suite for this refresh. ADR-088 records the advisory result.

## 2026-10-03 complete upstream refresh and workspace deduplication

**Date:** 2026-10-03

**Status:** Verified in isolated checkout; independent acceptance review and integration pending

**Updates:** ADR-031/088's 2026-08-31 version ceilings and blocker list (not their historical verification records)

### Scope and evidence

Inspect all 8 Cargo manifests: the root, all six workspace members,
and the vendored eframe manifest, including normal, development, build,
target-specific, and optional dependencies. The tracked repository has one
Cargo lockfile and no other package-manager manifest/lockfile or CI dependency
pin surface. Query the live crates.io sparse index for each upstream name,
including disabled vendor dependencies and names removed during this pass.

The complete inventory is [dependency-inventory-2026-10-03.csv](../dependency-inventory-2026-10-03.csv):
499 unique upstream names, source URLs, checked-at timestamps, baseline and
selected versions, manifest scopes, and the actual parent requirements for
retained older versions. Query errors: 0. "Latest" means newest
non-yanked stable SemVer release; prereleases are not silently adopted and
hyphens in build metadata are not misclassified as prereleases. Target-only
packages in Cargo.lock are counted even when they are not built on Linux.

### Decision

Upgrade every direct workspace upstream dependency to the latest stable
release line. Preserve feature minimality and behavior. Keep wgpu, egui,
eframe, plot and CommonMark version-compatible as one coordinated migration.
Keep exact, owner-documented exceptions only for real upstream version splits;
do not fork dependencies or substitute incompatible types just to reduce a count.

Major/minor transitions:

| Dependency | Previous | Selected |
|---|---|---|
| eframe / egui / egui_extras | 0.35.0 | 0.36.2 |
| egui_plot | 0.36.0 | 0.37.0 |
| egui_commonmark / backend | 0.24.0 | 0.25.0 |
| wgpu / naga stack | 29.0.4 | 30.0.1 |
| pollster | 0.4.0 direct | 1.0.1 direct |
| zstd | 0.13.3 | 0.14.0 |
| base64 | 0.22.1 | 0.23.1 |
| wasm-encoder | 0.258.0 | 0.261.0 |
| pest / pest_derive | 2.8 requirement | 2.9 requirement (2.9.2 resolved) |

All 46 distinct direct workspace upstream crates resolve their latest
stable release. Compatible patch/minor updates refresh the rest of the graph;
the CSV records every transition, rather than selecting a few headline crates.
The previously member-local `tempfile` and platform Secret Service store
requirements now inherit the workspace table, preserving their feature sets.

#### Preserve native rendering and GPU readback

Re-vendor eframe 0.36.2 from its crates.io archive; its SHA-256 is
`55ad41fac6e3149abb4866e93df37dbd33baa95db525c3368c944584e95a5dc2`,
matching the registry checksum. Preserve the local watchdog only in the same
four native source files listed in vendor/eframe/README.md. Adapt upstream's
`run_ui` to `show_ui` rename while retaining `!background_tick`: hidden ticks
must execute logic without UI, painting or swapchain presentation. Preserve
upstream's removal of `ControlFlow::Poll` on a requested redraw to avoid
Wayland callback-starvation busy loops. Background tick throttling stays 250ms,
with the 1s starvation threshold unchanged.

Eframe 0.36 makes browser links optional; enable `links` explicitly to preserve
existing news/help hyperlinks. Do not re-enable default GPU backends, HTTP image
loaders or other unused convenience features.

Wgpu 30 makes `get_mapped_range` return a Result. Migrate all eleven readback
sites to one helper that copies successful data and drops the view before
unmapping. Its callers own an established mapping after a successful map
callback, with no outstanding views or concurrent staging-buffer users. An
unavailable range within that mapping returns None with a diagnostic; both
supported paths release the mapping for subsequent dispatches. Passing an
already-unmapped buffer violates this precondition and is not a supported
failure case. Add explicit Vulkan success/remap and mapped-invalid-range proofs.
These tests are ignored in the
portable default suite only because a Vulkan device is required; the verification
run explicitly executes them. Three headless egui interaction tests now clear
their deliberately unpainted texture deltas, as required by egui 0.36; runtime
rendering continues to hand deltas to the upstream painter.

#### Dedupe results and tradeoffs

| Metric (whole lockfile, including target support) | Before | After |
|---|---:|---:|
| Packages | 537 | 534 |
| Unique names | 500 | 497 |
| True duplicate families | 34 | 35 |
| Extra versions | 37 | 37 |

The initial blanket cargo update introduced Windows 0.59/0.60 and a second
windows-targets generation. Precise resolver updates to windows-sys 0.61.2
satisfy rustix/quinn-udp's broad upstream ranges and remove those avoidable
splits. The GPU migration removes gpu-descriptor and its hashbrown 0.15 /
foldhash 0.1 island. The HTTP-stack base64 0.23 migration clears the old direct
hold without adding a second base64 version.

Latest upstream behavior also introduces unavoidable current-generation splits:
PNG 0.18.1 still requires miniz_oxide 0.8 whereas flate2 1.1.10 requires 0.9;
rfd 0.17.2 still requires pollster 0.4 whereas eframe 0.36 requires 1.0.
Retain both latest owners instead of downgrading them purely for a cosmetic
count. Do not claim the duplicate-family count fell: it increases by one,
while package count falls by three and extra-version count is unchanged.

`deny.toml` still denies multiple versions by default. Remove the obsolete
foldhash 0.1/hashbrown 0.15 exceptions; record exact miniz_oxide 0.8.9 and
pollster 0.4.0 owner constraints. Do not add advisory ignores. The normal
bans gate passes; deleting only the aes 0.8.4 exception in a temporary config
produces an actual duplicate diagnostic and exit 2.

### Why retained crates cannot move independently

The table below covers **every older resolved version** relative to its current
latest stable upstream release, including duplicate lines and target-only crates.
Each parent requirement is taken from Cargo metadata for this exact graph.
These are semver/API constraints, not claims that newer upstream releases do
not exist. Unblock a row by upgrading its named parent(s) to a release whose
requirements accept the new line, then re-run resolver, behavioral tests and
advisory/duplicate gates. A direct override does not relax another crate's
manifest requirement; adding a second unused latest version is not an upgrade.
Where a named parent is itself constrained, follow its own row below.

Specific holds:

- **Secret Service old RustCrypto:** dbus-secret-service 4.1.0 remains the latest
  backend behind dbus-secret-service-keyring-store 1.0.1. Its AES/CBC/HKDF/SHA2
  line owns generic-array 0.14. `crypto-common 0.1.7` pins exactly `=0.14.7`:
  an explicit offline precise 0.14.9 probe fails with exit 101. Removal needs
  an upstream backend migration, not changes to credential encryption or formats.
- **Winit/platform support:** winit 0.30.13 is latest stable. Its Smithay 0.19,
  old Objective-C and Redox edges remain distinct from newer clipboard/UI
  target support. The winit ahash default edge still activates getrandom 0.3
  despite requesting no-rng. Keep clipboard, Wayland and X11 functionality;
  await parent migrations rather than add new forks or remove supported behavior.
- **Graphics/text:** egui/wgpu are now latest; their font/CPU-rendering utilities
  and target-specific gpu-allocator still impose older requirements shown below.
- **HTTP/HTML/images/build tooling:** latest reqwest, scraper, image, Wayland
  scanner and other direct owners have not yet accepted every latest child.
  These require owner releases, not blanket patches. Advisory scans below
  must stay unignored and fail closed if a retained version becomes vulnerable.

| Retained version | Latest stable | Blocking parent requirements / owner-release trigger |
|---|---|---|
| `accesskit@0.24.1` | `0.25.1` | `egui@0.36.2 requires ^0.24.1` |
| `aes@0.8.4` | `0.9.3` | `dbus-secret-service@4.1.0 requires ^0.8` |
| `allocator-api2@0.2.21` | `0.4.0` | `hashbrown@0.16.1 requires ^0.2.9` |
| `bit-set@0.10.0` | `0.11.1` | `naga@30.0.1 requires ^0.10`; `wgpu-core@30.0.1 requires ^0.10` |
| `bit-vec@0.9.1` | `0.10.1` | `bit-set@0.10.0 requires ^0.9.1`; `wgpu-core@30.0.1 requires ^0.9.1` |
| `bitflags@1.3.2` | `2.13.2` | `core-graphics-types@0.1.3 requires ^1.0`; `core-graphics@0.23.2 requires ^1.0`; `redox_syscall@0.4.1 requires ^1.1.0` |
| `block-buffer@0.10.4` | `0.12.1` | `digest@0.10.7 requires ^0.10` |
| `block-padding@0.3.3` | `0.4.2` | `dbus-secret-service@4.1.0 requires ^0.3`; `inout@0.1.4 requires ^0.3` |
| `block2@0.5.1` | `0.6.2` | `objc2-app-kit@0.2.2 requires ^0.5.1`; `objc2-cloud-kit@0.2.2 requires ^0.5.1`; `objc2-contacts@0.2.2 requires ^0.5.1`; `objc2-core-data@0.2.2 requires ^0.5.1`; `objc2-core-image@0.2.2 requires ^0.5.1`; `objc2-core-location@0.2.2 requires ^0.5.1`; `objc2-foundation@0.2.2 requires ^0.5.1`; `objc2-link-presentation@0.2.2 requires ^0.5.1`; `objc2-metal@0.2.2 requires ^0.5.1`; `objc2-quartz-core@0.2.2 requires ^0.5.1`; `objc2-ui-kit@0.2.2 requires ^0.5.1`; `objc2-uniform-type-identifiers@0.2.2 requires ^0.5.1`; `objc2-user-notifications@0.2.2 requires ^0.5.1`; `winit@0.30.13 requires ^0.5.1` |
| `calloop@0.13.0` | `0.14.5` | `calloop-wayland-source@0.3.0 requires ^0.13.0`; `smithay-client-toolkit@0.19.2 requires ^0.13.0`; `winit@0.30.13 requires ^0.13.0` |
| `calloop-wayland-source@0.3.0` | `0.4.1` | `smithay-client-toolkit@0.19.2 requires ^0.3.0` |
| `cbc@0.1.2` | `0.2.1` | `dbus-secret-service@4.1.0 requires ^0.1` |
| `cipher@0.4.4` | `0.5.2` | `aes@0.8.4 requires ^0.4.2`; `cbc@0.1.2 requires ^0.4.2` |
| `core-foundation@0.9.4` | `0.10.1` | `core-graphics-types@0.1.3 requires ^0.9.4`; `core-graphics@0.23.2 requires ^0.9`; `winit@0.30.13 requires ^0.9.3` |
| `core-graphics@0.23.2` | `0.25.0` | `winit@0.30.13 requires ^0.23.1` |
| `core-graphics-types@0.1.3` | `0.2.0` | `core-graphics@0.23.2 requires ^0.1` |
| `cpufeatures@0.2.17` | `0.3.1` | `aes@0.8.4 requires ^0.2`; `sha2@0.10.9 requires ^0.2` |
| `crypto-common@0.1.7` | `0.2.2` | `cipher@0.4.4 requires ^0.1.6`; `digest@0.10.7 requires ^0.1.3` |
| `cssparser@0.37.0` | `0.38.0` | `scraper@0.27.0 requires ^0.37.0`; `selectors@0.38.0 requires ^0.37` |
| `digest@0.10.7` | `0.11.3` | `hmac@0.12.1 requires ^0.10,^0.10.3`; `sha2@0.10.9 requires ^0.10.7` |
| `downcast-rs@1.2.1` | `2.0.2` | `wayland-backend@0.3.17 requires ^1.2` |
| `enum-map@2.7.3` | `3.1.0` | `egui_extras@0.36.2 requires ^2.7` |
| `enum-map-derive@0.17.0` | `1.0.1` | `enum-map@2.7.3 requires ^0.17.0` |
| `fax@0.2.7` | `0.3.0` | `tiff@0.11.3 requires ^0.2.6` |
| `fearless_simd@0.4.1` | `1.0.0` | `vello_common@0.1.0 requires ^0.4.0` |
| `generic-array@0.14.7` | `1.4.5` | `block-buffer@0.10.4 requires ^0.14`; `block-padding@0.3.3 requires ^0.14`; `crypto-common@0.1.7 requires =0.14.7`; `inout@0.1.4 requires ^0.14` |
| `getrandom@0.2.17` | `0.4.3` | `ring@0.17.14 requires ^0.2.10` |
| `getrandom@0.3.4` | `0.4.3` | `ahash@0.8.12 requires ^0.3.1` |
| `glifo@0.2.0` | `0.4.0` | `vello_cpu@0.1.0 requires ^0.2.0` |
| `glow@0.17.0` | `0.18.0` | `egui_glow@0.36.2 requires ^0.17.0` |
| `harfrust@0.12.0` | `0.13.3` | `epaint@0.36.2 requires ^0.12.0` |
| `hashbrown@0.16.1` | `0.17.1` | `gpu-allocator@0.28.0 requires ^0.16.0` |
| `hkdf@0.12.4` | `0.13.0` | `dbus-secret-service@4.1.0 requires ^0.12` |
| `hmac@0.12.1` | `0.13.0` | `hkdf@0.12.4 requires ^0.12.1` |
| `html5ever@0.39.0` | `0.40.1` | `scraper@0.27.0 requires ^0.39.0` |
| `inout@0.1.4` | `0.2.2` | `cipher@0.4.4 requires ^0.1` |
| `jni-sys@0.3.1` | `0.4.1` | `ndk-sys@0.6.0+11769913 requires ^0.3.0`; `ndk@0.9.0 requires ^0.3` |
| `libloading@0.8.9` | `0.9.0` | `ash@0.38.0+1.3.281 requires ^0.8`; `dlib@0.5.3 requires >=0.7, <0.9`; `glutin@0.32.3 requires ^0.8.0`; `wgpu-hal@30.0.1 requires ^0.8`; `x11rb@0.13.2 requires ^0.8.0` |
| `linux-raw-sys@0.4.15` | `0.12.1` | `rustix@0.38.44 requires ^0.4.14` |
| `markup5ever@0.39.0` | `0.40.0` | `html5ever@0.39.0 requires ^0.39` |
| `miniz_oxide@0.8.9` | `0.9.1` | `png@0.18.1 requires ^0.8` |
| `moxcms@0.8.1` | `0.9.1` | `image@0.25.10 requires ^0.8.0` |
| `num-bigint@0.4.8` | `0.5.1` | `num-rational@0.4.2 requires ^0.4.0`; `num@0.4.3 requires ^0.4.5` |
| `objc2@0.5.2` | `0.6.4` | `block2@0.5.1 requires ^0.5.2`; `objc2-app-kit@0.2.2 requires ^0.5.2`; `objc2-cloud-kit@0.2.2 requires ^0.5.2`; `objc2-contacts@0.2.2 requires ^0.5.2`; `objc2-core-data@0.2.2 requires ^0.5.2`; `objc2-core-image@0.2.2 requires ^0.5.2`; `objc2-core-location@0.2.2 requires ^0.5.2`; `objc2-foundation@0.2.2 requires ^0.5.2`; `objc2-link-presentation@0.2.2 requires ^0.5.2`; `objc2-metal@0.2.2 requires ^0.5.2`; `objc2-quartz-core@0.2.2 requires ^0.5.2`; `objc2-symbols@0.2.2 requires ^0.5.2`; `objc2-ui-kit@0.2.2 requires ^0.5.2`; `objc2-uniform-type-identifiers@0.2.2 requires ^0.5.2`; `objc2-user-notifications@0.2.2 requires ^0.5.2`; `winit@0.30.13 requires ^0.5.2` |
| `objc2-app-kit@0.2.2` | `0.3.2` | `objc2-link-presentation@0.2.2 requires ^0.2.2`; `winit@0.30.13 requires ^0.2.2` |
| `objc2-cloud-kit@0.2.2` | `0.3.2` | `objc2-ui-kit@0.2.2 requires ^0.2.2` |
| `objc2-contacts@0.2.2` | `0.3.2` | `objc2-core-location@0.2.2 requires ^0.2.2` |
| `objc2-core-data@0.2.2` | `0.3.2` | `objc2-app-kit@0.2.2 requires ^0.2.2`; `objc2-ui-kit@0.2.2 requires ^0.2.2` |
| `objc2-core-image@0.2.2` | `0.3.2` | `objc2-app-kit@0.2.2 requires ^0.2.2`; `objc2-ui-kit@0.2.2 requires ^0.2.2` |
| `objc2-core-location@0.2.2` | `0.3.2` | `objc2-cloud-kit@0.2.2 requires ^0.2.2`; `objc2-ui-kit@0.2.2 requires ^0.2.2`; `objc2-user-notifications@0.2.2 requires ^0.2.2` |
| `objc2-foundation@0.2.2` | `0.3.2` | `objc2-app-kit@0.2.2 requires ^0.2.2`; `objc2-cloud-kit@0.2.2 requires ^0.2.2`; `objc2-contacts@0.2.2 requires ^0.2.2`; `objc2-core-data@0.2.2 requires ^0.2.2`; `objc2-core-image@0.2.2 requires ^0.2.2`; `objc2-core-location@0.2.2 requires ^0.2.2`; `objc2-link-presentation@0.2.2 requires ^0.2.2`; `objc2-metal@0.2.2 requires ^0.2.2`; `objc2-quartz-core@0.2.2 requires ^0.2.2`; `objc2-symbols@0.2.2 requires ^0.2.2`; `objc2-ui-kit@0.2.2 requires ^0.2.2`; `objc2-uniform-type-identifiers@0.2.2 requires ^0.2.2`; `objc2-user-notifications@0.2.2 requires ^0.2.2`; `winit@0.30.13 requires ^0.2.2` |
| `objc2-link-presentation@0.2.2` | `0.3.2` | `objc2-ui-kit@0.2.2 requires ^0.2.2` |
| `objc2-metal@0.2.2` | `0.3.2` | `objc2-core-image@0.2.2 requires ^0.2.2`; `objc2-quartz-core@0.2.2 requires ^0.2.2` |
| `objc2-quartz-core@0.2.2` | `0.3.2` | `objc2-app-kit@0.2.2 requires ^0.2.2`; `objc2-ui-kit@0.2.2 requires ^0.2.2` |
| `objc2-symbols@0.2.2` | `0.3.2` | `objc2-ui-kit@0.2.2 requires ^0.2.2` |
| `objc2-ui-kit@0.2.2` | `0.3.2` | `winit@0.30.13 requires ^0.2.2` |
| `objc2-uniform-type-identifiers@0.2.2` | `0.3.2` | `objc2-ui-kit@0.2.2 requires ^0.2.2` |
| `objc2-user-notifications@0.2.2` | `0.3.2` | `objc2-ui-kit@0.2.2 requires ^0.2.2` |
| `orbclient@0.3.55` | `0.4.6` | `winit@0.30.13 requires ^0.3.47` |
| `phf@0.13.1` | `0.14.0` | `cssparser@0.37.0 requires ^0.13.1`; `selectors@0.38.0 requires ^0.13`; `web_atoms@0.2.6 requires ^0.13` |
| `phf_codegen@0.13.1` | `0.14.0` | `selectors@0.38.0 requires ^0.13`; `web_atoms@0.2.6 requires ^0.13` |
| `phf_generator@0.13.1` | `0.14.0` | `phf_codegen@0.13.1 requires ^0.13.1`; `phf_macros@0.13.1 requires ^0.13.1`; `string_cache_codegen@0.6.1 requires ^0.13` |
| `phf_macros@0.13.1` | `0.14.0` | `phf@0.13.1 requires ^0.13.1` |
| `phf_shared@0.13.1` | `0.14.0` | `phf@0.13.1 requires ^0.13.1`; `phf_codegen@0.13.1 requires ^0.13.1`; `phf_generator@0.13.1 requires ^0.13.1`; `phf_macros@0.13.1 requires ^0.13.1`; `string_cache@0.9.0 requires ^0.13`; `string_cache_codegen@0.6.1 requires ^0.13` |
| `pollster@0.4.0` | `1.0.1` | `rfd@0.17.2 requires ^0.4` |
| `quick-xml@0.41.0` | `0.42.0` | `wayland-scanner@0.31.11 requires ^0.41` |
| `quinn-udp@0.5.16` | `0.6.3` | `quinn@0.11.12 requires ^0.5` |
| `r-efi@5.3.0` | `7.1.0` | `getrandom@0.3.4 requires ^5.1` |
| `r-efi@6.0.0` | `7.1.0` | `getrandom@0.4.3 requires ^6` |
| `read-fonts@0.41.0` | `0.45.0` | `harfrust@0.12.0 requires ^0.41.0`; `skrifa@0.44.0 requires ^0.41.0` |
| `redox_syscall@0.4.1` | `0.9.4` | `winit@0.30.13 requires ^0.4.1` |
| `redox_syscall@0.5.18` | `0.9.4` | `parking_lot_core@0.9.12 requires ^0.5` |
| `rustc-hash@1.1.0` | `2.1.3` | `naga-types@30.0.1 requires ^1.1`; `naga@30.0.1 requires ^1.1`; `wgpu-core@30.0.1 requires ^1.1` |
| `rustix@0.38.44` | `1.1.5` | `calloop-wayland-source@0.3.0 requires ^0.38.4`; `calloop@0.13.0 requires ^0.38`; `smithay-client-toolkit@0.19.2 requires ^0.38.15`; `winit@0.30.13 requires ^0.38.4` |
| `selectors@0.38.0` | `0.41.0` | `scraper@0.27.0 requires ^0.38.0` |
| `servo_arc@0.4.3` | `0.5.0` | `selectors@0.38.0 requires ^0.4.3` |
| `sha2@0.10.9` | `0.11.0` | `dbus-secret-service@4.1.0 requires ^0.10` |
| `skrifa@0.44.0` | `0.48.0` | `epaint@0.36.2 requires ^0.44.0`; `glifo@0.2.0 requires ^0.44.0` |
| `smithay-client-toolkit@0.19.2` | `0.21.1` | `winit@0.30.13 requires ^0.19.2` |
| `smithay-client-toolkit@0.20.0` | `0.21.1` | `smithay-clipboard@0.7.3 requires ^0.20.0` |
| `smol_str@0.2.2` | `0.3.6` | `winit@0.30.13 requires ^0.2.0` |
| `string_cache@0.9.0` | `0.11.0` | `web_atoms@0.2.6 requires ^0.9.0` |
| `string_cache_codegen@0.6.1` | `0.11.2` | `web_atoms@0.2.6 requires ^0.6.1` |
| `syn@2.0.119` | `3.0.6` | `derive_more-impl@2.1.1 requires ^2.0.45`; `enum-map-derive@0.17.0 requires ^2.0.0`; `jni-macros@0.22.4 requires ^2.0`; `jni-sys-macros@0.4.1 requires ^2`; `num_enum_derive@0.7.6 requires ^2`; `pest_generator@2.9.2 requires ^2.0`; `phf_macros@0.13.1 requires ^2`; `pin-project-internal@1.1.13 requires ^2.0.1`; `thiserror-impl@1.0.69 requires ^2.0.87`; `windows-implement@0.60.2 requires ^2.0`; `windows-interface@0.59.3 requires ^2.0`; `zerocopy-derive@0.8.59 requires ^2.0.46`; `zeroize_derive@1.5.0 requires ^2` |
| `thiserror@1.0.69` | `2.0.21` | `calloop@0.13.0 requires ^1.0.7`; `ndk@0.9.0 requires ^1.0.23`; `smithay-client-toolkit@0.19.2 requires ^1.0.30` |
| `thiserror-impl@1.0.69` | `2.0.21` | `thiserror@1.0.69 requires =1.0.69` |
| `tower-http@0.6.11` | `0.7.1` | `reqwest@0.13.5 requires ^0.6.8` |
| `vello_common@0.1.0` | `0.3.0` | `glifo@0.2.0 requires ^0.1.0`; `vello_cpu@0.1.0 requires ^0.1.0` |
| `vello_cpu@0.1.0` | `0.3.0` | `epaint@0.36.2 requires ^0.1.0` |
| `wasi@0.11.1+wasi-snapshot-preview1` | `0.14.7+wasi-0.2.4` | `getrandom@0.2.17 requires ^0.11`; `mio@1.2.3 requires ^0.11.0` |
| `wasip2@1.0.4+wasi-0.2.12` | `2.0.1+wasi-0.2.12` | `getrandom@0.3.4 requires ^1` |
| `wayland-protocols-experimental@20250721.0.1` | `20251230.0.3` | `smithay-client-toolkit@0.20.0 requires ^20250721.0.1` |
| `web_atoms@0.2.6` | `0.3.0` | `markup5ever@0.39.0 requires ^0.2.3` |
| `weezl@0.1.12` | `0.2.1` | `tiff@0.11.3 requires ^0.1.10` |
| `windows-collections@0.3.2` | `0.100.0` | `windows@0.62.2 requires ^0.3.2` |
| `windows-core@0.62.2` | `0.100.0` | `windows-collections@0.3.2 requires ^0.62.2`; `windows-future@0.3.2 requires ^0.62.2`; `windows-numerics@0.3.1 requires ^0.62.2`; `windows@0.62.2 requires ^0.62.2` |
| `windows-future@0.3.2` | `0.100.0` | `windows@0.62.2 requires ^0.3.2` |
| `windows-implement@0.60.2` | `0.100.0` | `windows-core@0.62.2 requires ^0.60.2` |
| `windows-interface@0.59.3` | `0.100.0` | `windows-core@0.62.2 requires ^0.59.3` |
| `windows-link@0.2.1` | `0.100.0` | `gethostname@1.1.0 requires ^0.2.1`; `jni@0.22.4 requires ^0.2`; `libloading@0.8.9 requires ^0.2`; `parking_lot_core@0.9.12 requires ^0.2.0`; `windows-core@0.62.2 requires ^0.2.1`; `windows-future@0.3.2 requires ^0.2.1`; `windows-numerics@0.3.1 requires ^0.2.1`; `windows-result@0.4.1 requires ^0.2.1`; `windows-strings@0.5.1 requires ^0.2.1`; `windows-sys@0.61.2 requires ^0.2.1`; `windows-threading@0.2.1 requires ^0.2.1` |
| `windows-numerics@0.3.1` | `0.100.0` | `windows@0.62.2 requires ^0.3.1` |
| `windows-result@0.4.1` | `0.100.0` | `windows-core@0.62.2 requires ^0.4.1` |
| `windows-strings@0.5.1` | `0.100.0` | `windows-core@0.62.2 requires ^0.5.1` |
| `windows-sys@0.52.0` | `0.61.2` | `arboard@3.6.1 requires >=0.52.0, <0.61.0`; `glutin@0.32.3 requires ^0.52`; `glutin_egl_sys@0.7.1 requires ^0.52`; `ring@0.17.14 requires ^0.52`; `rustix@0.38.44 requires >=0.52, <=0.59`; `winit@0.30.13 requires ^0.52.0` |
| `windows-targets@0.52.6` | `0.53.5` | `windows-sys@0.52.0 requires ^0.52.0` |
| `windows-threading@0.2.1` | `0.100.0` | `windows-future@0.3.2 requires ^0.2.1` |
| `windows_aarch64_gnullvm@0.52.6` | `0.53.1` | `windows-targets@0.52.6 requires ^0.52.6` |
| `windows_aarch64_msvc@0.52.6` | `0.53.1` | `windows-targets@0.52.6 requires ^0.52.6` |
| `windows_i686_gnu@0.52.6` | `0.53.1` | `windows-targets@0.52.6 requires ^0.52.6` |
| `windows_i686_gnullvm@0.52.6` | `0.53.1` | `windows-targets@0.52.6 requires ^0.52.6` |
| `windows_i686_msvc@0.52.6` | `0.53.1` | `windows-targets@0.52.6 requires ^0.52.6` |
| `windows_x86_64_gnu@0.52.6` | `0.53.1` | `windows-targets@0.52.6 requires ^0.52.6` |
| `windows_x86_64_gnullvm@0.52.6` | `0.53.1` | `windows-targets@0.52.6 requires ^0.52.6` |
| `windows_x86_64_msvc@0.52.6` | `0.53.1` | `windows-targets@0.52.6 requires ^0.52.6` |
| `wit-bindgen@0.57.1` | `0.62.0` | `wasip2@1.0.4+wasi-0.2.12 requires ^0.57.1` |
| `x11rb@0.13.2` | `0.14.0` | `arboard@3.6.1 requires ^0.13`; `winit@0.30.13 requires ^0.13.0` |
| `x11rb-protocol@0.13.2` | `0.14.0` | `x11rb@0.13.2 requires ^0.13.2` |
| `xml-rs@0.8.29` | `1.0.0` | `gl_generator@0.14.0 requires ^0.8` |

### Verification and acceptance

Fresh Linux verification of the integrated primary working tree completed with
`CARGO_BUILD_JOBS=44`, `CMAKE_BUILD_PARALLEL_LEVEL=44`, and explicit `-j 44`.
The earlier isolated candidate passed 3,281 workspace tests; the final primary
run includes the preserved pre-existing toolbar/cache tests and passed 3,286.
No gate was weakened and no advisory was ignored.

| Command | Observed result |
|---|---|
| `cargo check -j 44 --workspace --all-targets --locked` | Exit 0 |
| `cargo build -j 44 --workspace --locked` | Exit 0 |
| `cargo clippy -j 44 --workspace --all-targets --locked` | Exit 0; existing warning backlog remains |
| `cargo test -j 44 --workspace --locked` | Exit 0; 3,286 passed, 0 failed, 8 ignored |
| `cargo test -j 44 -p typhoon-native --bin typhoon app::app_runtime_toolbar::tests::status_row_sits_between_controls_and_tabs_and_wraps_without_overlap --locked -- --exact` | Exit 0; layout assertions pass at all three tested widths |
| `cargo test -j 44 -p typhoon-native readback_tests --locked -- --ignored` | Exit 0; both Vulkan tests passed |
| `cargo test -j 44 -p typhoon-transpiler --locked` | Exit 0; 235 passed |
| `cargo test -j 44 -p typhoon-engine cordim --locked` | Exit 0; 2 passed |
| `cargo audit --deny warnings` | Exit 0; 534 packages, 0 vulnerabilities, 0 warnings |
| `cargo deny check advisories` / `cargo deny check bans` | Both exit 0 |
| Duplicate negative control: remove only `aes@0.8.4` from a temporary policy | Exit 2 with an AES duplicate diagnostic |
| `git diff --check` | Exit 0 |

The default suite's two Vulkan exclusions were explicitly exercised above.
The other six pre-existing exclusions are two Kraken network tests and four
OS-keyring tests; they remain unrun to avoid broker connections and credential
store mutations. Live Wayland workspace switching/refocus, device-loss recovery,
and non-Linux runtime behavior were not exercised.

The initial isolated full test run exposed three headless texture-delta ownership
failures; those were repaired, not suppressed. Primary integration exposed the
same ownership requirement in a pre-existing toolbar test. The user explicitly
approved clearing its intentionally unpainted warm-up and inspected-frame texture
deltas; all geometry/paint assertions and production code remain unchanged.
Independent review also found
that the new GPU failure fixture violated mapping ownership and that the reuse
fixture omitted GPU submission. The corrected fixtures test a mapped invalid
range and an actual queued write/submit before remapping; both pass. All
production readback callers must retain the established-mapping precondition.

Broad Clippy initially failed on four pre-existing approximate-constant errors
in three otherwise unchanged files. Use the standard PI constant in two
transpiler test fixtures and remove an unused prototype `log_radii` vector in
CORDIM. Keep the active radii formula, statistics, and trading behavior unchanged;
the focused transpiler/CORDIM proofs and full rerun pass. Do not suppress the lint
or replace an active numerical constant merely to satisfy it.

Independent GPT acceptance completed after the inventory provenance corrections;
integration and final primary verification then completed as separate gates.
The user-approved GPT substitution applies to this migration only. Primary
closeout did not change the reviewed production code or dependency graph; its
additional repair is the explicitly approved headless test cleanup above.
Exact commands, exits, logs, source hashes, and pinned auditor versions are
retained in the local verification evidence. This records uncommitted working-tree
verification, not remote CI or deployment. No commit, push, release, broker
session, credential change or live trade is authorized.

## 2026-11-06 upstream refresh and egui 0.37 compatibility

**Status:** Final local verification and independent source acceptance complete.

### Inventory and selected versions

Recheck all eight Cargo manifests (root, six workspace members and vendored
eframe), including normal, development, build, target-specific and disabled
optional declarations. The complete
[2026-11-06 inventory](../dependency-inventory-2026-11-06.csv) covers **509
upstream names**, including baseline-only and manifest-only names, with fresh
primary sparse-index URLs/timestamps and zero lookup errors or missing rows.
The CSV retains the actual active parent requirement, dependency kind, target
and rename where applicable for every older selected version. Historical
inventories and their verification records remain unchanged.

| Dependency | Baseline | Selected |
|---|---|---|
| eframe / egui / egui_extras | 0.36.2 | 0.37.0 |
| egui_plot | 0.37.0 | 0.38.0 |
| egui_commonmark | 0.25.0 | 0.26.0 |
| rusqlite | 0.40.2 | 0.41.1 |
| scraper | 0.27.0 | 0.29.0 |
| tokio | 1.53.1 | 1.54.1 |
| wasm-encoder | 0.261.0 | 0.263.0 |
| zstd | 0.14.0 | 0.14.3 |
| wgpu | 30.0.1 | 30.0.1 (remains paired with egui-wgpu) |

Keep direct feature minimization. Eframe 0.37 makes clipboard support optional;
explicitly enable `clipboard` to preserve native copy/paste, alongside the
existing browser `links`, Wayland/X11 and minimal wgpu backend selection.
Do not enable system-font discovery, experimental features or remote/local
image loaders merely as a side effect of the migration.

The final targeted patch pass updates `cc` to 1.11.1, `flate2` to 1.1.11,
`toml_edit` to 0.25.19+spec-1.1.0 and `toml_datetime` to
1.1.3+spec-1.1.0 without adding another Windows binding generation.

### Preserve native rendering and screenshot behavior

Re-vendor the pristine eframe 0.37.0 archive. SHA-256
`9c5642501a65ca657d05f00c643a5c14ff2346cb3818032bfe23d58e1f8e5f84`
matches its primary registry checksum. The only source differences from that
archive remain the four documented native watchdog files. Upstream now supplies
`PassMode::LogicOnly` and a one-shot 250ms missed-redraw timeout. Preserve its
fixes while retaining the local recurring watchdog (1s starvation threshold,
250ms minimum background tick interval) and the full-pass-only paint/present
gates; see `vendor/eframe/README.md`. These are source-derived invariants, not
a claim that live Wayland workspace switching was exercised.

Egui 0.37 replaces `Event::Screenshot`/`UserData` with a one-shot callback.
Use an app-owned, capacity-one safe channel, refuse to replace an in-flight
capture, and drain before rearming. Successful delivery requests a repaint of
the requesting viewport; disconnected callbacks release the slot for retry.
Keep a pending user request coalesced in the existing Boolean. Pixel conversion
and lossless WebP encoding remain off the render thread. Regression coverage
exercises real viewport screenshot commands, exact pixel/dimension preservation,
empty/take-once behavior, retry, idle-UI wakeup, app isolation and callback-after-
app-drop safety. This does not claim a live desktop screenshot/save test.

Replace deprecated `Ui::id` and `Id::new` calls with their equivalent
`Ui::scope_id` and `Id::unique` APIs, preserving widget salts and identity. Do
not globally hide compiler diagnostics to make the regular build warning-free.

### Duplicates and owner constraints

| Whole-lockfile metric, including target support | Before | After |
|---|---:|---:|
| Packages | 534 | 550 |
| Unique names | 497 | 511 |
| True duplicate families | 35 | 36 |
| Extra versions | 37 | 39 |

The clipboard stack now reaches `arboard -> wl-clipboard-rs -> tree_magic_mini
-> petgraph 0.8.3`. Current stable petgraph requires `hashbrown ^0.15.0`, which
requires `foldhash ^0.1.2`; these cannot unify with hashbrown 0.17/foldhash 0.2
without changing the owning upstream requirement. Exact offline precise probes
for both newer lines fail with exit 101 and identify those requirements. Keep
copy/paste and the current owners rather than downgrade them or introduce a
fork for a cosmetic count. The new hashbrown line adds one extra version to an
already-duplicated family; foldhash adds one duplicate family and extra version.

`deny.toml` continues to deny duplicates by default, with only exact exceptions
for `hashbrown@0.15.5` and `foldhash@0.1.5`, and refreshes the retained objc2
0.5 exception to 0.5.3. All 36 exact skips identify present versions. Their
removal trigger is a petgraph migration, not a local type override. Preserve
`windows-sys 0.52/0.61` rather than accept the blanket resolver's avoidable
0.59 addition. Secret Service's exact `generic-array =0.14.7` hold remains;
a precise 0.14.9 probe again fails with exit 101. Other retained-owner
requirements are fully enumerated in the dated CSV.

### Verification boundary

The serial verification battery completed with actual producer exits retained
in private command receipts. Audit commands below use the pinned auditor
executables; their versions and absolute paths are recorded with those receipts.

| Verification | Result |
|---|---|
| `cargo check -j 44 --workspace --all-targets --locked` | Exit 0; no compiler warnings |
| `cargo build -j 44 --workspace --locked` | Exit 0; no compiler warnings |
| `cargo clippy -j 44 --workspace --all-targets --locked` | Exit 0; 3,688 emitted advisory-warning lines, not a warning-free lint claim |
| `cargo test -j 44 --workspace --locked` | Exit 0; 3,292 passed, 0 failed, 8 ignored |
| `cargo test -j 44 -p typhoon-native readback_tests --locked -- --ignored` | Exit 0; both Vulkan copy/remap/failure tests passed |
| `cargo test -j 44 -p typhoon-transpiler --locked` | Exit 0; 235 passed |
| `cargo test -j 44 -p typhoon-engine cordim --locked` | Exit 0; 2 passed |
| Exact toolbar status-row layout regression | Exit 0; all three tested widths passed |
| `cargo build -j 44 -p typhoon-native --profile release-max --locked` | Exit 0; full-LTO artifact built without compiler warnings |
| `cargo-audit audit --deny warnings` | Exit 0; no vulnerabilities or audit warnings, no advisory ignores |
| `cargo-deny --locked check advisories` | Exit 0 |
| `cargo-deny --locked check bans` | Exit 0 |
| Evidence-only duplicate-policy negative control | Expected exit 2 with the actual AES duplicate diagnostic after removing only its exact exception |
| Tracked and added-file whitespace checks | Exit 0 using a private alternate index; real staging preserved |

The six new screenshot regression cases are included in the workspace total,
not additional tests. Of the eight default-suite ignores, the two GPU tests
were executed explicitly above; the two Kraken network and four OS-keyring
tests remain unexecuted. Live Wayland workspace/refocus/device-loss behavior,
actual desktop screenshot/save, non-Linux runtime behavior, and remote CI were
not exercised. No broker session, credential mutation, trade, release or remote
publication was performed.

The final test and release receipts bind the unchanged production candidate;
the subsequent ADR-only closeout (EOF cleanup and verification table) does not
change compiled inputs. Relative to the frozen review snapshot before this
documentation closeout, older audit/build/Clippy receipts differ only in the
EOF and the explanatory flate2-version comment in `deny.toml`; reconstruction
of the original full Git-diff fingerprints in a separate evidence copy
verifies this distinction.
Historical failed or interrupted attempts remain separate from these passes.
Independent GPT-6.1-Sol review, explicitly pinned at Max effort in an enforced
read-only sandbox, returned **PASS with no findings** for all 38 assigned source,
manifest, lockfile, policy and inventory paths. The reviewer verified all 995
frozen source identities and examined the critical implementation bodies; the
ADR remained parent-owned documentation outside that source verdict. Parent
validation confirmed the exact source/manifest identities, a terminal successful
reviewer exit, and the receipt-fingerprint reconciliation above. The review's
remaining documentation/provenance closeout obligations are now fulfilled.
This is source acceptance plus parent-executed proof, not independently executed
runtime or live-desktop acceptance. This section records local verification;
commit and publication state are tracked separately in Git history.

## 2026-11-23 workspace dependency refresh

The [2026-11-23 inventory](../dependency-inventory-2026-11-23.csv) records all
509 upstream names checked against the crates.io sparse index. Of these, 504
are resolved (including the local eframe patch), four are declared only in
the excluded vendor manifest, and Chrono was deliberately removed. The inventory
covers the root, all six members and `vendor/eframe/Cargo.toml` (162 declaration
rows before projecting out first-party dependencies). It includes normal,
optional, dev, build and target scopes. It does not count the six TyphooN
crates as upstream or treat vendored eframe as a first-party crate. Cargo's
locked, unfiltered all-feature metadata matched every package ID in the
full lockfile; that is a resolver observation, not a build of every feature
on every target.

59 upstream names changed selected versions, in addition to removing Chrono.
Advance `rusqlite` from 0.41.1
to 0.43.0 and `libsqlite3-sys` from 0.39.1 to 0.40.0; the bundled SQLite
3.54.1 amalgamation is byte-identical, and the workspace retains `bundled`
and `cache`. Advance `rfd` from 0.17.2 to 0.18.0 with defaults still off and
only the existing XDG portal feature enabled. The new version requires
Rust 1.92, below the toolchain used for this workspace check (1.98.1). No
GTK backend is enabled. Preserve the eframe 0.37.0 watchdog patch, clipboard
and renderer feature selection; 0.37.0 remains the latest stable release.
The patch-level wgpu and naga updates move together to 30.0.2. The set also
updates the URL/cookie, D-Bus/keyring, TLS and compression stacks without
changing their manifest feature selections. See [ADR-088](088-dependency-audit-and-rustsec-advisory-closure.md)
for the strict RustSec gate and advisory closure.

### Time handling

Use the already resolved `time 0.3.55` in the engine, broker runtime, chart,
research UI and native app. Use native `time` types for arithmetic and
shared boundary helpers for RFC 3339 text, civil dates and signed Unix units.
Keep existing `+00:00` versus `Z` forms, 0/3/6/9 fractional digits, persisted
ISO calendar-date strings, UTC time units and exchange-session rules.
`time` represents an RFC 3339 leap second as the preceding nanosecond;
ordinary market data timestamps retain their values and formats. The
workspace duplicate/advisory policy rejects any future Chrono dependency.

### Deduplication

| Whole-lockfile metric, including target support | Before | After |
|---|---:|---:|
| Packages | 550 | 549 |
| Unique names | 511 | 510 |
| True duplicate families | 36 | 36 |
| Extra versions | 39 | 39 |
| Source splits | 0 | 0 |

- `rfd 0.18.0` shares `pollster 1.0.3` with eframe and the native app, so
  `pollster 0.4.0` and its duplicate-policy exception are gone.
- The same update adds `objc2-uniform-type-identifiers 0.3.2` on macOS.
  The all-feature graph still carries `0.2.2` from `objc2-ui-kit 0.2.2`'s
  `^0.2.2` edge; `cargo update --precise 0.3.2` refuses that replacement.
  The latter edge is absent from the default workspace build tree even
  across targets. The default-feature tree across all targets drops from 34
  to 33 split families (36 to 35 extra versions). The full lockfile still has
  36 split families; no new cargo-deny exception is needed or added.
- Keep `windows-sys 0.52.0/0.61.2`. A blanket update wants to add 0.59.0
  for `rustix 0.38.44`'s `>=0.52, <=0.59` range, which already admits
  0.52.0. Other active owners, including `winit 0.30.13`, require the 0.52
  generation. Precise updates preserve the two-line resolution.
- The inventory records exact resolved owner versions, requirements,
  target/kind and optional/rename annotations for 111 older package
  versions across 105 families. A precise offline dry run for each of the
  111 rejected the absolute latest release on a resolver requirement;
  no lockfile bytes changed. For all 42 pairs of retained duplicate lines,
  no non-yanked stable release satisfies both sets of active parent
  requirements. `crypto-common 0.1.7` also pins `generic-array =0.14.7`,
  blocking the newer 0.14.9 patch. Do not degrade current owners, remove
  platform support or carry another fork to improve the count.

### Verification boundary

Verify refreshes with locked workspace builds and tests, the supported Windows
cross-check, strict RustSec audit, and Cargo's full graph and duplicate gates.
The time boundary is covered by wire-format, malformed-input, signed Unix
precision, civil-date serialization, and chart-label regressions in addition
to the market-session and cache suites. Use disposable profiles for tests:
live brokers, credentials and the user's stored state are not verification
fixtures. Record exact executions and limits in the refresh commit.

## 2026-12-02 workspace dependency refresh

The [2026-12-02 inventory](../dependency-inventory-2026-12-02.csv) checks
509 upstream names against the crates.io sparse index: 503 resolved, four
declared only by the excluded vendor manifest, and two dropped from the lock.
It covers all 162 dependency declarations in the root, six workspace members
and vendor manifest, including optional, build, dev and target scopes. Fifty
existing crate names changed selected versions; `fearless_simd_macros` entered
via `fearless_simd 1.3.0` in the GUI stack.

Use egui/eframe/egui_extras 0.38.0, egui_plot 0.39.0 and egui_commonmark
0.27.0 together. The verified eframe 0.38.0 archive has SHA-256
`3b97e2e4b2c3b6322927d71869d13046eccaf0e7c8dd6f41da503a4d5aca5278`.
The [local watchdog](../../vendor/eframe/README.md) still runs logic-only
ticks during redraw starvation. The rebase keeps upstream's event-loop
context for overdue passes and its Windows touchpad timer dispatch. The GPU
stack stays on wgpu 30.0.2; browser links, clipboard, default fonts, Wayland
and X11 stay explicitly enabled. Screenshot export uses the new `ColorImage`
accessors and keeps its bounded callback handoff and off-thread WebP encoding.
The refresh also moves Hyper to 1.13.0,
rustls to 0.23.47, the D-Bus keyring store to 1.1.0 and the bundled zstd
encoder to 1.6.0 without enabling new workspace dependency features.

| Whole-lockfile metric, including target support | Before | After |
|---|---:|---:|
| Packages | 549 | 546 |
| Unique names | 510 | 509 |
| Duplicate version families | 36 | 35 |
| Extra versions | 39 | 37 |
| Source splits | 0 | 0 |

- `ahash 0.8.15` admits `getrandom >=0.3.1, <0.5` and resolves to the already
  shared 0.4.3. It removes the 0.3.4 copy, `r-efi 5.3.0`, and the older line's
  `wasip2` and `wit-bindgen` packages. `getrandom 0.2.17` still belongs to
  `ring 0.17.14` in the lockfile. Remove the two stale `cargo-deny` exceptions.
- A blanket update introduces `windows-sys 0.59.0` for `rustix 0.38.44`.
  Resolve that edge to the already-required 0.52.0 with a precise update.
  Keep the workspace Windows power-status binding on 0.61.2, shared with
  eframe, tokio and rfd. A move to 0.101.0 would add separate `windows-sys`
  and `windows-link` lines without removing the 0.52 or 0.61 requirements.
- Locked all-feature metadata matches the full lockfile. For each of the
  105 versions below the latest stable in the index, the inventory names
  its exact resolved parent requirements. None admits a higher non-yanked
  stable release under those same requirements. The 35 duplicate families
  need their respective version counts even if the same upstream parent
  requirements are redistributed across their published stable releases;
  each count has a disjoint-requirement witness or a minimum-cover check.
  Do not downgrade, remove platform support or add a fork for a smaller count.

See [ADR-088](088-dependency-audit-and-rustsec-advisory-closure.md) for the
advisory and duplicate-policy checks. Verification of the delivered binary
and test matrix is recorded in the refresh commit.
