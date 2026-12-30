# Troubleshooting

> **In this chapter, you will:**
>
> - Check your environment first with `water doctor` and resolve toolchain, SDK, and GPU adapter errors
> - Fix split re-exported dependencies and missing Cargo features
> - Recognize silent bugs that compile cleanly and catch them early with `waterui-lints`
> - Read WaterUI's fast-fail contract violations, compile errors, and device logs

Most setup failures come from the host environment, and the `water` CLI checks that environment for you. Start with `water doctor`, then jump to the symptom you hit.

## Doctor first

```bash
water doctor          # inspect the environment
water doctor --fix    # install fixable tools and targets
water doctor --json   # machine-readable report, one record per item
water clean           # remove this project's generated backends and build cache
```

`water doctor` groups checks by category: Rust toolchain, host tools (Git and a C toolchain), Apple, Hydrolysis (desktop and web), WinUI, GTK4, Android, and build helpers (`stow`, `cargo-nextest`). Missing items are marked `[fixable]` when `--fix` can install them and `[manual]` when they need manual setup. Inside a project directory, `doctor` checks every backend and platform; outside a project, it checks only the backends your host builds for and treats the rest as optional.

`--fix` runs up to three passes and attempts every fixable item even if one fails. On Windows, installs that modify the system outside `~/.water` (Visual Studio Build Tools, the LLVM MSI) ask for confirmation; pass `--yes` on unattended runs.

If `water doctor` is green and the app still misbehaves, jump to [Fast-fail messages](#fast-fail-messages) or [Silent bugs that compile](#silent-bugs-that-compile). For platform setup, see [Platforms](../01-getting-started/05-platforms.md) and [the CLI chapter](../01-getting-started/01-cli.md).

## Rust toolchain and dependencies

### Rust version too old

**Symptom**: compile errors about unsupported syntax or unstable features.

WaterUI uses Rust edition 2024 with a minimum Rust version (`rust-version`) of **1.100**. `water doctor` enforces the highest `rust-version` across the CLI, your project, and the selected framework revision.

```bash
rustc --version
rustup update stable
```

If your repository pins a toolchain in `rust-toolchain.toml`, `doctor` checks that pinned toolchain and `--fix` installs targets into it. Raise the pin in `rust-toolchain.toml` if it sits below the floor.

### Missing target triple or retired Intel Apple target

**Symptom**: `error[E0463]: can't find crate for 'std'` during cross-compilation.

`water doctor --fix` installs required targets automatically, or you can add them directly:

```bash
rustup target add aarch64-apple-ios          # iOS device
rustup target add aarch64-apple-ios-sim      # iOS simulator
rustup target add aarch64-linux-android      # Android device
rustup target add x86_64-linux-android       # Android emulator on x86_64 host
```

Apple support is ARM64-only (`aarch64-apple-darwin`, `aarch64-apple-ios`, `aarch64-apple-ios-sim`). Intel macOS and Intel iOS simulator targets are retired, and the CLI rejects requests such as `water build --platform macos --arch x86-64` with an explicit unsupported-target error.

### Split re-exported dependencies (`reexported-dependencies`)

**Symptom**: `water build` or `water run` fails before invoking `rustc` with `the project splits crates the framework re-exports in its public API`, or plain `cargo check` floods the terminal with mismatched-type errors between two copies of `nami`, `wgpu`, `color`, `jiff`, `url`, `suiteki`, or `anyhow`.

The `waterui` facade re-exports several foundational crates in its public API and records the mapping under `[package.metadata.waterui].reexported-dependencies`. If your `Cargo.toml` also depends on one of those crates directly at a different semver-incompatible version, Cargo links two copies into the graph and types from your copy stop unifying with WaterUI's types.

**Fix**: remove the direct dependency from `Cargo.toml` and import from the facade path named in the CLI error (for example, `waterui::reactive` instead of `nami`, `waterui::log` instead of `tracing`, `waterui::Error` instead of `anyhow`, `waterui::Str` instead of `suiteki`, `waterui::graphics::gpu::wgpu` instead of `wgpu`, `waterui::graphics::Color` instead of `color`, `waterui::media::Url` instead of `url`). If you must keep a direct dependency (for example, for a crate feature the facade does not enable), pin it to the exact version the framework carries.

### Framework channel lock mismatch or stale build cache

**Symptom**: the CLI reports a framework-revision or lock mismatch, or Cargo fails with stale artifact errors.

Never edit `Water.lock` or `[framework]` entries by hand. Use `water channel` to inspect or update the selection (`water channel dev|nightly|stable`, or `water channel dev --rev <sha>`).

`water` compiles managed backend artifacts under `~/.water/build_cache` rather than your project's `target/`. Run `water clean` to wipe this project's managed cache, or `water gc build-cache --shared-target` to drop the shared Cargo target directory across all projects.

## Missing features

WaterUI is feature-granular, so a disabled feature appears as an unresolved module or type at compile time.

### `cannot find ... in crate waterui`

If you set `default-features = false` (for example, to build a lean app without `gpu`), list every feature your app uses. The facade defaults are `avatar`, `cpu-time`, `link`, `list`, `table`, `navigation`, `menu`, `calendar`, `color-picker`, `date-picker`, `file-picker`, `multi-date-picker`, `picker`, `secure-field`, `slider`, `stepper`, `text-field`, `toggle`, `validation`, `canvas`, `gpu`, `assets`, `dialog`, `snackbar`, `highlight`, `locale-datetime`, `locale-list`, and `locale-relative-time`.

```toml
waterui = { version = "0.6", default-features = false, features = ["gpu", "assets", "list"] }
```

Heavy or platform-specific capabilities are opt-in and off by default:

| Feature(s) | What they enable |
|------------|------------------|
| `webview` | `waterui::webview`. The backing engine follows what your app links (`waterui-browser-cef`, `waterui-browser-wpe`, or the platform's system web view); see [WebView](../04-rich/03-webview.md). |
| `map`, `map-gpu` | `waterui::map`. Apple bridges MapKit; Hydrolysis requires `map-gpu` for the vector map renderer. |
| `image`, `camera`, `video`, `video-gpu`, `remote` | Media and image decoders. `asset!("logo.png")` requires both `assets` and `image` for `ImageAsset`; remote URL fetching (`Url::fetch`, remote `Photo`) requires `remote`. |
| `chart`, `barcode`, `particle`, `transition`, `flow-markdown`, `math`, `markdown-math`, `capture`, `cpu`, `haptics`, `hotkey`, `inspector`, `widgets`, `ts`, `ts-ota`, `tokio` | Opt-in component, graphics, and runtime crates; enable only what your crate uses. |

If a crate with `default-features = false` compiles inside a workspace but fails standalone, sibling workspace members were unifying features into it; declare the required features explicitly in that crate's `Cargo.toml`.

## Platform SDKs and GPU adapters

### iOS: Xcode, simulators, and signing

If `xcode-select -p` points at CommandLineTools instead of Xcode:

```bash
sudo xcode-select -s /Applications/Xcode.app/Contents/Developer
sudo xcodebuild -license accept
```

Check visible simulators and boot one with:

```bash
water devices
water run --platform ios
```

Simulator builds need no signing. Physical iOS device builds need an Apple Developer team, certificate, and provisioning profile configured in Xcode (or `--unsigned` in CI followed by `codesign`).

### Android: SDK, NDK, and emulators

The CLI checks `ANDROID_SDK_ROOT`, then `ANDROID_HOME`, then the standard OS default (`~/Library/Android/sdk` on macOS, `~/Android/Sdk` on Linux, `%LOCALAPPDATA%\Android\Sdk` on Windows). The CLI builds against a pinned NDK version; run `water doctor --fix` to install it if cross-compilation fails looking for `aarch64-linux-android*-clang`.

```bash
water devices --platform android
water run --platform android --device Pixel_9   # boots a stopped AVD automatically
```

### Linux: backend choice and system packages

Linux builds use `hydrolysis`, the mainline self-drawn backend, by default. The experimental GTK4 backend (Tier 3) is opt-in — pass `--backend gtk4` or declare it in `Water.toml` (experimental backends prompt for confirmation; `-y` accepts):

```bash
water run --platform linux --backend gtk4 -y
```

The `gtk4` backend needs GTK4 4.14 and Pango 1.50 or newer. `water doctor` reports older system versions, and `--fix` cannot upgrade them: use a newer distribution or build with Hydrolysis.

Run `water doctor --fix` to install required distribution development packages (`pkg-config`, Wayland, XCB, fontconfig, ALSA, GBM, and GTK4 headers when using `gtk4`).

### GPU adapter errors (Vulkan, DX12, Metal)

**Symptom**: Hydrolysis fails at startup with `this host has no GPU Hydrolysis can use` or `no surface-compatible adapter was found`.

GPU rendering is single-API per native OS to keep binaries small: Vulkan on Linux and Android, DirectX 12 on Windows, Metal on macOS and iOS, and WebGPU (with a WebGL2 compatibility path) on the web. There is no silent fallback to OpenGL on native targets; a GPU-only build fails fast on hardware without that API.

- On Linux, install the Vulkan loader and Mesa drivers (which include `lavapipe`, a software Vulkan driver) and verify with `vulkaninfo --summary`:

```bash
sudo apt install libvulkan1 mesa-vulkan-drivers vulkan-tools         # Ubuntu / Debian
sudo dnf install vulkan-loader mesa-vulkan-drivers vulkan-tools       # Fedora
sudo pacman -S vulkan-icd-loader vulkan-swrast vulkan-tools           # Arch Linux
```

- On virtual machines, enable 3D acceleration, or build Hydrolysis with the `cpu` feature (`cherenkov-cpu`) alongside `gpu` so hosts without a hardware GPU fall back cleanly to the CPU rasterizer.
- To test fallback-adapter behavior on a machine that does have a hardware GPU, set `WATER_HYDROLYSIS_FORCE_FALLBACK_ADAPTER=1`.

### Linking errors and outdated CLI

For `undefined reference` or `unresolved external symbol`, check `water doctor`, verify `rustup target list --installed`, and run `water clean` before rebuilding.

If `water` on `PATH` is behind the framework's `minimum-cli-version`, run `water update` (or `water update --check` to inspect the latest release first).

## Fast-fail messages

WaterUI treats broken invariants as *contract violations*: **debug builds panic** with a message naming the cause, while **release builds log an error** through `tracing` and continue with a documented safe fallback so shipped apps do not crash casually. Always inspect `--logs debug` (or error-level logs) before treating a release build as healthy.

### Theme tokens: `... is not installed in the environment`

A theme color or color scheme was resolved against a bare `Environment::new()` that no backend or theme populated (usually in a hand-built test harness). Run through `waterui-testing` or `water preview`, or install a `Theme` into the environment. To check for a scheme without triggering a violation, call `waterui::theme::installed_color_scheme(env)`. Font tokens and graphics color keys (`BackgroundColor`) panic in release builds as well when missing.

### `Label` builder panics

Decoration builders (`Label::icon`, `leading`, `trailing`, `spacing`, `font`) only apply to semantic text labels. Calling them on a custom `Label::new(semantic_text, content)` panics in every build rather than silently ignoring the call; compose icons inside the custom content builder instead.

### Hydrolysis: missing capability or GPU device

Generated host launchers catch missing `map-gpu` or webview engine features at compile time via `hydrolysis::assert_host_capabilities()`. If an unrealized view reaches Hydrolysis directly (for example in a library test or CPU-only build), it reports a contract violation:

| Message | Cause | Fix |
|---------|-------|-----|
| `Map is unsupported on this Hydrolysis build` | `waterui/map` is enabled without `map-gpu`. | Enable `waterui/map-gpu` (or link `waterui-map-gpu`), see [Maps](../04-rich/02-maps.md). |
| `WebView is unsupported on this Hydrolysis build` | No web engine feature is enabled for this target. | Link `waterui-browser-cef` or `waterui-browser-wpe`, or target a platform with `webview-system`, see [WebView](../04-rich/03-webview.md). |
| `hydrolysis: ... needs a GPU device` | A GPU-only view (`GpuView`, `ExternalFrameView`) reached a `cpu`-only Hydrolysis build. | Enable `gpu` or avoid GPU-device views on CPU-only targets. |

Apple's `SfSymbol` is compile-time absent on non-Apple targets; use a portable icon crate (`waterui-icons-lucide`, `waterui-icons-material-icon`, `waterui-icons-fontawesome7`) for cross-platform icons.

### Extraction and executor panics

| Panic | Cause and fix |
|-------|---------------|
| `Environment state T not found at position N` / `Environment value T not found` | A handler asked for `State<T>`, a `#[state]` type, or `Use<T>` that was never injected. Add `.state(&value)` on the view or an ancestor, or `App::state(&value)` for application-wide handlers (such as menu bar commands). |
| `Local executor not set` | `spawn_local` ran before the backend mounted the view tree (for example inside `app(env)` or a store constructor). Move async startup work into `.task(...)`, `.on_appear(...)`, or a handler. |
| `Image::new` panics | Buffer length must equal `width * height * 4` (RGBA8) with non-zero area. |
| `Id::try_from(0)` fails | `Id` is non-zero; offset zero-based indices by `+ 1`. |

## Silent bugs that compile

The Rust type checker cannot catch semantic UI mistakes that still type-check. Install [`water-rs/lints`](https://github.com/water-rs/lints) (`cargo install cargo-dylint dylint-link`, configure `[workspace.metadata.dylint]`, and run `cargo dylint --all`) to catch most of these automatically at compile time (`signal_get_in_view`, `watch_for_reactive_value`, `watch_over_collection`, `opacity_as_visibility`, `task_handle_dropped`, `discarded_wait_result`, `thread_sleep_in_test`, `spawn_local_in_app`, `positional_state_ambiguity`).

### The UI never updates (`.snapshot()` freeze)

Calling `.snapshot()` in a view-building expression (including inside `when(..)` or `.otherwise(..)` branches) reads the signal once and never subscribes:

```rust,ignore
view.opacity(fade.snapshot())   // frozen at initial value
view.opacity(fade.clone())      // reactive
```

The same bug appears with text: `text(format!("Count: {}", n.snapshot()))` freezes after the first build. Use `text!("Count: {n}")`. (Plain `text(format!(..))` over non-signal Rust values is fine.)

### Input resets or loses focus on every keystroke

A `watch(...)` above the control is rebuilding the subtree on every state update, creating a fresh control instance each time. Replace `watch` with `text!`, pass signals straight to modifiers, or use `VStack::for_each` / `List::for_each` over an `Identifiable` collection (with a stable `#[id]`, never an array index). For derived filtered or sorted lists, wrap the signal in `SignalCollection` rather than `watch`.

### A handler receives the wrong binding

Multiple handler parameters of the same type bind to `.state(...)` calls positionally: the first `.state(&a)` feeds the first parameter of that type. Once you have more than two or three bindings, bundle them into a `#[state] #[derive(Clone)]` struct and inject that single value instead.

### Rounded corners look wrong on non-square boxes

`RoundedRectangle::new(points)` takes logical points and clamps to half the shorter side. Use `CornerRadius::fraction(r)` when corners should scale proportionally with the shorter side (`0.1` is subtle, `0.5` is capsule), `CornerRadii::new(top_leading, top_trailing, bottom_leading, bottom_trailing)` in reading order (not clockwise) for per-corner radii, and `Capsule` when you always want pill-shaped ends:

```rust
use waterui::prelude::*;
use waterui::shape::{CornerRadius, RoundedRectangle};

fn cards() -> impl View {
    vstack((
        text("Fixed 12pt").padding().clip(RoundedRectangle::new(12.0)),
        text("Proportional")
            .padding()
            .clip(RoundedRectangle::new(CornerRadius::fraction(0.1))),
    ))
}
```

### A background task never runs or cancels immediately

The task handle returned by `spawn_local` cancels its future on drop. Call `.detach()` when the task should outlive the current statement:

```rust
use std::time::Duration;
use waterui::prelude::*;
use waterui::task::{sleep, spawn_local};

fn refresh_button() -> impl View {
    let status: Binding<Str> = binding("Idle");

    vstack((
        text!("{status}"),
        button("Refresh")
            .action(|State(status): State<Binding<Str>>| {
                spawn_local(async move {
                    sleep(Duration::from_millis(500)).await;
                    status.set(Str::from("Done"));
                })
                .detach();
            })
            .state(&status),
    ))
}
```

Prefer `.action_async(...)` for async button handlers (single-flight, automatically managed) and `.task(...)` for work tied to a view's lifetime.

### The app quits on window close, or a secondary window fails to reopen

`App::new(env).window(Window::new("Notes", view))` opens a window in `WindowState::Normal` by default, and `LastWindowPolicy::Quit` terminates the app when its last open window closes.

- For tray, resident, or on-demand-window desktop apps, set `.on_last_window_closed(LastWindowPolicy::StayResident)` on `App` (iOS and Android reject apps declaring no open window).
- For a single-instance secondary window (such as Settings), declare it on `App::window` with `.state(&state)` starting at `WindowState::Closed` (`Binding::container(WindowState::Closed)`). Setting `WindowState::Normal` opens it when closed and focuses it when open. Use `Window::show(&manager)` only when every call should spawn a distinct document window.

### Other silent traps

| Trap | Fix |
|------|-----|
| Padding lands on the wrong edges | `EdgeInsets::new(top, leading, bottom, trailing)` follows SwiftUI's order, not CSS. Use `EdgeInsets::symmetric(vertical, horizontal)` when axes match. |
| Row-level `.on_tap` never fires | The topmost interactive view (such as a child `button`) captures the press. Move the handler to the target view or remove the nested interactive control. |
| A test wait passes without asserting | `.wait_for_existence(timeout)` returns `bool`; wrap it in `assert!(...)`. |
| An animation snapshot shows the final state | Tests advance animations via `app.pump_for(duration)`, never `std::thread::sleep`. |
| A snackbar shown from a non-handler callback does nothing | Attach `.snackbar_host()` to an ancestor, capture `SnackbarManager` with `use_env(\|manager: SnackbarManager\| ...)` during view construction, and move it into the callback. |

## Compile errors

| Error | Cause | Fix |
|-------|-------|-----|
| `no function or associated item named 'new' found for struct 'Binding'` | `Binding::new` does not exist. | Use `Binding::i32(v)`, `Binding::bool(v)`, `Binding::container(v)`, or `Binding::default()`. |
| type annotations needed for `Binding<_>` after `binding(v)` | `binding` accepts `impl Into<T>`, leaving `T` unconstrained. | Use a typed constructor, a `let` type annotation, or `binding::<T>(v)`. |
| `` `Button<_, _>` is not a WaterUI view `` (`NoAction: ButtonAction`) | A `Button` has no action attached. | Chain `.action(...)` or `.action_async(...)`. |
| `cannot find function 'when'` / `cannot find macro 's'` | Not in the prelude (or macro path). | `use waterui::widget::condition::when;` / `use waterui::reactive::s;` |
| `E0525` / `E0507` inside `when(..)`, `.or(..)`, or `.otherwise(..)` | Branch closures are `Fn` and run each time the branch activates. | Clone captured bindings inside the closure body. |
| `LongPressGesture::new` argument error | `LongPressGesture::new()` takes no arguments; custom duration uses a `Duration` builder. | `LongPressGesture::new().minimum_duration(Duration::from_millis(500))` |
| `no method named 'is_empty'` on a string signal | Signal string helpers are prefixed. | `.str_is_empty()`, `.str_len()`, `.str_contains(..)` |
| `ForEach<..> is not a WaterUI view` | `ForEach` is a `Views` collection, not a `View`. | Pass it to `VStack::for_each`, `HStack::for_each`, or `List::for_each`. |
| `.title("Inbox")` fails or takes 0 args | `Text::title()` sets typography; navigation titles use `.navigation_title(..)`. | Use `.navigation_title("Inbox")` or `NavigationView::new(title, content)`. |
| `expected 'Binding<T>', found '&Binding<T>'` (or vice versa) | Two-way controls borrow `&binding`; modifiers take owned signals. | Pass `&binding` to controls and `binding.clone()` to modifiers. |
| `borrowed data escapes outside of function` | Views are `'static`. | Take `&'static str`, `Str`, or `impl IntoText` (or return `impl View + use<>` if reading `&T` only during construction). |
| `mismatched types` across `if`/`match` arms returning views | Branches produce different concrete view types. | Wrap static branches in `view! { .. }`, annotate with `#[view_builder]`, use `OneOf2`..`OneOf8`, or use `when(..).otherwise(..)` for reactive branches. |
| `use of undeclared crate 'tracing'` | Logging is re-exported through the facade. | `use waterui::log::debug;` with no extra dependency. |
| `cannot find macro 'text'` | Macro not in scope. | `use waterui::prelude::*;` then bare `text!` (never `waterui::text!`). |
| `clippy::future_not_send` on an async UI helper | UI futures legitimately hold `!Send` state. | Add an item-level `#[expect(clippy::future_not_send, reason = "...")]`. |

Avoid crate-, module-, or file-level `allow` attributes to silence warnings; scope an `#[expect(..., reason = "...")]` to the specific item when a lint is a genuine false positive.

```rust
use waterui::log::debug;
use waterui::prelude::*;

fn labelled(name: &'static str) -> impl View {
    debug!(name, "building the label");
    text(name)
}
```

## Assets and layout

| Symptom | Fix |
|---------|-----|
| Asset not found at runtime | Verify the file lives in `assets/` with exact matching filename case (mobile filesystems are case-sensitive). |
| Image not displaying | PNG, JPEG, GIF, WebP, BMP, ICO, and TIFF decode in Rust; AVIF and HEIF use platform decoders on Apple, Android, and Web (and a software fallback elsewhere). |
| Zero-sized or invisible view | Read accessibility bounds through `water inspector` or `.all()` in a test to see which container collapsed it. Do not paper over a broken container with `.size(...)` on the child, which hides the root defect. |
| Edge-anchored overlay drifts on resize | A window overlay layer must fill the window; use `absolute(..)` with `.pin(..)` rather than a content-sized `zstack`. |
| Custom `Shape` corners look stretched | `Shape` path coordinates are normalized in unit space and scale with aspect ratio; test custom shapes on non-square bounds. |

## Runtime issues and logging

| Symptom | Fix |
|---------|-----|
| `water run` exits immediately to the prompt | The app crashed on startup. Re-run with `--logs debug` to read the panic or contract violation. |
| Android network calls fail with a DNS resolution error | Add `[permissions.internet]` with `enable = true` in `Water.toml`. Debug builds include internet permission for the inspector, so missing declarations often surface only in release packages. |
| Backend conflict with `Water.toml` | `[platforms.<platform>] backend = "..."` locks the project's backend for that platform; CLI overrides that disagree are rejected before compiling. |

WaterUI logs through `tracing` (re-exported as `waterui::log`). Never use `println!` for diagnostics: it bypasses the CLI log stream.

```bash
water run --platform ios --logs debug
water run --platform android --logs debug --native-logs

# Periodic Hydrolysis frame-render diagnostics (info level)
WATERUI_HYDROLYSIS_RENDER_DIAG=1 water run --platform linux --backend hydrolysis \
  --logs debug --env WATERUI_HYDROLYSIS_RENDER_DIAG
```

`--logs` accepts `error`, `warn`, `info` (default), `debug`, and `verbose`. `--native-logs` includes OS-level logs (`NSLog`, `Log.d`, etc.) alongside WaterUI output (not supported on web).

Direct platform log commands:

```bash
# Apple unified log (dev.waterui subsystem)
log stream --predicate 'subsystem == "dev.waterui"' --level debug

# Android logcat filtered to your process
adb logcat --pid="$(adb shell pidof -s dev.waterui.myapp)"
```

## Diagnosing without a device

Reach for headless tools before booting a simulator; they run faster and produce reproducible artifacts for bug reports:

```bash
water preview my_view --backend hydrolysis --theme material3 --output preview.png
cargo nextest run -p my-app -E 'test(the_case)' --no-capture
water inspector
water bench --format json
```

Before trusting a passing test, verify what the assertion actually observes and what failure mode would make it fail.

## Getting help

1. Search existing [GitHub issues](https://github.com/water-rs/waterui/issues).
2. Attach `water doctor` output, `rustc --version`, your OS, and platform SDK versions.
3. Include the full error and `--logs debug` tail alongside a minimal reproduction.

For scripted CI usage of these commands, see [Automation and CI](automation.md).
