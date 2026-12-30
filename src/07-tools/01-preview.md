# Previews

> **In this chapter, you will:**
>
> - Mark view functions with `#[preview]` (including defaults, frame sizes, and catalog tags) and render them with `water preview`
> - Pick the target platform, backend, and Hydrolysis theme (`material3` or `glass`)
> - Render a full light-and-dark gallery with `water preview --all` and compare backends using FLIP heatmaps
> - Capture interaction timelines and run semantic assertions with `water preview test`
> - Understand how `.wmeta` records, `waterui-dylib`, and `stow` keep repeated previews fast

Booting a device, navigating five screens deep, and waiting for a full app bundle is too much friction for a two-pixel adjustment. A preview cuts that loop down to one command: annotate a view function, run `water preview`, and open the PNG.

`water preview` is one-shot. There is no file watcher and no live tree patching: you edit, run the command again, and the build cache determines how little work runs. On desktop hosts each run compiles a small generated preview binary that links your crate, mounts the view in its own process, and writes the PNG. On Android the build is pushed to a preview host running on the device (see [Where each platform renders](#where-each-platform-renders)).

## The `#[preview]` attribute

Apply `#[preview]` to any free function that returns `impl View`. The macro is exported from `waterui::prelude` (and `waterui::preview`).

```rust
use waterui::prelude::*;

#[preview]
fn sidebar() -> impl View {
    vstack((
        text("Sidebar"),
        text("Content"),
    ))
}
# fn main() {}
```

The macro keeps your function intact and generates a C-exported companion that constructs the view, wraps it in `AnyView`, and returns a boxed raw pointer. `#[preview]` applies to free functions only; putting it on a method with `self` is a compile error.

### Default arguments and frame size

A preview host has no arguments to pass at runtime, so every function parameter must receive a default in the attribute. You can also set a default logical frame size with `width` and `height` (both are required if you provide either, and `--frame` on the command line overrides them):

```rust
use waterui::prelude::*;

#[preview(width = 320, height = 140, count = 5, name = "John Appleseed")]
fn user_card(count: i32, name: &str) -> impl View {
    vstack((
        text!("Name: {name}"),
        text!("Count: {count}"),
    ))
}
# fn main() {}
```

Missing defaults, unknown attribute keys, duplicate arguments, and non-identifier parameter patterns are all compile errors pinned to the offending identifier.

> **Tip:** Pick defaults that look like real data. A card previewed with an empty string tells you nothing about wrapping or line height. When your data includes Chinese, include Japanese and Korean strings too so CJK shaping is exercised.

### Catalog tagging and `catalog_cases!`

Component libraries, backend galleries, and style packages can tag a preview with the framework catalog entry it demonstrates using `component` and an optional `variant` string:

```rust
use waterui::prelude::*;

#[preview(component = waterui::catalog::button, variant = "disabled")]
pub fn button_disabled() -> impl View {
    button("Continue").bordered().action(|| {}).disabled(true)
}
# fn main() {}
```

`component` must resolve to an item in `waterui::catalog`, and `variant` requires `component`. Invoke `waterui::catalog_cases!();` once at the crate root to emit the framework catalog record alongside your previews. When you run `water preview --all`, the CLI reads both records and includes a `CatalogCoverageReport` in `report.json` and `index.html`, showing which components have passing cases, failed renders, or missing coverage.

### Exported symbols and `.wmeta` records

Each `#[preview]` emits two debug-only items gated on `cfg(debug_assertions)`:

1. A C-exported entry symbol named `waterui_preview_<module_path>::<function_name>`, where `<module_path>` comes from `module_path!()`.
2. A metadata record named `waterui_meta_preview_<module_path>::<function_name>` placed in the `.wmeta` linker section (`__DATA,__wmeta` on Apple debug builds). The record stores the symbol name, bare function name, `module_path!()`, source `file!()` and `line!()`, optional `(width, height)`, and optional `component` and `variant` tags.

Because the symbol includes `module_path!()`, sibling modules can both define `#[preview] fn card()` without colliding:

| Crate name     | Module and function      | Export symbol                                     |
|----------------|--------------------------|---------------------------------------------------|
| `my_app`       | `sidebar`                | `waterui_preview_my_app::sidebar`                 |
| `together-app` | `dashboard::admin::card` | `waterui_preview_together_app::dashboard::admin::card` |

When you pass a target on the command line, the CLI inspects the `.wmeta` records in the compiled artifact and matches in order: exact export symbol, exact crate-qualified path (with optional `crate::` or `<crate>::` prefix), or a unique suffix or short name such as `card` or `admin::card`. If a short name matches multiple previews across modules, the CLI stops and lists every matching path with its `file:line`.

Both the exports and the `.wmeta` records are omitted when `debug_assertions` is off, so release builds carry zero preview symbols, metadata, or dead preview views. The CLI keeps them active during optimized preview builds by leaving debug assertions enabled for your crate.

### Discovery happens on the compiled artifact

The CLI never parses your `.rs` files to find previews. Single-target previews and `--all` both inspect the compiled library's `.wmeta` records and exports. A preview behind a `#[cfg(...)]` or generated by a macro exists if and only if the compiler emitted it for that build.

## Project setup

No special Cargo feature is required in your `Cargo.toml`. On macOS and Linux, the generated preview launcher crates link against the shared `waterui-dylib` runtime automatically using your app's resolved feature set; Windows and Android launchers link the runtime statically.

`water preview` works on applications, component libraries without `pub fn app`, and Hydrolysis style packages. When your crate exports `pub fn app(env: Environment) -> App`, previews resolve under the `Environment` returned by `app(env)` so themes, fonts, and custom services you install there apply to previews as well.

Monorepo examples set `waterui_path = "../.."` in `Water.toml` so previews build against the local framework checkout. See [Project structure](../01-getting-started/04-project-structure.md).

## The `water preview` command

```bash
water preview sidebar --platform macos --path ./my-app --output preview.png
```

| Argument / flag       | Description                                                                        | Default                           |
|-----------------------|------------------------------------------------------------------------------------|-----------------------------------|
| `target`              | `#[preview]` function path, or a Rust expression with `--expr`                     | required (unless `--all`)         |
| `--all`               | Render every `#[preview]` in light and dark into `--output-dir` with HTML report   | off                               |
| `--expr`              | Treat `target` as a Rust expression returning `impl View`                          | off                               |
| `--platform`, `-p`    | `ios`, `macos`, `android`, `linux`, or `windows`                                   | host OS                           |
| `--backend`           | Backend declared in `preview-backends` (`apple`, `hydrolysis`, `gtk4`, `winui`, `tui`) | from `Water.toml` or platform |
| `--theme`             | Hydrolysis widget theme: `material3` or `glass`                                    | `material3` on Hydrolysis         |
| `--color-scheme`      | Override appearance: `light` or `dark` (omitted with `--all`)                      | host default                      |
| `--locale`            | Override the preview locale with a BCP 47 tag (`en-US`, `ar`, `ja-JP`)             | host locale                       |
| `--safe-area`         | Override edge insets: `all`, `vertical,horizontal`, or `top,leading,bottom,trailing` in logical points | host safe area |
| `--scale`             | Display scale factor applied to captured output                                    | `2.0`                             |
| `--frame`, `-f`       | Logical size `WIDTHxHEIGHT` (overrides `#[preview(width = ..., height = ...)]`)    | declared frame or `375x667`       |
| `--output`, `-o`      | Output PNG path for single-frame captures                                          | `preview.png`                     |
| `--content-timeout`   | Seconds to wait for pending images or `Suspense` futures                           | `10`                              |
| `--scenario`          | Scenario TOML path for interaction timeline capture                                | none                              |
| `--output-dir`        | Output directory for `--all` gallery artifacts or `--scenario` PNG frames          | none                              |
| `--video`             | Hardware-encoded MP4 video output path (requires `--scenario`)                     | none                              |
| `--fps`               | Fixed frame rate for `--video`                                                     | `60`                              |
| `--hdr`               | Capture 16-bit Display P3 PQ PNGs (and 10-bit PQ HEVC with `--video`)              | off                               |
| `--device`, `-d`      | Android serial or AVD name (only with `--platform android`)                        | remembered or picked              |
| `--offline`           | Build offline (`cargo build --offline`); missing cached fonts fail                 | off                               |
| `--path`              | Project directory                                                                  | `.`                               |

A target that is not a plain Rust path is treated as an expression even without `--expr`.

### Preview backends and where each platform renders

Preview backends are declared in the framework's `[package.metadata.waterui.preview-backends]` table rather than hardcoded into the CLI. The framework currently declares `apple` (`macos`, `ios`), `hydrolysis` (`macos`, `linux`, `windows`, `android`), `gtk4` (`linux`), `winui` (`windows`), and `tui` (`macos`, `linux`, `windows`).

| Platform  | Backend      | How the capture is produced                                                             |
|-----------|--------------|-----------------------------------------------------------------------------------------|
| `macos`   | `apple`      | Generated `aarch64-apple-darwin` preview binary rendering the AppKit realization        |
| `ios`     | `apple`      | Generated `aarch64-apple-ios-sim` preview binary running headlessly against the installed Xcode iOS Simulator runtime without booting CoreSimulator or opening a window |
| `macos`, `linux`, `windows` | `hydrolysis` | Generated Hydrolysis preview binary                                                     |
| `android` | `hydrolysis` | Hydrolysis preview host instrumentation on a connected device or emulator over `adb`    |

Backend resolution checks `--backend`, then `[platforms.<platform>] backend` in `Water.toml`, then the platform default (`apple` on macOS and iOS, `hydrolysis` on Android, Windows, and Linux). An explicit `--backend` that disagrees with `Water.toml` fails before building. Desktop platforms must match the host OS: you cannot run `--platform windows` on macOS.

On macOS, `--platform ios` compiles for `aarch64-apple-ios-sim` (install the target with `water doctor --fix`) and runs against the Xcode iOS Simulator runtime directly without booting SpringBoard. To verify interactive device behavior or full compositor effects on hardware, use `water run --platform ios` ([Platforms](../01-getting-started/05-platforms.md)).

On Android, previews render on a real device or emulator using the device's GPU and system fonts. `--device` accepts a serial or AVD name; omitting it reuses the last connected device, selects a lone candidate automatically, or prompts when several devices are attached (non-interactive shells fail listing every candidate). Passing `--device` with any other platform is an error. Unlike desktop previews, the Android preview host stays alive between runs; the CLI pushes only changed payload parts and restarts the host only when the payload changes.

```bash
# AppKit through the Apple backend
water preview my_view --platform macos

# UIKit headlessly against the iOS Simulator runtime
water preview profile_card --platform ios --frame 390x844

# Hydrolysis with the glass theme in dark mode
water preview my_view --backend hydrolysis --theme glass --color-scheme dark

# Android device over adb
water preview home_screen --platform android --device emulator-5554

# Inline expression instead of a #[preview] function
water preview 'vstack((text("A"), text("B")))' --expr
```

`--expr` compiles the expression inside generated Rust code with `waterui::prelude::*` and your crate's root items in scope, so type errors surface as regular Rust compiler errors.

`--theme` selects a Hydrolysis style package (`material3` or `glass`; see [Styling](../03-ui/11-styling.md)) and is rejected on non-Hydrolysis backends.

### Batch galleries and FLIP comparisons

`water preview --all --output-dir <dir>` builds one batch preview binary for the crate and renders every discovered `#[preview]` in both light and dark appearance:

```bash
water preview --all --output-dir gallery/
water preview --all --output-dir gallery/ --backend hydrolysis --theme material3 --reference apple
```

Each capture is written to `<suite>/<case>/<appearance>.png`, alongside a machine-readable `report.json` (including blank-frame analysis and `CatalogCoverageReport` when catalog metadata is present) and a self-contained `index.html` gallery.

Pass `--reference <backend>` to render the same previews on a second backend and compute NVIDIA LDR-FLIP perceptual diffs and heatmaps between them:

- `--reference-platform <platform>` and `--reference-theme <theme>` configure the reference backend independently.
- `--flip-mean-max <f64>` and `--flip-p95-max <f64>` fail the run if any case exceeds the perceptual error ceiling.
- `--case-timeout <seconds>` sets the per-case render timeout (default `60`).

`water preview --all` cannot be combined with a positional target, `--expr`, `--scenario`, `--video`, `--color-scheme`, or `--platform android`.

### Waiting for pending content

Capture runs after the view tree mounts. Asynchronous work a view is waiting on, such as a decoding image or a `Suspense` future ([Suspense](../06-advanced/03-suspense.md)), blocks capture for up to `--content-timeout` seconds. If it does not settle in time, the preview fails and names what is still pending instead of writing a half-rendered frame.

### Interaction scenarios and video

A scenario TOML captures a timeline of frames (or an MP4 with `--video`) driven by synthetic input events:

```toml
captures_ms = [0, 120, 400]

[[events]]
at_ms = 50
kind = "pointer_down"
x = 100.0
y = 240.0

[[events]]
at_ms = 90
kind = "pointer_up"
x = 100.0
y = 240.0
```

```bash
water preview checkout --backend hydrolysis --scenario press.toml --output-dir frames/
water preview checkout --backend hydrolysis --scenario press.toml --video press.mp4 --fps 60
```

Capture times must be non-empty and unique. Supported event kinds are `pointer_move` (alias `hover`), `pointer_down`, `pointer_up`, `pointer_cancel`, and `scroll` (alias `wheel`). Every event except `pointer_cancel` requires `x` and `y`; `scroll` also requires a non-zero `dx` or `dy` and accepts `is_line_delta`; `button` defaults to `primary` (`secondary` and `middle` are also accepted). Each capture writes a PNG named like `frame-0120ms.png` into `--output-dir`.

## Asserting on a preview

`water preview test` resolves targets the same way as `water preview` and runs a Rust automation body against the preview's accessibility tree:

```bash
water preview test sidebar \
    --code 'app.query().role(Role::BUTTON).label("Save").assert_exists();'
```

The automation body receives `app: &mut waterui_testing::SemanticApp`, with `waterui_testing::*` and `waterui::prelude::*` in scope. Pass `--code-file <path>` for multi-line checks (`--code` and `--code-file` are mutually exclusive). Use `--all` to test every `#[preview]` in the crate (mutually exclusive with a positional target, `--expr`, and `--video`). `--locale` and `--safe-area` work here too, so the assertions run against the overridden environment. You can also record the test timeline with `--video <path>` and `--fps <fps>`.

`water preview test` works with any backend that declares `session-entry` in `[package.metadata.waterui.preview-backends]` (`apple` on macOS/iOS and `hydrolysis` on desktop). `--platform android` is rejected because Android runs through instrumentation rather than a host session. For the full testing API, see [Testing](03-testing.md); for frame-time budgets, see [Benchmarks](04-benchmarks.md).

## What a repeated preview rebuilds

Running `water preview` again after an edit triggers one incremental Cargo build of the generated preview crate, then executes the capture:

- Your crate rebuilds while the runtime stays cached. On macOS and Linux, the generated launcher links the shared `waterui-dylib` runtime, reusing compiled runtime units across `water run` and `water preview`. Windows and Android link statically.
- Repeating the same target skips rewriting the generated target module (`write_file_if_changed`), leaving its compilation unit untouched. Switching to another `#[preview]` function rebuilds only the small generated target crate, not your crate.
- Each run starts with fresh state. No `Binding`, `Computed`, or `Environment` carries over between runs, so initialize the state you want to inspect inside the preview function or via `#[preview(...)]` defaults.

### Build caching with `stow`

The CLI integrates with [`water-rs/stow`](https://github.com/water-rs/stow), a signed prebuilt artifact cache and copy-on-write local compilation cache for Rust and C/C++. Run `water doctor --fix` to install and wire `stow` into `$CARGO_HOME/config.toml`. When `stow` is installed but not yet wired globally, the CLI configures it automatically per build invocation.

To bypass `stow` for a command, set `WATERUI_DISABLE_STOW=1` (also accepts `true`, `yes`, `on`), or set an explicit non-stow `RUSTC_WRAPPER`.

### Debug output

CLI diagnostics go through `tracing` and print only when `RUST_LOG` is set (for example `RUST_LOG=debug water preview ...`). If the generated preview binary fails, its stderr is attached to the error the CLI prints.

## Troubleshooting

| Error | Fix |
|---|---|
| `Preview backend ... is not declared` / `does not support platform ...` | Check `--backend`, `--platform`, and `[platforms.<platform>]` in `Water.toml`. |
| `Explicit backend ... conflicts with Water.toml backend ...` | Drop `--backend`, or update `[platforms.<platform>] backend`. |
| `Preview target ... is ambiguous` | Two modules define `#[preview]` functions with the same bare name. Pass the module-qualified path printed in the error (for example `alpha::card`). |
| `No #[preview] functions found` | The compiled library contains no `.wmeta` preview records for this crate, usually because a `#[cfg(...)]` excluded them. |
| `Preview timed out waiting for pending content` | Raise `--content-timeout`, or pass local synthetic data instead of waiting on a live network fetch. |

## Next

Write automated behavioral checks against the same views in `cargo nextest`: [Testing](03-testing.md). To inspect a running app's live frames, tree, and tasks, see [The inspector](05-inspector.md); to let an agent drive previews and live sessions, see [Driving your app from an agent](06-mcp.md).
