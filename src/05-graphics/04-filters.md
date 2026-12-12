# Filters and visual effects

> **In this chapter, you will:**
> - Apply blur, brightness, contrast, and dozens of built-in filters to any view via `FilterViewExt`
> - Chain multiple filters in one pass so consecutive color operations compose automatically
> - Drive filter parameters reactively and animate them with springs or easing curves
> - Write a custom post-process shader with `ShaderEffect` or implement `Effect` directly
> - Understand how `effects`, `gpu`, and `cpu` features split portable descriptions from execution

WaterUI's filter system captures the rendered output of a view, runs it through one or more `filtrate` 0.3.0 filter stages, and displays the result. Blurred backdrops, frosted cards, monochrome previews, and distortion effects all take a single modifier call on any existing view.

Filters live behind three Cargo features on `waterui`:

- `effects` enables `FilterViewExt`, `Filtered`, `FilteredView`, `FilterDescription`, and the built-in filter types with zero GPU dependencies. A backend that lowers filters into platform-native primitives only needs `effects`.
- `gpu` (enabled by default) implies `effects` and adds `WithEffect`, `.effect(E)`, `ShaderEffect`, `Effect`, and the `wgpu` `Executor`.
- `cpu` implies `effects` and enables CPU-side execution of filter chains (`AnyEffect::into_cpu`) through Cherenkov's lane executor without `wgpu`.

`FilterViewExt` is in `waterui::prelude::*` whenever `effects` is enabled.

## Quick start

```rust
use waterui::prelude::*;

fn frosted_card() -> impl View {
    text("Hello, World!")
        .blur(10.0)
        .brightness(0.1)
        .contrast(1.2)
}
```

The blur samples neighboring pixels, while brightness and contrast are per-pixel color operations that compose into a single stage after it.

![Filtered gradient card with blur brightness and contrast](../assets/visuals/05-graphics/filter-frosted-gradient.png)

*FilterViewExt applied to a WaterUI view snapshot. [Example source](https://github.com/water-rs/book/tree/main/examples/book-visuals).*

## How a filter reaches the backend

`FilterViewExt` has two core entry points, and every named shortcut builds on the first:

```text
view.filter(F)   F: Reach + RenderTransfer             -> Filtered<V, F>
view.effect(E)   E: filtrate::Effect + RenderTransfer  -> WithEffect<V, E>   (requires `gpu`)
```

A `Filter` is pure data from `filtrate`: a typed chain of WGSL stages and parameters. Calling `view.blur(10.0)` binds the parameter into a reactive slot and wraps the view in `Filtered<V, Blur>`. Calling further shortcuts or `.then(...)` / `.filter(...)` appends to the same chain.

An `Effect` is the GPU runtime trait: it owns `wgpu` pipelines between setup and teardown, reads an input texture, and encodes into an output texture. `view.effect(E)` accepts any `Effect` (such as `ShaderEffect` or a custom struct) and returns `WithEffect<V, E>`.

Both `Filtered` and `WithEffect` lower into the same `FilteredView<C>` leaf, which holds an erased `AnyEffect` and its `ParamGuards`. A backend realizes `AnyEffect` in whichever way fits its architecture:

- GPU execution: move `AnyEffect` to the render thread and call `AnyEffect::build()` to run `filtrate`'s `Executor` for filters or the custom `Effect` directly.
- CPU execution (with `cpu`): call `AnyEffect::into_cpu()` to run portable filter stages on Cherenkov's CPU lane executor.
- Native lowering: inspect `AnyEffect::description()`, which returns `Some(FilterDescription)` listing every stage, flattened parameter value, reactive signal, and auxiliary image. Custom GPU effects return `None` because they have no portable stage description.

The facade re-exports the filter vocabulary under `waterui::graphics::filter_view` and the raw generic filter structs under `waterui::graphics::filter_view::filters`, so app code never depends on `filtrate` directly.

## Built-in filters

Scalar parameters accept `impl IntoSignalF32`, so a literal `10.0`, a `Binding<f32>`, a `Binding<f64>`, or a `Computed<f32>` all work directly. Angle parameters (`hue_rotation`, `motion_blur`, `twirl_distortion`, `vortex_distortion`, `dot_halftone`, `line_halftone`, and `kaleidoscope`) accept `impl IntoSignal<Angle>` (such as `Angle::degrees(90.0)`). Color matrices (`[[f32; 4]; 3]`), perspective quads (`[[f32; 2]; 4]`), and 3x3 / 5x5 convolution kernels also accept reactive signals.

`blur` radius and `gaussian_blur` sigma are measured in logical points (scaled to device pixels by the pipeline); pixel-space effects like `pixellate` operate in pixels.

Color filters transform each pixel independently:

| Method | Parameters | Description |
|--------|------------|-------------|
| `.brightness(amount)` | 1 scalar | `0.0` unchanged; positive brightens |
| `.exposure(ev)` | 1 scalar | Exposure in photographic stops |
| `.contrast(amount)` | 1 scalar | `1.0` unchanged; above `1.0` increases contrast |
| `.gamma(gamma)` | 1 scalar | Gamma curve adjustment |
| `.saturation(amount)` | 1 scalar | `1.0` unchanged; `0.0` fully desaturated |
| `.vibrance(amount)` | 1 scalar | Boosts muted colors more than saturated ones |
| `.grayscale(intensity)` | 1 scalar | `0.0` full color, `1.0` full grayscale |
| `.sepia(intensity)` | 1 scalar | `0.0` none, `1.0` full sepia |
| `.hue_rotation(angle)` | `Angle` | Rotate hue around the color wheel |
| `.invert()` | 0 | Invert RGB channels |
| `.temperature_tint(temp, tint)` | 2 scalars | White-balance adjustment |
| `.highlights_shadows(hi, lo)` | 2 scalars | Recover highlights, lift shadows |
| `.color_matrix(m)` | `[[f32; 4]; 3]` | Arbitrary 3x4 color matrix |
| `.white_point(r, g, b)` | 3 scalars | Color balance from an explicit white point |
| `.tone_curve(shadows, midtones, highlights, gamma, amount)` | 5 scalars | Five-point master tone curve |

Spatial filters sample neighboring pixels or depend on pixel coordinates:

| Method | Parameters | Description |
|--------|------------|-------------|
| `.vignette(radius, softness)` | 2 scalars | Darken toward edges |
| `.lut_color_grade(lut, intensity)` | `LutImage` + 1 scalar | 3D LUT grading from a 2D strip |
| `.blur(radius)` | 1 scalar | Blur by radius in points |
| `.gaussian_blur(sigma)` | 1 scalar | Gaussian blur by standard deviation |
| `.motion_blur(radius, angle)` | scalar + `Angle` | Directional blur |
| `.zoom_blur(amount, x, y)` | 3 scalars | Radial blur around a focal point |
| `.sharpen(amount)` | 1 scalar | Edge sharpening |
| `.unsharp_mask(radius, amount)` | 2 scalars | Classic unsharp mask |
| `.bloom(radius, intensity, threshold)` / `.gloom(...)` | 3 scalars each | Bright-region glow or highlight damping |
| `.sobel()` / `.prewitt()` | 0 | 3x3 edge detection |
| `.median3x3()` | 0 | 3x3 per-channel median denoise |
| `.morphology_min()` / `.morphology_max()` / `.morphology_gradient()` | 0 | 3x3 erosion, dilation, and outline |
| `.convolution3x3(kernel)` / `.convolution5x5(kernel)` | `[P; 9]` / `[P; 25]` | Arbitrary convolution kernels |
| `.pixellate(size)` / `.crystallize(size)` | 1 scalar | Mosaic effects |
| `.edge_work(...)`, `.dot_halftone(...)`, `.line_halftone(...)` | 2 / 4 / 4 | Stylized halftone and ink-edge effects |
| `.kaleidoscope(...)` / `.mirror_tile(...)` | 4 / 2 | Radial kaleidoscope and mirrored tiling |
| `.bump_distortion(...)`, `.pinch_distortion(...)`, `.twirl_distortion(...)`, `.vortex_distortion(...)` | 4 each | Geometric warps around a center |
| `.perspective_transform(quad)` / `.perspective_correction(quad)` | `[[f32; 2]; 4]` | Four-corner perspective warps |
| `.guided_smooth(...)`, `.depth_aware_blur(...)`, `.temporal_denoise(...)`, `.replace_background(...)` | images + scalars | Auxiliary-image smoothing and matting |

Eight zero-parameter photo presets are also available: `.photo_effect_mono()`, `.photo_effect_noir()`, `.photo_effect_chrome()`, `.photo_effect_instant()`, `.photo_effect_fade()`, `.photo_effect_process()`, `.photo_effect_tonal()`, and `.photo_effect_transfer()`.

Multi-image filters take a second image as `FilterImage` (from `waterui::graphics::filter_view`, alongside `LutImage`, `BlendMode`, and `TransitionDirection`): `.blend_with_image(...)`, `.masked_blur(...)`, `.displacement_warp(...)`, `.transition_to_image(...)`, `.swipe_transition_to_image(...)`, `.radial_transition_to_image(...)`, `.zoom_transition_to_image(...)`, and `.displacement_transition_to_image(...)`.

To apply raw `filtrate` filter structs directly (for example, with plain constant values rather than reactive slots), pass them to `.filter(...)` and `.then(...)`:

```rust
use waterui::graphics::filter_view::filters::{Blur, Brightness};
use waterui::prelude::*;

fn soft_and_light() -> impl View {
    text("Soft").filter(Blur(6.0_f32)).then(Brightness(0.1_f32))
}
```

`waterui::graphics::Blur` (at the root of `waterui::graphics`) is a type alias for `filtrate::filters::Blur<Reactive>`, while `waterui::graphics::filter_view::filters::Blur` is the generic struct that accepts plain `f32` constants.

## Chaining and composition

Every shortcut on `FilterViewExt` is also an inherent method on `Filtered` (along with `Filtered::filter` and `Filtered::then`). Chaining any sequence of built-in filters extends one `Chain` without introducing nested captures:

```rust
use waterui::prelude::*;

fn warm_vintage() -> impl View {
    vstack((Red.size(60.0, 40.0), Yellow.size(60.0, 40.0), Purple.size(60.0, 40.0)))
        .brightness(0.05)
        .sepia(0.3)
        .contrast(1.1)
}
```

The shader composer merges consecutive color-only stages into a single fragment pass. When a color run precedes a spatial filter, the composer also exposes a folded plan that evaluates the color math inside the spatial stage's samples. The reference `Executor` materializes each spatial stage into an intermediate texture, whereas Cherenkov can pick folded plans when profitable. Either way, group color adjustments together rather than alternating them with blurs or warps.

## Reactive filters

Pass a `Binding` or `Computed` directly into any filter shortcut. A slider bound to `Binding<f64>` drives `.blur(...)` without rebuilding the wrapped view:

```rust
use waterui::prelude::*;

fn interactive_blur() -> impl View {
    let blur_radius = Binding::f64(0.0);

    vstack((
        hstack((Red.size(50.0, 50.0), Green.size(50.0, 50.0), Blue.size(50.0, 50.0)))
            .blur(blur_radius.clone()),
        slider("Blur radius", &blur_radius).range(0.0..=30.0),
    ))
}
```

Updating `blur_radius` re-renders only the filtered texture; child view state inside the filtered subtree stays intact.

### Animating a parameter

Attach an `Animation` to a signal with `SignalExt::with`. The filter interpolates smoothly between old and new values and keeps the surface dirty until the animation finishes:

```rust
use core::time::Duration;
use waterui::animation::Animation;
use waterui::prelude::*;

fn animated_blur() -> impl View {
    let blur = Binding::f64(0.0);

    vstack((
        hstack((Red.size(50.0, 50.0), Green.size(50.0, 50.0), Blue.size(50.0, 50.0)))
            .blur(blur.with(Animation::spring(180.0, 22.0))),
        hstack((
            button("Sharp")
                .action(|State(blur): State<Binding<f64>>| blur.set(0.0))
                .state(&blur),
            button("Blurred")
                .action(|State(blur): State<Binding<f64>>| blur.set(20.0))
                .state(&blur),
        )),
        text("Eased")
            .blur(blur.with(Animation::ease_in_out(Duration::from_millis(250)))),
    ))
}
```

`Animation::spring(stiffness, damping)` runs until settled; `Animation::ease_in_out(duration)` and other bezier curves run for their fixed duration; `.animated()` from `AnimationExt` uses the platform's default curve.

## Output size

By default, an effect writes to an output texture matching the captured input size. `WithEffect::output_size` and `FilteredView::output_size` override the GPU processing resolution without changing view layout. Both accept `impl IntoSignal<OutputSize>` (`waterui::graphics::OutputSize`, `#[non_exhaustive]`): `OutputSize::MatchInput`, `OutputSize::Scale(f32)`, or `OutputSize::Fixed { width, height }`. `Filtered` itself does not expose `output_size`.

## Custom shaders with ShaderEffect

When built-in filters cannot express an effect (such as CRT scanlines, custom distortion, or a terminal post-process pass), write a WGSL fragment shader and wrap it in `ShaderEffect` (`waterui::graphics::filter_view::ShaderEffect`, requires `gpu`). Define `@fragment fn main`; the effect appends this prelude automatically:

```wgsl
struct ShaderEffectUniforms {
    resolution: vec2<f32>,       // output size in physical pixels
    input_resolution: vec2<f32>, // input size in physical pixels
    time: f32,                   // seconds on the host frame timeline
    time_delta: f32,             // seconds since the previous frame
    frame: u32,                  // host frame sequence
    param_count: u32,
    params: array<vec4<f32>, 4>,
}
@group(0) @binding(0) var input_texture: texture_2d<f32>;
@group(0) @binding(1) var input_sampler: sampler;
@group(0) @binding(2) var<uniform> uniforms: ShaderEffectUniforms;
fn effect_param(index: u32) -> f32;
// VertexOutput { position: vec4<f32>, uv: vec2<f32> }, uv (0,0) is top-left
```

Those identifiers and `shader_effect_vs` are reserved. One `ShaderEffect` supports up to `SHADER_EFFECT_MAX_PARAMS` (16) parameters.

```rust
use waterui::graphics::filter_view::{ShaderEffect, ShaderEffectError};
use waterui::prelude::*;

const SCANLINES: &str = r"
@fragment
fn main(in: VertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(input_texture, input_sampler, in.uv);
    let row = u32(in.position.y);
    let line = select(1.0, 0.0, (row / 2u) % 2u == 1u);
    let flicker = 0.97 + 0.03 * sin(uniforms.time * 50.0);
    let shade = mix(1.0, line, effect_param(0u)) * flicker;
    return vec4<f32>(color.rgb * shade, color.a);
}
";

/// WGSL is validated on the CPU when the effect is built, so a malformed
/// shader fails here with line and column numbers in your own source.
fn scanline_effect() -> Result<ShaderEffect, ShaderEffectError> {
    Ok(ShaderEffect::new(SCANLINES)?.continuous())
}

fn crt(strength: Binding<f64>, effect: ShaderEffect) -> impl View {
    text("日本語 한국어 中文 Hello")
        .effect(effect)
        .param(strength)
}
```

`ShaderEffect::new` validates WGSL on the CPU at construction and returns `Result<ShaderEffect, ShaderEffectError>` (`Parse`, `Validation`, or `MissingEntryPoint`), so malformed shaders never reach the GPU. In real apps, keep `.wgsl` source in a separate file loaded with `include_str!` (see [Shaders](03-shaders.md)), and log runtime shader errors through `waterui::log`.

On the view side, `WithEffect<V, ShaderEffect>` adds two reactive builders:

- `.param(signal)` appends the next parameter (read as `effect_param(n)` after any constants added via `ShaderEffect::param(f32)`) and animates whenever the signal carries an animation.
- `.continuous(flag)` drives continuous frame requests reactively while `flag` is `true` (the reactive counterpart of `ShaderEffect::continuous()`).

A non-continuous shader re-renders only when its input texture or a parameter changes. Device-dependent checks run in `Effect::setup`: a shader referencing `input_sampler` fails with `EffectSetupError::InputNotFilterable` if the host supplies an unfilterable input texture format.

### Implementing Effect yourself

`ShaderEffect` handles single-pass fragment shaders. For multi-pass pipelines, compute shaders, or custom intermediate textures, implement `Effect` (`waterui::graphics::filter_view::Effect`) and pass it to `.effect(...)`:

- `encode_render` is the required render method (not `render`). Record passes into the caller's `wgpu::CommandEncoder` so the host batches multiple effects into one queue submission. Use `TextureViews` (`waterui::graphics::filter_view::TextureViews`) to cache `TextureView` handles keyed by `input.timing().sequence()`.
- `setup` returns `EffectSetupResult` (`Result<(), EffectSetupError>`), and `encode_render` returns `EffectRenderResult` (`Result<bool, EffectRenderError>`), where `Ok(true)` requests another frame.
- `retained_memory` and `trim` are required so hosts can track GPU memory and release recreatable intermediate textures under pressure.

```rust,ignore
use core::future::Future;
use waterui::graphics::filter_view::{
    Effect, EffectContext, EffectInput, EffectOutput, EffectRenderResult, EffectSetupResult,
    RetainedMemory,
};
use waterui::graphics::gpu::wgpu;

struct CustomEffect {
    pipeline: Option<wgpu::RenderPipeline>,
}

impl Effect for CustomEffect {
    fn setup(&mut self, ctx: &EffectContext) -> impl Future<Output = EffectSetupResult> {
        // build pipelines from ctx.device, ctx.input_format, ctx.output_format
        async { Ok(()) }
    }

    fn encode_render(
        &mut self,
        input: &EffectInput,
        output: &EffectOutput,
        encoder: &mut wgpu::CommandEncoder,
    ) -> EffectRenderResult {
        // encode a pass reading input.texture() and writing output.texture()
        Ok(false)
    }

    fn retained_memory(&self) -> RetainedMemory {
        RetainedMemory::default()
    }

    fn trim(&mut self) {}
}
```

Optional trait hooks include `output_size(input_w, input_h)`, `set_redraw_callback`, and `redraw_hint()`. Because a custom `Effect` has no portable `FilterDescription`, only GPU-capable backends can run it.

## Color and alpha contract

Every stage's input, intermediates, and output obey one contract:

- Premultiplied alpha end to end: every stage samples and returns premultiplied color.
- Linear Display P3 working space: texel values are linear Display P3 without implicit gamma encoding. Stages defined in sRGB are wrapped in transfer conversions automatically by the executor.
- `Rgba16Float` intermediates: values round to `f16` at materialization boundaries and preserve extended-range HDR highlights above `1.0` across passes.

Write custom `ShaderEffect` and `Effect` shaders against this exact contract: sample premultiplied linear Display P3 and output premultiplied linear Display P3.

## Writing a backend

A backend that lowers filters natively inspects `AnyEffect::description()` on each `FilteredView`:

- `FilterDescription::params()` returns the flattened current parameter values, and `collect_stages` emits stages in application order with `Placed::param_base` and `Placed::image_base` offsets.
- `visit_signals` yields every reactive parameter as a `FilterSignal` with `index()`, `snapshot()`, and `watch_animated(...)`. Unvisited parameters are constant.
- `visit_links` walks individual filters and `visit_images` walks auxiliary images.

Several `filtrate-core` metadata and error enums (`AuxFormat`, `OperatingSpace`, `ParamSource`, `AuxSource`, `ShapeInput`, `LaneFilterError`, `CpuFilterError`) as well as `OutputSize` are `#[non_exhaustive]`, so include a fallback arm when matching them in backend code.

A GPU backend moves `AnyEffect` to its render thread, calls `AnyEffect::build()`, and retains `FilteredView::guards` for the view's lifetime. A CPU backend uses `AnyEffect::into_cpu()` when `cpu` is enabled. See [Backends](../08-internals/04-backends.md) for how backends realize leaf views.

## Verifying filters

Inspect filter rendering visually rather than asserting raw pixel counts. Inside the WaterUI repository, `filtrate` exports every built-in filter to `/tmp/waterui_filter_gallery/`:

```sh
cargo nextest run -p filtrate --lib -E 'test(gpu_export_filter_gallery_images)' --no-capture
```

The `examples/filter` app in the WaterUI repository demonstrates animated sliders, chained filters, nested filter hosts, and custom `Effect` implementations. See [Testing](../07-tools/03-testing.md) for snapshot workflows.

## Performance notes

- Keep color-only filters adjacent so the composer fuses them into one pass. Spatial filters materialize intermediate textures; `vignette` and `lut_color_grade` count as spatial and break a color-only run.
- Filtering a large view subtree captures that subtree to an offscreen texture before running any stage.
- Animated parameters keep the layer dirty until settled (springs settle automatically; curves run for their duration).
- Hosts call `Effect::trim` under memory pressure to discard recreatable intermediate textures.

## Next

Filters transform existing views. To generate GPU-simulated motion from scratch, continue to [Particle systems](05-particles.md). For standalone fragment shaders, revisit [Shaders](03-shaders.md).
