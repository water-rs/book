# Canvas drawing

> **In this chapter, you will:**
> - Record fills, strokes, shadows, images, and text on a `Canvas`
> - Bind operands to reactive signals so changes update a single command in place
> - Scope clips, transforms, and layers with closures, and re-record subregions with `scope` and `each`
> - Wire raw input, IME caret queries, and child accessibility elements on a canvas
> - Reuse static artwork as a `Drawing`, then build a live clock

`Canvas` is WaterUI's retained 2D vector drawing view. Rather than calling a paint callback on every frame, the closure you pass to `Canvas::new` records a command list once. Whichever renderer draws the screen around the canvas draws that recording (Core Animation layers on Apple platforms, the Cherenkov engine elsewhere). The canvas carries no `wgpu` handle and no per-frame draw callback. When you need custom pipelines or compute passes, use [`GpuView`](02-gpu-surface.md) instead.

The retained canvas lives in `waterui::canvas`, enabled by default through the `canvas` feature of `waterui`. If you turn default features off, add `canvas` back in `Cargo.toml`:

```toml
[dependencies]
waterui = { version = "0.6", default-features = false, features = ["canvas"] }
```

This built-in `waterui::canvas` module is part of `waterui-graphics` and records Cherenkov commands directly. Do not confuse it with the separate `waterui-canvas` crate (`water-rs/canvas`), which is a standalone immediate-mode 2D canvas wrapper.

## A first canvas

```rust
use waterui::canvas::{Canvas, Circle};
use waterui::layout::{Point, Rect, Size};
use waterui::prelude::*;

fn badge() -> impl View {
    Canvas::new(|cx| {
        cx.fill(
            Rect::from_size(Size::new(120.0, 120.0)),
            Color::srgb(32, 36, 48),
        );
        cx.fill(
            Circle::new(Point::new(60.0, 60.0), 36.0),
            Color::srgb(59, 130, 246),
        );
    })
    .intrinsic_size(Size::new(120.0, 120.0))
}
```

`Canvas::new` accepts a `'static` `FnOnce(&mut Cx)`. Each method on `Cx` (`fill`, `stroke`, `shadow`, `image`, `image_sampled`, `text`, `glyphs`, `draw`, and the scoping closures) appends one retained command. Coordinates are logical points with `(0, 0)` at the top-left corner of the canvas box.

Your closure runs once per mounted canvas instance and the recording stays alive until unmount. Every command operand accepts either a plain value or a signal via `Operand<T>`, so a `Rect`, a `Color`, a `Binding<Circle>`, and `binding.map(...)` all fit the same slot. When a bound signal changes, only that operand of that command updates in place (animating if the change carries an animation). Nothing re-records and your closure never runs again.

Because the closure runs once, do not call `.snapshot()` on a signal inside it. Pass the signal itself, or derive a new signal with `.map(...)`, so the recording stays subscribed. See [the reactive chapter](../02-core/02-reactive.md) for `Binding`, `Computed`, and `map`.

## Shapes

`fill` and `stroke` take any shape from `waterui::canvas` (plus `Rect` from `waterui::layout`):

| Type | Constructor |
|------|-------------|
| `Rect` (from `waterui::layout`) | `Rect::new(origin, size)`, `Rect::from_size(size)` |
| `RoundedRect` | `RoundedRect::new(rect, radius)` |
| `Circle` | `Circle::new(center, radius)`, `Circle::inscribed(rect)` |
| `Ellipse` | `Ellipse::new(bounds)` |
| `Line` | `Line::new(start, end)` |
| `Path` | `Path::builder()` ... `.build()` |

Build a `Path` by chaining `PathBuilder` methods: `move_to`, `line_to`, `quad_to(control, to)`, `cubic_to(c1, c2, to)`, `arc(center, (rx, ry), start, sweep)`, `close`, and `fill_rule(FillRule::EvenOdd)`. `arc` takes `Angle` values for `start` and `sweep` (clockwise in canvas space, at most one full turn). A finished `Path` is immutable and cheap to clone.

```rust
use waterui::canvas::{Canvas, Path, StrokeStyle};
use waterui::layout::Point;
use waterui::prelude::*;

fn triangle() -> impl View {
    let outline = Path::builder()
        .move_to(Point::new(60.0, 10.0))
        .line_to(Point::new(110.0, 100.0))
        .line_to(Point::new(10.0, 100.0))
        .close()
        .build();

    Canvas::new(move |cx| {
        cx.fill(outline.clone(), Color::srgb(16, 185, 129));
        cx.stroke(outline, StrokeStyle::new(3.0), Color::srgb(6, 95, 70));
    })
}
```

`Path::contains(point)` and `Path::bounds()` answer hit-testing and bounding-box queries directly, without mounting a canvas.

## Strokes

`stroke(shape, style, paint)` takes a `StrokeStyle`. `StrokeStyle::new(width)` starts as a solid stroke with butt caps and miter joins; chain methods to customize it.

```rust
use waterui::canvas::{Cap, Canvas, Join, Line, StrokeStyle};
use waterui::layout::Point;
use waterui::prelude::*;

fn dashed_rule() -> impl View {
    Canvas::new(|cx| {
        cx.stroke(
            Line::new(Point::new(10.0, 20.0), Point::new(190.0, 20.0)),
            StrokeStyle::new(4.0)
                .cap(Cap::Round)
                .join(Join::Round)
                .dash(vec![8.0, 6.0], 0.0),
            Color::srgb(148, 163, 184),
        );
    })
}
```

`Cap` has `Butt`, `Round`, and `Square`; `Join` has `Miter`, `Round`, and `Bevel`; `miter_limit(limit)` caps miter length; and `dash(pattern, offset)` takes alternating dash and gap lengths in points.

## Paints

The paint operand of `fill` and `stroke` accepts a theme `Color`, a `WorkingColor`, a gradient, or an `ImagePattern`.

A theme `Color` resolves against the canvas's environment and stays subscribed to it, so light and dark mode updates happen automatically. Call `cx.resolve(color)` when you want that resolution as a `Computed<WorkingColor>` to build a derived gradient or tint.

`WorkingColor` is the renderer's native color space: linear Display P3 with straight alpha. `WorkingColor::BLACK`, `WorkingColor::WHITE`, and `WorkingColor::TRANSPARENT` are constants, `.with_alpha(a)` replaces alpha, and types like `Srgb` convert with `.into()`.

The canvas gradient types live in `waterui::canvas`:

- `LinearGradient::new(start, end)`, `RadialGradient::new(center, radius)` (or `RadialGradient::two_point`), and `ConicGradient::new(center, start_angle, end_angle)` (with `Angle` values) take stops via `.stop(offset, color)`, where `color` converts into `WorkingColor`. Chain `.extend(Extend)` and `.interpolation(Interpolation)` for edge and blending behavior.
- `MeshGradient::new(columns, rows, points, colors)` paints a `columns` by `rows` grid of bilinear patches over `(columns + 1) * (rows + 1)` vertices, listed row by row. Call `.smooths_colors(true)` to ease colors across patch boundaries with smoothstep instead of linear interpolation. Import it explicitly from `waterui::canvas`, because the prelude's `MeshGradient` is the standalone gradient view.

Any paint can also transform its own coordinate space through an `Affine2` without moving the shape it fills: `Paint::from(gradient).transformed(transform)`.

```rust
use waterui::canvas::{Canvas, LinearGradient, RoundedRect, Shadow};
use waterui::color::{Srgb, WorkingColor};
use waterui::layout::{Point, Rect, Size};
use waterui::prelude::*;

fn card_background() -> impl View {
    let card = Rect::new(Point::new(10.0, 10.0), Size::new(180.0, 100.0));
    Canvas::new(move |cx| {
        cx.shadow(
            RoundedRect::new(card, 12.0),
            Shadow::new(6.0, WorkingColor::BLACK.with_alpha(0.4)).offset(0.0, 3.0),
        );
        cx.fill(
            RoundedRect::new(card, 12.0),
            LinearGradient::new(Point::new(10.0, 10.0), Point::new(190.0, 110.0))
                .stop(0.0, Srgb::new(0.36, 0.52, 0.98))
                .stop(1.0, Srgb::new(0.55, 0.30, 0.90)),
        );
    })
    .intrinsic_size(Size::new(200.0, 120.0))
}
```

`cx.shadow(shape, shadow)` casts a blurred shadow as its own command, independent of the shape's fill. `Shadow::new(blur, color)` takes the blur standard deviation in points and a `WorkingColor`, with `.offset(dx, dy)` and `.spread(amount)` to displace or expand it. For gradients used directly as views, see [the gradients chapter](06-gradients.md).

## Clips, transforms, and layers

`Canvas` has no `save` or `restore` stack. State is scoped by closures and unwinds automatically when the closure returns.

```rust
use waterui::canvas::{Canvas, Circle, Layer, Line, StrokeStyle};
use waterui::layout::{Affine2, Point, Rect, Size};
use waterui::prelude::*;

fn scoped_state() -> impl View {
    Canvas::new(|cx| {
        // Everything inside is clipped to the rectangle.
        cx.clip(
            Rect::new(Point::new(10.0, 10.0), Size::new(100.0, 100.0)),
            |cx| {
                cx.fill(Circle::new(Point::new(60.0, 60.0), 80.0), Color::srgb(239, 68, 68));
            },
        );

        // Everything inside is moved and rotated together.
        cx.transform(Affine2::translate(160.0, 60.0), |cx| {
            cx.transform(Affine2::rotate(Angle::radians(0.5)), |cx| {
                cx.stroke(
                    Line::new(Point::new(-30.0, 0.0), Point::new(30.0, 0.0)),
                    StrokeStyle::new(4.0),
                    Color::srgb(37, 99, 235),
                );
            });
        });

        // The layer composites its content as one image at half opacity.
        cx.layer(Layer::opacity(0.5), |cx| {
            cx.fill(Circle::new(Point::new(260.0, 40.0), 30.0), Color::srgb(16, 185, 129));
            cx.fill(Circle::new(Point::new(280.0, 60.0), 30.0), Color::srgb(245, 158, 11));
        });
    })
    .intrinsic_size(Size::new(320.0, 120.0))
}
```

- `clip(shape, body)` restricts drawing inside `body` to any shape, including a `Path`.
- `transform(affine, body)` applies an `Affine2`: `translate(tx, ty)`, `scale(sx, sy)`, `rotate(angle)`, or raw matrix coefficients. Nested transforms compose.
- `layer(layer, body)` isolates `body` and composites it as a single image. `Layer::opacity(o)` sets opacity, while `.blend(BlendMode)` and `.blend_space(BlendSpace)` control blending against the backdrop. In the overlapping circles above, the layer fades the pair together so the overlap does not double-darken.

Each scope's own operand also accepts a signal. Writing `cx.transform(angle.map(Affine2::rotate), |cx| ...)` rotates the entire subtree whenever `angle` changes without re-recording any inner command.

## Images

Images are described declaratively and never manually registered. You build an `ImageSource` from pixels (or decode encoded bytes with `ImageSource::decode` when the `image` feature is enabled). The render target uploads it on first use, keeps it alive while a canvas references it, and re-registers it automatically if the engine restarts. Cloning an `ImageSource` shares the underlying pixel allocation.

```rust
use waterui::canvas::{Canvas, ImageSource, PixelBuffer, PixelFormat, Sampling};
use waterui::layout::{Rect, Size};
use waterui::prelude::*;

/// A 4x4 checkerboard of straight-alpha sRGB pixels.
fn checkerboard() -> Result<ImageSource, waterui::Error> {
    let pixels: Vec<u8> = (0..16u32)
        .flat_map(|i| {
            let light = (i % 4 + i / 4) % 2 == 0;
            let value = if light { 255 } else { 40 };
            [value, value, value, 255]
        })
        .collect();
    Ok(ImageSource::new(PixelBuffer::new(4, 4, PixelFormat::Rgba8, pixels))?)
}

fn pixel_art(image: ImageSource) -> impl View {
    Canvas::new(move |cx| {
        cx.image_sampled(
            image,
            Rect::from_size(Size::new(128.0, 128.0)),
            Sampling::Nearest,
        );
    })
    .intrinsic_size(Size::new(128.0, 128.0))
}
```

`ImageSource::new` returns an error if either dimension is zero or the byte length does not match the format. `PixelBuffer::new` assumes straight-alpha sRGB; set its `color_space` and `premultiplied` fields for other encodings, or use `PixelFormat::Rgba16F` for wide-gamut and HDR pixels.

`cx.image(image, rect)` draws with bilinear filtering (`Sampling::Linear`). Use `cx.image_sampled(image, rect, Sampling::Nearest)` when you want sharp pixel edges.

Because the image operand is a signal, passing a `Binding<ImageSource>` or `Computed<ImageSource>` swaps the image in place. `ImageSource::status()` returns a `Computed<ImageStatus>` that starts as `Pending`, transitions to `Ready` once a target uploads it, or reports `Refused` if the image exceeds device limits or the target's image budget (a refused image draws nothing). To tile an image as a fill or stroke paint, wrap it in `ImagePattern::new(image)` and configure `.transform(...)`, `.extend(x, y)`, and `.sampling(...)`.

`ImageSource` is meant for pixels you compute or decode directly. For bundled app assets, see [the assets chapter](../04-rich/05-assets.md).

## Text

`cx.text(styled, placement)` draws text laid out by the host's text stack in the canvas's environment, using the same fonts, locale, and theme colors as every `Text` view. The canvas does not measure text; instead, `TextPlacement` specifies its anchor and wrapping:

- `TextPlacement::at(origin)` anchors leading-aligned, unwrapped text at `origin`.
- `.aligned(HorizontalAlignment::Center)` aligns lines and picks which edge of the text box sits on `origin` (leading, center, or trailing).
- `.width(points)` wraps lines at `points`.

The text box is `width` wide (or as wide as its longest line when unwrapped), with its top edge at `origin.y`.

```rust
use waterui::canvas::{Canvas, TextPlacement};
use waterui::layout::{HorizontalAlignment, Point, Size};
use waterui::prelude::*;
use waterui::text::StyledStr;

fn captions() -> impl View {
    Canvas::new(|cx| {
        let centred = |y: f32| {
            TextPlacement::at(Point::new(100.0, y))
                .aligned(HorizontalAlignment::Center)
                .width(180.0)
        };
        cx.text(StyledStr::from("Time"), centred(10.0));
        cx.text(StyledStr::from("时间 / 時間 / 시간"), centred(36.0));
    })
    .intrinsic_size(Size::new(200.0, 64.0))
}
```

Both operands accept signals. Changing the text, alignment, or width triggers a fresh text layout; changing only the anchor origin moves the existing laid-out text (and animates if the signal change carries an animation). If surrounding layout needs to know the text's dimensions ahead of time, place a normal `Text` view over the canvas instead (see [the Text chapter](../03-ui/01-text.md)).

When you position glyphs yourself (for example, in a math typesetter or map renderer), call `cx.glyphs(GlyphRun::new(font, size, glyphs), paint)` with `Font::system(family)` or `Font::from_bytes(data, index)`.

## Reusable drawings

A `Drawing` is an immutable recording of constant commands that any canvas can stamp repeatedly. It is `Send` and `Sync`, so you can parse and record large vector assets on a worker thread, and cloning shares the recording.

`Drawing::record(size, |cx| ...)` hands you a `DrawingCx`, which mirrors `Cx`'s shape, paint, image, glyph, and scope methods for plain constant values (`Paint` values such as `WorkingColor`, gradients, or `ImagePattern`, `&StrokeStyle`, `&ImageSource`, and `&GlyphRun`). Because a `Drawing` is target- and environment-independent, `DrawingCx` omits theme `Color`, `text`, `scope`, `each`, `keep`, clocks, and `size`.

```rust
use waterui::canvas::{Canvas, Circle, Drawing, StrokeStyle};
use waterui::color::{Srgb, WorkingColor};
use waterui::layout::{Affine2, Point, Size};
use waterui::prelude::*;

fn star_mark() -> Drawing {
    Drawing::record(Size::new(24.0, 24.0), |cx| {
        cx.fill(
            Circle::new(Point::new(12.0, 12.0), 10.0),
            WorkingColor::from(Srgb::new(0.96, 0.62, 0.04)),
        );
        cx.stroke(
            Circle::new(Point::new(12.0, 12.0), 10.0),
            &StrokeStyle::new(2.0),
            WorkingColor::BLACK,
        );
    })
}

fn row_of_marks() -> impl View {
    let mark = star_mark();
    Canvas::new(move |cx| {
        for index in 0..5 {
            cx.draw(&mark, Affine2::translate(30.0 * index as f32, 0.0));
        }
    })
    .intrinsic_size(Size::new(144.0, 24.0))
}
```

Passing a non-finite or non-positive size to `Drawing::record` is a contract violation (panicking in debug builds and clamping bad sides to 1 point in release). `Canvas::from(drawing)` turns a `Drawing` directly into a view with its natural `intrinsic_size` and scales it to fill whatever box layout assigns.

## Changing structure: scope and each

Operand signals handle changing values. When the set of commands itself changes (items appear, disappear, or reorder), use `scope` or `each` to re-record only that region.

`cx.scope(signal, body)` records `body` for the current value and re-records that subregion on the next frame whenever `signal` changes; multiple updates between frames coalesce into one re-record:

```rust
use waterui::canvas::{Canvas, Line, StrokeStyle};
use waterui::layout::{Point, Size};
use waterui::prelude::*;

fn optional_grid(show_grid: Binding<bool>) -> impl View {
    Canvas::new(move |cx| {
        cx.scope(show_grid, |cx, on: &bool| {
            if *on {
                for step in 0..=4 {
                    let x = 25.0 * step as f32;
                    cx.stroke(
                        Line::new(Point::new(x, 0.0), Point::new(x, 100.0)),
                        StrokeStyle::new(1.0),
                        Color::srgb(148, 163, 184),
                    );
                }
            }
        });
    })
    .intrinsic_size(Size::new(100.0, 100.0))
}
```

`cx.each(items, key, body)` records `body` once per element of a `Vec`, keyed by `key`. When the list updates, new keys record, removed keys drop, and moved keys reorder without re-recording unchanged entries. Changes to an existing item's value arrive through the `Computed<T>` passed to `body`. Duplicate keys are a contract violation.

```rust
use waterui::canvas::Canvas;
use waterui::layout::{Point, Rect, Size};
use waterui::prelude::*;

#[derive(Clone, PartialEq)]
struct Bar {
    id: u32,
    height: f32,
}

fn bar_chart(bars: Binding<Vec<Bar>>) -> impl View {
    Canvas::new(move |cx| {
        cx.each(
            bars,
            |bar: &Bar| bar.id,
            |cx, bar| {
                let rect = bar.map(|bar: Bar| {
                    Rect::new(
                        Point::new(bar.id as f32 * 20.0, 100.0 - bar.height),
                        Size::new(16.0, bar.height),
                    )
                });
                cx.fill(rect, Color::srgb(59, 130, 246));
            },
        );
    })
    .intrinsic_size(Size::new(200.0, 100.0))
}
```

Call `cx.keep(value)` to tie an arbitrary resource (such as a watcher guard or handle) to the current recording's lifetime. It drops when the canvas unmounts, when its enclosing `scope` re-records, or when its `each` item is removed.

## Time and animation

`Cx` provides four clock signals so you never need a manual `request_next_frame` loop:

- `cx.time()` is a `Computed<Duration>` counting time since mount. It advances once per presented frame while observed and requests no frames when nothing reads it.
- `cx.time_until(end)` stops at `end` and releases its frame subscription once reached so the host can go idle.
- `cx.every(interval)` steps on multiples of `interval` (`0`, `interval`, `2 * interval`, ...) and wakes the host only at each step rather than every display refresh.
- `cx.after(delay)` is a one-shot `Computed<bool>` that flips from `false` to `true` after `delay` and then stops waking the host.

`cx.reduce_motion()` exposes the environment's reduced-motion setting as a `Computed<bool>`, and `cx.redraw_handle()` returns a thread-safe `RedrawHandle` when background work needs to wake the canvas.

## Input and IME

For custom interactive surfaces such as a diagram editor or terminal, `Canvas` accepts the same raw input callbacks as [`GpuView`](02-gpu-surface.md):

```rust
use waterui::canvas::{Canvas, Circle};
use waterui::graphics::input::{SurfaceInputEvent, SurfaceInputHandling};
use waterui::layout::{Point, Rect, Size};
use waterui::prelude::*;

fn interactive_pad() -> impl View {
    let cursor = Binding::container(Point::new(100.0, 60.0));
    let writer = cursor.clone();

    Canvas::new(move |cx| {
        cx.fill(
            cursor.map(|p: Point| Circle::new(p, 10.0)),
            Color::srgb(59, 130, 246),
        );
    })
    .intrinsic_size(Size::new(200.0, 120.0))
    .on_input(move |event| match event {
        SurfaceInputEvent::PointerMove { position } => {
            writer.set(Point::new(position.x as f32, position.y as f32));
            SurfaceInputHandling::Handled
        }
        _ => SurfaceInputHandling::Ignored,
    })
    .on_ime_caret(|| Some(Rect::new(Point::new(12.0, 12.0), Size::new(2.0, 18.0))))
}
```

`Canvas::on_input` receives `&SurfaceInputEvent` in canvas-local logical points. Return `SurfaceInputHandling::Handled` to consume platform shortcuts (such as `Cmd+W` on macOS) instead of letting the host menu process them, or return `()` / `SurfaceInputHandling::Ignored` to keep default platform dispatch. `Canvas::on_ime_caret` returns `Option<Rect>` in canvas-local points so the host positions IME candidate panels beside your text caret. See the [Input section of GPU content](02-gpu-surface.md#input) for the full list of `SurfaceInputEvent` variants.

`Canvas::on_cursor_style(query)` answers which pointer cursor style the canvas wants while the pointer hovers it. The Apple backend honors it on macOS; Hydrolysis honors it on every host with a pointer. Like the caret query, it needs `.on_input`: a canvas that takes no input is never asked. The query returns `Option<CursorStyle>` (`waterui::cursor::CursorStyle`, the same styles `.cursor(style)` accepts) — `None` defers to the surroundings. It re-runs as input arrives, so it can track pointer position and modifier state captured in `.on_input`:

```rust
use waterui::canvas::Canvas;
use waterui::cursor::CursorStyle;
use waterui::graphics::input::{SurfaceInputEvent, SurfaceInputHandling};
use waterui::layout::Size;
use waterui::prelude::*;

fn link_region() -> impl View {
    let hovered = Binding::bool(false);

    Canvas::new(|_cx| {})
        .intrinsic_size(Size::new(120.0, 40.0))
        .on_input({
            let hovered = hovered.clone();
            move |event| {
                if let SurfaceInputEvent::PointerMove { position } = event {
                    hovered.set(position.x <= 80.0);
                }
                SurfaceInputHandling::Ignored
            }
        })
        .on_cursor_style(move || {
            hovered
                .snapshot()
                .then_some(CursorStyle::PointingHand)
        })
}
```

## Size, layout, and accessibility

Without `intrinsic_size`, a `Canvas` stretches on both axes and fills whatever box layout gives it. `cx.size()` returns that box as a `Computed<Size>`. Because the closure runs at mount before the first layout pass, `cx.size()` reads zero initially and updates as soon as layout places the view.

`intrinsic_size(size)` declares the drawing's natural size in points (an image's pixel dimensions, a typeset formula's box). With an intrinsic size, the canvas becomes content-sized and preserves its aspect ratio when constrained on only one axis. The parameter accepts a signal (`impl IntoSignal<Option<Size>>`), so layout re-measures whenever it changes. Non-finite or non-positive dimensions panic during layout.

To share the laid-out box with code outside the drawing closure, construct a `CanvasSize` first, read its `.signal()`, and pass it to `Canvas::sized_by(size)`. Bind one `CanvasSize` to at most one mounted canvas at a time.

Because vector commands carry no inherent semantics for screen readers, give the canvas accessible names and, where appropriate, child accessibility elements:

```rust
use waterui::accessibility::AccessibilityRole;
use waterui::canvas::{AccessibilityElement, Canvas, Circle};
use waterui::layout::{Point, Rect, Size};
use waterui::prelude::*;

fn labelled_dot() -> impl View {
    Canvas::new(|cx| {
        cx.fill(Circle::new(Point::new(20.0, 20.0), 16.0), Color::srgb(239, 68, 68));
        cx.accessibility(
            AccessibilityElement::new(
                1,
                Rect::new(Point::new(4.0, 4.0), Size::new(32.0, 32.0)),
                AccessibilityRole::Image,
            )
            .label("Recording dot"),
        );
    })
    .intrinsic_size(Size::new(40.0, 40.0))
    .offered_label(Str::from("Recording indicator"))
    .offered_value(Str::from("On"))
}
```

`offered_label` and `offered_value` supply default accessibility metadata from the drawing itself (like an SVG title or spoken math). An outer `.a11y_label(...)` or `.a11y_value(...)` modifier overrides them. `cx.accessibility(element)` publishes structured child nodes inside the canvas; their bounds automatically follow enclosing `cx.transform` scopes, and their lifetimes follow `scope` and `each`. See [the accessibility chapter](../06-advanced/05-accessibility.md).

## A clock face

This clock records its face, tick marks, and hands once. A transform bound to `cx.size()` centers the dial on resize, and two transforms bound to `cx.time()` rotate the hands every frame:

```rust
use core::time::Duration;

use waterui::canvas::{Cap, Canvas, Circle, Line, StrokeStyle};
use waterui::layout::{Affine2, Point, Size};
use waterui::prelude::*;

fn clock() -> impl View {
    Canvas::new(|cx| {
        let centre = cx.size().map(|size: Size| {
            Affine2::translate(size.width / 2.0, size.height / 2.0)
        });
        let elapsed = cx.time();

        cx.transform(centre, |cx| {
            let face = Circle::new(Point::new(0.0, 0.0), 90.0);
            cx.fill(face, Color::srgb(24, 26, 34));
            cx.stroke(face, StrokeStyle::new(3.0), Color::srgb(200, 200, 210));

            for tick in 0..12 {
                cx.transform(Affine2::rotate(Angle::turns(tick as f32 / 12.0)), |cx| {
                    cx.stroke(
                        Line::new(Point::new(0.0, -80.0), Point::new(0.0, -88.0)),
                        StrokeStyle::new(2.0).cap(Cap::Round),
                        Color::srgb(200, 200, 210),
                    );
                });
            }

            // One turn per minute, advancing every presented frame.
            let second =
                elapsed.map(|time: Duration| Affine2::rotate(Angle::turns(time.as_secs_f32() / 60.0)));
            cx.transform(second, |cx| {
                cx.stroke(
                    Line::new(Point::new(0.0, 8.0), Point::new(0.0, -78.0)),
                    StrokeStyle::new(2.0).cap(Cap::Round),
                    Color::srgb(239, 68, 68),
                );
            });

            // One turn per hour.
            let minute =
                elapsed.map(|time: Duration| Affine2::rotate(Angle::turns(time.as_secs_f32() / 3600.0)));
            cx.transform(minute, |cx| {
                cx.stroke(
                    Line::new(Point::new(0.0, 0.0), Point::new(0.0, -60.0)),
                    StrokeStyle::new(4.0).cap(Cap::Round),
                    Color::srgb(240, 240, 245),
                );
            });
        });
    })
    .intrinsic_size(Size::new(200.0, 200.0))
    .offered_label(Str::from("Clock"))
}
```

The clock starts at zero on mount; to display wall-clock time, add the current time-of-day offset inside each `.map(...)`. Only three operands change after mount: the centering transform on resize and the two hand rotations each frame.

## Next

When 2D vector commands are not enough and you need custom render pipelines, compute shaders, or instanced draws, continue to [GPU content with `GpuView`](02-gpu-surface.md). For shape views used as fills and clips in regular UI layouts, see [the styling chapter](../03-ui/11-styling.md).
