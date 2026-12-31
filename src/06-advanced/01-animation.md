# Animation

> **In this chapter, you will:**
> - Attach an `Animation` to a signal so the renderer interpolates every change
> - Choose between cubic Bézier curves, spring physics, and playback modifiers (delay, speed, repeat)
> - Animate view insertion and removal with property transitions and opt-in GPU pixel transitions
> - Morph between built-in shapes with `ShapeExt::morph_to`
> - Implement `Interpolatable` and `Animatable`, and drive an `AnimationTrack` yourself
> - Run code on every animation frame of a visible view with `.on_animation_frame`

WaterUI has no imperative "animate from A to B" call. Instead, you attach an
`Animation` to a reactive signal, and every later update to that signal
interpolates smoothly rather than jumping in one frame. Because the metadata
travels with the signal, any modifier or control reading it animates without
extra wiring. Structural changes, such as a list row appearing or a conditional branch
swapping out, use a declared `Transition`, covered later in this chapter.

## Attaching an animation to a signal

`SignalExt::with` attaches metadata to a signal's emissions. `Animation`,
`Angle`, and `AnimationExt` are in the prelude, so you can pass an `Animation`
straight to `.with(...)` and every downstream consumer receives that timing:

```rust
use waterui::prelude::*;

fn pulsing_box(scale: &Binding<f32>) -> impl View {
    let animated = scale.with(Animation::spring(300.0, 15.0));

    Blue.size(80.0, 80.0).scale(animated)
}
```

Setting `scale` to `1.5` springs the box to its new size. The binding itself
stays plain: `.with(...)` returns a wrapper signal, so one binding can drive
several views with different curves. Uniform scaling takes one factor through
`.scale(factor)`; per-axis scaling uses `.scale_xy(x, y)`.

For standard UI motion, `.animated()` attaches `Animation::DEFAULT`, a 250 ms
ease-in-out in the shared timing engine:

```rust
use waterui::prelude::*;

fn fading(opacity: &Binding<f32>) -> impl View {
    text("Hello").opacity(opacity.animated())
}
```

`.animated()` comes from `AnimationExt`, which the prelude re-exports. Use
`.animated()` for the default timing and `.with(animation)` whenever you choose
a specific curve or spring.

### Switching animation off

A signal carrying no animation metadata leaves the choice to the receiver, so a
control that owns its own motion (a toggle, slider, or progress bar) may still
animate the change. `NoAnimation` disables motion explicitly: the update lands
on the next frame regardless of the receiver's default.

```rust
use waterui::animation::NoAnimation;
use waterui::prelude::*;

fn snapping(angle: &Binding<Angle>) -> impl View {
    Blue.size(60.0, 60.0).rotation(angle.with(NoAnimation))
}
```

`.rotation(...)` takes `impl IntoSignal<Angle>` rather than a raw float, so
units are always explicit: build angles with `Angle::degrees(...)`,
`Angle::radians(...)`, or `Angle::turns(...)` (plus `Angle::ZERO`,
`Angle::QUARTER`, `Angle::HALF`, and `Angle::FULL`).

`NoAnimation` overrides any `Animation` attached anywhere else on the same
change, so both `angle.animated().with(NoAnimation)` and
`angle.with(NoAnimation).animated()` snap immediately. Backends distinguish the
three metadata states (`Animated`, `Unspecified`, `Disabled`) through
`waterui::animation::ChangeAnimation::of`; application code rarely needs to
inspect it directly.

## Cubic Bézier curves

Timed curves map normalized time to progress along a cubic Bézier from `(0, 0)`
to `(1, 1)`. Four constructors match the standard CSS keywords:

| Constructor | Control points | Behavior |
|---|---|---|
| `Animation::linear(duration)` | `(0.0, 0.0, 1.0, 1.0)` | Constant velocity |
| `Animation::ease_in(duration)` | `(0.42, 0.0, 1.0, 1.0)` | Starts slow, accelerates |
| `Animation::ease_out(duration)` | `(0.0, 0.0, 0.58, 1.0)` | Starts fast, decelerates |
| `Animation::ease_in_out(duration)` | `(0.42, 0.0, 0.58, 1.0)` | Slow start and end |

`Animation::bezier` accepts custom control points directly:

```rust
use core::time::Duration;
use waterui::prelude::*;

let gentle = Animation::bezier(Duration::from_millis(400), 0.25, 0.1, 0.25, 1.0);
```

All four coordinates must be finite, and `x1` and `x2` must lie in `[0.0, 1.0]`
so the curve remains a function of time; `y1` and `y2` are unclamped to allow
overshoot. Debug builds assert these bounds in the constructor, and consumers
call `Animation::validated`, which panics in debug builds and logs a contract
violation while falling back to `Animation::DEFAULT` in release builds.

## Spring physics

Drag releases, toggles, and interactive gestures feel stiff on a fixed duration
because real motion responds to initial velocity. WaterUI exposes physical
springs on a unit mass in two ways.

You can pass stiffness and damping coefficients directly with
`Animation::spring(stiffness, damping)`, or work in perceptual terms with
`Animation::spring_response(response, damping_ratio)` and three presets:

```rust
use core::time::Duration;
use waterui::prelude::*;

let custom_physics = Animation::spring(100.0, 10.0);
let perceptual = Animation::spring_response(Duration::from_millis(450), 0.85);

let smooth = Animation::smooth(); // critically damped (damping ratio 1.0), 500 ms response
let snappy = Animation::snappy(); // slight overshoot (0.85), 500 ms response
let bouncy = Animation::bouncy(); // visible bounce (0.70), 500 ms response
```

For `Animation::spring`, the damping ratio is `damping / (2 * sqrt(stiffness))`:
below `1.0` the spring overshoots and oscillates, at `1.0` it reaches the target
as fast as possible without overshoot, and above `1.0` it settles slowly. Both
stiffness and damping (or response and damping ratio) must be finite and
strictly greater than zero, since an undamped spring never settles.

Springs run in real seconds until every lane stays within
`waterui::easing::SETTLE_TOLERANCE` of the target. `Animation::cycle_duration()`
and `Animation::duration()` compute that settling duration from the physics
parameters rather than guessing a fixed constant.

### Delay, speed, and repeat

Any curve or spring accepts schedule modifiers before you attach it to a signal:

```rust
use core::time::Duration;
use waterui::animation::Repeat;
use waterui::prelude::*;

let staggered = Animation::ease_out(Duration::from_millis(250))
    .delay(Duration::from_millis(80))
    .speed(1.25);

let pulsing = Animation::ease_in_out(Duration::from_millis(600))
    .repeat(Repeat::Forever { autoreverse: true });
```

`Repeat` has three variants: `Repeat::Once` (the default),
`Repeat::Count { count, autoreverse }`, and `Repeat::Forever { autoreverse }`.
`Animation::total_duration()` returns `Option<Duration>`, yielding `None` for
`Repeat::Forever`; `Animation::duration()` returns `Duration::MAX` instead.

## Timing and easing curves as values

`Animation::timing()` returns the single-cycle `Timing` enum: either
`Timing::Curve { curve: CubicBezier, duration }` or `Timing::Spring(Spring)`.
`Animation::playback()` returns the full `Playback` schedule with delay, speed,
and repeat.

When you only need a normalized timing curve without a duration or schedule, use
`waterui::easing::EasingCurve`. It represents a cubic Bézier with the CSS
constants `LINEAR`, `EASE`, `EASE_IN`, `EASE_OUT`, and `EASE_IN_OUT`, plus
`EasingCurve::bezier(x1, y1, x2, y2)`:

```rust
use core::time::Duration;
use waterui::easing::{EasingCurve, Timing};
use waterui::prelude::*;

let anim = Animation::ease_in(Duration::from_millis(200));
assert_eq!(
    anim.timing(),
    Timing::Curve {
        curve: EasingCurve::EASE_IN.cubic_bezier(),
        duration: 0.2,
    }
);

// Ease-out is already past 0.5 at the halfway mark.
assert!(EasingCurve::EASE_OUT.ease(0.5) > 0.5);
```

Both `waterui-animation` and the Cherenkov rendering engine evaluate curves and
springs through the same `waterui-easing` math, so sampled values agree across
CPU tracks, GPU transitions, and native backends.

## Different curves, one state change

Because each signal carries its own metadata, one state flip can animate several
properties on independent schedules:

```rust
use core::time::Duration;
use waterui::prelude::*;

fn card(revealed: &Binding<bool>) -> impl View {
    let opacity = revealed
        .select(1.0_f32, 0.0_f32)
        .with(Animation::ease_in_out(Duration::from_millis(300)));
    let offset_y = revealed
        .select(0.0_f32, 100.0_f32)
        .with(Animation::spring(100.0, 10.0));
    let scale = revealed
        .select(1.0_f32, 0.8_f32)
        .with(Animation::ease_out(Duration::from_millis(250)));

    text("Now you see me")
        .padding()
        .opacity(opacity)
        .offset(0.0, offset_y)
        .scale(scale)
}
```

Flipping `revealed` starts all three animations at once and lets each settle on
its own curve. Derived signals work the same way: attach `.animated()` or
`.with(...)` after `.map(...)` or `.zip(...)`.

```rust
use core::time::Duration;
use waterui::prelude::*;

let count = Binding::i32(0);
let opacity = count.map(|n: i32| if n > 5 { 1.0_f32 } else { 0.5 }).animated();

let width = Binding::f32(0.0);
let height = Binding::f32(0.0);
let area = width
    .zip(&height)
    .map(|(w, h)| w * h)
    .with(Animation::ease_in_out(Duration::from_millis(250)));
```

## What reads animation metadata

The visual modifiers `.scale()`, `.scale_xy()`, `.scale_from()`,
`.scale_xy_from()`, `.rotation()`, `.rotation_from()`, `.offset()`, and
`.opacity()` read signal metadata and interpolate frame by frame without
re-running layout. Controls that own a value, such as `progress`, toggles, and
sliders, also respect animation metadata on their bound signals.

Layout parameters like a stack's `spacing` or a frame's `width` accept signals
too, but changing them re-runs layout. When you want smooth 60/120 Hz motion,
animate a transform on top of a stable layout rather than animating layout
dimensions directly.

## Animating structure with transitions

A signal animation interpolates a property on an existing view; it cannot
animate a view being inserted into or removed from the tree. For structural
changes, `ViewExt::transition` declares how a view enters and leaves:

```rust
use core::time::Duration;
use waterui::layout::stack::VStack;
use waterui::prelude::*;

#[derive(Clone, Identifiable)]
struct Message {
    #[id]
    id: u64,
    title: Str,
}

fn inbox(rows: &BindingList<Message>) -> impl View {
    VStack::for_each(rows.clone(), |message: Message| {
        text(message.title)
            .transition(PropertyTransition::opacity())
            .animation(Animation::ease_out(Duration::from_millis(220)))
    })
    .spacing(4.0)
}
```

`.transition(...)` wraps the view in `Transitioned<V>`, whose `.animation(...)`
sets the timing shared across the transition (defaulting to
`Animation::DEFAULT`). Ordinary property updates never trigger a transition;
only structural insertion and removal do. On a collection row, the transition
tracks row membership. On a `Dynamic` view (the mechanism behind `watch` and
`when`; see [the conditional chapter](../03-ui/06-conditional.md)), it animates
the swap between old and new branches.

Removal follows a fixed contract (section 4.5 of
[the layout spec](https://github.com/water-rs/waterui/blob/main/docs/layout-spec.md)):

- The outgoing view leaves the accessibility tree, hit testing, and focus
  immediately. Only a non-interactive visual remains while it animates out.
- A leaving collection row keeps its last measured layout slot until the
  transition completes, after which siblings close the gap.
- Content replaced inside `watch` or `when` holds no layout slot: the container
  sizes the new view immediately while the old visual finishes beneath it.
- An inserted row receives its normal layout slot right away and animates its
  visuals in. Re-inserting an item that is still exiting spawns a fresh row
  while the old visual finishes on its own clock.

Put `.transition(...)` last in a row's modifier chain so the container reads it
from the outermost wrapper. Rows without a transition appear and vanish in a
single frame.

### Property transitions

`PropertyTransition` covers native property effects without capturing view
pixels. Each constructor describes the view's absent endpoint (`progress = 1.0`);
insertion plays the same path in reverse (`1.0 -> 0.0`):

| Constructor | Absent state |
|---|---|
| `PropertyTransition::opacity()` | Fully transparent |
| `PropertyTransition::scale(factor)` | Scaled uniformly about the center |
| `PropertyTransition::offset(x, y)` | Displaced by `(x, y)` logical pixels |
| `PropertyTransition::move_in(edge)` | Displaced by one slot extent toward `edge` |
| `PropertyTransition::slide()` | Enters from `Edge::Leading`, leaves toward `Edge::Trailing` |
| `PropertyTransition::blur(radius)` | Blurred by `radius` logical pixels |
| `PropertyTransition::rotation(angle)` | Rotated clockwise by `Angle` |

`Edge` has four logical variants (`Top`, `Bottom`, `Leading`, `Trailing`);
`Leading` and `Trailing` flip automatically in right-to-left layouts. Combine
multiple effects with `Transition::combined`, and split insertion from removal
with `AnyTransition::asymmetric`:

```rust
use core::time::Duration;
use waterui::prelude::*;

fn toast_transition() -> impl Transition {
    AnyTransition::asymmetric(
        PropertyTransition::move_in(Edge::Bottom)
            .combined(PropertyTransition::opacity()),
        PropertyTransition::scale(0.9)
            .combined(PropertyTransition::rotation(Angle::degrees(-4.0)))
            .combined(PropertyTransition::opacity()),
    )
}

fn toast(message: Str) -> impl View {
    text(message)
        .padding()
        .transition(toast_transition())
        .animation(Animation::ease_out(Duration::from_millis(200)))
}
```

Combined transitions share a single animation clock and progress signal.

### GPU pixel transitions

For effects that deform or shatter the rendered pixels of a view, enable the
opt-in `transition` feature on `waterui` (which implies `gpu`):

```toml
waterui = { version = "0.6", features = ["transition"] }
```

This exposes `waterui::transition` with five self-drawn GPU transitions, each
implementing `Transition`:

| Transition | Visual effect | Notable builders |
|---|---|---|
| `Disintegrate` | Breaks the view into color-sampled dust blocks along a sweep front | `sweep`, `block_size`, `drift`, `gravity`, `curl`, `curl_frequency`, `jitter`, `seed` |
| `Dissolve` | Erodes pixels along a fractal noise threshold with a glowing edge | `scale`, `edge_width`, `glow_color`, `glow_intensity`, `seed` |
| `Pixelate` | Grows mosaic blocks that shrink and drop out | `max_block_size`, `seed` |
| `Burn` | Advances a directional fire front with char darkening and embers | `edge`, `flame_width`, `char_width`, `noise_scale`, `seed` |
| `Shatter` | Fractures the view into Voronoi shards with spread, spin, and gravity | `grid`, `spread`, `gravity`, `spin`, `seed` |

Like property transitions, pixel transitions play forward on removal and in
reverse on insertion, compose with `AnyTransition::asymmetric`, and automatically
collapse to a plain opacity fade when reduced motion is active:

```rust
use core::time::Duration;
use waterui::prelude::*;
use waterui::transition::{Burn, Disintegrate, Dissolve, Pixelate, Shatter};

fn dramatic_card(visible: &Binding<bool>) -> impl View {
    let fx = AnyTransition::asymmetric(
        Dissolve::new().scale(12.0),
        Disintegrate::new().sweep(Edge::Trailing).block_size(2.5),
    );

    let _others = (
        Pixelate::new().max_block_size(20.0),
        Burn::new().edge(Edge::Bottom),
        Shatter::new().grid(6, 4).spread(0.5),
    );

    when(visible.clone(), move || {
        text("Archived")
            .padding()
            .transition(fx.clone())
            .animation(Animation::ease_in_out(Duration::from_millis(500)))
    })
}
```

Removal captures the view once into a frozen texture and renders the effect in a
window-level overlay so particles and shards can travel outside the original
layout bounds.

### Reduced motion

Every `Transition` defines a reduced fallback through `Transition::reduced`,
which defaults to `PropertyTransition::opacity()`. When `ReduceMotion` is active
in the environment, each transition site starts the reduced form instead:
movement, scale, rotation, blur, and GPU pixel effects collapse to a fade.

Platform hosts install `ReduceMotion` from the operating system's accessibility
setting at startup and update its underlying signal live when the user toggles
it. `ReduceMotion` wraps a private `Computed<bool>`; build custom scopes or test
overrides with `ReduceMotion::new(...)`, which accepts a `bool`,
`Binding<bool>`, or `Computed<bool>`:

```rust
use waterui::prelude::*;

fn settings(reduce_motion: &Binding<bool>) -> impl View {
    vstack((text("Notifications"), text("Privacy")))
        .with(ReduceMotion::new(reduce_motion.clone()))
}
```

In unit tests, insert it directly into the `Environment`:

```rust
use waterui::prelude::*;

let mut env = Environment::new();
env.insert(ReduceMotion::new(true));
assert!(ReduceMotion::is_reduced(&env));
```

## Scrolling with an animation

`ScrollController::animate_to` takes the same `Animation` type, so scripted
scrolls can follow any curve or spring (`Animation::DEFAULT` uses the backend's
native scroll motion). A newer request or manual user scrolling cancels an
in-flight animated scroll:

```rust
use waterui::layout::{Point, scroll::ScrollController};
use waterui::prelude::*;

let controller = ScrollController::new(Point::zero());
controller.scroll_to(Point::new(0.0, 2_400.0));
controller.animate_to(Point::zero(), Animation::spring(100.0, 10.0));
```

Attach the controller with `ScrollView::scroll_controller`. See
[the lists chapter](../03-ui/05-lists.md) and
[the layout chapter](../03-ui/02-layout.md) for scroll views.

## Shape morphing

Shapes are geometry rather than scalar properties, so `ShapeExt::morph_to`
interpolates between built-in shapes directly and renders the live silhouette on
a `Canvas`. Every backend draws the same outline in both square and non-square
bounds:

```rust
use core::time::Duration;
use waterui::animation::Repeat;
use waterui::prelude::*;

fn morphs() -> impl View {
    hstack((
        Circle
            .morph_to(RoundedRectangle::new(0.22), Color::srgb_hex("#3B82F6"))
            .animation(
                Animation::ease_in_out(Duration::from_millis(1100))
                    .repeat(Repeat::Forever { autoreverse: true }),
            )
            .size(90.0, 90.0),
        Rectangle
            .morph_to(Capsule, Color::srgb_hex("#10B981"))
            .animation(Animation::ease_out(Duration::from_millis(900)))
            .size(128.0, 72.0),
    ))
}
```

By default, `MorphShape` runs a 900 ms ease-in-out repeating forever with
autoreverse. Override the timing with `.animation(Animation)`, or take direct
control with a reactive progress signal in `[0.0, 1.0]`, which overrides the
clock:

```rust
use waterui::prelude::*;

fn manual_morph(progress: &Binding<f32>) -> impl View {
    Circle
        .morph_to(Rectangle, Color::srgb_hex("#EF4444"))
        .progress(progress.clone())
        .size(100.0, 100.0)
}
```

Morphing supports all parameterized built-in shapes (`Rectangle`, `Circle`,
`Ellipse`, `Capsule`, `RoundedRectangle`, `UnevenRoundedRectangle`,
`FixedRoundedRectangle`, and `FixedUnevenRoundedRectangle`). A custom `Path` has
no corner parameters to blend; passing one triggers a contract violation that
panics in debug builds and holds the other shape steady in release builds.

## Making your own types animatable

Animation tracks blend values by decomposing them into scalar `f64` lanes.
`Interpolatable` (in `waterui::easing`) defines that lane layout so curves can
blend every lane in lockstep and springs can carry per-lane velocity across
mid-flight retargets. `Animatable` (in `waterui::animation`) maps a type to its
`Interpolatable` payload and back:

```rust
use core::time::Duration;
use waterui::animation::Animatable;
use waterui::easing::Interpolatable;
use waterui::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Rgb {
    r: f32,
    g: f32,
    b: f32,
}

impl Interpolatable for Rgb {
    const LANES: usize = 3;

    fn write_lanes(&self, lanes: &mut [f64]) {
        lanes[0] = f64::from(self.r);
        lanes[1] = f64::from(self.g);
        lanes[2] = f64::from(self.b);
    }

    fn from_lanes(lanes: &[f64]) -> Self {
        Self {
            r: lanes[0] as f32,
            g: lanes[1] as f32,
            b: lanes[2] as f32,
        }
    }
}

impl Animatable for Rgb {
    type AnimatableData = Self;

    fn animatable_data(&self) -> Self::AnimatableData {
        *self
    }

    fn from_animatable_data(data: Self::AnimatableData) -> Self {
        data
    }
}

let red = Rgb { r: 1.0, g: 0.0, b: 0.0 };
let blue = Rgb { r: 0.0, g: 0.0, b: 1.0 };
let mid = Animation::linear(Duration::from_millis(100)).interpolate(
    &red,
    &blue,
    Duration::from_millis(50),
);
assert!((mid.r - 0.5).abs() < 1e-5 && (mid.b - 0.5).abs() < 1e-5);
```

`Interpolatable` provides `lerp(&self, other: &Self, t: f64)` automatically from
your lane methods. The framework already implements `Interpolatable` and
`Animatable` for `f32`, `f64`, tuples up to four elements, and fixed-size arrays
(and `Interpolatable` for `Angle`). If your type is a plain group of scalars,
set `type AnimatableData = [f32; 3];` (or a tuple) in `Animatable` and skip
implementing `Interpolatable` altogether.

## Driving a timeline yourself

Custom renderers and GPU views often own their frame loop. `AnimationTrack<T>`
holds one `Animatable` value plus its active animation and advances by a frame
delta:

```rust
use core::time::Duration;
use waterui::animation::AnimationTrack;
use waterui::prelude::*;

let mut track = AnimationTrack::new(0.0_f32);
track.set_target(1.0, Some(Animation::ease_in_out(Duration::from_millis(120))));
assert!(track.is_active());

while track.advance(Duration::from_millis(16)) {
    let _sample = track.value();
}
assert_eq!(track.value(), 1.0);
```

`advance` returns `true` while motion is still in progress and snaps exactly to
the target on completion. Calling `set_target` mid-flight starts from the
current value and carries over the current per-lane velocity, so an interrupted
spring redirects smoothly instead of snapping to zero velocity. Passing `None`
(or a zero-duration, non-repeating curve with no delay) snaps immediately. For
stateless one-off sampling without a track, call `Animation::interpolate`,
`Animation::progress`, or `Animation::is_complete` directly with an elapsed
`Duration`.

## Running code on every frame

An `Animation` needs a target. Motion that you compute step by step, such as a
wheel slowing down under friction, has none until it stops. Attach
`.on_animation_frame(active, handler)` to the view that shows it: while the view
is visible and `active` is true, the handler runs on the UI thread once per
window frame, before that frame is rendered.

```rust
use waterui::prelude::*;

fn wheel(degrees: &Binding<f32>, velocity: &Binding<f32>) -> impl View {
    let moving = velocity.clone().map(|velocity| velocity.abs() > 1.0);
    let spin = velocity.clone();
    let (degrees, velocity) = (degrees.clone(), velocity.clone());

    vstack((
        Blue.size(80.0, 80.0)
            .rotation(degrees.clone().map(Angle::degrees))
            .on_animation_frame(moving, move |frame: AnimationFrame| {
                let seconds = frame.delta().as_secs_f32();
                let speed = velocity.snapshot();
                degrees.set((degrees.snapshot() + speed * seconds) % 360.0);
                velocity.set(speed * (-1.5 * seconds).exp());
            }),
        button("Spin").action(move || spin.set(720.0)),
    ))
}
```

`active` takes a `bool` or any boolean signal. Here it is derived from the
velocity, so the callbacks stop by themselves once the wheel has nearly stopped,
and start again when the button sets a new velocity.

`AnimationFrame` carries two values:

- `delta()` is the time since the previous callback. Scale motion by it rather
  than by a fixed step, because displays refresh at different rates. It is zero
  on the first callback and on the first one after the view was hidden or
  `active` was false, so motion resumes where it stopped instead of jumping.
- `presentation_time()` is the platform's estimate of when the frame reaches the
  screen, or `None` where the platform gives none.

A callback does not repaint anything on its own; the views reading the signals
you set in it do. To ask for a particular refresh rate, add
[`.frame_rate(rate)`](../02-core/04-modifiers.md). The callback also ignores
`ReduceMotion`, so include that setting in `active` when the motion is only
decorative. Extractors may follow the frame argument, as in `.on_change`.

Use an `Animation` whenever there is a target value: the renderer interpolates
it without running your code each frame.

## Testing animation

In `waterui-testing`, the animation clock is virtual: time advances only when
your test pumps frames, not by wall-clock time. Skip `std::thread::sleep` and
drive frames with `OffscreenApp::pump_for`:

```rust,ignore
use std::time::Duration;
use waterui_testing::{Role, TestStyle, ui};

let mut rows = BindingList::from(vec![
    Message { id: 1, title: "Welcome".into() },
    Message { id: 2, title: "Invoice".into() },
]);
let view_rows = rows.clone();
let mut app = ui()
    .viewport(240, 160)
    .theme(TestStyle::new())
    .mount_offscreen(move || inbox(&view_rows));

// The removed row leaves the accessibility tree on the next frame...
let _ = rows.remove(0);
app.pump_for(Duration::from_millis(16));
assert_eq!(app.query().role(Role::LABEL).all().len(), 1);

// ...while its 220 ms removal keeps the layout slot; sample mid-exit, then settled.
app.pump_for(Duration::from_millis(90));
app.pump_for(Duration::from_millis(200));
```

This snippet reuses `inbox` and `Message` from the transition section above and
requires `waterui-testing` as a dev-dependency. `pump_until(timeout, condition)`
pumps frames until a predicate succeeds. See
[the testing chapter](../07-tools/03-testing.md) for the query and snapshot
APIs.

## What's next

Animations respond to state changes; in the [next chapter](02-gestures.md), you
will recognize taps, drags, pinches, and rotations to drive that state. For the
signals themselves, see [the reactive chapter](../02-core/02-reactive.md); for
visual transform modifiers, see
[the modifiers chapter](../02-core/04-modifiers.md).
