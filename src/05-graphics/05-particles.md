# Particle systems

> **In this chapter, you will:**
> - Build a GPU-simulated particle effect with `ParticleSystem`'s builder chain
> - Position emitters, motion, forces, and collisions in normalized coordinates
> - Bind live parameters to signals so effects react to app state without rebuilding
> - Size and compose particle systems in layouts, and render frames offscreen for review

A particle effect is custom drawn content rather than a native UI control, so `ParticleSystem` runs on the GPU across every backend instead of bridging to a platform emitter like Core Animation. Compute passes simulate every particle and one instanced draw call renders them consistently on every target. Its view body is a [`GpuView`](02-gpu-surface.md), so it participates in layout, clipping, and composition like any other view.

> **Feature flag:** Particles live in the split crate `waterui-particle` (`0.3.0`, from `water-rs/particle`), re-exported as `waterui::particle` behind the opt-in `particle` feature. Enable it in `Cargo.toml`: `waterui = { version = "0.6", features = ["particle"] }`. The module exports `ParticleSystem`, the `particles` constructor, `BlendMode`, `EmitterShape`, `ParticleShape`, and the lower-level `TextureParticleEmitter`, `TextureSeedParams`, and `TextureSimState` types used by GPU pixel transitions (`waterui::transition`).

## Quick start

```rust
use core::f32::consts::PI;
use waterui::particle::ParticleSystem;
use waterui::prelude::*;

fn rain() -> impl View {
    ParticleSystem::new(8_000)
        .emit_from_rect(1.4, 0.08)
        .at(0.5, -0.04)
        .rate(480_000.0)
        .life(0.6, 0.8)
        .speed(2.4, 4.2)
        .angle(PI * 0.49, PI * 0.51)
        .particle_size(0.0008, 0.0015)
        .color(
            Color::srgb_hex("#D5E8FF").with_opacity(0.45),
            Color::srgb_hex("#E8F5FF").with_opacity(0.0),
        )
        .gravity(0.0, 5.0)
        .stretch_with_velocity()
}
```

Range builders take two arguments (`min`, `max`) rather than a Rust `Range`: `life(0.6, 0.8)` samples a random lifetime between 0.6 and 0.8 seconds per particle at spawn. `particles(8_000)` is a shorthand for `ParticleSystem::new(8_000)`.

## Coordinates and units

Positions, emitter extents, collider bounds, speeds, and accelerations are normalized to the system's own frame: `x` as a fraction of width and `y` as a fraction of height, with `(0.0, 0.0)` at the top-left and `(1.0, 1.0)` at the bottom-right. Configurations scale with the view automatically, though on non-square frames the same normalized speed spans more points along the longer axis.

Sprite radius is the one exception: `particle_size(min, max)` measures against the frame's shorter side so circular particles stay round at any aspect ratio. Placing an emitter slightly outside `[0, 1]` (such as `at(0.5, -0.04)`) lets particles enter cleanly from off-screen.

Angles are in radians from the `+x` axis with `y` pointing down: `0.0` points right, `PI * 0.5` down, `PI` left, and `PI * 1.5` up. Durations are in seconds.

## The emitter

| Modifier | Meaning |
|---|---|
| `at(x, y)` | Emitter center (default `0.5, 0.5`) |
| `rate(per_second)` | Target emission rate (see below) |
| `emit_from_point()` | Spawn from a single point (default) |
| `emit_from_rect(width, height)` | Spawn inside a rectangle centered on `at` |
| `emit_from_circle(radius)` | Spawn inside a disk centered on `at` |

Those three shape modifiers select the `EmitterShape` variants (`Point`, `Rect { width, height }`, `Circle { radius }`). `EmitterShape` is `#[non_exhaustive]`.

`ParticleSystem::new(max_particles)` allocates a fixed pool of GPU slots once and recycles dead slots in place. On each frame, every dead slot independently respawns with probability `rate * dt / max_particles`. Emission naturally throttles as the pool fills: empty pools emit near `rate` per second, while 90%-full pools emit about a tenth as fast. Once `rate * dt >= max_particles`, every free slot refills on the very next frame (for example, `480_000.0` at 60 fps saturates an 8,000-slot pool). Tune `rate` visually relative to `max_particles` rather than expecting an exact per-second count.

## Particle properties

| Modifier | Meaning |
|---|---|
| `life(min, max)` | Lifetime in seconds |
| `speed(min, max)` | Initial speed magnitude |
| `angle(min, max)` | Initial direction in radians |
| `particle_size(min, max)` | Sprite radius as a fraction of the frame's shorter side |
| `spin(min, max)` | Angular velocity in radians/sec (with random initial angle) |
| `color(start, end)` | Tint interpolated from birth to death |
| `softness(value)` | SDF edge falloff, `0.0` (hard) to `1.0` (soft), default `0.5` |
| `shape(ParticleShape)` | `Circle` (default) or `Rect` SDF sprite (`#[non_exhaustive]`) |
| `stretch_with_velocity()` | Elongate sprites along their velocity vector |

`color` accepts any signal convertible to `Color` and resolves against the view's environment, so theme tokens work alongside hex literals. Every particle in a system shares one start-to-end color ramp (defaulting to opaque white fading to transparent). Layer multiple `ParticleSystem` views in a `zstack` when you need multicolored bursts.

Spin is only visible on `ParticleShape::Rect`, whose sprites draw as narrow strips with oscillating apparent width to mimic tumbling confetti:

```rust
use core::f32::consts::{PI, TAU};
use waterui::particle::{ParticleShape, ParticleSystem};
use waterui::prelude::*;

fn confetti() -> impl View {
    ParticleSystem::new(20_000)
        .emit_from_circle(0.05)
        .at(0.5, 0.5)
        .rate(1_200_000.0)
        .life(0.8, 1.5)
        .speed(0.5, 3.0)
        .angle(0.0, TAU)
        .particle_size(0.003, 0.008)
        .spin(-PI, PI)
        .shape(ParticleShape::Rect)
        .softness(0.0)
        .gravity(0.0, 3.0)
}
```

## Forces

Spawn properties (`life`, `speed`, `angle`, `particle_size`, `spin`) are chosen once per particle at birth. Forces apply to every active particle on every simulation step:

| Modifier | Meaning |
|---|---|
| `gravity(x, y)` | Constant acceleration vector |
| `wind(x, y)` | Additional constant acceleration vector |
| `turbulence(value)` | Random horizontal velocity jitter per frame |
| `drag(factor)` | Frame-rate-independent velocity retention normalized to 60 fps (`1.0` = no drag) |

```rust
use waterui::particle::ParticleSystem;
use waterui::prelude::*;

fn drifting_dust() -> impl View {
    ParticleSystem::new(2_000)
        .emit_from_rect(1.5, 0.2)
        .at(0.5, 1.1)
        .rate(40_000.0)
        .life(8.0, 12.0)
        .speed(0.02, 0.08)
        .gravity(0.0, -0.01)
        .wind(0.02, 0.0)
        .turbulence(0.2)
        .drag(0.98)
}
```

## Blending

`additive()` switches from the default `BlendMode::Alpha` to `BlendMode::Additive` (`BlendMode` is `#[non_exhaustive]`). Overlapping particles brighten each other, which suits fire, sparks, and glow effects:

```rust
use core::f32::consts::PI;
use waterui::particle::ParticleSystem;
use waterui::prelude::*;

fn flame() -> impl View {
    ParticleSystem::new(3_000)
        .emit_from_rect(0.05, 0.0)
        .at(0.5, 0.82)
        .rate(180_000.0)
        .life(0.4, 0.8)
        .speed(0.5, 1.2)
        .angle(PI * 1.4, PI * 1.6)
        .particle_size(0.03, 0.06)
        .color(
            Color::srgb_hex("#FFB433").with_opacity(0.6),
            Color::srgb_hex("#FF2A0D").with_opacity(0.0),
        )
        .gravity(0.0, -1.0)
        .softness(0.6)
        .additive()
}
```

## Collisions and interaction

| Modifier | Meaning |
|---|---|
| `collide_with_viewport()` | Keep particles inside `[0, 0]..[1, 1]` |
| `collide_with_rect(x, y, width, height)` | Keep particles inside a normalized rectangle with top-left `(x, y)` |
| `collide_with_circle_obstacle(x, y, radius)` | Bounce off a disk centered at `(x, y)`; call repeatedly to add more obstacles |
| `bounce(restitution)` | Normal velocity fraction retained on impact (default `1.0`) |
| `surface_friction(value)` | Tangential velocity fraction retained on impact (default `1.0`) |
| `collide_with_particles(radius, strength)` | GPU neighbor-grid particle-to-particle repulsion |

```rust
use waterui::particle::ParticleSystem;
use waterui::prelude::*;

fn pinball() -> impl View {
    ParticleSystem::new(6_000)
        .emit_from_circle(0.02)
        .at(0.5, 0.18)
        .rate(90_000.0)
        .life(4.0, 6.0)
        .speed(0.5, 1.4)
        .gravity(0.0, 1.4)
        .collide_with_rect(0.08, 0.08, 0.84, 0.84)
        .collide_with_circle_obstacle(0.5, 0.36, 0.08)
        .bounce(0.82)
        .surface_friction(0.9)
        .collide_with_particles(0.01, 16.0)
}
```

Bounding rectangles clamp particles back inside so none escape. Circle obstacles are tested at each particle's stepped position per frame, so keep obstacle radii large enough relative to `speed * dt` that fast particles do not tunnel through. `collide_with_particles` scans a GPU neighbor grid each frame; leave it off unless particle-to-particle clumping matters visually.

## Live parameters

Every numeric argument and both `color` arguments accept reactive signals (`IntoSignalF32` / `IntoSignal<Color>`). Literals become constants, while `Binding` and `Computed` signals are sampled each frame without rebuilding the view or resetting particles already in flight:

```rust
use core::f32::consts::PI;
use waterui::particle::ParticleSystem;
use waterui::prelude::*;

fn snowfall() -> impl View {
    let density = Binding::f64(0.25);
    let drift = Binding::f64(0.0);

    vstack((
        ParticleSystem::new(4_000)
            .emit_from_rect(1.4, 0.05)
            .at(0.5, -0.03)
            .rate(density.map(|value| value * 400_000.0))
            .life(4.0, 7.0)
            .speed(0.05, 0.12)
            .angle(PI * 0.45, PI * 0.55)
            .particle_size(0.004, 0.01)
            .gravity(0.0, 0.05)
            .wind(drift.clone(), 0.0)
            .softness(0.8),
        slider("Snowfall density", &density),
        slider("Wind drift", &drift).range(-0.3..=0.3),
    ))
}
```

Deriving with `density.map(...)` preserves the reactive dependency instead of snapshotting the binding once (see [Reactive state](../02-core/02-reactive.md)).

When a live parameter changes, its effect depends on which stage reads it:

- Applied immediately to all live particles: `gravity`, `wind`, `turbulence`, `drag`, collision bounds, obstacle positions and radii, `bounce`, `surface_friction`, interaction `radius` and `strength`, `color`, and `softness`.
- Applied to newly spawned particles only: `at`, `rate`, emitter shape/extents, `life`, `speed`, `angle`, `particle_size`, and `spin`.
- Fixed at construction: `max_particles`, `shape`, `additive`, `stretch_with_velocity`, the count of circle obstacles, and whether bounds collision or particle-particle interaction is enabled. Changing these requires building a new `ParticleSystem`.

## Placing a system in a layout

`ParticleSystem` lowers to a [`GpuView`](02-gpu-surface.md) with no intrinsic size, so it expands to fill whatever space its parent offers:

```rust
use waterui::particle::ParticleSystem;
use waterui::prelude::*;

fn celebration_card() -> impl View {
    zstack((
        ParticleSystem::new(2_000)
            .emit_from_rect(1.0, 0.0)
            .at(0.5, -0.05)
            .rate(120_000.0)
            .life(1.4, 2.4)
            .speed(0.3, 0.6)
            .particle_size(0.005, 0.012)
            .gravity(0.0, 0.6),
        vstack((
            text("Order placed"),
            text("Thanks for shopping with us."),
        ))
        .padding(),
    ))
}
```

Along an unconstrained axis (such as inside a scroll view), a bare `ParticleSystem` measures zero unless you give it a frame. Because sprite radius uses `.particle_size(min, max)`, `ViewExt::size(width, height)` works directly on both wrapped and bare particle systems:

```rust
use waterui::particle::particles;
use waterui::prelude::*;

fn pinned_burst() -> impl View {
    particles(2_000)
        .particle_size(0.004, 0.01)
        .size(320.0, 180.0)
}
```

## Rendering offscreen

For visual tests and snapshot review, `ParticleSystem::render_offscreen` steps the simulation headlessly on a shared `&GpuRuntime` without opening a window. Because `ParticleSystem` keeps its internal `GpuContent` renderer private and requires multiple simulation steps before particles spread out, it exposes this dedicated method:

```rust
use core::f32::consts::TAU;
use core::num::NonZeroU32;
use core::time::Duration;
use waterui::graphics::{GpuRuntime, OffscreenImage, OffscreenSize};
use waterui::particle::ParticleSystem;
use waterui::prelude::*;

async fn export_burst(path: &str) -> Result<(), Box<dyn core::error::Error>> {
    let runtime = GpuRuntime::new().await?;
    let size = OffscreenSize::try_from_pixels(600, 600).ok_or("size must be non-zero")?;
    let frames = NonZeroU32::new(8).ok_or("frame count must be non-zero")?;

    let readback = ParticleSystem::new(20_000)
        .emit_from_circle(0.05)
        .at(0.5, 0.5)
        .rate(1_200_000.0)
        .life(0.8, 1.5)
        .speed(0.5, 3.0)
        .angle(0.0, TAU)
        .particle_size(0.003, 0.008)
        .render_offscreen(
            &runtime,
            size,
            &Environment::new(),
            frames,
            Duration::from_secs_f64(1.0 / 60.0),
        )?;

    OffscreenImage::from_readback(&readback).save_png(path)?;
    Ok(())
}
```

One setup frame initializes the GPU buffers, then `frames` deterministic steps of `frame_interval` advance the simulation with no wall-clock sleep. Because the pool starts empty, pick `frames * frame_interval` large enough for particles to leave the emitter and reach the state you want to inspect.

`render_offscreen` returns a `Readback` of premultiplied linear Display P3 floats (`Rgba16Float`), so HDR values above `1.0` from additive blending stay intact. `OffscreenImage::from_readback` converts to straight-alpha sRGB8 for PNG export. Particle spawning is randomized per frame, so inspect snapshots visually rather than comparing hashes (see [Testing](../07-tools/03-testing.md)).

## Next

[Animated gradients](06-gradients.md) covers full-surface reactive and self-animating color fields that need no per-particle simulation.
