# GPU content with GpuView

> **In this chapter, you will:**
> - Implement `GpuContent` (`setup`, `update`, and `render`) to draw directly with `wgpu` inside a view
> - Host GPU content with `GpuView`, pass reactive parameters via `.params(...)`, and wire input, frame hooks, and accessibility
> - Wake the host with `RedrawHandle`, handle device loss with `DeviceLoss`, and choose HDR or SDR presentation
> - Present externally produced GPU frames (video decoders, cameras, compositors) with `ExternalFrameView`
> - Capture frames headlessly with `GpuRuntime::render_content` and `OffscreenRenderer::render_drawing`

[Canvas](01-canvas.md) and [shaders](03-shaders.md) cover most custom drawing. When you need direct `wgpu` control (custom render pipelines, compute passes, instanced draws, or a 3D viewport), implement `GpuContent` and mount it inside a `GpuView`. The engine owns the device and composites your texture as an ordinary layer, so a GPU view sits beside text and buttons, accepts layout modifiers, and clips and animates like any other view.

`GpuView` and `GpuContent` require the `gpu` feature of `waterui`, which is enabled by default.

## Architecture

```text
your code (impl GpuContent) <-> GpuView <-> backend
                                              |
                               engine device + queue (wgpu 31)
                                              |
                              texture composited as a layer
```

Your content never owns a swapchain. Each frame, the engine hands you an offscreen texture (`frame.texture()` / `frame.view()`), you encode commands into it, and the engine composites the result.

Because `GpuContent` runs on the render thread, the trait requires `Send + 'static`. Reactive UI state crosses from the UI thread through `GpuView::params(...)` into `GpuContent::update(...)` over a lock-free single-slot mailbox. You do not need to rig up your own mutexes or atomics just to pass parameters.

Each `GpuView` owns one `GpuContent` instance for its mounted lifetime. When a parent rebuild replaces the view, the old content drops and the new view constructs a fresh instance. Keep GPU resources inside the content struct rather than stashing them in process-global caches.

## wgpu and bytemuck come from the facade

WaterUI currently links `wgpu` 31. Any crate implementing `GpuContent` must use the exact `wgpu` and `bytemuck` versions the facade links, or the device and texture types will not unify. Import both through `waterui::graphics::gpu`:

```rust,ignore
use waterui::graphics::gpu::bytemuck;
use waterui::graphics::gpu::wgpu;
```

The low-level `backend` module inside `waterui-graphics` (along with `cherenkov*` and `filtrate` internals) is deliberately omitted from `waterui::graphics` so engine upgrades stay decoupled from the top-level `waterui` API.

## The GpuContent trait

```rust,ignore
pub trait GpuContent: Send + 'static {
    type Params: Send + 'static;

    fn setup(&mut self, gpu: &Context<'_>);
    fn render(&mut self, frame: &mut Frame<'_>);

    // Everything below has a default.
    fn update(&mut self, _params: Self::Params) {}
    fn is_opaque(&self) -> bool { false }
    fn intrinsic_size(&self) -> Option<Size> { None }
    fn measure(&self, proposal: ProposalSize) -> ViewDimensions { /* intrinsic size or fill */ }
    fn preferred_surface_hdr(&self) -> Option<bool> { None }
}
```

`Params`, `setup`, and `render` are the three required items:

- `type Params` declares the parameter value delivered from the UI thread to `update`. Set `type Params = ();` for content without reactive inputs; `GpuView::new(content)` then implements `View` directly. When `Params` is another type, `GpuView` does not implement `View` until you bind a signal with `.params(signal)`, so missing bindings fail at compile time.
- `setup` runs on the render thread before the first `render`, and runs again on every replacement device after a device loss. Rebuild every pipeline, buffer, bind group, and texture here and replace anything created on an earlier device.
- `update` receives the initial parameter snapshot after `setup` and before the first `render`, receives the latest value again after a device-loss re-setup, and runs before the next `render` whenever the bound signal changes. Multiple changes between frames coalesce to the latest value and wake an idle host automatically.
- `render` draws one frame into `frame.texture()`. Call `frame.request_redraw()` (or `frame.request_redraw_at(rate)`) when your content animates and needs another frame. Without a redraw request or a parameter change, the view stays idle.
- `is_opaque` tells the engine it can skip blending underneath the layer when every pixel you write has alpha `1.0`.
- `intrinsic_size` and `measure` govern layout in logical points. With `intrinsic_size() == None`, the view stretches on both axes; with `Some(size)`, it takes that fixed size. Override `measure` when dimensions resolve asynchronously (such as a video decoder learning stream dimensions after startup). `measure` runs on every layout pass and must not touch GPU state.

`GpuView::new` reads `is_opaque` and `intrinsic_size` once at construction. `measure` and `preferred_surface_hdr` are queried dynamically on the live content whenever needed.

### Context

`setup` receives `&Context<'_>` with getters for the engine's device handles:

| Getter | Returns |
| --- | --- |
| `instance()`, `adapter()` | The `wgpu::Instance` and `wgpu::Adapter` behind the device |
| `device()`, `queue()` | The engine's `wgpu::Device` and `wgpu::Queue` |
| `format()` | The `wgpu::TextureFormat` of the target texture (`Rgba16Float`) |
| `redraw()` | A `&RedrawHandle` that wakes the host from any thread |

### Frame

`render` receives `&mut Frame<'_>` with accessor methods:

| Method | Meaning |
| --- | --- |
| `device()`, `queue()` | The engine's device and queue |
| `texture()`, `view()` | The render target texture and a full `TextureView` of it |
| `format()` | The render target's `TextureFormat` |
| `width()`, `height()`, `size()` | The texture extent in physical pixels |
| `scale()` | Physical pixels per logical point |
| `elapsed()`, `delta()` | `Duration` since the first rendered frame and since the previous frame |
| `presentation_time()` | Target presentation instant when the platform reports one |
| `request_redraw()`, `request_redraw_at(rate)` | Ask for another frame after this one (at `FrameRate::FAST` or a specific `FrameRate`) |
| `set_source_rate(Option<FrameRate>)` | Declare or clear a latched non-redrawing source cadence |

Drive animation from `frame.elapsed()` and `frame.delta()` rather than wall-clock reads of your own.

The target texture is always `Rgba16Float` in premultiplied, extended linear Display P3, where `1.0` is reference white. Write linear colors premultiplied by alpha; do not apply sRGB gamma encoding yourself.

## A first view

This example clears the target to a color that pulses over time and shifts horizontally with the pointer. The pointer's x coordinate flows from `on_input` into a `Binding<f32>`, which `GpuView::params` delivers to `Pulse::update`:

```rust
use waterui::graphics::gpu::wgpu;
use waterui::graphics::gpu::{Context, Frame};
use waterui::graphics::{GpuContent, GpuView, SurfaceInputEvent};
use waterui::prelude::*;

struct Pulse {
    pointer_x: f32,
}

impl GpuContent for Pulse {
    type Params = f32;

    fn setup(&mut self, _gpu: &Context<'_>) {}

    fn update(&mut self, pointer_x: f32) {
        self.pointer_x = pointer_x;
    }

    fn render(&mut self, frame: &mut Frame<'_>) {
        let logical_width = frame.width() as f32 / frame.scale();
        let hue = (self.pointer_x / logical_width).clamp(0.0, 1.0);
        let wave = (frame.elapsed().as_secs_f32() * 2.0).sin() * 0.5 + 0.5;

        let mut encoder = frame
            .device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("pulse"),
            });
        {
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("pulse"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: frame.view(),
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: f64::from(hue * wave),
                            g: f64::from(0.2 + 0.3 * wave),
                            b: f64::from((1.0 - hue) * wave),
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
        }
        frame.queue().submit([encoder.finish()]);
        frame.request_redraw();
    }

    fn is_opaque(&self) -> bool {
        true
    }
}

pub fn pulse_view() -> impl View {
    let pointer_x = Binding::f32(0.0);
    let writer = pointer_x.clone();

    GpuView::new(Pulse { pointer_x: 0.0 })
        .params(pointer_x)
        .on_input(move |event| {
            if let SurfaceInputEvent::PointerMove { position } = event {
                writer.set(position.x as f32);
            }
        })
        .offered_label(Str::from("Pulse"))
        .offered_value(Str::from("A color field that follows the pointer"))
        .size(400.0, 300.0)
}
```

`Frame` here is `waterui::graphics::gpu::Frame` (also re-exported as `waterui::graphics::Frame`). The `.size(...)` modifier returns the layout type `waterui::layout::frame::Frame`, which you do not need to import.

### A real pipeline

Most GPU views build pipelines in `setup`, store them in struct fields, and draw with them in `render`. Keep WGSL in a separate `.wgsl` file and load it with `include_str!`. Configure the color target against `gpu.format()`:

```wgsl
// triangle.wgsl
@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    var corners = array<vec2<f32>, 3>(
        vec2<f32>(0.0, 0.7),
        vec2<f32>(-0.7, -0.7),
        vec2<f32>(0.7, -0.7),
    );
    return vec4<f32>(corners[index], 0.0, 1.0);
}

@fragment
fn fs_main() -> @location(0) vec4<f32> {
    return vec4<f32>(0.95, 0.45, 0.2, 1.0);
}
```

```rust,ignore
use waterui::graphics::GpuContent;
use waterui::graphics::gpu::wgpu;
use waterui::graphics::gpu::{Context, Frame};

#[derive(Default)]
struct Triangle {
    pipeline: Option<wgpu::RenderPipeline>,
}

impl GpuContent for Triangle {
    type Params = ();

    fn setup(&mut self, gpu: &Context<'_>) {
        let device = gpu.device();
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("triangle"),
            source: wgpu::ShaderSource::Wgsl(include_str!("triangle.wgsl").into()),
        });
        self.pipeline = Some(device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("triangle"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: gpu.format(),
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        }));
    }

    fn render(&mut self, frame: &mut Frame<'_>) {
        let Some(pipeline) = &self.pipeline else {
            return;
        };
        let mut encoder = frame
            .device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("triangle"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("triangle"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: frame.view(),
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.draw(0..3, 0..1);
        }
        frame.queue().submit([encoder.finish()]);
    }
}
```

The `Option` field is only there because `setup` runs after construction. Upload uniforms with `frame.queue().write_buffer(&buffer, 0, bytemuck::cast_slice(&values))` using plain-old-data types like `[f32; 4]` or structs deriving `bytemuck::Pod` and `bytemuck::Zeroable`.

## GpuView

`GpuView::new(content)` constructs the view, which lowers to a native backend leaf mounted on an engine layer:

| Method | Purpose |
| --- | --- |
| `params(signal)` | Bind a reactive signal of `T::Params` delivered to `GpuContent::update` |
| `on_input(handler)` | Receive pointer, keyboard, IME, and scroll events as `&SurfaceInputEvent` |
| `on_frame(hook)` | Run a UI-thread closure once per visible frame before content renders |
| `on_ime_caret(query)` | Return `Option<waterui::graphics::gpu::Rect>` in logical view-local points for IME panels |
| `on_cursor_style(query)` | Return `Option<waterui::cursor::CursorStyle>` for the pointer to show while hovering the view |
| `offered_label(text)` | Default accessibility name (overridden by `.a11y_label(...)`) |
| `offered_value(text)` | Default accessibility value (overridden by `.a11y_value(...)`) |
| `prefer_hdr_surface()` / `prefer_sdr_surface()` | Override the dynamic-range preference for this view |

Set `offered_label` (or an outer `.a11y_label`) on every GPU view. A raw texture carries no semantic structure for screen readers on its own.

Calling `on_input` is what opts the view into raw input routing. `on_input`, `on_frame`, `on_ime_caret`, and `on_cursor_style` accept plain `Fn` closures (no `Send` bound) that run on the UI thread, while `GpuContent` runs on the render thread. `on_frame` pauses automatically while the host reports the view hidden, which fits UI-thread producers that only need to tick while visible. The cursor query is consulted only while the pointer hovers a view that takes input: a view without `on_input` never becomes an input target, so `on_cursor_style` is never asked.

### Layout

Without an `intrinsic_size`, a `GpuView` stretches on both axes. Constrain it with standard layout modifiers:

```rust
use waterui::graphics::{GpuContent, GpuView};
use waterui::prelude::*;

fn fixed(content: impl GpuContent<Params = ()>) -> impl View {
    GpuView::new(content).size(400.0, 300.0)
}
```

## Input

`on_input` receives `&SurfaceInputEvent` and returns either `()` (treated as `SurfaceInputHandling::Ignored`) or `SurfaceInputHandling` (`waterui::graphics::input::SurfaceInputHandling`). Returning `SurfaceInputHandling::Handled` tells the host backend to skip default platform menu and shortcut dispatch (such as `Cmd+W` on macOS) so the surface receives the shortcut exclusively.

Every position is logical and surface-local: `(0, 0)` is the view's top-left corner in logical points, independent of display scale or window placement.

| Variant | When |
| --- | --- |
| `Resize { size, scale }` | Before the first frame, and whenever logical size or scale changes |
| `Focus(bool)` | Keyboard focus entered or left; key, text, and composition events arrive only while focused |
| `Modifiers(Modifiers)` | The modifier chord changed without a key event |
| `PointerMove { position }` | The pointer moved over the view, or anywhere while it holds press capture |
| `PointerButton { pressed, button, position, click_count }` | A button went down or up; `click_count` is a `NonZeroU32` multi-click count |
| `Scroll { position, delta_x, delta_y, unit, phase }` | Wheel or trackpad scroll, with `ScrollUnit` and `ScrollPhase` |
| `Key { pressed, key, code, modifiers, repeat }` | Raw key press or release |
| `TextInput(Str)` | Committed text to insert |
| `Paste(Str)` | The platform paste command with clipboard text |
| `CompositionStart`, `CompositionUpdate { text, caret }`, `CompositionCommit(text)`, `CompositionCancel` | Input-method composition lifecycle |

Key events follow the W3C UI Events model through `keyboard-types`: `Key` is the logical value, `Code` is the physical key, and `Modifiers` is the held chord. All of these, along with `NamedKey`, `GesturePhase`, `ScrollUnit`, `ScrollPhase`, `SurfacePointerButton`, and `SurfaceInputHandling`, are exported under `waterui::graphics::input` (and most directly under `waterui::graphics`).

Text entered through an IME arrives via composition events or `TextInput`, not `Key`, so text-editing surfaces handle both. If you only need taps or drags, prefer the gesture modifiers in [gestures](../06-advanced/02-gestures.md); reserve `on_input` for raw interactive surfaces such as editors, terminals, or games.

## Waking the host and device loss

### RedrawHandle

A frame renders when the view is dirty, when `render` calls `frame.request_redraw()`, when a bound `.params(...)` signal updates, or when a `RedrawHandle` fires. `RedrawHandle` is cheap to clone and `Send + Sync`, so a decoder thread, network task, or simulation worker can wake the view as soon as new data arrives:

```rust,ignore
use waterui::graphics::RedrawHandle;

fn setup(&mut self, gpu: &Context<'_>) {
    let redraw: RedrawHandle = gpu.redraw().clone();
    // `worker` is your own producer; it runs the closure after each new sample.
    self.worker.on_new_data(move || redraw.request_redraw());
}
```

Requesting a redraw while one is already scheduled is a no-op. A handle only wakes the mounted view instance that created it; once the view unmounts, old handles become no-ops. `RedrawHandle::new(wake)` constructs a handle from a closure for hosts and tests.

### DeviceLoss

Drivers can reset or lose a GPU device at runtime. `GpuRuntime` tracks device lifetimes by generation (`SharedGpuContext::generation()`) and attaches a `DeviceLoss` handle (`waterui::graphics::DeviceLoss`) to every device it opens via `DeviceLoss::observe(&device)`.

For ordinary `GpuContent`, recovery is automatic: the runtime rebuilds the shared device, calls `GpuContent::setup` on the new device, re-delivers the latest `.params(...)` snapshot to `update`, and resumes rendering. If you run background worker threads that hold their own `wgpu` buffers or import textures off the frame path, clone `SharedGpuContext::device_loss()` and check `loss.is_lost()` (or inspect `loss.reason()`) so those threads stop submitting to a dead device immediately instead of waiting for the next frame.

## HDR and SDR

Content and views can express a dynamic-range preference for their presentation surface:

- `GpuContent::preferred_surface_hdr` returns `Some(true)` for HDR, `Some(false)` for SDR, or `None` (default) to follow the host's policy.
- `GpuView::prefer_hdr_surface()` and `prefer_sdr_surface()` override the content's preference for that view.

This choice affects the presentation target, not the `Frame` texture you draw into. Your render texture stays `Rgba16Float` in extended linear Display P3 either way, where values above `1.0` represent HDR highlights above reference white.

## Frames produced elsewhere

Video decoders, cameras, and compositor-backed web views already hold pixels in GPU memory (`IOSurface`, `AHardwareBuffer`, dmabuf, or shared textures via `wgpu-external-frame`). `ExternalFrameView` presents those frames in place with zero copy and no custom draw pass: the engine samples the frame's planes directly, converts `Y'CbCr` into the working space from the frame's color metadata, and orders reads behind the frame's GPU sync primitives.

Implement `ExternalFrameSource` on the UI-thread producer. When the host creates (or rebuilds) the layer, it calls `start(&mut self, output: FrameOutput)` with a cloneable, native-`Send` `FrameOutput` handle that your background producing thread publishes through:

```rust
use std::sync::mpsc::{Receiver, Sender};

use waterui::graphics::gpu::interop::ExternalFrame;
use waterui::graphics::gpu::wgpu::Device;
use waterui::graphics::{ExternalFrameSource, ExternalFrameView, FrameOutput};
use waterui::prelude::*;

struct Stream {
    // Hands each output to the producing thread.
    outputs: Sender<FrameOutput>,
}

impl ExternalFrameSource for Stream {
    // Called on the UI thread once the host builds the layer, and again
    // with a fresh output on the replacement device after a device loss.
    fn start(&mut self, output: FrameOutput) {
        let _ = self.outputs.send(output);
    }

    fn is_opaque(&self) -> bool {
        true
    }
}

// The producing thread's loop. `next_frame` imports the next frame's planes
// onto the given device and returns `None` when the stream ends.
fn produce(
    outputs: Receiver<FrameOutput>,
    mut next_frame: impl FnMut(&Device) -> Option<ExternalFrame>,
) {
    for output in outputs {
        loop {
            let Some(frame) = next_frame(output.device()) else {
                return;
            };
            if output.present(frame).is_err() {
                // `RetiredOutput`: this host is gone. Wait for the next output.
                break;
            }
        }
    }
}

pub fn stream_view(outputs: Sender<FrameOutput>) -> impl View {
    ExternalFrameView::new(Stream { outputs })
        .offered_label(Str::from("Live stream"))
}
```

How `ExternalFrameSource` and `FrameOutput` behave:

- Frames pass through a single-slot mailbox. `FrameOutput::present` replaces any undrained frame and drops it immediately so its planes return to your pool; register a callback with `ExternalFrame::on_release` to recycle pooled buffers when the host finishes reading them.
- Always import planes onto `output.device()` (or `output.shared_device()` for low-level importers). Once a layer tears down or loses its device, `present` returns `Err(RetiredOutput)` (`waterui::graphics::gpu::RetiredOutput`) so your producer stops using that output.
- Sources without an inherent resolution (such as a browser compositor) query `output.presented_size()` to render at the exact physical pixel extent and scale of the layer. It returns `None` until the first host pass runs.
- Video streams can declare their natural frame cadence with `output.set_source_rate(Some(FrameRate::fixed(24.0)))` (and `None` when paused) so the host scheduler matches the stream cadence without extra wakes.
- `ExternalFrameView` provides the same view hooks as `GpuView`: `on_input`, `on_frame`, `on_ime_caret`, `on_cursor_style`, `offered_label`, `offered_value`, `prefer_hdr_surface`, and `prefer_sdr_surface`. Because frames stretch to the view's bounds, override `ExternalFrameSource::measure` if you need to preserve aspect ratio.

In most applications you will not implement `ExternalFrameSource` by hand; media and camera views build on it directly (see [media](../04-rich/01-media.md)).

## Capturing pixels headlessly

Live rendering paths never read GPU textures back to CPU memory. Pixel readback is a separate, explicit API meant for visual tests, previews, and exports.

### GPU content

`GpuRuntime::render_content` renders an owned parameterless `GpuContent` (`Params = ()`) for one frame into an offscreen target and returns `Result<OffscreenImage, HostedLayerError>`:

```rust
use waterui::graphics::gpu::GpuRuntime;
use waterui::graphics::{GpuContent, OffscreenSize};

fn capture(
    runtime: &GpuRuntime,
    content: impl GpuContent<Params = ()>,
) -> Result<(), Box<dyn std::error::Error>> {
    let size = OffscreenSize::try_from_pixels(800, 600).ok_or("zero-sized capture")?;
    let image = runtime.render_content(content, size, 2.0)?;
    image.save_png("capture.png")?;
    Ok(())
}
```

`GpuRuntime::new()` is an async constructor that opens a device and returns `Err(GpuRuntimeError)` when no supported adapter exists. On native targets `render_content` blocks on the frame (with `render_content_async` available when you want a future); on `wasm32`, `render_content` is `async`.

### Drawings

`OffscreenRenderer` renders reusable [`Drawing`](01-canvas.md#reusable-drawings) recordings offscreen and reports failures as `OffscreenError`:

```rust
use waterui::canvas::Drawing;
use waterui::graphics::{OffscreenImage, OffscreenRenderer, OffscreenSize};

fn capture_drawing(drawing: &Drawing) -> Result<OffscreenImage, Box<dyn std::error::Error>> {
    let renderer = OffscreenRenderer::new()?;
    let size = OffscreenSize::try_from_pixels(512, 512).ok_or("zero-sized capture")?;
    Ok(renderer.render_drawing(drawing, size)?)
}
```

`render_drawing` scales `drawing.size()` points to fill `size` physical pixels. On `wasm32`, both `OffscreenRenderer::new` and `render_drawing` are `async`.

For hosts without a GPU, enable the `cpu` feature on `waterui` (`features = ["cpu"]`) and build a CPU rasterizer with `OffscreenRenderer::cpu()`.

### OffscreenImage

`OffscreenImage` stores straight-alpha sRGB8 pixels in row-major order. The engine reads back premultiplied linear Display P3 floats, and `OffscreenImage::from_readback` unpremultiplies them, converts to sRGB, and clips out-of-gamut values. Inspect pixels with `width()`, `height()`, `rgba8()`, `premultiplied_rgba8()`, and `pixel(x, y)`, or write PNG files with `save_png` (enabled with the `image` feature). Judge renders visually rather than by counting pixels; see [testing](../07-tools/03-testing.md) for the snapshot workflow.

## Platforms

GPU rendering on Linux and Android is Vulkan-only, on Windows Direct3D 12-only, and on Apple platforms Metal-only. There is no silent fallback to another GPU API: if a host lacks the required backend (or lacks `Features::PASSTHROUGH_SHADERS`), `GpuRuntime::new()` returns a clear `GpuRuntimeError`. See [platforms](../01-getting-started/05-platforms.md) for platform support tiers.

## What next

- Wrap a fragment shader without implementing `GpuContent`: [Shaders](03-shaders.md).
- Apply GPU effects and built-in filters to any view: [Filters](04-filters.md).
- Explore `ParticleSystem`, built on `GpuView`: [Particles](05-particles.md).
- Read how the engine composites layers: [Rendering](../08-internals/01-rendering.md).
