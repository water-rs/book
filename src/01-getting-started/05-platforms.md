# Platforms and backends

> **In this chapter, you will:**
> - Learn which backend renders your app on each platform and which targets are supported
> - Pin backends in `Water.toml` and know how the CLI resolves conflicts
> - Choose between Android's three Hydrolysis painters, Cherenkov GPU/CPU rendering, and Hydrolysis themes
> - Understand platform-only capabilities versus cross-platform components

Your view code stays the same across platforms. A `vstack` lays out identically
on an iPhone, an Android phone, and a Linux desktop, and gestures recognize the
same input rules everywhere. What changes is the backend: the layer that turns
your view tree into pixels, controls, and events on a given target. Picking a
backend is a build-time choice, never a silent runtime fallback.

## Two mainline backends

WaterUI ships two mainline backends in the framework repository.

The Apple backend (`waterui-apple`) builds AppKit views on macOS and UIKit
views on iOS through `objc2`, with a thin Swift host and no hand-written C FFI
bridge. Where an OS control covers the full semantic, it uses that control;
otherwise it composes AppKit or UIKit views directly from Rust. With no style
override, a `Toggle` is a checkbox `NSButton` on macOS and a `UISwitch` on iOS.

Hydrolysis (`hydrolysis`) is self-drawn. It lays out the view tree and renders
every widget itself through Cherenkov (WaterUI's 2D engine) or, on Android when
selected, through Android HWUI `RenderNode` display lists. Hydrolysis is the
backend for Android, Windows, Linux, and the web, and an option on macOS and
iOS.

In both cases, component semantics and APIs are defined once in Rust while the
backend supplies the platform look.

## Platform support and floors

| Tier | Platforms | Meaning |
| --- | --- | --- |
| 1 | macOS, iOS, Android | Tested on real devices |
| 2 | Windows, Linux | Built and tested in CI; failures fixed promptly |
| 3 | GTK4, WinUI, and TUI backends | Experimental |

Platform limits and deployment floors:

| Area | Constraint |
| --- | --- |
| Apple architectures | ARM64 only (`aarch64-apple-darwin`, `aarch64-apple-ios`, `aarch64-apple-ios-sim`). Intel macOS and Intel iOS simulators are retired and rejected with an unsupported-target error. `x86_64` remains supported on Linux, Windows, and Android emulators. |
| Apple OS floors | macOS 26.0, iOS 26.0, tvOS 26.0, watchOS 26.0, and visionOS 2.5. Projects bundling a web frontend (`include_web!`) raise the Apple deployment target to 27.0. |
| Android floor | Minimum API 33 (API 34 with the `hwui` painter), built with Gradle 9.7.1 and NDK `29.0.14206865`. |
| Windows linkage | No dynamic runtime linking; development builds link statically. |
| Embedded | ESP32 is not supported. |

## Which backend runs where

| Platform | Default backend | Also available |
| --- | --- | --- |
| macOS | `apple` (AppKit) | `hydrolysis` |
| iOS and iOS simulator | `apple` (UIKit) | `hydrolysis` (UIKit host; no preview) |
| Android | `hydrolysis` | none |
| Linux | `hydrolysis` | `gtk4` (experimental) |
| Windows | `hydrolysis` | `winui` (experimental) |
| Web | `hydrolysis` (WASM + WebGPU) | none |

Valid backend names are `apple`, `gtk4`, `hydrolysis`, and `winui`. On Android,
Hydrolysis is the sole backend: Android's legacy View widgets are not used, and
Hydrolysis draws every component itself.

The GTK4 (`waterui-gtk`), WinUI (`waterui-winui`), and TUI (`waterui-tui`)
backends are experimental. They live in separate repositories
(`water-rs/gtk-backend`, `water-rs/winui-backend`, `water-rs/tui-backend`),
carry no stability guarantee, and never block a mainline release. Selecting one
asks for confirmation (`-y` skips the prompt); declare
`[platforms.linux] backend = "gtk4"` in `Water.toml` to use GTK4 without
passing `--backend gtk4` every time.

## Choose a backend in Water.toml

Declare per-platform backends with `[platforms.<platform>]`:

```toml
[platforms.linux]
backend = "hydrolysis"

[platforms.macos]
backend = "apple"
```

Valid platform keys are `ios`, `ios-simulator`, `macos`, `android`, `linux`,
`windows`, and `web`. `water create` leaves these tables out so new projects
use the defaults above until you pin one.

`water build`, `water run`, `water package`, and previews resolve the backend
in order:

1. If `Water.toml` declares a backend for the platform, that declaration wins.
2. An explicit `--backend` flag may repeat the declaration, but contradicting it
   fails before compilation begins.
3. With no declaration, `--backend` is used.
4. With neither, the platform default applies.

An unknown platform name, unknown backend name, or unsupported pair (such as
`apple` on Linux) fails immediately and lists the valid options.

## Android: three painters

On Android, Hydrolysis supports three painters:

| Painter | How it draws | Effective minimum SDK |
| --- | --- | --- |
| `gpu` (default) | Cherenkov GPU into a `SurfaceView` (`HydrolysisGpuBand`) | API 33 (painter floor 26, raised to framework floor 33) |
| `cpu` | Cherenkov CPU RGBA8 frames through `ANativeWindow` (`HydrolysisCpuBand`) | API 33 (painter floor 26, raised to framework floor 33) |
| `hwui` | Android `RenderNode` display lists through the host view hierarchy | API 34 (`Canvas.drawMesh`) |

Within-window `Material` backgrounds (`Regular`, `Thick`, `UltraThick`) render
on the `hwui` painter through quarter-resolution `RenderNode` backdrop
captures; custom WGSL `ChromeMaterial` backdrops — what `hydrolysis-glass` uses
— have no HWUI pipeline and fail as a contract violation, so glass materials
need the `gpu` or `cpu` painter.

Set the project default in `Water.toml`:

```toml
[hydrolysis]
painter = "hwui"
```

Leaving `painter` unset selects `gpu`. `water run` and `water package` also
accept `--painter gpu`, `--painter cpu`, or `--painter hwui` to override the
manifest for one Android command (passing `--painter` for any other platform is
an error). Selecting a painter that the pinned Android host does not provide
fails at scaffold time rather than substituting another painter.

## GPU API policy and Cherenkov rendering

GPU rendering compiles in one native graphics API per platform to keep binary
sizes tight:

| Platform | Graphics API |
| --- | --- |
| Linux and Android (`gpu` painter) | Vulkan only (`hwui` uses Android display lists; `cpu` rasterizes on CPU) |
| Windows | DX12 only |
| macOS and iOS | Metal |
| Browsers | WebGPU (OpenGL remains only as a compatibility path for browsers without WebGPU and will be removed once WebGPU is ubiquitous) |

No alternate GPU API is compiled in or fallen back to on any platform.

For desktop and offscreen Hydrolysis builds, `[hydrolysis] render` controls
which Cherenkov engines are compiled (matching the `gpu` and `cpu` Cargo
features):

```toml
[hydrolysis]
render = "both"   # "gpu", "cpu", or "both"
```

- `gpu`: compiles `cherenkov-gpu` only. A machine without a usable native GPU
  adapter fails at startup with an unsupported-device error.
- `cpu`: compiles `cherenkov-cpu` only, with no `wgpu` dependency; desktop
  windows present frames through `softbuffer`.
- `both`: compiles both engines; renders on the GPU when a usable hardware
  adapter is present, and renders on the CPU otherwise.

When `render` is omitted, Linux, Windows, and offscreen previews default to
`both` (so headless runners and machines without hardware Vulkan or DX12 still
render), while Apple targets default to `gpu`.

## Hydrolysis style packages

Hydrolysis itself is theme-independent: `hydrolysis-style` defines the public
widget and theme traits, and style packages implement them in separate
repositories. Two first-party themes ship today:

| Theme | Package | Look |
| --- | --- | --- |
| `material3` (default) | `hydrolysis-m3` | Material Design 3 widgets and tokens, bundling Roboto's variable font offline |
| `glass` | `hydrolysis-glass` | Translucent glass surfaces that refract, blur, and tint the captured backdrop through Cherenkov backdrop materials |

Choose a theme for your project in `Water.toml`:

```toml
[hydrolysis]
theme = "glass"
```

Override it for a single run or preview with `--theme`:

```bash
water run --backend hydrolysis --theme glass
water preview my_view --backend hydrolysis --theme material3
```

Passing `--theme` with a backend other than `hydrolysis` is an error.

Your view code does not reference a style package directly. Views read semantic
theme tokens (`Foreground`, `Background`, `Surface`, `Accent`, `Border`,
`Error`) so the same tree picks up the active backend's appearance without
hardcoded colors. See [Colors, themes, and styles](../03-ui/11-styling.md).

## Platform-only capabilities and escape hatches

Some capabilities depend on an OS asset or service that only one platform
provides. SF Symbols is the canonical example: Apple ships the icon catalog in
the OS, while Android has none. WaterUI exposes `SfSymbol` only under Apple
targets (it does not exist at compile time on non-Apple targets) instead of
bundling a lookalike and pretending it is a system icon. For icons that must
render identically everywhere, use an icon-set crate (`waterui-icons-lucide`,
`waterui-icons-material-icon`, or `waterui-icons-fontawesome7`); see
[Icons and SVG](../03-ui/12-icons.md).

A few other capabilities carry explicit platform boundaries at compile time.
When a plugin must embed a genuinely platform-coupled native view (such as
`PKPaymentButton` or an ad SDK banner), `waterui-apple` provides `AppleView`
(`AppleContent`) and `hydrolysis` provides `AndroidView` (`AndroidContent`,
Android only). TypeScript views (`ts` feature) run on JavaScriptCore on macOS,
iOS, tvOS, and visionOS, and on QuickJS-NG on Android, Linux, and Windows;
watchOS is unsupported and fails at compile time.

By contrast, a missing standard WaterUI control (or one missing part of its
semantics) is never "unsupported": every backend implements the complete
`NativeBackend` contract, and gaps are backend bugs to fix.

## Your code stays the same

Platform realization belongs in the backend, not in `#[cfg]` branches scattered
across your views (save for intentional shell adaptations like desktop menu
bars vs. mobile sheets). The same `app` entry point serves every platform:

```rust
use waterui::app::{App, Windows};
use waterui::prelude::*;

fn root() -> impl View {
    vstack((
        text("Hello"),
        text("你好 / こんにちは / 안녕하세요"),
    ))
}

pub fn app(env: Environment) -> App<impl Windows> {
    App::new(env).window(Window::new("Hello", root))
}
```

Switching `[platforms.linux]` between `gtk4` and `hydrolysis`, or switching
`[hydrolysis] theme` between `material3` and `glass`, changes how this tree
renders without touching your Rust code.

## Next steps

- Inspect the full manifest reference in
  [Project structure and Water.toml](04-project-structure.md).
- Capture a view on any backend with [Previews](../07-tools/01-preview.md).
- Read how Apple and Hydrolysis work internally in
  [Backend architecture](../08-internals/04-backends.md) and
  [How WaterUI renders](../08-internals/01-rendering.md).
- Build release artifacts in
  [Packaging and distribution](../07-tools/07-packaging.md).
