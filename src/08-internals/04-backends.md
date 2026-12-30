# Backend architecture

> **In this chapter, you will:**
>
> - See how `NativeBackend` enforces complete, statically dispatched component coverage with no default fallbacks
> - Understand how the Apple backend maps views to `NSView` and `UIView` through `objc2` and `cocoa-ui`
> - Learn how Hydrolysis combines native platform hosts, Cherenkov (GPU and CPU), Android HWUI, and `hydrolysis-style` packages
> - Know what `waterui-backend-core` shares, how browser engines plug in, and where the experimental GTK4, WinUI 3, and TUI backends live

A backend turns the same Rust view tree into pixels and input on one platform. WaterUI ships two mainline backends with opposite designs: the Apple backend wraps AppKit and UIKit directly, while Hydrolysis draws controls itself. Your application code stays identical across both:

```rust
use waterui::prelude::*;

fn greeting() -> impl View {
    text!("Hello, 你好, こんにちは, 안녕하세요")
}
```

You do not need this chapter to build applications. Read it when you are contributing to a backend, wrapping a platform-specific view, or tracking down platform behavior.

## One semantic, one `NativeBackend` contract

A component's semantics and API are defined once in Rust, and each backend realizes that semantic with its platform's look. The Apple backend (`waterui-apple`) drives AppKit and UIKit directly, using the platform control where it covers the full semantic and composing AppKit or UIKit views in Rust otherwise. Hydrolysis (`hydrolysis`) draws the component through a style package implementing `hydrolysis-style`.

Style is an attribute, not a separate component, so backends do not grow parallel types like a separate checkbox next to a switch. Visual presentation comes from the backend's platform default, theme tokens in the environment, or a `.style(...)` modifier. See [Styling](../03-ui/11-styling.md).

Self-drawn rendering is a deliberate backend choice, never a runtime fallback. A native bridge that fails is an error to fix, never a trigger to switch renderers silently.

"Native" means platform-coupled: the realization projects WaterUI semantics directly into the platform's canonical object model, lifecycle, accessibility, input, graphics, or media pipeline. A portable self-contained engine (such as ExoPlayer/Media3, FFmpeg, GStreamer, or a bundled map engine) is not native even when preinstalled.

Every backend, experimental ones included, implements every WaterUI component through a single trait in `waterui-backend-core`: `NativeBackend`.

```rust,ignore
// waterui-backend-core, backends/core/src/native_backend.rs
pub trait NativeBackend: Sized {
    type Output: 'static;
    type Ctx: 'static;
    type Family: NativeBackendFamily<Output = Self::Output, Ctx = Self::Ctx>;
    #[cfg(waterui_feature = "webview")]
    type WebViewController: crate::webview::WebViewController;
    #[cfg(waterui_feature = "capture")]
    type Offscreen: ViewRenderer;

    // One required method per WaterUI component and metadata key (no defaults).
    fn text(&mut self, native: TextConfig, env: &Environment, cx: Self::Ctx) -> Self::Output;
    fn button<C: ChildView<Self>>(&mut self, native: ButtonConfig<C>, env: &Environment, cx: Self::Ctx) -> Self::Output;
    // ...

    // Backend-provided components outside the cross-platform set (AppleView, AndroidView, SfSymbol).
    fn provided<T: NativeView + 'static>(&mut self, native: T, env: &Environment, cx: Self::Ctx) -> Self::Output;
    fn provided_dyn(&mut self, native: ErasedPayload<'_>, env: &Environment, cx: Self::Ctx) -> Self::Output;
    fn provided_metadata<K: MetadataKey, C: ChildView<Self>>(&mut self, metadata: Metadata<K, C>, env: &Environment, cx: Self::Ctx) -> Self::Output;
    fn provided_metadata_dyn(&mut self, metadata: ErasedPayload<'_>, env: &Environment, cx: Self::Ctx) -> Self::Output;
}
```

None of the component or metadata methods have default implementations. A backend that misses a component fails to compile rather than shipping a silent stub. Feature-gated components are guarded by `waterui_feature` cfgs derived from `waterui-core`'s `DEP_WATERUI_FEATURES`, so disabling a feature removes both the trait method and the backend code behind it.

Backends realize a tree through `Realize::child(backend, view, env, cx)`. On statically dispatched paths, `Realize` matches each concrete payload type by `TypeId` (which folds to a constant after monomorphization) and calls the corresponding `NativeBackend` method directly. Only an explicit `AnyView` enters the erased `DynBackend` path.

## The Apple backend

`waterui-apple` (`backends/apple`) projects WaterUI semantics directly into AppKit on macOS and UIKit on iOS through [`objc2`](https://crates.io/crates/objc2). One `NSView` or `UIView` is created per realized view in Rust, with no C header or FFI bridge between the view tree and the platform widgets.

```text
Your Rust app (waterui views)
        |
waterui-apple          AppleBackend (NativeBackend), component ports,
        |              layout bridging, windows/scenes, preview, capture
cocoa-ui               safe Rust API over AppKit / UIKit (objc2)
        |
AppKit / UIKit
```

`AppleBackend` implements `NativeBackend` directly in `backends/apple/src/backend.rs`, routing each component method to its module under `src/components/`. There is no startup handler table; unused component ports never enter the final binary.

`cocoa-ui` (`backends/apple/cocoa-ui`) is a standalone crate with no WaterUI dependency. It wraps AppKit and UIKit in a safe Rust API covering application delegates, windows and scenes, host views whose layout and hit testing call Rust closures, and system notifications. Its public API contains no `unsafe` functions and no `msg_send!`: main-thread types require a `MainThreadMarker`, platform objects are held via `Retained`, and panics inside callbacks invoked by Objective-C are logged and abort rather than unwinding across the runtime boundary.

The application entry stays in Rust. The `waterui_apple::export_app!` macro, invoked in the companion crate the `water` CLI generates, exports `waterui_apple_main`, which enters `waterui_apple::entry::run` and never returns. Process startup, environment setup, native services, declared windows, and the run loop all run from Rust; the generated Xcode target's `main.swift` is a single call into `waterui_apple_main`.

The thin Swift package (`backends/apple/Sources/WaterUI/Embedding.swift`, published by the repository-root `Package.swift` as the `WaterUI` library) exists only for embedding WaterUI inside an existing SwiftUI, UIKit, or AppKit app. It binds the exported runtime, mount, and scene entry points with `@_extern(c)` and exposes `WaterUIRuntime`, `WaterUIHost`, and `WaterUIHostController`.

For third-party or vendor Apple controls that do not belong in the cross-platform API (such as Apple Pay's `PKPaymentButton` in `waterui-payment-button`), `waterui-apple` exposes `AppleContent` and `AppleView`. An `AppleView` travels through `NativeBackend::provided` without boxing, answers `ProvidedSemantics` on semantic test runtimes without creating an `NSView`/`UIView`, and reports a contract violation on any non-Apple presentation backend. `waterui-apple` also re-exports `SfSymbol` on Apple targets.

Apple support is ARM64-only: `aarch64-apple-darwin`, `aarch64-apple-ios`, and `aarch64-apple-ios-sim`. Intel Apple targets are retired.

Layout and gestures behave identically across backends (see [The layout engine](03-layout-engine.md)). Typesetting (shaping, line breaking, and line metrics) belongs to each platform's text leaf.

## Hydrolysis

Hydrolysis (`backends/hydrolysis`) is WaterUI's self-drawn backend and its Android backend. `HydroBackend` implements `NativeBackend` to build a retained `RenderNode` tree whose per-node `Mount` layers commit to a painter selected at build time via Cargo features:

| Painter | Feature | Target | Notes |
|---------|---------|--------|-------|
| Cherenkov GPU (`cherenkov-gpu`) | `gpu` (default) | All targets | 2D GPU engine on `wgpu`, targeting 120fps (8.33 ms budget) with precompiled shaders |
| Cherenkov CPU (`cherenkov-cpu`) | `cpu` | All targets | Multi-core SIMD rasterizer supporting full-frame and 16-row banded targets; presents desktop windows via `softbuffer` and links no `wgpu` in `cpu`-only builds |
| Android HWUI | `hwui` | Android only | Records the layer tree into Android `RenderNode` display lists replayed by the Kotlin host, with text shaped by Android's `StaticLayout`; within-window `Material` lowers to quarter-resolution `RenderNode` backdrop captures, while custom WGSL `ChromeMaterial` backdrop shaders report a contract violation |

Painters compose cleanly:

- Enabling both `gpu` and `cpu` lets desktop hosts and the offscreen runtime render on the GPU when adapter selection finds a usable hardware adapter, and render on `cherenkov-cpu` otherwise.
- On Android, enabling `hwui` with `gpu` keeps HWUI as the UI painter while retaining GPU crates for hosted `GpuView` content. A pure HWUI build (`--no-default-features --features hwui`) drops `wgpu` and Cherenkov from the dependency graph.

GPU rendering is Vulkan-only on Linux and Android, DirectX 12-only on Windows, and Metal on Apple platforms. Web targets use WebGPU with a WebGL2 compatibility path for browsers without WebGPU. On native targets, a GPU-only build fails fast with an unsupported-device error when the platform's GPU API is unavailable instead of falling back to OpenGL; build with `cpu` as well when software rendering is desired. Runtime render paths never read GPU textures back to CPU memory.

### Native platform hosts

Hydrolysis owns its platform hosts directly and does not depend on `winit`:

| Platform | Host implementation (`backends/hydrolysis/src/runner/`) |
|----------|---------------------------------------------------------|
| Windows | Native Win32 windows and message loop, DirectComposition presentation, compositor-clock pacing, IME, and `accesskit_windows` (`windows`) |
| Linux | Native Wayland (`wayland-client`, `smithay-client-toolkit`) and X11 (`x11rb`) desktop protocol clients selected from `WAYLAND_DISPLAY` / `DISPLAY`, XDG portal appearance, and `accesskit_unix` (`linux`) |
| macOS and iOS | `cocoa-ui` AppKit/UIKit views driven from display links, Metal surfaces, and `accesskit_macos` / `accesskit_ios` (`apple`) |
| Android | JNI session bridge and Kotlin Gradle host in `backends/hydrolysis/android` (`android`), with `AndroidContent` / `AndroidView` for embedding native `android.view.View` controls |
| Web | Browser canvas, DOM accessibility mirror, and `requestAnimationFrame` runner via `wasm-bindgen` and `web-sys` (`web_runner`) |
| Headless and tests | Pump-driven `HeadlessRuntime` and `SemanticRuntime` (`headless`, `semantic`) used by `waterui-testing` and `water preview` |

Reactive updates request frames through `FrameSignals`, shared with the host's frame pump. Idle windows schedule no timers or polling; changes arriving outside a frame wake the host once.

On Android, Hydrolysis exposes `AndroidContent` and `AndroidView` (mirroring `AppleContent` and `AppleView` on Apple) so plugins such as `waterui-payment-button` can host real `android.view.View` controls inside a Hydrolysis tree. On Apple targets, Hydrolysis re-exports `SfSymbol`.

### Style packages (`hydrolysis-style`)

Hydrolysis is theme-independent. Its widget and theme contract lives in a separate crate, `hydrolysis-style` (`backends/hydrolysis-style`), so style packages implement `Style` and `WidgetTheme` without pulling in the renderer, Cherenkov painters, or platform hosts:

```rust,ignore
// hydrolysis-style, backends/hydrolysis-style/src/lib.rs
pub trait Style: theme::WidgetTheme + 'static {
    fn install_tokens(&self, env: &mut Environment);
}
```

A style package records widgets through `hydrolysis_style::draw` (re-exported from `cherenkov-record`) using render-target-neutral `Recorder`, `Paint`, shapes, and backdrop materials. Applications can install or switch a Hydrolysis style from Rust inside `app(mut env)` with `env.install(RuntimeStyle::new(style))`.

A look also declares how a control's drag maps to its value. `SliderLook::new` takes `drag: impl Into<SliderDrag>`, a mapping per pointer kind (`hydrolysis_style::theme::SliderDrag` has `touch`, `mouse`, and `pen` fields) — `SliderDrag::uniform(mapping)` or a bare `DragMapping` applies one mapping to all three. `DragMapping::Absolute` sets the value from the pointer's position along the track, `DragMapping::Relative { knob_only }` tracks the pointer's movement from the press point, and `DragMapping::SeekOnTrack` seeks absolutely when the press lands outside the knob's visual frame (`Knob::frame`) but drags relatively from inside it. `SliderLook::get_drag()` returns the `SliderDrag` a look was built with.

Two first-party style packages live in their own repositories. `hydrolysis-m3` (`water-rs/hydrolysis-m3`) implements Material 3 widget styling and bundles the variable Roboto font as a crate-local asset so apps render offline with real weight instances. `hydrolysis-glass` (`water-rs/hydrolysis-glass`) draws translucent glass surfaces that refract, blur, and tint captured backdrops with rim highlights and shape-merging interaction, recorded as Cherenkov backdrop materials grouped through `.material_group()`.

Hydrolysis's own tests mount the minimal in-tree `hydrolysis::testing::TestStyle` so renderer tests stay independent of external style packages.

### Web views and browser engines

`WebView` uses compile-time engine selection on Hydrolysis through mutually exclusive features:

- `webview-system`: `WKWebView` on macOS, `android.webkit.WebView` on Android, and `<iframe>` on the web.
- `webview-cef`: shared Chromium Embedded Framework engine from `waterui-browser-cef` (`water-rs/browsers`) on macOS, Linux, and Windows.
- `webview-wpe`: bundled WPE WebKit engine from `waterui-browser-wpe` (`water-rs/browsers`) on Linux.

`waterui-apple` bridges `WKWebView` by default (`webview` feature) and also supports `webview-cef` on macOS.

### Capability gates and unsupported components

Hydrolysis never draws a mock or placeholder for a component it cannot realize. Generated host launchers evaluate `const _: () = hydrolysis::assert_host_capabilities();` at compile time so enabling `waterui/map` without `hydrolysis/map-gpu`, or `waterui/webview` without a supported web engine feature, fails the build immediately. If an unrealized leaf (such as a `GpuView` on a `cpu`-only build, or a `Map` without `map-gpu` in a library test) still reaches the renderer, Hydrolysis reports a contract violation (`contract_violation!`) naming the missing capability and how to enable it: debug builds panic, and release builds log the error and measure the node as zero.

## Shared contracts: `waterui-backend-core`

`waterui-backend-core` (`backends/core`) holds the infrastructure shared across backends:

| Module | What it provides |
|--------|------------------|
| `native_backend` | `NativeBackend`, `Realize`, `catalog` (the component catalog), and `report_unprovided` |
| `child` | `Child<F>`, `ChildView<B>`, `IntoChild<F>`, and `NativeBackendFamily` for typed child slots |
| `hooked` | `Hooked<B, H, E>`, the static backend decorator that implements `.hooks(...)` scopes |
| `dynamic` | `DynamicNode`, the receiver protocol for `Dynamic` views |
| `frame_signals` | `FrameSignals`, the cloneable handle reactive closures use to request redraws, patches, or structural rebuilds |
| `gesture` (`gestures` feature) | Platform-agnostic gesture state machines so thresholds, timing, and competition match everywhere |
| `input` | Shared pointer, touch, and key event types (`TouchPhase`, etc.) |
| `scroll` | Scroll offset, viewport math, and controller handles |
| `overlay` (`overlay` feature) | Window-space placement of anchored overlays |
| `app`, `window`, `task` (`runtime` feature) | Application and window lifecycle contracts (`App`, `Window`, `LastWindowPolicy`) and `task::init_main_thread_runtime` |
| `offscreen` (`offscreen-session` feature) | `OffscreenSession` contract driven by `waterui-testing` and `water preview` |
| `time` | Monotonic clock valid across native and `wasm32` targets |
| `log` (`log` feature) | Shared `WATERUI_LOG` / `RUST_LOG` subscriber filter |
| `sf_symbol` (`target_vendor = "apple"`) | `SfSymbol`, compile-time absent on non-Apple targets |

### The main-loop executor rule

Whoever owns the main loop supplies the `LocalExecutor`. Every host binds an executor to its own event loop (Apple's main queue, Android's `Looper` via `eventfd`, Win32's message loop, Linux's Wayland/X11 poll loop, GTK's `glib::idle_add_local_once`, or the headless runner's pump) and passes it to `try_init_local_executor`.

Never pass `native_executor::NativeExecutor` as the local executor on a non-Apple host. Its main-thread polyfill asserts that `spawn_main_local` runs on the thread that called `start_main_executor`, which blocks and never returns; calling it from a host that owns its loop leaves the UI thread unregistered and panics on the first `spawn_local`. Call `task::init_main_thread_runtime` at host startup to install the global executor (`NativeExecutor` by default, or Tokio under the `tokio` feature) and hold the returned `MainThreadContextGuard` on the main thread.

## Support tiers and experimental backends

| Tier | Platforms / Backends | Policy |
|------|----------------------|--------|
| 1 | macOS, iOS, Android (Apple and Hydrolysis) | Tested on real devices; required checks gate every release |
| 2 | Windows, Linux (Hydrolysis) | Built and tested in CI; failures fixed promptly. Windows links statically in dev builds |
| 3 | GTK4, WinUI 3, TUI | Experimental, maintained in separate repositories; failures never block framework releases |

The three tier-3 backends live in their own `water-rs` repositories and implement `NativeBackend` just like the mainline backends:

| Crate | Repository | Implementation |
|-------|------------|----------------|
| `waterui-gtk` | `water-rs/gtk-backend` | Native GTK4 widgets on Linux, layout via `waterui-layout`, and `GpuView` rendered through `GtkGLArea` with an adopted `wgpu` GL context |
| `waterui-winui` | `water-rs/winui-backend` | Native WinUI 3 controls on Windows via the Windows App SDK (WinRT bindings generated in `build.rs` with `windows-bindgen`) |
| `waterui-tui` | `water-rs/tui-backend` | Terminal cell grid rendered with `ratatui` and `crossterm`, quantizing logical points to cells (1pt = 1 column, 8pt = 1 row). Supports Kitty, Sixel, and iTerm2 graphics protocols with half-block fallbacks for GPU surfaces and gradients, plus a `preview` feature (`TuiOffscreenRenderer` on `cherenkov-cpu`) for `water preview --all --backend tui` |

ESP32 is not currently supported. For the full platform support matrix, see [Platforms](../01-getting-started/05-platforms.md).

## Where to go next

- [How WaterUI renders](01-rendering.md) traces static dispatch, Cherenkov, Filtrate, and offscreen capture.
- [The layout engine](03-layout-engine.md) details the frozen layout contract every backend implements.
- [Library authoring](05-library-authoring.md) covers building portable components, plugins, and self-drawn crates.
