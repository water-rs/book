# How WaterUI renders

> **In this chapter, you will:**
>
> - Follow a view from a Rust struct through static dispatch to a platform widget or a recorded draw command
> - Tell composite views, native leaves, and metadata wrappers apart
> - Understand how `NativeBackend`, `.wreach` reachability markers, and `erased-dispatch` keep shipped binaries small
> - See how Hydrolysis drives Cherenkov (GPU and CPU), Filtrate filters, and Android HWUI
> - Know how fine-grained signal updates, offscreen capture, and realized stretch axes fit into the render path

You do not need this chapter to build applications. Read it when you are debugging a view that renders wrong, authoring a backend or component library, or investigating why a leaf type tripped a contract violation at mount.

Your application builds a tree of Rust values implementing `View`. A backend turns that tree into platform widgets or draw commands. Everything between your code and the backend (dispatch, leaf payloads, metadata wrappers, and layout) runs in Rust inside one process with no C ABI in the middle.

## The pipeline

```text
Rust view tree (your View types)
     |
     |  View::dispatch<B: Backend> (monomorphized expansion)
     v
Realize<'_, B>  ->  NativeBackend methods (native payloads + Metadata<K, C>)
     |
     +-- waterui-apple ---> AppKit / UIKit views via objc2
     |
     +-- hydrolysis ------> retained RenderNode tree + per-node Mount layers
                               |
                               +-- Cherenkov GPU (cherenkov-gpu on wgpu)
                               +-- Cherenkov CPU (cherenkov-cpu SIMD rasterizer)
                               +-- Android HWUI (RenderNode display lists)
```

Every backend receives the same view tree and realizes it in its own way. Apple (macOS, iOS) and Android are tier-1 platforms tested on real hardware, Windows and Linux are tier 2, and the GTK4, WinUI 3, and TUI backends are tier-3 experiments maintained in their own repositories. See [Platforms](../01-getting-started/05-platforms.md) and [Backends](04-backends.md) for platform details.

| Backend | Crate | Realizes a leaf as |
|---------|-------|--------------------|
| Apple | `waterui-apple` (`backends/apple`) | An AppKit or UIKit view built in Rust through `objc2` |
| Hydrolysis | `hydrolysis` (`backends/hydrolysis`) | A node in a retained tree painted by Cherenkov (GPU or CPU) or Android HWUI |

`waterui-backend-core` (`backends/core`) holds the contracts backends share: `NativeBackend` and `Realize`, child slots, hook decorators, dynamic-view receivers, gesture recognition, scroll math, input events, frame signals, and the main-loop executor contract. The Swift package under the Apple backend (`Sources/WaterUI/Embedding.swift`) is a thin host for embedding WaterUI inside an existing native app; component rendering and layout stay in Rust.

## Three kinds of node

View expansion stops at one of three shapes.

### Composite views

A composite view implements `View::body` and returns another view:

```rust
use waterui::prelude::*;

struct Greeting {
    name: Binding<String>,
}

impl View for Greeting {
    fn body(self, _env: &Environment) -> impl View {
        let name = self.name;
        vstack((text!("Hello, {name}"), spacer()))
    }
}
```

`View::dispatch` defaults to `self.body(env).dispatch(backend, env, cx)`. Because `body` returns a concrete `impl View` and `dispatch` is generic over `B: Backend`, a chain of composite views monomorphizes and expands directly down to leaves without boxing. `body` consumes `self` by value and reads the `&Environment` in scope at that point in the tree. See [the View chapter](../02-core/01-view.md) and [the Environment chapter](../02-core/03-environment.md).

### Native leaves

A leaf is a payload type that a backend claims directly. Components define leaves with `raw_view!` (a plain leaf) or `configurable!` (a view wrapping a config struct, with an optional `resolve` step against the environment). Both end with `Native<T>`:

```rust,ignore
// waterui-core, core/src/components/native.rs
pub struct Native<T: NativeView> {
    native: T,
}

pub trait NativeView {
    fn stretch_axis(&self) -> StretchAxis { StretchAxis::None }

    fn realize_provided(
        self,
        context: &mut dyn core::any::Any,
        env: &Environment,
    ) -> Result<(), Self>
    where
        Self: Sized,
    {
        let _ = (context, env);
        Err(self)
    }
}
```

`Native<T>` overrides `View::dispatch` to call `backend.native(self.native, env, cx)`. A backend never sees `Text` or `Button` directly; it receives `TextConfig` or `ButtonConfig<C>` with the live `Computed` and `Binding` signals inside. `Native<T>` has no runtime fallback view. Its `body()` is unreachable and panics if called directly, because every backend must realize every native leaf it can receive.

When a subtree needs to intercept a component (for example, to apply a custom button style or plug in a custom realization), it wraps the subtree with `.hooks(...)` (`Hooks<V, H>`). That modifier routes through `Backend::scoped`, decorating the backend with `Hooked<B, H, E>` so every payload below is offered to the active `Hook` list before reaching the inner backend. On statically dispatched paths, each hook's target check folds to a constant at compile time, so unhooked leaves pay zero runtime cost.

### Metadata wrappers

Modifiers that attach attributes without adding a separate control (opacity, transforms, offsets, accessibility properties, environment overrides, lifecycle hooks, capture scopes) wrap their content in `Metadata<T, C>`:

```rust,ignore
// waterui-core, core/src/components/metadata.rs
pub struct Metadata<T: MetadataKey, C> {
    pub content: C,
    pub value: T,
}

pub trait MetadataKey: 'static {}
```

`Metadata<T, C>` keeps its child's concrete type `C` instead of erasing it to `AnyView`. Its `View::dispatch` wraps `self.content` in the backend's `ChildSlot` and calls `backend.metadata(...)`.

Every metadata key is strict. There is no separate ignorable-metadata wrapper: every backend implements every `NativeBackend` metadata method explicitly, either realizing the attribute or intentionally ignoring it in its own code. A custom key that no `NativeBackend` method names lands in `NativeBackend::provided_metadata` (or `provided_metadata_dyn` on an erased path). Unless the backend claims that key as a backend-provided metadata type, it calls `report_unprovided`, which panics in debug builds and logs an error through `tracing` in release builds.

`Retain` is a built-in metadata key that keeps an arbitrary value (such as a watcher guard or subscription) alive for the lifetime of the view it wraps:

```rust
use waterui::metadata::{Metadata, Retain};
use waterui::prelude::*;

struct Guard;

fn with_guard(content: impl View) -> impl View {
    Metadata::new(content, Retain::new(Guard))
}
```

`Retain::resolved` constructs the retained value lazily from the environment the content resolves in, so environment installs on either side of the modifier chain are visible to it.

## Static dispatch and reachability

WaterUI dispatches views statically. `View::dispatch<B: Backend>` resolves composites, native payloads, and metadata wrappers through monomorphized code, and `waterui-backend-core` bridges that trait to backends through `Realize<'_, B>` and `NativeBackend`.

`NativeBackend` declares one required method for each WaterUI component and metadata key, with no default implementations. Feature-gated components are guarded by `waterui_feature` cfgs derived from the application's enabled features. A backend that omits a component fails to compile rather than failing at runtime.

Inside `Realize`, `route_native` and `route_metadata` match the generic payload type against each `NativeBackend` method using `waterui_core::backend::cast`, a `TypeId` check that folds to a constant after monomorphization. Each payload type compiles down to a single direct call to its backend method. Any component method that no view in your application instantiates is never reached, so LTO and linker dead stripping (`--gc-sections`, `-dead_strip`, `/OPT:REF`) drop its implementation from the final binary.

Type erasure happens only at an explicit `AnyView`, reserved for genuinely open runtime sets such as the TypeScript view runtime or an explicit `AnyView::new`. When dispatch hits an `AnyView`, it enters `Backend::erased` (`DynBackend`), expands the erased view's own subtree statically through `Erased`, and hands its leaves back as `ErasedPayload` values matched by `TypeId` at runtime.

Reachability is verified directly on linked release binaries through `.wreach`. Every `NativeBackend` method invokes `mark_reached!("<name>")` from `waterui-meta`, which emits a NUL-terminated static in the `.wreach` section (`__DATA,__wreach` on Apple) without `#[used]` and references it through `core::hint::black_box`. Because the static is not forced live, linker garbage collection removes the marker if and only if it removes the realization code, even when `strip = true` strips the symbol table. Tests inspect `.wreach` on linked release binaries to confirm unused components were actually stripped.

Static monomorphization produces the smallest, fastest release binaries, while debug builds care more about compile time. Enabling the `erased-dispatch` Cargo feature routes `View::dispatch`, `ViewSequence`, `Metadata`, and `Hooks` through `AnyView` so debug builds compile less monomorphized IR. The `water` CLI enables `erased-dispatch` automatically for development builds (`debug` and `optimized` profiles) and leaves it off for release, profiling, and packaging builds. Public types and runtime behavior stay identical either way.

Proc macros that need to pass compile-time facts (such as `#[preview]` coordinates or catalog tables) to the `water` CLI use a sibling linker section in `waterui-meta`, `.wmeta` (`__DATA,__wmeta` in Apple debug builds, `__DWARF,__wmeta,regular,debug` in Apple release builds). See [Library authoring](05-library-authoring.md#conveying-metadata-to-tooling) for the record format.

## Fine-grained updates

Tree dispatch runs once per mounted subtree. After mount, WaterUI does not diff view trees. Each leaf stores the live `Computed` or `Binding` signals from its payload and subscribes directly to them:

```rust
use waterui::prelude::*;

fn counter() -> impl View {
    let count = Binding::i32(0);
    let add = count.clone();

    vstack((
        text!("Count: {count}"),
        button("Add").action(move || *add.get_mut() += 1),
    ))
}
```

When `count` changes, only the text leaf reading it receives a notification. `counter` does not run again, and the surrounding stack is untouched unless the text's new size invalidates layout. That is why snapshotting a signal with `.snapshot()` inside a view body freezes the output: no subscription is created. See [Reactive state](../02-core/02-reactive.md).

On Apple (`AppleBackend`), each realized `NativeLeaf` owns a `KeepAlive` list holding watcher guards and Objective-C targets or delegates. A signal update writes one property on one `NSView` or `UIView`. Dropping the leaf drops its guards in reverse insertion order so watchers disconnect before the platform view is released.

On Hydrolysis (`HydroBackend`), nodes keep their live signals and mark layout or paint dirty when a signal fires. Several interactive widgets (toggles, tabs, progress indicators, segmented controls) record their visual parts once with animated values bound as live Cherenkov operands, so press, hover, and drag retarget those operands in place. The window pump (`refresh_window_scene` in `backends/hydrolysis/src/runner/window.rs`) is still migrating away from re-reading reactive inputs and re-encoding the retained tree on awake frames as more widgets move onto live operands.

Structural changes stay local to the node that owns them. A `Dynamic` host replaces only its own child subtree, and collections such as `VStack::for_each` and `List::for_each` reconcile rows by `Identifiable` id rather than rebuilding siblings. Wrapping a `Vec` in `watch(...)` forces a full subtree rebuild and drops per-row focus and animation state. See [Lists](../03-ui/05-lists.md) and [Conditional views](../03-ui/06-conditional.md).

## Hydrolysis: retained tree, Cherenkov, Filtrate, and HWUI

Hydrolysis is WaterUI's self-drawn backend and its Android backend. It draws controls itself using a style package (`hydrolysis-style`, implemented by crates such as `hydrolysis-m3` and `hydrolysis-glass`) and hosts platform views only for surfaces that cannot be self-drawn, such as a system web view or an `AndroidView`. See [Styling](../03-ui/11-styling.md).

Its render path is split into three stages. First, `HydroBackend` implements `NativeBackend` to build a retained `RenderNode` tree (`src/renderer/tree`) once per window; each awake frame runs `patch` (structural updates), `layout` (re-measuring and re-placing dirty subtrees with cached child placements), and `flush` (recording each node's draw program). Next, every node that draws, places children, clips, or carries a visual effect owns one engine layer through `Mount` (`src/renderer/mount`), which drives live opacity, transform, clip, and backdrop material scopes without tearing down neighboring layers. Finally, `Mount` commits layers through a `LayerTarget` selected by Cargo features at build time:

| Painter | Feature | What it runs |
|---------|---------|--------------|
| Cherenkov GPU (`cherenkov-gpu`) | `gpu` (default) | 2D GPU engine on `wgpu` targeting 120fps (8.33 ms budget) on phones, tablets, and desktops |
| Cherenkov CPU (`cherenkov-cpu`) | `cpu` | Multi-core SIMD rasterizer with full-frame and 16-row banded targets; presents desktop windows via `softbuffer` and links no `wgpu` in `cpu`-only builds |
| Android HWUI | `hwui` (Android only) | Records the layer tree into Android `RenderNode` display lists replayed by the Kotlin host, with text shaped by Android's `StaticLayout` |

Painters combine where useful. Building Hydrolysis with both `gpu` and `cpu` renders on the GPU when a usable hardware adapter exists and falls back to `cherenkov-cpu` when the host has no hardware GPU. On Android, enabling `hwui` alongside `gpu` keeps HWUI as the UI painter while retaining the GPU stack for hosted `GpuView` content; `--no-default-features --features hwui` strips the GPU stack out completely.

On the `hwui` painter, the within-window `Material` levels (`Regular`, `Thick`, `UltraThick`) lower to `RenderNode` backdrop captures at a quarter of device resolution, filtered by the level's color-then-blur `RenderEffect` chain to match the measured Cherenkov treatment. Custom WGSL backdrop shaders (`ChromeMaterial`) have no HWUI pipeline and report a contract violation at mount.

View filters and shader effects run through Filtrate (`graphics/filtrate/`). A `Filter` is pure data describing WGSL stages composed by `cherenkov-shader` and typed as either a `ColorFilter` or a `SpatialFilter`. On GPU targets, Cherenkov and Filtrate's `Executor` run those stages on `wgpu` textures (and on Apple, `waterui-apple` fuses filter chains across views). On `cherenkov-cpu`, supported filters execute across raster bands through Filtrate's CPU lane executor (`lanes` feature); arbitrary GPU-only effects or `GpuView` leaves reaching a CPU-only build report a contract violation at mount.

Hosts own the native event loop directly (Hydrolysis does not use `winit`): Win32 with DirectComposition on Windows, native Wayland and X11 on Linux, `cocoa-ui` AppKit/UIKit on macOS and iOS, the JNI/Kotlin host on Android, `wasm-bindgen`/`web-sys` on the web, and `HeadlessRuntime`/`SemanticRuntime` for tests and offscreen captures. Every host installs a `LocalExecutor` bound to its own loop rather than calling a blocking `start_main_executor`.

## Offscreen view capture (`waterui-capture`)

Backends also support rendering a view offscreen to RGBA pixels through `waterui-capture`. Every backend implements `ViewRenderer` and exposes it from `NativeBackend::offscreen`:

- `ViewRenderer::render_to_rgba<V: View>(&self, view: V, env: &Environment, request: RenderRequest)` is generic over `V`, preserving static dispatch without boxing the view or storing an erased renderer in the environment.
- Before rasterizing, the renderer installs a fresh `ContentLedger` and waits (up to `request.content_deadline()`) for asynchronous content such as decoding images or `Suspense` futures to settle. If content is still pending when the deadline expires, it returns `RenderError::ContentPending` instead of returning a half-drawn frame.
- Application code that needs to capture a view from inside a running app enables the `capture` feature, attaches a typed `CaptureHandle<V>` to the tree with `view.capture(&handle)`, and calls `handle.render_to_rgba(...)` from a handler or async task.

## Stretch axis and measurement

Every leaf and container reports how it expands into spare space through `StretchAxis`:

| Value | Meaning | Example |
|-------|---------|---------|
| `None` | Content-sized | Text, buttons |
| `Horizontal` | Fills width, intrinsic height | Text field, segmented picker |
| `Vertical` | Fills height, intrinsic width | Vertically scrolling container |
| `Both` | Fills all offered space | `Color`, shapes, `List`, `Absolute` |
| `MainAxis` | Fills along the parent stack's main axis | `Spacer` |
| `CrossAxis` | Fills along the parent stack's cross axis | `Divider` |

`stretch_axis` lives on `NativeView`, `SubView`, and `Layout`, not on `View`. Because a `SubView` is a realized node, the stretch axis is derived after `body()` runs with the environment available. A leaf answers from its resolved payload, a container asks its `Layout::stretch_axis(&[StretchAxis])` over its realized children, and layout-transparent wrappers (metadata, padding, background, overlay) forward their content's axis. A composite view never has to declare `stretch_axis` by hand.

A parent negotiates with each `SubView` using `ProposalSize`, independently per axis: `None` asks for the ideal size, `Some(0.0)` for the minimum, `Some(f32::INFINITY)` for the maximum, and `Some(v)` to fit within `v`. The child answers with `ViewDimensions`, obeying `min <= ideal <= max`. `SubView::measure` is pure within one pass and may be called repeatedly with different proposals, so expensive measurements such as text shaping must cache inside the `SubView`, never inside `Layout`. Measurement runs single-threaded on the layout thread.

Layout semantics are frozen as of 0.5.0 (amended at 0.6.0 to add response geometry) and specified normatively in `docs/layout-spec.md`. See [the Layout chapter](../03-ui/02-layout.md) and [The layout engine](03-layout-engine.md) for the full contract.

## Reading a render problem

| Symptom | Where to look |
|---------|---------------|
| Contract violation naming a native payload or metadata key | Debug builds panic with the type name; release builds log through `tracing` and render nothing. Check whether the required facade feature (`map-gpu`, `webview`, `capture`) is enabled or whether a backend-provided view (`AppleView`, `AndroidView`) reached the wrong backend. |
| Value never updates | Search the view body for `.snapshot()`. Pass the signal directly (`text!("{count}")` or `.opacity(fade.clone())`). |
| View stretches or collapses unexpectedly | Check the leaf's `NativeView::stretch_axis` and the enclosing container's allocation rule in [The layout engine](03-layout-engine.md). |
| Frame drops or unexpected bounds | Attach [the inspector](../07-tools/05-inspector.md) to inspect live nodes and bounds, or pass `--env WATERUI_HYDROLYSIS_RENDER_DIAG` with `WATERUI_HYDROLYSIS_RENDER_DIAG=1` to `water run` for periodic Hydrolysis frame-phase diagnostics. |

## Next

[The layout engine](03-layout-engine.md) walks through the proposal protocol, response geometry, and custom `Layout` implementations, and [Backends](04-backends.md) covers how each backend implements `NativeBackend`.
