# Animated gradients

> **In this chapter, you will:**
> - Draw linear, radial, and angular gradients with `Gradient` using theme-aware `Color` stops and `UnitPoint`
> - Build static and reactive mesh gradients with `MeshGradient`
> - Use `AnimatedMeshGradient` and its presets for a self-animating background that respects reduced motion
> - Configure `FlowingGradient` with custom palettes and speed, and compare rendering costs

A gradient in WaterUI is a `View`. It expands to fill whatever box layout assigns, so you can drop it behind content with `.background(...)` or inside a `zstack` and drive its stops or control points from signals without rebuilding the view tree.

All four gradient views (`Gradient`, `MeshGradient`, `AnimatedMeshGradient`, and `FlowingGradient`) plus `GradientStops` live in `waterui::gradient` and are re-exported in `waterui::prelude::*`.

![Static mesh gradient rendered by WaterUI graphics](../assets/visuals/05-graphics/gradient-mesh.png)

*A mesh gradient. [Example source](https://github.com/water-rs/book/tree/main/examples/book-visuals).*

## Colors in gradients

`Gradient`, `MeshGradient`, and `FlowingGradient` take standard `Color` values (`Color::srgb`, `Color::srgb_hex`, theme tokens like `Color::ACCENT`, or `Color::new(Working(...))`). Because those colors resolve in the view's `Environment`, gradients follow light and dark mode automatically.

`AnimatedMeshGradientConfig::palette` takes `[WorkingColor; 16]` directly. `WorkingColor` (`waterui::color::WorkingColor`) is linear Display P3 with straight alpha, where components above `1.0` represent HDR highlights. Build one from linear sRGB components with `waterui::color::working::from_linear_srgb`:

```rust
use waterui::color::WorkingColor;
use waterui::color::working::from_linear_srgb;

fn linear_color(red: f32, green: f32, blue: f32) -> WorkingColor {
    from_linear_srgb([red, green, blue], 1.0)
}

fn constants() -> [WorkingColor; 3] {
    [WorkingColor::BLACK, WorkingColor::WHITE, WorkingColor::TRANSPARENT]
}
```

## The Gradient view

`Gradient` provides linear, radial, and angular (conic) gradients. Coordinates use `UnitPoint` (`waterui::layout::UnitPoint`, in the prelude): `UnitPoint::TOP_LEADING` is `(0.0, 0.0)`, `UnitPoint::BOTTOM_TRAILING` is `(1.0, 1.0)`, `UnitPoint::CENTER` is `(0.5, 0.5)`, and `UnitPoint::new(x, y)` (or `[x, y].into()`) constructs any point in unit space.

Stops are passed as `impl IntoSignal<GradientStops>`, which accepts:

- An array of `Color` (`[Color; N]`) for evenly spaced stops across `0.0..=1.0`
- `Vec<(f32, Color)>` for explicit `(offset, color)` stops (sorted automatically)
- `GradientStops::evenly_spaced(iter)` for dynamic iterators of `Color`
- Any reactive signal (`Binding` or `Computed`) that produces one of those forms and updates the gradient in place on change

Passing an empty stop list, out-of-range offsets, or non-finite values triggers a contract violation: debug builds panic, while release builds clamp or fall back to transparent.

### Linear gradients

```rust
use waterui::prelude::*;

fn linear_bg() -> impl View {
    Gradient::linear(
        [Color::srgb_hex("#FF4D80"), Color::srgb_hex("#4D80FF")],
        UnitPoint::TOP,
        UnitPoint::BOTTOM,
    )
}
```

### Radial gradients

`Gradient::radial` takes stops, a center `UnitPoint`, and start and end radii. Radii are fractions of the box's shorter side so a radial gradient stays circular on non-square rectangles rather than stretching into an ellipse. `start_radius` must be `>= 0.0` and `end_radius > 0.0`.

```rust
use waterui::prelude::*;

fn radial_bg() -> impl View {
    Gradient::radial(
        vec![
            (0.0, Color::srgb(255, 255, 204)),
            (0.5, Color::srgb(255, 153, 51)),
            (1.0, Color::srgb(153, 51, 26)),
        ],
        UnitPoint::CENTER,
        0.0,
        0.7,
    )
}
```

### Angular gradients

`Gradient::angular` sweeps around a `UnitPoint` center from `start_angle` to `end_angle` using `Angle` values (`Angle::ZERO`, `Angle::FULL`, `Angle::degrees(...)`, `Angle::radians(...)`). The sweep (`end_angle - start_angle`) must be positive and at most `Angle::FULL`.

```rust
use waterui::prelude::*;

fn conic_bg() -> impl View {
    Gradient::angular(
        vec![
            (0.0, Color::srgb(255, 0, 0)),
            (0.33, Color::srgb(0, 255, 0)),
            (0.66, Color::srgb(0, 0, 255)),
            (1.0, Color::srgb(255, 0, 0)),
        ],
        UnitPoint::CENTER,
        Angle::ZERO,
        Angle::FULL,
    )
}
```

### Sizing, clipping, and reactive stops

Because `Gradient` stretches on both axes, size it with `.size(w, h)`, place it inside a `zstack`, or pass it directly to `.background(...)`:

```rust
use waterui::prelude::*;
use waterui::shape::RoundedRectangle;

fn tile() -> impl View {
    Gradient::linear(
        [Color::srgb_hex("#FF4D80"), Color::srgb_hex("#4D80FF")],
        UnitPoint::TOP_LEADING,
        UnitPoint::BOTTOM_TRAILING,
    )
    .size(100.0, 100.0)
    .clip(RoundedRectangle::new(0.18))
}

fn badge(midpoint: Binding<f32>) -> impl View {
    let stops = midpoint.map(|p| {
        vec![
            (0.0, Color::srgb_hex("#1A3399")),
            (p, Color::srgb_hex("#801A80")),
            (1.0, Color::srgb_hex("#1A3399")),
        ]
    });
    text!("New").background(Gradient::linear(
        stops,
        UnitPoint::LEADING,
        UnitPoint::TRAILING,
    ))
}
```

`Gradient::gradient_type()` returns `waterui::gradient::GradientType` (`Linear`, `Radial`, or `Angular`; `#[non_exhaustive]`) for backends lowering gradients to platform-native primitives. See [Modifiers](../02-core/04-modifiers.md) for `.background` and [Layout](../03-ui/02-layout.md) for greedy sizing.

## Mesh gradients

Mesh gradients live on their own view type, `MeshGradient` (not on `Gradient`). `MeshGradient::new(columns, rows, colors)` interpolates across a `columns` by `rows` grid of vertices (at least `2x2`), listed row-major.

`colors` is any `Signal` whose output iterates `Color`, including a static array `[Color; N]`, a `Vec<Color>`, or a `Binding<Vec<Color>>`. By default, vertices sit on an evenly spaced unit grid and colors ease smoothly across each patch (`smooths_colors(true)`) to hide grid seams.

```rust
use waterui::prelude::*;

fn static_mesh() -> impl View {
    MeshGradient::new(
        2,
        2,
        [
            Color::srgb(0, 204, 102),
            Color::srgb(0, 102, 204),
            Color::srgb(204, 102, 0),
            Color::srgb(204, 0, 102),
        ],
    )
}
```

Pass a reactive `Binding<Vec<Color>>` to animate vertex colors in place without rebuilding the view:

```rust
use waterui::prelude::*;

fn reactive_mesh(colors: Binding<Vec<Color>>) -> impl View {
    MeshGradient::new(3, 3, colors)
}
```

Two optional builder methods also accept signals:

- `.points(signal)` overrides vertex positions with any `Signal` whose output iterates `UnitPoint` in row-major order.
- `.smooths_colors(bool_or_signal)` toggles cubic easing across patches (enabled by default).

```rust
use waterui::prelude::*;

fn warped_mesh() -> impl View {
    let colors = Binding::container(vec![
        Color::srgb(26, 26, 77),
        Color::srgb(51, 26, 102),
        Color::srgb(26, 51, 102),
        Color::srgb(77, 51, 128),
    ]);
    // Pulling the bottom-right vertex inward bends the patch.
    let points = Binding::container(vec![
        UnitPoint::TOP_LEADING,
        UnitPoint::TOP_TRAILING,
        UnitPoint::BOTTOM_LEADING,
        UnitPoint::new(0.6, 0.6),
    ]);

    MeshGradient::new(2, 2, colors)
        .points(points)
        .smooths_colors(false)
        .size(300.0, 200.0)
}
```

Delivering fewer or more than `columns * rows` colors or points triggers a contract violation: debug builds panic, while release builds draw a transparent patch.

You can also animate a static `MeshGradient` with zero per-frame Rust code by applying a repeating `.hue_rotation(...)` filter animation, as shown in `examples/gradient` in the WaterUI repository. For a ready-made flowing background, use `AnimatedMeshGradient` or `FlowingGradient` below.

## Self-animating gradients

### AnimatedMeshGradient

`AnimatedMeshGradient` is a 4x4 mesh whose interior vertices and colors drift with the canvas clock while its outer border stays pinned. It requires no manual timer or task and automatically pauses when `ReduceMotion` is active in the environment.

```rust
use waterui::prelude::*;

fn animated_background() -> impl View {
    AnimatedMeshGradient::default()
}
```

`AnimatedMeshGradient::default()` uses `AnimatedMeshGradientConfig::aqua_bloom()`. Four presets are built in (`aqua_bloom`, `pastel_lagoon`, `soft_blush`, and `deep_blue`), along with three builders:

- `.speed(f32)` multiplies the canvas clock (`0.0` holds the gradient still and lets the host idle).
- `.warp(f32)` sets vertex flow amplitude (recommended `0.0..0.5`).
- `.palette([WorkingColor; 16])` replaces the 4x4 palette, row-major with the first row along the bottom edge (alpha is ignored; `waterui::gradient::ANIMATED_MESH_PALETTE_LEN` is `16`).

Passing a negative or non-finite value to `.speed` or `.warp` triggers a contract violation and clamps to `0.0`.

```rust
use waterui::prelude::*;

fn bespoke_background() -> impl View {
    AnimatedMeshGradient::new(
        AnimatedMeshGradientConfig::aqua_bloom().speed(0.8).warp(0.3),
    )
}
```

Because `AnimatedMeshGradient::new` takes `impl IntoSignal<AnimatedMeshGradientConfig>`, you can pause or switch presets reactively:

```rust
use waterui::prelude::*;

fn pausable() -> impl View {
    let animating = Binding::container(true);
    let config = animating.map(|animating| {
        let config = AnimatedMeshGradientConfig::deep_blue();
        if animating { config } else { config.speed(0.0) }
    });

    vstack((
        zstack((
            AnimatedMeshGradient::new(config).size(300.0, 200.0),
            text!("Deep blue").foreground(Color::srgb(255, 255, 255)),
        )),
        toggle("Animate", &animating),
    ))
    .padding()
}
```

Inspect a config's private fields with `get_speed()`, `get_warp()`, and `get_palette()`.

### FlowingGradient

`FlowingGradient` renders drifting, noise-driven color bands through a built-in [`ShaderPaintView`](03-shaders.md). It requires either the `gpu` feature (enabled by default) or the `cpu` feature, and it automatically pauses when `ReduceMotion` is active.

You can use its default deep-indigo palette as-is, or customize its four-color palette, reactive speed, and accessibility metadata:

```rust
use waterui::prelude::*;

fn ambient_bg(speed: Binding<f32>) -> impl View {
    zstack((
        FlowingGradient::new()
            .palette([
                Color::srgb_hex("#0D142E"),
                Color::srgb_hex("#1F4D85"),
                Color::srgb_hex("#734799"),
                Color::srgb_hex("#F2F5FF"),
            ])
            .speed(speed)
            .offered_label(Str::from("Ambient background")),
        text!("Flowing").foreground(Color::srgb(255, 255, 255)),
    ))
    .size(300.0, 200.0)
}
```

Setting `.speed(0.0)` holds `FlowingGradient` on a static frame without requesting redraws. When you need a completely custom noise function, write a WGSL fragment shader with [`shader!`](03-shaders.md).

## Which one to use

| You want | Use |
| --- | --- |
| A linear, radial, or angular wash (static or reactive stops) | `Gradient::linear` / `radial` / `angular` |
| A static or signal-driven multi-point color grid | `MeshGradient` |
| A flowing 4x4 mesh background with presets | `AnimatedMeshGradient` |
| Noise-driven drifting color bands with a four-color palette | `FlowingGradient` |

## Cost

Linear, radial, and angular `Gradient` views lower to platform-native gradients on backends that support them. Mesh gradients (`MeshGradient` and `AnimatedMeshGradient`) render through `Canvas`, and `FlowingGradient` renders through `ShaderPaintView`. Both `AnimatedMeshGradient` and `FlowingGradient` request a frame per refresh only while their speed is positive and `ReduceMotion` is off; at speed `0.0`, they go completely idle. Measure frame cost on target hardware with [`water bench`](../07-tools/04-benchmarks.md).

## Next

Gradients fill a surface smoothly. For dynamic multi-element motion, revisit [Particle systems](05-particles.md); for animating arbitrary UI properties, continue to [Animation](../06-advanced/01-animation.md).
