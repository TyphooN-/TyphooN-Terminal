# eframe: the [`egui`](https://github.com/emilk/egui) framework

> **TyphooN-Terminal local patch** (vendored copy of eframe 0.38.0, wired via
> `[patch.crates-io]` in the workspace `Cargo.toml`):
>
> **Redraw-starvation watchdog** — Wayland compositors withhold frame
> callbacks from windows on inactive workspaces, so winit never delivers
> `RedrawRequested` while `window.is_visible()` still reports true. Upstream
> eframe then parks forever: no frame runs, and `App::logic` — documented to
> run "also when the UI is hidden" — never fires, freezing any in-frame data
> pump until the window is refocused. The patch tracks `request_redraw()`
> calls that go undelivered for ≥1s (`REDRAW_STARVATION_THRESHOLD` in
> `src/native/run.rs`) and, while starved, drives throttled (≥250ms)
> background ticks: `run_ui_and_paint(.., PassMode::LogicOnly)` runs
> `App::logic` but treats the viewport as invisible, so `App::ui`, painting
> and presentation are all skipped (an occluded Wayland swapchain present
> could otherwise block the event loop). The first genuinely delivered
> `RedrawRequested` clears the state and normal rendering resumes.
>
> eframe 0.37.0 added its own `MISSED_REDRAW_TIMEOUT` (250ms) path for the
> same Wayland symptom (emilk/egui#5136), including the `PassMode` parameter.
> Upstream runs one logic-only pass per overdue redraw request and re-arms
> only when the app requests another repaint; the watchdog is kept on top so
> a starved window keeps ticking even when the app stops requesting repaints.
> The former local `background_tick: bool` parameter is expressed as
> upstream's `PassMode::LogicOnly`, and the logic-only `show_ui` gate is now
> upstream code. Both mechanisms coexist; in the starved state only the
> watchdog drives logic-only ticks. The 0.38.0 rebase keeps the upstream event
> loop context active during these passes, including when an app asks for an
> immediate viewport.
>
> Files touched: `src/native/run.rs`, `src/native/winit_integration.rs`,
> `src/native/wgpu_integration.rs`, `src/native/glow_integration.rs` — all
> marked with "TyphooN-Terminal local patch". When bumping the egui/eframe
> version, re-vendor the new eframe and re-apply these marked blocks.

[![Latest version](https://img.shields.io/crates/v/eframe.svg)](https://crates.io/crates/eframe)
[![Documentation](https://docs.rs/eframe/badge.svg)](https://docs.rs/eframe)
![MIT](https://img.shields.io/badge/license-MIT-blue.svg)
![Apache](https://img.shields.io/badge/license-Apache-blue.svg)

`eframe` is the official framework library for writing apps using [`egui`](https://github.com/emilk/egui). The app can be compiled both to run natively (for Linux, Mac, Windows, and Android) or as a web app (using [Wasm](https://en.wikipedia.org/wiki/WebAssembly)).

To get started, see the [examples](https://github.com/emilk/egui/tree/main/examples).
To learn how to set up `eframe` for web and native, go to <https://github.com/emilk/eframe_template/> and follow the instructions there!

There is also a tutorial video at <https://www.youtube.com/watch?v=NtUkr_z7l84>.

For how to use `egui`, see [the egui docs](https://docs.rs/egui).

---

`eframe` defaults to using [wgpu](https://crates.io/crates/wgpu) for rendering (with an option to change to [glow](https://crates.io/crates/glow)), and on native it uses [`egui-winit`](https://github.com/emilk/egui/tree/main/crates/egui-winit).

To use on Linux, first run:

```
sudo apt-get install libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev
```

You need to either use `edition = "2024"`, or set `resolver = "2"` in the `[workspace]` section of your to-level `Cargo.toml`. See [this link](https://doc.rust-lang.org/edition-guide/rust-2021/default-cargo-resolver.html) for more info.

You can opt-in to the using [`egui_glow`](https://github.com/emilk/egui/tree/main/crates/egui_glow) for rendering by enabling the `glow` feature and setting `NativeOptions::renderer` to `Renderer::Glow`.

## Alternatives
`eframe` is not the only way to write an app using `egui`! You can also try [`egui-miniquad`](https://github.com/not-fl3/egui-miniquad), [`bevy_egui`](https://github.com/mvlabat/bevy_egui), [`egui_sdl2_gl`](https://github.com/ArjunNair/egui_sdl2_gl), and others.

You can also use `egui_glow` and [`winit`](https://github.com/rust-windowing/winit) to build your own app as demonstrated in <https://github.com/emilk/egui/blob/main/crates/egui_glow/examples/pure_glow.rs>.


## Limitations when running egui on the web
`eframe` and egui compiles to Wasm using either WebGPU (when available) or WebGL2 for rendering, and almost nothing else from the web tech stack. This has some benefits, but also produces some challenges and serious downsides.

* Rendering: Getting pixel-perfect rendering right on the web is very difficult.
* Search: you cannot search an egui web page like you would a normal web page.
* Bringing up an on-screen keyboard on mobile: there is no JS function to do this, so `eframe` fakes it by adding some invisible DOM elements. It doesn't always work.
* Mobile text editing is not as good as for a normal web app.
* No integration with browser settings for colors and fonts.
* Accessibility: There is an experimental screen reader for `eframe`, but it has to be enabled explicitly. There is no JS function to ask "Does the user want a screen reader?" (and there should probably not be such a function, due to user tracking/integrity concerns). `egui` supports [AccessKit](https://github.com/AccessKit/accesskit), but as of early 2024, AccessKit lacks a Web backend.

In many ways, `eframe` is trying to make the browser do something it wasn't designed to do (though there are many things browser vendors could do to improve how well libraries like egui work).

The suggested use for `eframe` are for web apps where performance and responsiveness are more important than accessibility and mobile text editing.


## Companion crates
Not all rust crates work when compiled to Wasm, but here are some useful crates have been designed to work well both natively and as Wasm:

* Audio: [`cpal`](https://github.com/RustAudio/cpal)
* File dialogs: [rfd](https://docs.rs/rfd/latest/rfd/)
* HTTP client: [`ehttp`](https://github.com/emilk/ehttp) and [`reqwest`](https://github.com/seanmonstar/reqwest)
* Time: [`chrono`](https://github.com/chronotope/chrono)
* WebSockets: [`ewebsock`](https://github.com/rerun-io/ewebsock)


## Name
The _frame_ in `eframe` stands both for the frame in which your `egui` app resides and also for "framework" (`eframe` is a framework, `egui` is a library).
