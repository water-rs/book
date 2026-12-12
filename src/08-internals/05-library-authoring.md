# Library authoring

> **In this chapter, you will:**
>
> - Classify a component into one of WaterUI's four categories and place its crate in the right repository
> - Define leaf and configurable views with `raw_view!`, `configurable!`, and static subtree `Hook`s
> - Apply the `Type::new` / free-function constructor split and accept `IntoText`, `IntoLabel`, `IntoSignal<T>`, and `IntoSignalF32`
> - Erase generic selection state with `Mapping<T>` and keep object-safety shims private
> - Convey metadata to tooling through `.wmeta` linker sections, test with `waterui-testing` and `OffscreenRenderer`, and lint with `waterui-lints`

A WaterUI component crate is a standard Rust library built on a small set of conventions. Following them keeps your components composable, statically dispatched, strippable by the linker, and testable without a device.

## Four component categories and where they live

WaterUI classifies every component by which backends realize it. Every capability starts as a general contract: backends never special-case a provider by type or string key, and providers never reach into backend internals.

| Category | Where it lives | Re-exported by `waterui`? | Examples |
|----------|----------------|---------------------------|----------|
| WaterUI component | `water-rs/waterui` | Yes (core or feature-gated) | `Toggle`, `Button`, `List`, `Map`, `WebView` |
| Backend-provided component | The owning backend or style repo | No (compile-time scoped to its backend/target) | `AppleView` (`waterui-apple`), `AndroidView` (`hydrolysis`), `SfSymbol` (Apple-only), `hydrolysis-m3`, `hydrolysis-glass` |
| Plugin | Its own repository | No (exposes platform boundary at compile time) | `waterui-payment-button` (`PKPaymentButton` via `AppleView`, Google Pay `PayButton` via `AndroidView`) |
| Self-drawn component | Its own repository | Optionally behind a facade feature | `waterui-barcode`, `waterui-chart`, `waterui-particle`, `waterui-transition`, `waterui-svg`, `waterui-math` |

The framework repository (`water-rs/waterui`) holds the core, layout, text, and reactive foundations, `waterui-backend-core`, the Apple and Hydrolysis backends, the Cherenkov and Filtrate graphics crates, the WaterUI components realized natively by backends, and the `water` CLI.

A new self-drawn component, style package, or vendor plugin starts in its own repository rather than as a crate inside `water-rs/waterui`. It depends on the published foundation crates (`waterui-core`, `waterui-signal`, `waterui-layout`, `waterui-graphics`) rather than the `waterui` facade or another repository's checkout layout:

```toml
[package]
name = "waterui-barcode"
edition = "2024"
rust-version = "1.100"

[features]
default = []
# Rasterizing into a standalone `OffscreenImage` needs a GPU device,
# so only that entry point pulls `waterui-graphics/gpu`.
gpu = ["waterui-graphics/gpu"]

[dependencies]
nami = "0.14"
waterui-accessibility = "0.6.0"
waterui-core = "0.6.0"
waterui-signal = "0.6.0"
waterui-graphics = { version = "0.6.0", default-features = false }
waterui-layout = "0.6.0"
```

Depend on the narrow foundation crates you actually use instead of `waterui`: the facade is for applications, and depending on it from a component pulls in the full dependency closure (and creates a cycle if the facade re-exports your crate). Keep Cargo features granular with `default-features = false` so consumers that omit `gpu` or target constrained hardware drop your GPU dependencies too.

If your self-drawn component ships WGSL shaders (like `waterui-transition`), compile them at build time with `shaderloom`: put `shaderloom = { version = "0.4.0", default-features = false, features = ["build"] }` in `[build-dependencies]` and `shaderloom = { version = "0.4.0", default-features = false, features = ["runtime"] }` in `[dependencies]` so `naga` stays out of the runtime binary.

### Consuming unreleased framework changes

Between releases, a split repository consumes unreleased commits from `water-rs/waterui` through `[patch.crates-io]` using `branch = "main"`, never `rev` or a local `path` outside your own workspace. Every `waterui-*` crate in the dependency graph must resolve to the same copy, because two versions of `waterui-core` in one graph produce two incompatible `View` traits:

```toml
[patch.crates-io]
waterui-core = { git = "https://github.com/water-rs/waterui", branch = "main" }
waterui-graphics = { git = "https://github.com/water-rs/waterui", branch = "main" }
waterui-layout = { git = "https://github.com/water-rs/waterui", branch = "main" }
waterui-testing = { git = "https://github.com/water-rs/waterui", branch = "main" }
```

`Cargo.lock` records the exact commit; advance it with `cargo update -p <crate>` instead of editing `Cargo.toml`.

### The facade only re-exports

The `waterui` crate is a re-export facade like `crossbeam`. It re-exports independently maintained crates (`waterui::barcode`, `waterui::chart`, `waterui::particle`, `waterui::transition`) via direct `pub use`, with no wrapper types or duplicate implementations, so `waterui_barcode::Barcode` and `waterui::barcode::Barcode` are the exact same type. Heavyweight components sit behind optional Cargo features whose disabling drops their entire dependency graph.

## Building leaves and plugins

### `raw_view!`

For a leaf view that a backend realizes directly without a separate wrapper struct, `raw_view!` implements `NativeView` and `View` (returning `Native::new(self)`). The facade re-exports it:

```rust
use waterui::prelude::*;
use waterui::raw_view;

pub struct Swatch;
raw_view!(Swatch);

pub struct Rule;
raw_view!(Rule, StretchAxis::Horizontal);

pub fn palette() -> impl View {
    vstack((Swatch, Rule))
}
```

### `configurable!`

`configurable!` in `waterui-core` generates a wrapper view struct around a configuration struct, implements `NativeView` on the config with the declared `StretchAxis`, adds `config(self)` and `From<Config>`, and implements `View` returning `Native::new(config)`:

```rust,ignore
use waterui_core::{configurable, layout::StretchAxis};

// Default stretch axis (None): sized by content.
#[derive(Debug)]
pub struct BadgeConfig {
    pub count: u32,
}
configurable!(Badge, BadgeConfig);

// Explicit stretch axis.
#[derive(Debug)]
pub struct GaugeConfig {
    pub value: f64,
}
configurable!(Gauge, GaugeConfig, StretchAxis::Horizontal);

// Stretch axis derived from the resolved config.
#[derive(Debug)]
pub struct ProgressConfig {
    pub circular: bool,
}
configurable!(Progress, ProgressConfig, |config| if config.circular {
    StretchAxis::None
} else {
    StretchAxis::Horizontal
});
```

An optional `resolve` clause transforms the config against the active `&Environment` just before handing it to `Native::new`:

```rust,ignore
#[derive(Debug, Clone, Copy, Default)]
pub struct Density(pub f32);

#[derive(Debug)]
pub struct MeterConfig {
    pub value: f64,
    pub density: Density,
}

configurable!(Meter, MeterConfig, StretchAxis::Horizontal, resolve |config, env| {
    MeterConfig {
        density: env.get::<Density>().copied().unwrap_or_default(),
        ..config
    }
});
```

Use `resolve` only for environment metadata a backend cannot look up on its own. Never call `.snapshot()` on a reactive signal inside `resolve`, which would freeze the input at build time.

### Static subtree hooks (`Hook`, `HookableView`, `.hooks(...)`)

Subtree customization does not insert dynamic closures into `Environment`. Instead, hooks are static backend decorators installed on a subtree with `.hooks(...)` (`waterui::view::hook::Hooks`).

Implement `Hook` for a type specifying `type Target: NativeView + 'static` and `apply(&self, target, env) -> Result<impl View, Self::Target>`. Returning `Ok(view)` realizes the target using the inner backend (never recursing into the same hook); returning `Err(target)` declines so the next hook or the backend receives it unchanged:

```rust
use waterui::prelude::*;
use waterui::raw_view;
use waterui::view::hook::Hook;

#[derive(Debug)]
pub struct Banner {
    pub title: Str,
}
raw_view!(Banner);

#[derive(Clone)]
struct BrandedBanner;

impl Hook for BrandedBanner {
    type Target = Banner;

    fn apply(&self, target: Banner, _env: &Environment) -> Result<impl View, Banner> {
        Ok(text(target.title).headline().padding())
    }
}

pub fn screen() -> impl View {
    vstack((Banner {
        title: Str::from_static("Release notes"),
    },))
    .hooks(BrandedBanner)
}
```

On statically dispatched paths, each hook's target `TypeId` check folds to a constant after monomorphization, so unhooked payloads pass straight to the backend with zero overhead.

When a component is not realized natively by backends by default, yet applications should be able to override its presentation via `.hooks(...)`, implement `HookableView` (`compose(self, env) -> impl View`). Backends offer it to active hooks first and fall back to `compose` if none claims it.

### Self-drawn and platform-view contracts

Before defining a new `NativeView`, check whether an existing capability contract already fits:

| Capability | Implement | Expose |
|------------|-----------|--------|
| Self-drawn GPU or vector content | `GpuContent` or `Canvas` drawing from `waterui-graphics` | `GpuView` or `Canvas` (renders on every backend without backend-specific code) |
| Apple-only native view | `waterui_apple::AppleContent` over `objc2` | `waterui_apple::AppleView` |
| Android-only native view | `hydrolysis::AndroidContent` over `jni` | `hydrolysis::AndroidView` |

A cross-platform plugin such as `waterui-payment-button` wraps `PKPaymentButton` via `AppleView` under `#[cfg(target_vendor = "apple")]` and Google Pay's `PayButton` via `AndroidView` under `#[cfg(target_os = "android")]`, intentionally omitting the component on platforms without a compliant payment button so unsupported builds fail at compile time.

## The constructor split

WaterUI splits every public component's construction into two entry points, and libraries should match this pattern. `Type::new(...)` is the general constructor: it accepts the widest shape the component supports and appears by name in type signatures. Free functions (`button(...)`, `text(...)`, `slider(...)`) are ergonomic entry points accepting narrower semantic inputs so literals enter the localization and accessibility pipelines automatically.

```rust
use waterui::prelude::*;

pub fn actions() -> impl View {
    // Ergonomic: the literal becomes semantic text with a default a11y label.
    let save = button("Save").action(|| {});

    // General: arbitrary visual content with explicit spoken text.
    let verified = Button::new(Label::new("Verified account", || {
        hstack((text("Account"), text("Verified")))
    }))
    .action(|| {});

    vstack((save, verified))
}
```

`Button` only implements `View` once an action is attached via `.action(...)` or `.action_async(...)`; a button without an action fails to compile rather than shipping a dead control. `Button::new` takes a `Label` instead of an unconstrained `impl View` so every button carries spoken text for screen readers. `Label::new(semantic_text, builder)` takes a closure rather than a single view value because containers such as recycled list rows may realize a label more than once.

Never add parallel constructors like `Type::custom(...)`. If `Type::new` is too narrow, widen `Type::new`.

## Flexible input types

### `IntoText` and `IntoLabel`

Accept `IntoText` for semantic text and `IntoLabel` for control labels. Both route `&'static str`, `String`, `Str`, `StyledStr`, `Text`, and reactive signals (`Binding<T>`, `Computed<T>`) through localization and accessibility. A `&'static str` is a localization key; an owned `String` or `Str` renders verbatim:

```rust
use waterui::prelude::*;
use waterui::text::IntoText;

pub fn caption(content: impl IntoText) -> Text {
    Text::new(content).font(font::Caption)
}

pub fn captions() -> impl View {
    vstack((caption("Saved"), caption(String::from("Saved"))))
}
```

Use bare `impl View` only when the parameter represents arbitrary visual composition rather than a text label.

### `IntoSignal<T>` and `IntoSignalF32`

For dynamic non-textual inputs, accept `impl IntoSignal<T>` so callers can pass either a plain constant or any live signal without manual wrapping:

```rust
use waterui::prelude::*;

pub fn advanced(content: impl View, shown: impl IntoSignal<bool>) -> impl View {
    content.visible(shown)
}

pub fn settings(show_advanced: Binding<bool>) -> impl View {
    vstack((
        advanced(text("Always shown"), true),
        advanced(text("Proxy settings"), show_advanced),
    ))
}
```

Taking a plain `bool` for a value that can change forces callers into subtree rebuilds (`watch`). Every new public parameter over dynamic state should take `impl IntoSignal<T>`, `impl Signal<Output = T>`, or `&Binding<T>`. If your own custom plain value type should be accepted directly by `impl IntoSignal<T>`, register it with `waterui_core::impl_constant!(MyType)` in its defining module rather than forcing callers to wrap it in `Computed::constant`.

`f32` inputs are the single exception. Because Rust defaults unsuffixed float literals to `f64`, an `impl IntoSignal<f32>` parameter would force callers to write `0.5_f32` everywhere. Accept `impl IntoSignalF32` (defined in `waterui-signal` and re-exported in `waterui::prelude::*`) to coerce integer literals, float literals, `Binding<f64>`, and `Computed<f32>` into an `f32` signal at the boundary:

```rust
use waterui::prelude::*;

pub fn spacing(value: impl IntoSignalF32) -> Computed<f32> {
    value.into_signal_f32().computed()
}

pub fn callers(gap: &Binding<f64>) {
    let _ = spacing(8);
    let _ = spacing(8.0);
    let _ = spacing(gap.clone());
}
```

Do not invent sister monomorphic traits (`IntoSignalF64`, `IntoSignalColor`); `impl IntoSignal<T>` plus `impl_constant!` handles every other type.

## Erased configuration with `Mapping<T>`

Backend configuration structs store erased selection state (`Binding<Id>`, `Binding<Option<Id>>`, `Computed<Vec<PickerItem<Id>>>`) because a backend cannot be generic over an application's item type. Keep the public constructor generic over the app's type and erase through `Mapping<T>`, which assigns stable non-zero `Id`s and maps writes back:

```rust
use waterui::id::{Id, Mapping};
use waterui::prelude::*;

pub fn erase(selection: &Binding<String>) -> (Mapping<String>, Binding<Id>) {
    let mapping: Mapping<String> = Mapping::new();
    // A `Binding<Id>` synchronized two-way with the caller's `Binding<String>`.
    let erased = mapping.binding(selection);
    (mapping, erased)
}
```

`Picker::new`, `NavigationSplitView::new`, and `Tabs::new` all follow this split. Writing an `Id` that the mapping never issued is a contract violation: debug builds panic and release builds drop the write. Never expose raw `Id` values in an authoring API by putting `raw_view!` directly on the public view struct.

## Object safety stays private

Never degrade a public trait's ergonomics to make it object-safe. Expose `-> impl Future`, `-> impl View`, and generic methods on the public trait. For example, `waterui_capture::ViewRenderer` keeps `render_to_rgba<V: View>(&self, view: V, env: &Environment, request: RenderRequest) -> impl Future<Output = Result<RenderResult, RenderError>>` generic so default paths stay statically dispatched.

When a component genuinely requires runtime polymorphism over an open set of implementors, place a private object-safe shim trait (`XxxImpl`) with a blanket `impl<T: Xxx> XxxImpl for T` behind a public wrapper storing `Box<dyn XxxImpl>`:

```rust,ignore
// Public trait: callers write a plain `async fn`.
pub trait TileSource: 'static {
    fn fetch(&self, key: TileKey) -> impl Future<Output = Result<TileBytes, TileError>>;
}

// Private object-safe shim: boxing happens only behind the erasure boundary.
trait TileSourceImpl: 'static {
    fn fetch<'a>(
        &'a self,
        key: TileKey,
    ) -> Pin<Box<dyn 'a + Future<Output = Result<TileBytes, TileError>>>>;
}

impl<T: TileSource> TileSourceImpl for T {
    fn fetch<'a>(
        &'a self,
        key: TileKey,
    ) -> Pin<Box<dyn 'a + Future<Output = Result<TileBytes, TileError>>>> {
        Box::pin(TileSource::fetch(self, key))
    }
}

// Public erased wrapper.
pub struct AnyTileSource(Box<dyn TileSourceImpl>);
```

The public trait stays clean, and `AnyTileSource::new` accepts any `T: TileSource`.

## Environment for context passing

`Environment` is a type-indexed store. Use `store::<K, V>` and `query::<K, V>` when a value's type alone is not a unique key:

```rust
use waterui::prelude::*;

pub struct DensitySlot;

pub fn density_of(env: &Environment) -> f32 {
    env.query::<DensitySlot, f32>().copied().unwrap_or(1.0)
}

pub fn configured() -> Environment {
    Environment::new().store::<DensitySlot, f32>(2.0)
}
```

Library views should read contextual settings from `Environment` rather than making callers thread extra arguments through every function. See [the Environment chapter](../02-core/03-environment.md).

### The `Plugin` trait

Bundle a library's setup into one installable `Plugin`. `Plugin::install` takes `self` by value and defaults to inserting `self` into the environment, so a plain configuration struct needs no method body:

```rust
use waterui::prelude::*;
use waterui::Plugin;

pub struct Density {
    pub scale: f32,
}

impl Plugin for Density {}

pub fn scale_of(env: &Environment) -> f32 {
    env.get::<Density>().map_or(1.0, |density| density.scale)
}

pub fn app_environment() -> Environment {
    let mut env = Environment::new();
    env.install(Density { scale: 2.0 });
    env
}
```

See [the plugins chapter](../06-advanced/07-plugins.md) for plugins that register services or theme overrides.

## Composition patterns

Prefer a plain function composing existing views and modifiers over a new struct:

```rust
use waterui::prelude::*;

pub fn panel(content: impl View) -> impl View {
    content.padding()
}
```

Introduce a dedicated struct only when the component needs one:

- It exposes reactive state through `&Binding<T>` inputs or builder methods.
- It is a native, backend-provided, or self-drawn leaf.
- It uses `configurable!` or `HookableView`.
- It scopes environment values for its subtree.

Keep a component body's shape as simple as its semantics: never wrap static content in `Dynamic` merely to unify branches (use `OneOf2`..`OneOf8`, `view!`, or `#[view_builder]`).

### State belongs to the caller, not the body

`View::body` consumes `self` by value. State that must survive rebuilds belongs in a `Binding` owned above the view and passed in by reference:

```rust
use waterui::prelude::*;

pub fn counter(count: &Binding<i32>) -> impl View {
    vstack((
        text!("Count: {count}"),
        button("+1")
            .action(|State(count): State<Binding<i32>>| *count.get_mut() += 1)
            .state(count),
    ))
}
```

Handlers receive state through `State<T>` extractors paired with `.state(...)`. Once a handler needs more than two or three bindings, group them into a `#[derive(Clone)]` struct annotated with `#[state]` so the handler takes it as a single bare parameter. Never call `.snapshot()` inside a view body.

WaterUI has no renderer-provided local state slots (no hook cursors or body-position state tables), and backends will never add them. If a component feels like it needs hidden slot state, move ownership of the `Binding` up one level.

## Theming

Backends read semantic theme tokens (`Foreground`, `Background`, `Surface`, `SurfaceVariant`, `Border`, `Accent`, `AccentForeground`, `AccentContainer`, `MutedForeground`, `TertiaryForeground`, `DisabledForeground`, `Tertiary`, `TertiaryContainer`, `SelectionContainer`, `SelectionForeground`, `UnemphasizedSelection`, `Error`, `ErrorForeground`) instead of hard-coding platform colors. Do the same in your library: a component rendered with no extra modifiers should look right on every platform and in both light and dark schemes. See [Styling](../03-ui/11-styling.md).

## Conveying metadata to tooling

WaterUI's shipped tooling never scrapes user `.rs` files with regexes or parsers, because source text cannot see through macro expansion, `cfg` attributes, or generics. When a proc macro needs to pass metadata to the `water` CLI, a test runner, or a packager, it emits a record into the `.wmeta` linker section of the compiled library artifact. Never spawn external processes inside a proc macro (`rust-analyzer` and `cargo check` re-expand macros continuously).

The record format lives in `waterui-meta` (`utils/meta`), a zero-dependency `no_std` crate. A macro emits a `#[used] static` whose item name starts with `waterui_meta_` in `.wmeta` on ELF/COFF (`__DATA,__wmeta` for Apple debug builds, `__DWARF,__wmeta,regular,debug` for Apple release builds so `ld` strips it from final shipped binaries). Its bytes are self-describing: `name`, NUL, `payload`, NUL. Records are identified by their own name field rather than the symbol table because linked MSVC images carry no COFF symbol table.

Use `dir_static!` and `dir_entry` to emit a record in const context:

```rust,ignore
use waterui_meta::{dir_entry, dir_static};

const NAME: &[u8] = b"waterui_meta_mycrate_widget";
const PAYLOAD: &[u8] = br#"{"kind":"widget"}"#;
const LEN: usize = NAME.len() + PAYLOAD.len() + 2;

dir_static! {
    #[allow(non_upper_case_globals)]
    static waterui_meta_mycrate_widget: [u8; LEN] = dir_entry::<LEN>(NAME, PAYLOAD);
}
```

The CLI reads records from the library artifact it just compiled using `waterui_meta::dir_records`. Follow three rules when emitting records:

- Always keep `#[used]` on every target (`dir_static!` adds it automatically) so staticlib internal linkage does not drop a release-consumed record.
- Never put `#[no_mangle]` or `#[export_name]` on a metadata static; export tables are reserved for host entry points like `waterui_preview_*`.
- Gate debug-only metadata with `#[cfg(debug_assertions)]` so release binaries carry zero debug metadata.

## Testing and linting

### Accessibility-first component tests

`waterui-testing` mounts views headlessly and queries their accessibility tree. Every UI component must expose a meaningful accessibility tree; a component that `waterui-testing` cannot query has an accessibility bug. `#[waterui::test(view_fn)]` expands to a plain `#[test]` that runs under `cargo nextest run`:

```rust
use waterui::prelude::*;
use waterui_testing::{Role, SemanticApp};

fn login_view() -> impl View {
    vstack((text("Welcome back"), button("Login").action(|| {})))
}

#[waterui::test(login_view)]
fn login_smoke(app: &mut SemanticApp) {
    app.query().role(Role::LABEL).label("Welcome back").assert_exists();
    app.query().role(Role::BUTTON).label("Login").assert_exists();
}
# fn main() {}
```

Tests that check rendered pixels, bounds, or animations use `offscreen` with a style package (`theme = ...`) and advance the virtual animation clock with `OffscreenApp::pump_for`, never `std::thread::sleep`. Because `waterui-testing` depends on `hydrolysis`, place mounted tests in a separate dev-only workspace package (as `water-rs/barcode` does in `tests/mounted`) so your library's own unit tests compile without pulling in the full renderer. See [Testing](../07-tools/03-testing.md).

### GPU content and scenes

Self-drawn components built on `waterui-graphics` can render offscreen without a window:

- `OffscreenRenderer::<Gpu>::new()` (`waterui-graphics` `gpu` feature) renders scene content through `render(...)` and recorded `Canvas` drawings through `render_drawing(&drawing, size)`.
- `OffscreenRenderer::<Raster>::cpu()` (`waterui-graphics` `cpu` feature) runs the same path on `cherenkov-cpu` with no GPU device required.
- Owned `GpuContent` renders through `GpuRuntime::render_content` on an async `GpuRuntime::new()`.

```rust,ignore
use waterui_graphics::{
    OffscreenRenderer, OffscreenSize, backend::cherenkov_gpu::Gpu,
};

let size = OffscreenSize::try_from_pixels(768, 768).expect("valid output size");
let gpu = OffscreenRenderer::<Gpu>::new().expect("a working GPU renderer");
let image = gpu.render(&mut my_scene_content, size, 1.0).expect("frame renders");
image.save_png("qr.png").expect("png written");
```

Judge rendered images visually with perceptual tolerances (such as FLIP), never by byte identity or heuristic pixel counts. Log diagnostics with `tracing` (or `waterui::log`), never `println!`.

### WaterUI lints (`waterui-lints`)

`rustc` and `clippy` catch mechanical Rust mistakes, not WaterUI-specific semantic bugs that compile cleanly. The [`water-rs/lints`](https://github.com/water-rs/lints) repository provides a `dylint` library (`waterui_lints`) that runs inside the compiler on type-resolved HIR.

Install `cargo-dylint` and `dylint-link`, declare the library under `[workspace.metadata.dylint]` in your `Cargo.toml`, and run `cargo dylint --all`. Key lints for library authors:

| Lints | What they catch |
|-------|-----------------|
| `binding_parameter_by_value`, `computed_parameter` | Public functions taking `Binding<T>` by value (instead of `&Binding<T>`) or `Computed<T>` (instead of `impl IntoSignal<T>`), with autofix |
| `signal_get_in_view`, `collection_item_snapshot`, `watch_for_reactive_value` | Frozen `.snapshot()` reads and needless `watch(...)` rebuilds |
| `blocking_in_ui_context`, `thread_sleep_in_ui` | Synchronous I/O, lock waits, or `std::thread::sleep` inside view bodies, handlers, async UI blocks, or `GpuView::render` |
| `empty_label_literal`, `image_without_label`, `tappable_without_role` (`waterui_a11y`) | Missing or empty accessibility labels and roles across components |

## Public API shape

Re-export constructors, view types, and style enums at the crate root. Keep configuration structs public in their module (so backends and hooks can name them) with private fields behind getters. A public struct is either fixed-shape plain data with every field public and no `#[non_exhaustive]`, or keeps its fields private behind `Type::new` and getters; `#[non_exhaustive]` on a struct with public fields is banned.

```rust,ignore
pub mod button;
pub use button::{Button, ButtonStyle, button};
// `button::ButtonConfig` stays public in its module, with private fields
// behind getters.
```

Mark items that exist only for macro expansion with `#[doc(hidden)]`, and use `waterui_core::Error` instead of adding a direct `anyhow` dependency.

## What's next

The [next chapter](../09-philosophy.md) covers the eleven design principles that govern the framework and its ecosystem.
