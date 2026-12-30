# Gestures, hover, and haptics

> **In this chapter, you will:**
> - Predict which view receives a press under WaterUI's pass-through hit-testing model
> - Attach tap, long-press, drag, pinch, and rotation gestures and inspect their typed event payloads
> - Compose gestures sequentially, simultaneously, and exclusively
> - React to pointer hover, cursor motion, and custom `CursorStyle` values
> - Drive visuals from `InteractionState` and trigger haptic feedback with the `haptics` feature

A gesture in WaterUI is a plain descriptor. You declare what interaction to
recognize and supply a handler; every backend feeds the same recognizer
contract, so thresholds, timing, and composition rules behave identically across
platforms.

The prelude brings the `gesture`, `cursor`, `event`, and `interaction` modules
into scope, while the individual gesture, event, and cursor types are imported
explicitly (`use waterui::gesture::TapGesture;`,
`use waterui::cursor::CursorStyle;`).

## Hit-testing model

WaterUI uses pass-through hit testing: non-interactive views (plain `Text`,
`Spacer`, layout stacks) let presses pass straight through to whatever lies
behind them in Z-order. Interactive views (`Button`, sliders, fields, or any
view carrying a gesture or draggable modifier) capture presses within their
bounds.

In a `ZStack` or overlay, the topmost interactive view under the pointer wins,
even when non-interactive views sit above it. When a tap misses a view you
expected it to reach, check whether an interactive sibling sits above it.

`.hittable(enabled)` overrides hit testing per view and takes
`impl IntoSignal<bool>`. Passing `false` makes the view and its entire subtree
transparent to presses without changing how it draws. `true` is the default and
never forces a non-interactive view to block touches.

```rust
use waterui::prelude::*;

fn dismissible_banner() -> impl View {
    let visible: Binding<bool> = binding(true);

    zstack((
        button("Underneath").action(|| waterui::log::info!("reached")),
        // Once dismissed, the banner fades out and stops catching taps
        // so presses reach the button underneath.
        button("Dismiss banner")
            .action(|State(visible): State<Binding<bool>>| visible.set(false))
            .state(&visible)
            .opacity(visible.select(1.0, 0.0))
            .hittable(visible),
    ))
}
```

`.disabled(true)` is stronger: it blocks hit testing, applies the platform
disabled appearance, and marks controls in the subtree disabled for assistive
technology. See [Controls](../03-ui/03-controls.md).

## Tap, long press, and drag

`ViewExt::gesture(descriptor, handler)` attaches any gesture recognizer. The
handler receives the gesture's typed event payload as its first parameter,
followed by any environment extractors:

```rust
use waterui::gesture::{TapEvent, TapGesture};
use waterui::prelude::*;

fn tappable() -> impl View {
    text("Tap me").gesture(TapGesture::new(), |event: TapEvent| {
        waterui::log::info!(?event, "tapped");
    })
}
```

All five gesture descriptors are `#[non_exhaustive]` and built through their
constructors:

```rust
use core::num::NonZeroU32;
use core::time::Duration;
use waterui::gesture::{
    DragGesture, LongPressGesture, MagnificationGesture, RotationGesture, TapGesture,
};
use waterui::prelude::*;

let single = TapGesture::new();
let double = TapGesture::repeat(NonZeroU32::new(2).unwrap());
let default_press = LongPressGesture::new(); // platform long-press timeout
let custom_press = LongPressGesture::new().minimum_duration(Duration::from_millis(500));
let drag = DragGesture::new(5.0); // 5 logical points of travel before starting
let pinch = MagnificationGesture::new(1.0); // initial scale factor
let rotation = RotationGesture::new(Angle::ZERO); // initial angle
```

`LongPressGesture::new()` follows the platform's standard long-press timeout;
chain `.minimum_duration(Duration)` only when you need a specific hold time.
`DragGesture::new(min_distance)` takes an `f32` travel threshold in logical
points and only *detects* pointer movement; moving typed data between views uses
[drag and drop](10-drag-drop.md).

When you do not need the event payload, two `ViewExt` shortcuts take an
ordinary `Handler`:

| Modifier | Behavior |
|---|---|
| `.on_tap(handler)` | Single primary tap (`TapGesture::new()`), no event parameter |
| `.on_long_press(handler)` | Platform-default long press (`LongPressGesture::new()`), no event parameter |

Use `.on_tap` for tappable content such as cards or list rows. Reach for
`button(..)` whenever an element is semantically a button so it gets platform
chrome and the button accessibility role.

### Pointer buttons

Tap, long-press, and drag gestures listen to `PointerButtons::PRIMARY` by
default (a touch or pen contact counts as primary). Call `.buttons(...)` with a
`PointerButtons` bitflag (`PRIMARY`, `SECONDARY`, `MIDDLE`, `BACK`, `FORWARD`)
to accept other mouse buttons. A pointer sequence belongs to the single button
that started it, and a secondary-button gesture yields to a `.context_menu`
attached at the same point.

```rust
use waterui::gesture::{PointerButtons, TapEvent, TapGesture};
use waterui::prelude::*;

fn closable_tab() -> impl View {
    text("Tab").gesture(
        TapGesture::new().buttons(PointerButtons::MIDDLE),
        |_: TapEvent| waterui::log::info!("middle click closes the tab"),
    )
}
```

## Passing state to a handler

Every interaction callback uses WaterUI's extractor model: inject values into
the environment with `.state(&value)` (either chained after the modifier on the
same view or installed on an ancestor), then extract them with `State<T>` or a
bare `#[state]` type:

```rust
use waterui::prelude::*;

fn counter() -> impl View {
    let count: Binding<i32> = binding(0);

    text!("Tapped {count} times")
        .padding()
        .on_tap(|State(count): State<Binding<i32>>| *count.get_mut() += 1)
        .state(&count)
}
```

Because `text!` subscribes directly to `count`, tapping updates the label in
place without rebuilding the view or re-registering the gesture. When using
`.gesture(...)`, the event payload comes first and extractors follow it:

```rust
use core::num::NonZeroU32;
use waterui::gesture::{TapEvent, TapGesture};
use waterui::prelude::*;

fn double_tap_counter() -> impl View {
    let count: Binding<i32> = binding(0);

    text!("Double-tap count: {count}")
        .gesture(
            TapGesture::repeat(NonZeroU32::new(2).unwrap()),
            |_: TapEvent, State(count): State<Binding<i32>>| *count.get_mut() += 1,
        )
        .state(&count)
}
```

If a handler expects the wrong gesture's event type (for instance `DragEvent` on
a `TapGesture`), compilation fails immediately.

## Event payloads

Each gesture descriptor is paired with a concrete event type passed as the
handler's first argument:

| Descriptor | Event type | Accessors |
|---|---|---|
| `TapGesture` | `TapEvent` | `location()`, `count()`, `button()` |
| `LongPressGesture` | `LongPressEvent` | `location()`, `duration()`, `button()` |
| `DragGesture` | `DragEvent` | `phase()`, `location()`, `translation()`, `velocity()`, `button()` |
| `MagnificationGesture` | `MagnificationEvent` | `phase()`, `center()`, `scale()`, `velocity()` |
| `RotationGesture` | `RotationEvent` | `phase()`, `center()`, `angle()`, `velocity()` |
| `Gesture` (composed) | `GestureEvent` | `Tap(..)`, `LongPress(..)`, `Drag(..)`, `Magnification(..)`, `Rotation(..)` |

Coordinates (`location()`, `translation()`, `velocity()`, `center()`) are
`waterui::layout::Point` values in logical points relative to the view's own
bounds. `LongPressEvent::duration()` returns a `Duration`, and
`RotationEvent::angle()` returns an `Angle`. Continuous gestures (drag,
magnification, rotation) invoke the handler across `GesturePhase::Started`,
`Updated`, `Ended`, and `Cancelled`; discrete gestures (tap, long press) fire
once upon recognition.

```rust
use waterui::gesture::{DragEvent, DragGesture, GesturePhase};
use waterui::prelude::*;

fn drag_readout() -> impl View {
    let dx: Binding<f32> = binding(0.0);

    vstack((
        text!("Horizontal travel: {dx}"),
        text("Drag me").padding().gesture(
            DragGesture::new(5.0),
            |event: DragEvent, State(dx): State<Binding<f32>>| {
                if event.phase() == GesturePhase::Cancelled {
                    dx.set(0.0);
                } else {
                    dx.set(event.translation().x);
                }
            },
        ),
    ))
    .state(&dx)
}
```

Here `.state(&dx)` sits on the enclosing `vstack`, an ancestor of the gesture,
which works just as well as chaining it directly on the child. Repeated
parameters of the same state type bind positionally to `.state()` call order;
wrapping related bindings in a `#[state]` struct avoids ambiguity.

## Combining gestures

Every gesture descriptor and `Gesture` itself exposes three composition methods.
Each returns the erased `Gesture` enum, which can be nested further and passed
directly to `.gesture(...)`:

| Method | Meaning |
|---|---|
| `.then(g)` | Arms `g` once the first gesture succeeds; the handler runs when `g` completes |
| `.simultaneously_with(g)` | Recognizes both in parallel; the handler runs whenever either fires |
| `.exclusively_before(g)` | Gives the first gesture priority; whichever fires first wins |

A composed `Gesture` delivers a `GestureEvent` enum so the handler can match
whichever branch fired:

```rust
use core::time::Duration;
use waterui::gesture::{DragGesture, GestureEvent, LongPressGesture, TapGesture};
use waterui::prelude::*;

fn composed() -> impl View {
    let status: Binding<&'static str> = binding("Waiting");

    vstack((
        text!("{status}"),
        text("Tap, then hold").padding().gesture(
            TapGesture::new()
                .then(LongPressGesture::new().minimum_duration(Duration::from_millis(300))),
            |_: GestureEvent, State(status): State<Binding<&'static str>>| {
                status.set("Chain complete");
            },
        ),
        text("Hold or tap").padding().gesture(
            LongPressGesture::new()
                .minimum_duration(Duration::from_millis(500))
                .exclusively_before(TapGesture::new()),
            |event: GestureEvent| match event {
                GestureEvent::LongPress(_) => waterui::log::info!("held"),
                GestureEvent::Tap(_) => waterui::log::info!("tapped"),
                _ => {}
            },
        ),
        text("Tap or drag").padding().gesture(
            TapGesture::new().simultaneously_with(DragGesture::new(8.0)),
            |event: GestureEvent| waterui::log::info!(?event, "tap or drag"),
        ),
    ))
    .state(&status)
}
```

There are no separate `.simultaneous_gesture` or `.high_priority_gesture`
modifiers; compose the descriptors explicitly whenever two recognizers on the
same view need to coordinate.

## Hover

`.on_hover(handler)` fires with `true` when a pointer enters the view's bounds
and `false` when it leaves. Use `.on_hover_enter(handler)` and
`.on_hover_exit(handler)` when enter and exit need distinct callbacks (neither
carries an event argument), and `.on_hover_move(|event: HoverEvent, ...| ...)`
(importing `HoverEvent` from `waterui::event`) to track pointer coordinates
inside the view via `event.location()`.

Hover exists only where a pointer device is present (macOS, desktop Linux and
Windows, iPadOS with a trackpad, Android with a pointer). Touch-only devices
never fire hover events, so never hide a required action behind hover alone.

Drive hover visuals from reactive state instead of rebuilding the view: stack
the resting and hovered layers and cross-fade their opacities while animating
scale on the signal (see [Animation](01-animation.md)):

```rust
use waterui::prelude::*;

fn hover_card() -> impl View {
    let hovered: Binding<bool> = binding(false);
    let scale = hovered.select(1.05, 1.0).with(Animation::snappy());

    zstack((
        Color::srgb(33, 150, 243)
            .with_opacity(0.3)
            .opacity(hovered.select(0.0, 1.0).animated()),
        Color::srgb(76, 175, 80)
            .with_opacity(0.5)
            .opacity(hovered.select(1.0, 0.0).animated()),
        text("Hover me").padding(),
    ))
    .width(200.0)
    .height(80.0)
    .on_hover(|is_hovered: bool, State(hovered): State<Binding<bool>>| {
        hovered.set(is_hovered);
    })
    .state(&hovered)
    .scale(scale)
}
```

## Pointer cursor

`.cursor(style)` takes `impl IntoSignal<CursorStyle>`: either a fixed style or a
reactive signal. The style applies while the pointer is inside the view's bounds
and reverts automatically when the pointer exits.

```rust
use waterui::cursor::CursorStyle;
use waterui::gesture::{DragEvent, DragGesture, GesturePhase};
use waterui::prelude::*;

fn cursors() -> impl View {
    let dragging: Binding<bool> = binding(false);

    vstack((
        text("Open the docs").cursor(CursorStyle::PointingHand),
        text("Drag handle")
            .cursor(dragging.select(CursorStyle::ClosedHand, CursorStyle::OpenHand))
            .gesture(
                DragGesture::new(0.0),
                |event: DragEvent, State(dragging): State<Binding<bool>>| {
                    dragging.set(matches!(
                        event.phase(),
                        GesturePhase::Started | GesturePhase::Updated
                    ));
                },
            )
            .state(&dragging),
    ))
}
```

`CursorStyle` is `#[non_exhaustive]`. Beyond the default `Arrow`, it covers
standard pointers (`PointingHand`, `IBeam`, `Crosshair`, `NotAllowed`, `Wait`,
`Move`, `Copy`), grab cursors (`OpenHand`, `ClosedHand`), directional resize
arrows (`ResizeLeft`, `ResizeRight`, `ResizeUp`, `ResizeDown`,
`ResizeLeftRight`, `ResizeUpDown`), and `Hidden` (which hides the pointer inside
the view for fullscreen video or custom drawing reticles). Styles unavailable on
a given platform fall back to the default arrow. On iPadOS, Hydrolysis maps any
non-text, non-arrow style (such as `PointingHand`) to a `UIPointerEffect` hover
highlight over the view's bounds.

## Reactive pressed and focus visuals

`.on_hover` tracks the pointer on *that* view alone. When surrounding chrome
(an elevation shadow, border outline, or chip container) needs to follow an inner
control's full interaction state, attach `.interaction_state(&binding)`. The
backend writes the `InteractionState` of the outermost interactive control at or
inside that view whenever its state changes, and leaves the binding at
`InteractionState::empty()` if no interactive control is present.

`InteractionState` is a bitflags set containing `HOVERED`, `FOCUSED`
(keyboard-visible focus, like CSS `:focus-visible`, never a mouse click),
`PRESSED`, `DRAGGED`, `SELECTED`, and `DISABLED`. Because flags combine, always
test with `.contains(...)` rather than `==`.

```rust
use waterui::interaction::InteractionState;
use waterui::prelude::*;

fn pressable_chip() -> impl View {
    let state: Binding<InteractionState> = binding(InteractionState::empty());
    let pressed = state.map(|s: InteractionState| s.contains(InteractionState::PRESSED));
    // The whole chip sinks two points while its button is pressed.
    let sink = pressed.select(2.0_f32, 0.0_f32);

    vstack((
        text("Filter"),
        button("Apply").action(|| waterui::log::info!("applied")),
    ))
    .offset(0.0, sink)
    .interaction_state(&state)
}
```

Theme authors describe per-state values with `StateValue<T>`: chain
`.when(InteractionState::..., value)` in precedence order and call
`.resolve(state)` to get the first matching override. `.selected(signal)` sets
`InteractionState::SELECTED` on the control it modifies (and reports selected
state to assistive technology) without propagating into nested controls.

## Haptic feedback

Haptic feedback sits behind the opt-in `haptics` feature (backed by
`waterkit-haptic`), so apps that do not need it skip those platform bindings:

```toml
waterui = { version = "0.6", features = ["haptics"] }
```

With `haptics` enabled, `waterui::haptic` exposes `Feedback`, `Haptic`,
`Intensity`, `HapticPattern`, `HapticCapabilities`, and `HapticError`, and the
prelude re-exports `Feedback`, `Haptic`, and `Intensity`.

To fire haptics declaratively from state, attach
`.sensory_feedback(feedback, &trigger)` to any view. It watches `trigger` (any
signal whose output implements `PartialEq + Clone`), skips the initial mount,
and plays `feedback` whenever the value changes. `Feedback` has five variants:
`Success`, `Warning`, `Error`, `Selection`, and `Impact(Intensity)`.

To trigger haptics imperatively inside an async action or local task, call
`Haptic::impact(intensity).await`, `Haptic::selection().await`,
`Haptic::notification_success().await`, or `Haptic::play(&pattern).await`.
`Intensity` defines `LOW` (0.25), `MEDIUM` (0.5), `HIGH` (0.75), `MAX` (1.0),
and validated custom values via `Intensity::new(f32)`.

```rust
use core::time::Duration;
use waterui::haptic::HapticPattern;
use waterui::prelude::*;

fn haptic_controls() -> impl View {
    let saved_count: Binding<i32> = binding(0);

    vstack((
        button("Save")
            .action(|State(count): State<Binding<i32>>| *count.get_mut() += 1)
            .state(&saved_count)
            .sensory_feedback(Feedback::Success, &saved_count),
        button("Confirm")
            .action_async(|| async {
                let _ = Haptic::impact(Intensity::HIGH).await;
            }),
        button("Pulse").action_async(|| async {
            let pattern = HapticPattern::builder()
                .add(Duration::from_millis(80), Intensity::MEDIUM)
                .pause(Duration::from_millis(40))
                .add(Duration::from_millis(120), Intensity::MAX)
                .build();
            let _ = Haptic::play(&pattern).await;
        }),
    ))
}
```

## Where next

Gestures detect pointer interactions on a single view.
[Drag and drop](10-drag-drop.md) carries typed values between views and
applications, and [Keyboard input and focus](09-keyboard-focus.md) covers key
handling, focus bindings, and system-wide global hotkeys. For how extractors
like `State<T>` and `#[state]` resolve, see
[Controls](../03-ui/03-controls.md) and
[the environment chapter](../02-core/03-environment.md).
