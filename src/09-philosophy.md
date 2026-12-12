# Philosophy

> **In this chapter, you will:**
>
> - Read the eleven design principles that govern WaterUI's APIs, backends, and reviews
> - Understand what "native" means in WaterUI and how Apple and Hydrolysis divide responsibilities
> - See why fine-grained reactivity, explicit state ownership, and static dispatch are non-negotiable
> - Learn why capabilities start as contracts and why layout and foundations change only deliberately

Every API choice in WaterUI traces back to a concrete set of constraints. Those constraints override short-term convenience during feature design and code review, and they explain why WaterUI's API looks different from both virtual-DOM frameworks and wrapper-heavy cross-platform toolkits. This chapter unpacks the reasoning behind all eleven principles.

## 1. Style is an attribute, not a separate component

`Toggle` covers both switches and checkboxes: `.style(ToggleStyle::Checkbox)` selects a checkbox, while the default `ToggleStyle::Automatic` renders a checkbox on macOS and a switch on iOS and Android. `Picker` covers menus, radio groups, and segmented controls through `.style(PickerStyle::...)`. `List` adapts to context (for example, adopting sidebar presentation inside a `NavigationSplitView` sidebar and inset-grouped sections on iOS).

You choose presentation through `.style(...)`, theme tokens, environment plugins, or the backend's platform default. WaterUI does not define parallel types such as `CheckboxToggle`, `RadioPicker`, or `GroupedList`. Semantic identity stays fixed; presentation belongs to the surrounding context. See [Styling](03-ui/11-styling.md).

## 2. Every backend realizes a component with its platform's look

A component's semantics and API are defined once in Rust, and every backend realizes them through `NativeBackend`. On Apple, `waterui-apple` drives AppKit and UIKit directly through `objc2`: it uses the platform control where that control covers the full semantic, and composes AppKit or UIKit views in Rust otherwise. On Hydrolysis (`hydrolysis`, Android included), the backend draws the component through a style package (`hydrolysis-style`, such as `hydrolysis-m3` or `hydrolysis-glass`).

The `waterui` crate itself is style-agnostic and carries no visual design-language styling. It holds only components delegated to backends (including `Card`, `Badge`, and `Disclosure`), control-flow and async state-routing combinators (`when`, `Suspense`, `ErrorView`), and document-structure lowering to semantic primitives such as Markdown.

A missing OS control is never a reason to drop a component on a platform: the backend builds it. Earlier versions of WaterUI composed components in Rust to avoid writing hand-maintained C FFI bindings for every widget. With `objc2` on Apple and self-drawn Hydrolysis on Android and desktop, backends compose or draw native primitives directly. See [Backends](08-internals/04-backends.md).

## 3. Native means platform-coupled

A native realization projects WaterUI semantics directly into the platform's canonical object model, lifecycle, accessibility, input, graphics, or media pipeline. It may come from the OS or an official platform extension inseparable from it.

Being preinstalled does not make a library native. A package that ships a largely self-contained, portable engine or runtime owning the domain and substantially expanding the dependency closure is not native: ExoPlayer/Media3, WaterKit, Zenwave, Hydrolysis, FFmpeg, GStreamer, Flutter, and React Native all fall outside that label.

Each layer is classified on its own. Using native hardware codecs, protected surfaces, media sessions, or platform controls around an application-owned playback engine does not make that engine native. Likewise, `NativeView` is an internal backend-leaf marker, not proof that a realization is native.

## 4. Apple bridges native; Hydrolysis draws

The Apple backend bridges AppKit and UIKit; Hydrolysis is the self-drawn realization and the Android backend. Neither is a runtime fallback for the other. A broken native bridge is a bug to fix, never a signal to switch renderers silently.

Content that is drawn rather than controlled (particle systems, charts, QR codes) is self-drawn on every backend through `waterui-graphics`, never handed off to a third-party engine called native.

Two media-heavy components show the boundary clearly. Video uses AVPlayer and AVKit on Apple platforms and the browser's `<video>` element on the web (where `video-gpu` is not built); other platforms use WaterUI's WaterKit and GPU-surface player (`waterui-video-gpu`), without ExoPlayer or Media3, while still integrating platform controls, hardware decoders, and media sessions around it ([Media](04-rich/01-media.md)). Maps bridge MapKit on Apple platforms; platforms without an equivalent native map primitive use WaterUI's MapLibre-style vector map (`waterui-map-gpu`) built on Cherenkov and `wgpu` ([Maps](04-rich/02-maps.md)).

Pixel-identical output across platforms is not a goal. Controls look and behave like controls on the host platform.

## 5. Native bridges preserve tree shaking and proportional size

A bridge makes reachable only the platform code and narrow glue needed by the features an application actually uses. Hiding an entire third-party framework behind FFI, reflection, string-keyed service registries, umbrella dependencies, or broad keep rules roots the dependency graph and defeats Cargo feature pruning, linker dead stripping, and Android's R8 shrinker.

Disabling a feature removes its Rust code, platform code, resources, and transitive dependencies from the shipped artifact. Backend dependencies stay feature-granular, and adding a runtime dependency requires measuring before-and-after release artifact sizes on every affected package format.

### Static dispatch and reachability

The framework's own architecture enforces the same proportionality. View trees resolve through monomorphized `View::dispatch` and `NativeBackend` calls, so LLVM inlines across composites and the linker strips unreachable component code. Type erasure (`AnyView`) appears only where the view set is genuinely open at runtime (such as the TypeScript runtime or an explicit `AnyView::new`). Which backend, style, or engine draws a component is fixed at build time by Cargo features, dependencies, or static backend decorators (`.hooks(...)`), never by runtime `Environment` tables or string registries, so missing or conflicting capabilities fail to compile rather than failing when a screen opens.

Reachability is verified directly on linked release binaries through `.wreach` linker markers (`waterui-meta`), never guessed from symbol names. Properties determined by the realized tree, such as `StretchAxis`, are read from realized `SubView` nodes instead of being declared and forwarded by hand through every composite wrapper. Development builds enable `erased-dispatch` to keep monomorphized compile times down while preserving public types and runtime behavior; release builds never carry it.

See [How WaterUI renders](08-internals/01-rendering.md) for how dispatch and `.wreach` work under the hood.

## 6. Default appearance is the framework's job

Backends read semantic theme tokens (`Foreground`, `Background`, `Surface`, `SurfaceVariant`, `Border`, `Accent`, `MutedForeground`, `TertiaryForeground`, `DisabledForeground`, `AccentForeground`, `AccentContainer`, `Tertiary`, `TertiaryContainer`, `SelectionContainer`, `SelectionForeground`, `UnemphasizedSelection`, `Error`, `ErrorForeground` in `waterui::theme::color`) instead of hard-coding `.label`, `.systemBackground`, or `NSColor.windowBackgroundColor`. Platform colors enter through the theme the backend installs into the environment.

Plain view code with zero extra modifiers should produce platform-correct output in both light and dark modes. If app code has to reach into backend details just to get sensible defaults, that is a backend bug and gets fixed in the backend.

## 7. Unsupported means only the platform could supply it

A capability is explicitly unsupported on a platform only when it depends on an asset or service that the OS alone can supply and that platform does not have. Apple's `SfSymbol` is the canonical example: Apple OSes ship the SF Symbols catalog, while Android has no equivalent OS icon catalog. `SfSymbol` is compile-time absent on non-Apple targets; portable code uses an icon-set crate (`waterui-icons-lucide`, `waterui-icons-material-icon`, `waterui-icons-fontawesome7`) rather than bundling a Material font and pretending it is a system icon. See [Icons](03-ui/12-icons.md).

A missing widget is never an "unsupported capability": the backend implements it per Principle 2. Genuinely unsupported platform capabilities are documented and fail at compile time or via explicit contract violations, never behind silent fallbacks.

## 8. Fine-grained reactivity is non-negotiable

WaterUI updates UI through precise per-`Binding` and per-`Computed` subscriptions. There is no virtual DOM, no structural tree diff, and no reconciliation pass over unchanged widgets:

```text
Binding<i32> changes from 0 to 1
  |
  v
Computed<Str> = "Count: 1"   (only this signal recomputes)
  |
  v
text leaf's content           (only this node updates)
```

Update cost scales with the number of affected signals, not the size of the view tree. Collections propagate targeted mutations by `Identifiable` id rather than diffing old and new row trees.

APIs over dynamic state accept signals (`impl IntoSignal<T>`, `impl Signal<Output = T>`, `&Binding<T>`, or `IntoSignalF32` for `f32`) so callers never have to reach for `watch(...)` just to animate or update a property. Any API that forces a structural subtree rebuild on a scalar value change is rejected.

`Dynamic::watch` is an escape hatch that discards state owned inside the replaced subtree. Prefer direct reactive bindings:

```rust,ignore
text!("{status}")                           // reactive formatted text
Photo::new(url).blur(blur.clone())          // reactive filter parameter
VStack::for_each(rows.clone(), row_view)    // identity-tracked collection
```

(`Photo` requires the `image` feature; `.blur` requires `effects`, which `gpu` enables.)

Never call `.snapshot()` inside a view body: it reads once at construction time and never subscribes. See [Reactive state](02-core/02-reactive.md).

## 9. React-style local state slots are forbidden

Component identity and state are never inferred from body call order. WaterUI has no renderer-provided local state slots, hook cursors, or body-position state stores, and backends never implement them.

Mutable UI state is an explicit `Binding`, `Computed`, or `impl Signal` owned at the right semantic level and passed into views. Because `View::body(self, env)` consumes `self` by value, recreating a view inside `when(...)` or `watch(...)` initializes a fresh instance. If state needs to survive that rebuild, lift the `Binding` to the owner above the branch. See [The View trait](02-core/01-view.md).

## 10. Foundations change only with deliberate approval

`waterui-core`, the foundational animation, reactivity, and layout primitives, and the shared backend contracts (`waterui-backend-core`) do not churn opportunistically. External frameworks are evidence for values and behavior, never justification to import another abstraction model into WaterUI's core.

### Layout is frozen

The layout system (the proposal protocol, `StretchAxis`, stack sizing and allocation, every container in `waterui-layout`, and backend leaf contracts) is frozen as of 0.5.0 and normatively specified in `docs/layout-spec.md`, with a single major-version amendment at 0.6.0 adding response geometry. Layout and gestures behave identically across every backend; typesetting (shaping, line breaking, and line metrics) belongs to each platform's text leaf.

Any disagreement between `docs/layout-spec.md` and code is a bug in the code. Changes to layout semantics require a major-version maintainer decision and are gated mechanically in CI by `.github/workflows/layout-decision.yml`. See [The layout engine](08-internals/03-layout-engine.md).

## 11. Capabilities are contracts first

Every new capability starts as a general contract: a trait that providers implement (`XContent` when drawing directly, `XSource` when supplying external frames) paired with a view leaf realized once by every backend (`GpuContent` -> `GpuView`, `AppleContent` -> `AppleView`, `AndroidContent` -> `AndroidView`).

A chart, a CEF browser page, a barcode, or a MapKit map is simply an implementer of its contract. Backends never special-case a provider by type name, `Environment` key, or string registry, and providers never reach into backend internals. If a provider does not fit the contract, redesign the contract rather than adding an exception.

## Supporting habits

A few engineering habits reinforce these eleven principles across the codebase.

WaterUI fails fast on broken invariants. Contract violations panic in debug builds and log through `tracing` in release builds (returning a documented safe behavior instead of crashing an app in production), while CLI commands, tests, and build scripts abort immediately on invalid input. Silent defaults only hide bugs and delay diagnosis; see [Error handling](06-advanced/04-error-handling.md).

Reactivity models signals rather than event streams. UI elements always have a current value, and late subscribers need that value immediately, so `Binding<T>` and `Computed<T>` represent time-varying values directly: `snapshot()` reads the current state, and `watch(...)` subscribes to future updates.

Everything stays in Rust from application logic and reactive state down through layout and backend realizations, leaving only thin platform hosts (a Swift embedding package, an Android Kotlin host) beside their crates. The same view tree flows through `waterui-apple` and `hydrolysis` unchanged while adapting to its host: `StretchAxis::MainAxis` adapts to its parent stack, `Foreground` resolves through the platform theme, and semantic font slots resolve to the host's typography scale.

## Checklist for contributors

1. Keep style as an attribute (`.style(...)` or theme tokens) rather than adding parallel component types.
2. Define semantics once in Rust and realize them per backend through `NativeBackend`.
3. Keep bridges and features proportional; verify unused features strip out.
4. Read defaults from theme tokens and fix bad defaults in backends, not in view code.
5. Accept `impl IntoSignal<T>` / `impl Signal<Output = T>` / `&Binding<T>` and own state explicitly without renderer slots.
6. Enforce invariants in the type system with generics and traits rather than enums, string keys, or runtime erasure.
7. Never degrade a public trait for object safety; hide `dyn` shims privately when erasure is truly needed.
8. Express new capabilities as general contracts (`XContent` -> `XView`), never backend special cases.
9. Fail fast on contract violations; treat frozen layout and core foundations as deliberate major-version boundaries.

To apply these principles to your own crate, continue with [Library authoring](08-internals/05-library-authoring.md).
