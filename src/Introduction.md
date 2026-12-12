# Introduction

> **In this chapter, you will:**
> - Learn what WaterUI is and how it reaches each platform
> - See which backends are mainline, which are experimental, and what each one renders with
> - Find your way around the framework repository, its satellite crates, and this book
> - Read a complete, compiling counter written in WaterUI

> **Pinned to upstream:** every example and API name in this book is
> verified against [waterui {{waterui_branch}} `{{waterui_commit_short}}`](https://github.com/water-rs/waterui/commit/{{waterui_commit}})
> ({{waterui_committed_at}}, "{{waterui_subject}}"). When the submodule
> bumps, the chapters bump with it.

## What is WaterUI?

WaterUI is a cross-platform UI framework for Rust. You describe your interface
as a tree of `View` values, and the backend you build for turns each node into
pixels and input on the target platform. You define component semantics once in
Rust, and each backend gives them its platform's look.

On Apple platforms that means AppKit and UIKit controls driven directly from
Rust through `objc2`. Where a platform control covers the full semantic, the
Apple backend uses it; otherwise it composes AppKit or UIKit views. On Android,
Windows, Linux, and the web, the Hydrolysis backend lays out and draws every
component itself. You pick the backend at build time; WaterUI never falls back
from one renderer to another at runtime.

```text
                                  ┌─ Apple backend → AppKit / UIKit (objc2)
Rust View tree → backend contracts┤
                                  └─ Hydrolysis    → Cherenkov (GPU and/or CPU)
                                                     or Android HWUI RenderNodes
```

Updates are fine-grained. `Binding<T>`, `Computed<T>`, and signal-aware
component inputs mutate only the affected property or leaf in place. There is
no virtual-tree diff pass, and updating one label does not rebuild its
siblings. Reactivity comes from the [`nami`](https://crates.io/crates/nami)
crate on crates.io, re-exported as `waterui::reactive`; the
[reactive chapter](02-core/02-reactive.md) covers it in detail.

## Backends

Two backends are mainline. Their integration suites define the framework's
release contract.

| Backend | Targets | Realization |
|---------|---------|-------------|
| Apple | macOS, iOS | AppKit and UIKit via `objc2`, with a thin Swift host and no C FFI bridge in between |
| Hydrolysis | Android, Windows, Linux, Web, and macOS or iOS on request | Self-drawn through Cherenkov, the 2D engine in this repository; on Android it can also paint through HWUI `RenderNode` display lists |

On Android, Hydrolysis supports three painters:

- `gpu` (default): renders through Cherenkov GPU into a `SurfaceView`.
- `cpu`: renders RGBA8 frames through Cherenkov CPU into a `SurfaceView` via `ANativeWindow`.
- `hwui`: records the layer tree into Android HWUI `RenderNode` display lists (raises the app minimum to API 34).

Pass `water run --platform android --painter hwui` (or `cpu`) for a single run,
or set `painter` under `[hydrolysis]` in `Water.toml` as the project default.

Cherenkov has a GPU renderer (`cherenkov-gpu`) and a CPU rasterizer
(`cherenkov-cpu`, which needs no `wgpu`). A GPU-only build fails with an
unsupported-device error if the host lacks the required native GPU API. A
Hydrolysis build that compiles both `gpu` and `cpu` (the default on desktop
Linux, Windows, and offscreen previews) renders on the GPU when a usable
hardware adapter is present and on the CPU otherwise. You can also compile
CPU-only via `render = "cpu"` in `Water.toml` or the `cpu` Cargo feature.

Hydrolysis itself is theme-independent: `hydrolysis-style` defines the public
widget and theme contracts, and style packages implement them in separate
repositories. Two first-party themes ship today: `hydrolysis-m3` (Material
Design 3, the default) and `hydrolysis-glass` (translucent glass surfaces built
on Cherenkov backdrop materials). Pick one with `[hydrolysis] theme = "glass"`
in `Water.toml` or `--theme glass` on `water run` and `water preview`.

Android, Windows, and the web build with Hydrolysis by default; macOS and iOS
default to the Apple backend. On Linux the `water` CLI still defaults to the
experimental GTK4 backend for an undeclared project, so pass
`--backend hydrolysis` or declare `[platforms.linux] backend = "hydrolysis"` in
`Water.toml`.

The GTK4 (`waterui-gtk`), WinUI (`waterui-winui`), and TUI (`waterui-tui`)
backends are experimental. They live in their own repositories outside the
framework tree, carry no stability guarantee, and never hold back a mainline
release.

### Platform support

| Tier | Platforms | Meaning |
|------|-----------|---------|
| 1 | macOS, iOS, Android | Tested on real devices |
| 2 | Windows, Linux | Built and tested in CI; failures fixed promptly |
| 3 | GTK4, WinUI, and TUI backends | Experimental |

A few hard limits apply from the start:

- Apple targets are ARM64 only (`aarch64-apple-darwin`, `aarch64-apple-ios`,
  `aarch64-apple-ios-sim`). Intel Macs and Intel iOS simulators are retired,
  and requesting one fails with an unsupported-target error.
- Minimum OS floors are macOS 26.0 and iOS 26.0 (raised to 27.0 when bundling a
  web frontend with `include_web!`), and Android API 33 (API 34 with the `hwui`
  painter), built with Gradle 9.7.1.
- GPU rendering compiles one graphics API per platform: Vulkan only on Linux
  and Android (`gpu` painter), DX12 only on Windows, Metal on Apple, and WebGPU
  in browsers. OpenGL exists only as a compatibility path for browsers without
  WebGPU and is planned for removal once WebGPU is widespread.
- Windows does not support dynamic linking, so development builds link
  statically there.

WaterUI is pre-1.0, so public APIs can still change between minor releases.
Start with one backend; you do not need the rest installed to learn the
framework.

## Repository layout and ecosystem

Your app depends on the single `waterui` crate. It is a facade (`facade.rs`
over `src/`, which builds `waterui-internal`) that re-exports foundations and
components through `waterui::prelude::*` and named modules. Heavyweight
components sit behind optional Cargo features so disabling a feature strips its
dependencies from your build.

The table below maps the upstream `waterui` repository for reading framework
source, not as a list of crates to add to `Cargo.toml`.

| Path | Crates | Role |
|------|--------|------|
| `src/`, `facade.rs` | `waterui`, `waterui-internal` | Facade crate, prelude, and internal wiring |
| `core/` | `waterui-core` | `View`, `Environment`, `AnyView`, layout and reactive contracts |
| `components/foundation/` | `waterui-layout`, `waterui-text`, `waterui-controls`, `waterui-form`, `waterui-navigation`, `waterui-shape`, `waterui-color`, `waterui-icon`, `waterui-accessibility`, `waterui-animation`, `waterui-capture`, `waterui-interaction`, `waterui-structural-transition` | Core UI primitives, accessibility, animation, transitions, capture, and interaction |
| `components/visual/` | `waterui-graphics`, `waterui-markdown` | Canvas, GPU surface contracts, gradients, and Markdown |
| `components/multimedia/`, `data/` | `waterui-media`, `waterui-video`, `waterui-map` | Media, video, and map abstractions |
| `components/platform/` | `waterui-webview`, `waterui-chromium`, `waterui-widgets`, `waterui-ts` (`schema`, `engine`, `jsc`, `quickjs`) | WebView, Chromium bridge, home-screen widgets, and TypeScript views |
| `components/assets/`, `devtools/`, `icon/` | `waterui-assets*`, `waterui-inspector*`, `waterui-preview*`, `waterui-mcp-protocol`, icon sets (`lucide`, `material`, `fontawesome7`) | Asset pipeline, devtools, and bundled icon crates |
| `backends/core` | `waterui-backend-core` | `App`, `Window`, and shared backend contracts |
| `backends/apple` | `waterui-apple` | Apple backend (AppKit/UIKit via `objc2`) and its thin Swift host |
| `backends/hydrolysis`, `backends/hydrolysis-style` | `hydrolysis`, `hydrolysis-style` | Self-drawn backend (including the Android Gradle host) and style contracts |
| `graphics/cherenkov/` | `cherenkov`, `cherenkov-gpu`, `cherenkov-cpu`, `cherenkov-record`, ... | 2D rendering engine behind Hydrolysis |
| `graphics/filtrate/` | `filtrate`, `filtrate-core`, `filtrate-derive` | GPU filter library behind `.filter(...)` and `.effect(...)` |
| `cli/` | `waterui-cli` | The `water` command |
| `macros/` | `waterui-macros` | `text!`, `#[preview]`, `#[form]`, `#[state]`, `#[derive(Identifiable)]`, `#[waterui::test]`, and friends |
| `utils/`, `testing/` | `waterui-locale`, `waterui-locale-parser`, `waterui-url`, `waterui-easing`, `waterui-frame-rate`, `waterui-meta`, `waterui-testing`, ... | Utilities and the semantic UI test harness |

Older pieces from early WaterUI versions are gone: the Dew CPU renderer, the
hand-written Android View backend, the C ABI bridge crate (`waterui-ffi`), and
the in-tree copy of `nami`. The `water` CLI generates the host project glue, so
your crate never writes FFI exports.

### Satellite repositories

Self-drawn components, style packages, experimental backends, and companion
tools live in separate repositories under `water-rs` on their own release lines:

| Group | Crates |
|-------|--------|
| Split components | `waterui-chart`, `waterui-barcode`, `waterui-particle`, `waterui-transition`, `waterui-image`, `waterui-svg`, `waterui-math`, `waterui-mermaid`, `waterui-video-gpu`, `waterui-map-gpu` |
| Style packages | `hydrolysis-m3`, `hydrolysis-glass` |
| Experimental backends | `gtk-backend`, `winui-backend`, `tui-backend` |
| Supporting libraries | `nami` (reactivity), `waterkit` (OS capabilities like permissions, location, biometrics, audio, and dialogs), `suiteki` (cheap-to-clone `Str`), `native-executor` |

Most split components are re-exported by the `waterui` facade behind matching
optional Cargo features (`waterui::chart`, `waterui::barcode`,
`waterui::particle`, `waterui::transition`, `waterui::math`, `waterui::map`);
`waterui-mermaid` is added as a direct dependency. Canvas drawing stays in-tree
in `waterui-graphics` as `waterui::canvas` (enabled by default).

For static checks beyond `rustc` and `clippy`,
[`water-rs/lints`](https://github.com/water-rs/lints) is a `cargo-dylint`
library that catches WaterUI-specific bugs such as calling `.snapshot()` inside
a view body, using `watch` over a collection, or bypassing localization with
`format!`.

## Prerequisites

You should be comfortable with Rust ownership, traits, generics, and closures
(if not, work through
[The Rust Programming Language](https://doc.rust-lang.org/book/) first) and
with using a terminal for `water` and `cargo`. Installing one platform
toolchain (Xcode on macOS, or the Android SDK and NDK) lets you run examples on
real hardware; `water doctor` reports what is missing.

## How to use this book

Parts I and II cover the CLI, project layout, and the four primitives every app
rests on (`View`, reactive signals, `Environment`, and modifiers). Read those in
order. After that, jump straight to whatever you need: UI components and rich
content in Parts III and IV, 2D/GPU graphics in Part V, interaction and system
integration in Part VI, developer tooling in Part VII, and rendering/backend
internals in Part VIII.

Most chapters include compiling examples. Create a scratch project with
`water create "Scratch"` and try snippets as you read;
[The water CLI](01-getting-started/01-cli.md) and
[Your first app](01-getting-started/03-first-app.md) walk through that setup.

## A taste of WaterUI

```rust
use waterui::app::{App, Windows};
use waterui::prelude::*;

fn counter() -> impl View {
    let count = Binding::i32(0);

    vstack((
        text!("Count: {count}"),
        hstack((
            button("Decrement")
                .action(|State(count): State<Binding<i32>>| count.sub_assign(1))
                .state(&count),
            button("Increment")
                .action(|State(count): State<Binding<i32>>| count.add_assign(1))
                .state(&count),
        )),
    ))
    .padding()
}

pub fn app(env: Environment) -> App<impl Windows> {
    App::new(env).window(Window::new("Counter", counter))
}
```

That is the entire user crate: a root view and a public `app(env)` function
that registers a window on `App::new(env)`. `text!("Count: {count}")` takes the
binding itself, not a snapshot of its value, so only that text leaf updates
when `count` changes. Calling `.snapshot()` on a signal belongs in event
handlers and `.map()` closures; calling it inside a view body freezes the value
forever. Because `water` generates and manages every native host project, the
same crate builds for every supported target without `#[cfg]` glue.

## Contributing

- Book source: [github.com/water-rs/book](https://github.com/water-rs/book)
- Framework source: [github.com/water-rs/waterui](https://github.com/water-rs/waterui)

Continue to [The water CLI](01-getting-started/01-cli.md) to install the
toolchain and scaffold a project.
