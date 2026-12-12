# Shaders

> **In this chapter, you will:**
> - Paint a view with a WGSL fragment shader using `shader!` and `ShaderPaintView`
> - Read built-in uniforms and bind reactive parameters with `.param(...)` and `.params(...)`
> - Drive time-based redraws on demand with `.continuous(...)`
> - Convert colors cleanly into WaterUI's premultiplied linear Display P3 working space
> - Post-process any view with `ShaderEffect` and `.effect(...)`, and know when `shaderloom` precompiles static WGSL

WaterUI has two entry points for custom WGSL shaders, depending on whether you are generating new pixels or transforming an existing view:

- `ShaderPaintView` generates pixels from scratch. The fragment shader takes no input texture; it fills the view's rectangle from `uv`, `uniforms.time`, `uniforms.resolution`, and your parameters. Procedural backgrounds, starfields, and plasma belong here.
- `ShaderEffect` transforms pixels. The fragment shader samples a captured view's rendered texture and outputs the filtered result. Scanlines, chromatic aberration, distortion, and color grading belong here.

`ShaderPaintView` and `shader!` require either the `gpu` feature (enabled by default) or the `cpu` feature. `ShaderEffect` requires the `gpu` feature. When you need custom pipelines, vertex buffers, or compute passes, drop down to [`GpuContent` and `GpuView`](02-gpu-surface.md).

Keep shader source in dedicated `.wgsl` files rather than inline Rust string literals so editors can highlight and check them independently.

## Painting a view: `shader!`

```rust,ignore
use waterui::graphics::shader;
use waterui::prelude::*;

fn starfield() -> impl View {
    shader!("starfield.wgsl")
        .continuous(true)
        .size(400.0, 500.0)
}
```

The `shader!` macro loads the WGSL file relative to the calling Rust source file, parses and validates it at compile time against the engine's shader prelude, and expands to a validated `ShaderPaintView`. Invalid syntax, type errors, or a missing `@fragment fn main` fail the Rust build directly with line and column numbers pointing into your `.wgsl` file. The snippet above is marked `ignore` because this book crate has no `starfield.wgsl`; see `examples/starfield` in the WaterUI repository for the runnable example.

A `ShaderPaintView` stretches on both axes, so constrain it with `.size(w, h)`, `.width(..)`, `.height(..)`, or `min_`/`max_` modifiers like any other greedy view (see [layout](../03-ui/02-layout.md)). Give it an accessible name with `.offered_label(...)` (or `.a11y_label(...)`) when it conveys information.

If you load shader source dynamically at runtime, call `ShaderPaintView::new(source)` instead. It runs the same CPU-side `naga` parse and validation pass as `shader!` and returns `Result<ShaderPaintView, ShaderError>`. `ShaderError` (`waterui::graphics::ShaderError`, `#[non_exhaustive]`) reports `Parse`, `Validation`, `MissingEntryPoint`, or `TooManyParams`.

## What your fragment can use

You write only the fragment stage. WaterUI supplies the uniforms, parameter array, helper accessor, and full-screen vertex stage in its prelude:

```wgsl
struct Uniforms {
    time: f32,
    _padding: f32,
    resolution: vec2<f32>,
}
@group(0) @binding(0) var<uniform> uniforms: Uniforms;
@group(0) @binding(1) var<uniform> params: array<vec4<f32>, 16>;

fn shader_param(index: u32) -> f32 {
    return params[index / 4u][index % 4u];
}
```

| Name | Meaning |
| --- | --- |
| `uniforms.time` | Seconds since the view's GPU content was set up |
| `uniforms.resolution` | The render target size in physical pixels |
| `shader_param(index)` / `params` | Your bound scalar parameters, up to 64 floats (`16` `vec4<f32>` slots) |
| `uv` | Fragment position in `[0, 1]`, with `(0, 0)` at the top-left |

The prelude also defines `VertexOutput` and `vs_main` (a single oversized triangle covering the viewport). Those names (`Uniforms`, `uniforms`, `params`, `shader_param`, `VertexOutput`, and `vs_main`) are reserved. Your file defines `@fragment fn main` taking `@location(0) uv: vec2<f32>` (or `in: VertexOutput`):

```wgsl
@fragment
fn main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let pulse = 0.5 + 0.5 * sin(uniforms.time * 2.0);
    let color = vec3<f32>(uv.x, uv.y, pulse);
    return vec4<f32>(cherenkov_linear_srgb(color), 1.0);
}
```

Engine color helpers prefixed with `cherenkov_` and color-space definitions prefixed with `space_` / `SPACE_` are already in scope.

### Aspect-correct coordinates

Because `uv` runs `0..1` independently along both axes, shapes drawn directly from `uv` stretch when the view is not square. Normalize against the aspect ratio first:

```wgsl
let aspect = uniforms.resolution.x / uniforms.resolution.y;
let p = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5);
```

`examples/starfield/src/starfield.wgsl` uses this pattern before layering noise and stars over `p`.

## Color output

Every paint shader writes into the engine's working color space: premultiplied, linear Display P3. Returning raw sRGB shifts both luminance and saturation. Convert with the built-in helpers:

| Helper | Converts |
| --- | --- |
| `cherenkov_linear_srgb(rgb: vec3<f32>)` | Linear sRGB to linear Display P3 |
| `cherenkov_srgb_decode(rgb: vec3<f32>)` | sRGB transfer decode to linear |
| `cherenkov_srgb(color: vec4<f32>)` | Straight-alpha sRGB to premultiplied linear Display P3 |
| `cherenkov_premultiplied_srgb(color: vec4<f32>)` | Encoded premultiplied sRGB to premultiplied linear Display P3 |

Do lighting and mixing math in linear space, convert through `cherenkov_linear_srgb`, and multiply `rgb` by `alpha` if you output translucent pixels.

## Passing parameters

Bind reactive scalar parameters to a `ShaderPaintView` with `.param(value)` or `.params(iter)`. Each argument accepts any `impl IntoSignalF32` (a literal `f32`/`f64`, a `Binding<f32>`, a `Binding<f64>`, or a `Computed`). Changing a parameter updates the shader without rebuilding the view, and a non-continuous shader renders once per change. Up to `SHADER_MAX_PARAMS` (64) parameters are supported; adding more returns `Err(ShaderError::TooManyParams { count, max })`.

```rust
use waterui::graphics::{ShaderError, ShaderPaintView};
use waterui::prelude::*;

fn tunable(
    fragment: &'static str,
    speed: Binding<f32>,
    hue: Binding<f32>,
    running: Binding<bool>,
) -> Result<impl View, ShaderError> {
    Ok(ShaderPaintView::new(fragment)?
        .param(speed)?
        .param(hue)?
        .continuous(running)
        .size(320.0, 240.0))
}
```

Parameters are indexed in the order you add them. Read them in WGSL with `shader_param(index)` (or directly through `params[index / 4u][index % 4u]`):

```wgsl
@fragment
fn main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let speed = shader_param(0u);
    let hue = shader_param(1u);
    let wave = 0.5 + 0.5 * sin(uv.x * 10.0 + uniforms.time * speed);
    return vec4<f32>(cherenkov_linear_srgb(vec3<f32>(wave, hue, 1.0 - wave)), 1.0);
}
```

Signals are covered in [Reactive state](../02-core/02-reactive.md).

## Continuous redraws and reduced motion

`.continuous(signal)` controls whether the shader ticks every frame:

- While the signal is `true`, the view requests another frame after every presented frame so `uniforms.time` advances continuously.
- While the signal is `false` (the default), the shader renders only when a parameter or the view size changes, so the host stays idle otherwise.

Pass `.continuous(true)` for always-on procedural backgrounds, or bind a `Binding<bool>` to pause when off-screen. `ShaderPaintView` also checks `ReduceMotion` from the environment when mounted and automatically suppresses continuous redraws if the user requested reduced motion.

## Post-processing a view: `.effect(...)`

`ShaderEffect` runs a WGSL fragment shader over the captured output of any view. Construct it from WGSL source and attach it with `.effect(...)` from `FilterViewExt` (imported by the prelude):

```rust,ignore
use waterui::graphics::filter_view::{ShaderEffect, ShaderEffectError};
use waterui::prelude::*;

fn scanlines(content: impl View) -> Result<impl View, ShaderEffectError> {
    let shader = ShaderEffect::new(include_str!("crt.wgsl"))?
        .param(0.35)
        .continuous();
    Ok(content.effect(shader))
}
```

`ShaderEffect::param(f32)` adds a constant parameter, and `ShaderEffect::continuous()` marks the effect as time-driven. This `crt.wgsl` darkens alternating pairs of pixel rows by parameter 0 and adds a subtle flicker:

```wgsl
@fragment
fn main(in: VertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(input_texture, input_sampler, in.uv);
    let row = u32(in.position.y);
    let line = select(1.0, 0.0, (row / 2u) % 2u == 1u);
    let flicker = 0.97 + 0.03 * sin(uniforms.time * 50.0);
    let shade = mix(1.0, line, effect_param(0u)) * flicker;
    return vec4<f32>(color.rgb * shade, color.a);
}
```

Effect shaders use a separate prelude with these built-in declarations:

| Name | Meaning |
| --- | --- |
| `input_texture`, `input_sampler` | The captured view texture and a bilinear clamp-to-edge sampler |
| `uniforms.resolution`, `uniforms.input_resolution` | Output and input dimensions in physical pixels |
| `uniforms.time`, `uniforms.time_delta` | Seconds on the host timeline and delta since the previous frame |
| `uniforms.frame`, `uniforms.param_count` | Frame counter (wrapping at 2^32) and number of bound parameters |
| `effect_param(index: u32) -> f32` | Parameters added to the effect, in order |
| `VertexOutput` | `position` (output pixel, top-left origin) and `uv` (input texture coordinates) |

Those names and the vertex entry point `shader_effect_vs` are reserved. Input texels arrive in premultiplied linear Display P3, and your fragment output must stay in the same format.

### Errors surface at construction

`ShaderEffect::new` parses and validates the WGSL on the CPU against core WebGPU capabilities and returns `Result<ShaderEffect, ShaderEffectError>` (`Parse`, `Validation`, or `MissingEntryPoint`), with line and column numbers counted in your source. Only device-specific constraints (such as whether the input format is filterable when your shader uses `input_sampler`) are checked during GPU setup.

For static shaders, propagate errors with `?`. When loading user-supplied shaders at runtime, log rejections through `waterui::log`:

```rust
use waterui::graphics::filter_view::{ShaderEffect, ShaderEffectError};
use waterui::prelude::*;

fn load_effect(source: &str) -> Option<ShaderEffect> {
    match ShaderEffect::new(source) {
        Ok(effect) => Some(effect.param(0.35)),
        Err(error) => {
            waterui::log::error!(%error, "rejected user shader");
            None
        }
    }
}

fn is_missing_entry(error: &ShaderEffectError) -> bool {
    matches!(error, ShaderEffectError::MissingEntryPoint)
}
```

### Reactive parameters

`.effect(...)` returns `WithEffect<V, E>` (`waterui::graphics::WithEffect`). For `ShaderEffect`, `WithEffect::param` accepts any `impl IntoSignalF32` and `WithEffect::continuous` accepts any `impl IntoSignal<bool>`. Both update GPU uniforms without rebuilding the wrapped view. Parameter indices count constants added on `ShaderEffect` first, followed by reactive parameters in call order:

```rust
use waterui::graphics::filter_view::ShaderEffect;
use waterui::prelude::*;

fn crt(
    content: impl View,
    shader: ShaderEffect,
    strength: Binding<f32>,
    running: Binding<bool>,
) -> impl View {
    content.effect(shader).param(strength).continuous(running)
}
```

Changes to `strength` re-render the effect and interpolate along any animation attached to the signal (see [Animation](../06-advanced/01-animation.md)). One `ShaderEffect` holds at most `waterui::graphics::filter_view::SHADER_EFFECT_MAX_PARAMS` (16) parameters in total (constants and signals combined). Adding a seventeenth triggers a contract violation: debug builds panic, while release builds log the error and drop the extra parameter.

## Build-time shader precompilation with `shaderloom`

`ShaderPaintView` and `ShaderEffect` compile dynamic WGSL at runtime through `naga`. When you author custom [`GpuContent`](02-gpu-surface.md) or component crates with static WGSL pipelines, you can eliminate runtime WGSL translation on native backends with `shaderloom` (`0.4.0`), the standalone build-time shader compiler used by WaterUI's own engine and components (`waterui-particle`, `cherenkov-gpu`).

`shaderloom` compiles static `.wgsl` files during `build.rs` into target-native binaries (MetalLib on Apple, DXIL on Windows Direct3D 12, SPIR-V on Linux/Android Vulkan, and validated WGSL for browser WebGPU) and embeds them as a `CompiledShader` constant. Because `waterui`'s shared `GpuRuntime` already requests `shaderloom::required_features(adapter.features())` (`Features::PASSTHROUGH_SHADERS`) when creating its device, precompiled shaders load directly on the engine's `wgpu::Device` via `CompiledShader::create_render_stages` or `create_entry_point`:

```toml
[dependencies]
shaderloom = "0.4"

[build-dependencies]
shaderloom = { version = "0.4", default-features = false, features = ["build"] }
```

Keep `default-features = false, features = ["build"]` in `[build-dependencies]` so the build script compiles `naga` without pulling `wgpu` into the host build.

## Which tool to use

| You want to... | Use |
| --- | --- |
| Fill a rectangle with generated pixels | `shader!` / `ShaderPaintView` |
| Transform the rendered output of an existing view | `.effect(ShaderEffect)` |
| Apply a standard blur, tint, color grade, or warp | Built-in [filters](04-filters.md) |
| Build custom pipelines, buffers, or compute passes | [`GpuContent` and `GpuView`](02-gpu-surface.md) (optionally with `shaderloom`) |

Next: [Filters and visual effects](04-filters.md).
