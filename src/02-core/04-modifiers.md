# Modifiers and ViewExt

> **In this chapter, you will:**
> - See how modifier chaining wraps a view in nested static types, and why order matters
> - Size, pad, align, and measure views with `Frame`, `EdgeInsets`, and `report_size`
> - Style views and subtrees with backgrounds, borders, shadows, clips, transforms, `muted`, `control_size`, and `text_selectable`
> - Attach gestures, hover handlers, tooltips, badges, `sensory_feedback`, `task`, and `capture`, and inject handler state with `.state(...)`
> - Look up every `ViewExt` and `FilterViewExt` method in the complete index

Modifiers are chainable methods that add styling, layout, and behavior to any view. Instead of constructors with twenty optional parameters, you construct the view once and layer modifiers on top:

```rust
use waterui::prelude::*;

fn badge_label() -> impl View {
    text!("Hello")
        .padding()
        .background(Color::blue())
        .on_tap(|| waterui::log::info!("tapped"))
}
```

![WaterUI modifiers preview showing padding background border opacity and filters](../assets/visuals/02-core/modifiers-visual-stack.png)

*A Hydrolysis preview showing how modifier order changes rendered output. [Example source](https://github.com/water-rs/book/tree/main/examples/book-visuals).*

## How modifiers work

Every method on `ViewExt` consumes `self` and returns a new typed wrapper:

```rust,ignore
text!("Hello")                          // Text
    .padding()                          // Padding<Text>
    .background(Color::blue())          // BackgroundView<Padding<Text>, Color>
    .border(Color::srgb(0, 0, 0), 1.0)  // Metadata<Border, BackgroundView<Padding<Text>, Color>>
```

Each step produces a concrete wrapper type rather than a runtime property bag, so passing the wrong argument type fails at compile time. Most modifiers return `Metadata<T, Self>` (pairing `Self` with a `MetadataKey` value `T`), a layout wrapper like `Padding<Self>` or `Frame<Self>`, an environment scope (`With<Self, T>` or `Installed<Self, P>`), or `impl View` when composing several modifiers.

`ViewExt` is blanket-implemented for every `View + Sized` and exported by `waterui::prelude::*`:

```rust,ignore
pub trait ViewExt: View + Sized { /* ... */ }

impl<V: View + Sized> ViewExt for V {}
```

## Layout modifiers

### `padding`

`padding()` adds 14 points on every side (`DEFAULT_PADDING`). `padding_with` accepts any `IntoSignal<EdgeInsets>`, `padding_horizontal` and `padding_vertical` pad one axis, and `padding_on` pads a chosen `EdgeSet`:

```rust
use waterui::prelude::*;

fn padded() -> impl View {
    vstack((
        text!("Default").padding(),
        text!("Uniform").padding_with(16.0),
        text!("Symmetric").padding_with(EdgeInsets::symmetric(8.0, 16.0)),
        text!("Top, leading, bottom, trailing").padding_with([4.0, 16.0, 12.0, 16.0]),
        text!("Explicit").padding_with(EdgeInsets::new(10.0, 20.0, 10.0, 20.0)),
    ))
}

fn rails() -> impl View {
    vstack((
        text!("Side rails").padding_horizontal(24.0),
        text!("Top and bottom").padding_vertical(8.0),
        text!("Top and leading").padding_on(EdgeSet::TOP | EdgeSet::LEADING, 12.0),
    ))
}
```

`EdgeInsets::new` takes `top, leading, bottom, trailing`, matching the four-element array order. `EdgeInsets::all`, `EdgeInsets::symmetric(vertical, horizontal)`, and builders such as `EdgeInsets::vertical(8.0).with_horizontal(16.0)` cover common combinations. Every padding variant accepts a reactive signal (`IntoSignal<EdgeInsets>` or `IntoSignalF32`).

### Size, constraints, alignment, and `report_size`

`width`, `height`, `ideal_width`, `ideal_height`, `min_*`, `max_*`, `size`, `min_size`, `max_size`, and `alignment` all wrap the view in a `Frame`. Every numeric sizing modifier accepts `impl IntoSignalF32`, so both constants and reactive bindings drive layout directly:

```rust
use waterui::prelude::*;

fn sized() -> impl View {
    let column_width = Binding::f32(200.0);

    vstack((
        Color::red().width(100.0),
        text!("Fixed box").size(140.0, 44.0),
        text!("Bounded").min_size(80.0, 40.0).max_size(300.0, 200.0),
        text!("Dynamic")
            .width(column_width)
            .height(60.0)
            .alignment(Alignment::TopLeading),
    ))
}
```

On `Text`, font sizing uses `.font_size(...)`, so `.size(w, h)` applies the frame size without shadowing. Calling a `ViewExt` sizing method wraps the view in a new `Frame`; chaining `Frame`'s own methods (`.width(...)`, `.height(...)`, `.min_width(...)`, `.max_width(...)`, `.alignment(...)`) mutates fields on that same `Frame` instead of nesting another one.

To observe a view's committed placed size after layout without altering proposals, attach `.report_size(&binding)`. The backend writes into the `Binding<Size>` only when the committed size changes:

```rust
use waterui::layout::Size;
use waterui::prelude::*;

fn adaptive() -> impl View {
    let size = Binding::container(Size::zero());

    when(size.map(|s| s.width > 600.0), || text("Wide"))
        .otherwise(|| text("Narrow"))
        .max_width(f32::INFINITY)
        .report_size(&size)
}
```

### `aspect_ratio` and `layout_priority`

`aspect_ratio(ratio)` accepts any `IntoSignalF32` and defaults to `ContentMode::Fit`, shrinking the view to fit inside its proposed bounds. Chain `.content_mode(ContentMode::Fill)` on the returned `AspectRatio` to cover the box instead. `layout_priority(i32)` decides which sibling yields first when a stack runs short: lower priorities compress first, and the default is `0`.

```rust
use waterui::prelude::*;

fn priorities() -> impl View {
    hstack((
        text!("A long title that may be squeezed").layout_priority(0),
        text!("Pinned").layout_priority(1),
    ))
}

fn thumbnail() -> impl View {
    Color::blue().aspect_ratio(16.0_f32 / 9.0)
}
```

### Alignment guides

`horizontal_alignment_guide` and `vertical_alignment_guide` override where a view's alignment guide sits in its own coordinate space. The closure receives `&ViewDimensions` and returns the guide offset; overriding a guide shifts how stacks and frames align the child without changing its measured size.

```rust
use waterui::prelude::*;

fn nudged() -> impl View {
    text!("Shifted guide").horizontal_alignment_guide(HorizontalAlignment::Leading, |dimensions| {
        dimensions.size.width / 4.0
    })
}
```

See [the layout chapter](../03-ui/02-layout.md) and [the layout engine](../08-internals/03-layout-engine.md) for how proposals and guides interact.

### `ignore_safe_area`

Extend a view past safe-area insets for edge-to-edge backdrops. Pass an `EdgeSet` to ignore all regions on those edges, or `SafeAreaRegions::KEYBOARD.on(EdgeSet::BOTTOM)` to target one region:

```rust
use waterui::prelude::*;

fn full_bleed() -> impl View {
    vstack((
        Color::red().ignore_safe_area(EdgeSet::ALL),
        text!("Title").ignore_safe_area(EdgeSet::TOP),
        text!("Editor").ignore_safe_area(SafeAreaRegions::KEYBOARD.on(EdgeSet::BOTTOM)),
    ))
}
```

## Visual modifiers

### `background`

`background` accepts any `IntoBackground`: a `Color`, a color signal, a gradient, any `View`, a `Material`, or a `Glass`:

```rust
use waterui::prelude::*;

fn backgrounds() -> impl View {
    vstack((
        text!("Color").background(Color::red()),
        text!("Material").background(Material::Regular),
        text!("Glass").padding().background(Glass::regular()),
        text!("Any view").background(hstack((Color::red(), Color::blue()))),
    ))
}
```

The content determines the layout size and the background fills its bounds. A `View` (including a `Color` or gradient) wraps in `BackgroundView`, whereas `Material` and `Glass` attach `MaterialBackground` and `GlassBackground` metadata realized by each backend because they sample what lies behind the view.

Materials come in five levels (`UltraThin`, `Thin`, `Regular`, `Thick`, `UltraThick`). `Regular`, `Thick`, and `UltraThick` blur window content behind the view on all mainline backends; `UltraThin` and `Thin` sample behind the window itself, so Hydrolysis realizes them only as a window background and panics if applied to an interior view. `Glass` (`Glass::regular()`, `Glass::clear()`) supports `.interactive(bool)`, `.tint(color)`, and `.shape(shape)` (defaulting to a capsule). The Apple backend maps `Glass` to native glass effects; Hydrolysis draws it through the active theme's `GlassLook` backdrop material.

`.material_group()` lets backdrop materials in a subtree share one behind-group capture so styles can merge neighboring glass controls into a single surface:

```rust
use waterui::prelude::*;

fn toolbar() -> impl View {
    hstack((
        text!("Back").padding().background(Glass::regular()),
        text!("Share").padding().background(Glass::regular()),
    ))
    .material_group()
}
```

### `foreground`, `muted`, `tint`, `font`, `control_size`, `icon_size`, and `text_selectable`

These modifiers write ambient appearance settings into the subtree's environment so descendants inherit them unless overridden closer to the leaf:

```rust
use waterui::prelude::*;
use waterui::theme::color::Foreground;

fn subtree_styling(auto: Binding<bool>) -> impl View {
    vstack((
        vstack((text!("Hello"), text!("World"))).foreground(Color::red()),
        vstack((
            text!("Last run: never").caption(),
            text!("Primary again").foreground(Foreground),
        ))
        .muted(),
        hstack((
            button("Apply").action(|| {}),
            toggle("Auto", &auto),
        ))
        .control_size(ControlSize::Small)
        .tint(Color::blue()),
        vstack((text("Copyable log line"), text("Second line")))
            .font(font::Caption)
            .text_selectable(true),
    ))
}
```

- `foreground` and `tint` accept `impl IntoSignal<Color>` directly (theme tokens, palette colors, or reactive color signals). `muted()` is shorthand for `.foreground(MutedForeground)`; call `.foreground(Foreground)` inside a muted subtree to restore the primary text color.
- `control_size` sets the ambient `ControlSize` (`ExtraSmall`, `Small`, `Medium`, `Large`, `ExtraLarge`) for controls in the subtree that have no explicit `.size(...)`.
- `font` installs a `DefaultFont` (`impl IntoSignal<Font>`) for unstyled descendant `Text` views; explicit text style calls like `.body()` or `.title()` still take precedence.
- `icon_size` sets the shared icon size in points (`impl IntoSignalF32`, default `24.0`) for icons in the subtree.
- `text_selectable` (`impl IntoSignal<bool>`) enables or disables copy selection on static `Text` views in the subtree (default `false`; leaf `Text::selectable(...)` overrides).

### `opacity` and `visible`

`opacity` accepts any `IntoSignalF32` and maps to compositor-native alpha without an offscreen GPU pass:

```rust
use waterui::prelude::*;

fn faded() -> impl View {
    let alpha = Binding::f32(1.0);

    vstack((text!("Faded").opacity(0.5), text!("Dynamic").opacity(alpha)))
}
```

`visible(signal)` composes three modifiers: opacity drops to `0.0`, hit testing turns off, and accessibility state marks the node as hidden so screen readers skip it.

### `overlay`

Draw content on top of a view without affecting its measured size. Unlike a `ZStack`, an overlay never grows or shrinks the base view, which fits badges and status dots:

```rust
use waterui::prelude::*;

fn dimmed() -> impl View {
    text!("Hello").overlay(Color::red().with_opacity(0.5))
}
```

For popovers anchored to a view, modal sheets, and dialogs, use `anchored_overlay`, `sheet`, and `dialog`; see [Overlays and dialogs](../03-ui/10-overlays.md).

### `shadow`

`Shadow::new(radius)` creates a black shadow with the given blur radius (`IntoSignalF32`) and zero offset. By default, a shadow inherits the view's `.clip(...)` silhouette (falling back to a rectangle when unclipped). Chain `.color(...)`, `.offset(x, y)`, and `.silhouette(shape)` to customize it, or use `Shadow::splat(value)` and `Shadow::default()`:

```rust
use waterui::prelude::*;

fn shadowed() -> impl View {
    vstack((
        text!("Soft")
            .padding()
            .background(Color::srgb(255, 255, 255))
            .clip(RoundedRectangle::new(12.0))
            .shadow(
                Shadow::new(8.0)
                    .color(Color::srgb(0, 0, 0).with_opacity(0.2))
                    .offset(0.0, 4.0),
            ),
        text!("Explicit silhouette").shadow(
            Shadow::new(4.0)
                .color(Color::srgb(0, 0, 0).with_opacity(0.3))
                .offset(2.0, 2.0)
                .silhouette(Rectangle),
        ),
        text!("Quick").shadow(Shadow::splat(4.0)),
        text!("Default").shadow(Shadow::default()),
    ))
}
```

`Shadow` lives in `waterui::style` and is re-exported by the prelude. Its fields are private; read them through `get_color()`, `offset_x()`, `offset_y()`, `radius()`, and `get_silhouette()`.

### `border` and `border_shape`

`border(color, width)` draws a square border on all edges. For rounded corners or selected edges, build a `Border` and pass it to `border_with`; to stroke along any `Shape` outline (without clipping content), use `border_shape`:

```rust
use waterui::prelude::*;
use waterui::theme::color::Accent;

fn bordered() -> impl View {
    let custom = Border::new(Color::blue(), 2.0)
        .corner_radius(12.0)
        .edges(EdgeSet::HORIZONTAL);

    vstack((
        text!("Bordered").border(Color::red(), 2.0),
        text!("Custom").border_with(custom),
        text!("Pill").padding().border_shape(Capsule, Accent, 1.0),
    ))
}
```

### `clip` and `mask`

Built-in shapes (`Circle`, `Capsule`, `Rectangle`, `RoundedRectangle`, and `ShapeExt`) live in `waterui::prelude::*`. `RoundedRectangle::new(radius)` takes logical points by default (`RoundedRectangle::new(12.0)`). Pass `CornerRadius::fraction(0.1)` (`waterui::shape::CornerRadius`) for a normalized fraction of the shorter side, `CornerRadii::new(...)` for per-corner radii, or `Capsule` for fully rounded ends:

```rust
use waterui::prelude::*;
use waterui::shape::CornerRadius;

fn clipped() -> impl View {
    hstack((
        Color::red().size(48.0, 48.0).clip(Circle),
        text!("Card")
            .padding()
            .background(Color::blue())
            .clip(RoundedRectangle::new(12.0)),
        text!("Fractional")
            .padding()
            .background(Color::green())
            .clip(RoundedRectangle::new(CornerRadius::fraction(0.2))),
    ))
}
```

`.mask(view)` masks a view using the alpha channel of another view while keeping the base view's layout size (useful for gradient-filled text, for example `gradient.mask(text("Title").title())`).

### `floating`

`floating()` promotes a view onto the active theme's elevated surface layer:

```rust
use waterui::prelude::*;

fn compose_button() -> impl View {
    button("Compose").action(|| {}).floating()
}
```

Floating presentation is a visual attribute (`Metadata<Floating, Self>`): a floating button keeps its semantic button identity and accessibility role while delegating elevation treatment to the backend.

## Transform modifiers

Transforms are purely visual and skip layout passes, so they are cheap to animate. Scale and offset take `IntoSignalF32`; rotation takes `IntoSignal<Angle>` (`Angle` is in the prelude):

```rust
use waterui::prelude::*;

fn transformed() -> impl View {
    let s = Binding::f32(1.0);

    vstack((
        text!("Uniform").scale(1.5),
        text!("Stretched").scale_xy(2.0, 1.0),
        text!("Bound").scale(s),
        text!("Corner").scale_from(0.5, Anchor::TOP_LEFT),
        text!("Corner XY").scale_xy_from(2.0, 1.0, Anchor::TOP_LEFT),
        text!("Dial").rotation_from(Angle::QUARTER, Anchor::TOP_LEFT),
        text!("Arrow").rotation(Angle::degrees(45.0)),
        text!("Badge").offset(10.0, -5.0),
    ))
}
```

`Angle::degrees(...)`, `Angle::radians(...)`, `Angle::turns(...)`, and the constants `Angle::ZERO`, `Angle::QUARTER`, `Angle::HALF`, and `Angle::FULL` specify rotation; positive values rotate clockwise. `Anchor` (`CENTER`, `TOP_LEFT`, `TOP_RIGHT`, `BOTTOM_LEFT`, `BOTTOM_RIGHT`, `Anchor::new(x, y)`) uses normalized coordinates and lives in the prelude. Bind any transform to an animated signal to animate it; see [Animation](../06-advanced/01-animation.md).

## Interaction modifiers

`on_tap` and `on_long_press` attach standard single-tap and platform-timeout long-press handlers without needing an event parameter. Use `.gesture(recognizer, handler)` for multi-tap counts, custom hold durations, or drag/magnification/rotation gestures; `.gesture` passes the gesture's event value as the first handler argument, followed by any extractors:

```rust
use core::num::NonZeroU32;
use core::time::Duration;
use waterui::gesture::{LongPressEvent, LongPressGesture, TapEvent, TapGesture};
use waterui::prelude::*;

const TRIPLE: NonZeroU32 = NonZeroU32::MIN.saturating_add(2);

fn taps() -> impl View {
    vstack((
        text!("Click me").on_tap(|| waterui::log::info!("tapped")),
        text!("Hold me").on_long_press(|| waterui::log::info!("long-pressed")),
        text!("Hold 500ms").gesture(
            LongPressGesture::new().minimum_duration(Duration::from_millis(500)),
            |_event: LongPressEvent| waterui::log::info!("held 500ms"),
        ),
        text!("Triple tap").gesture(
            TapGesture::repeat(TRIPLE),
            |_event: TapEvent| waterui::log::info!("thrice"),
        ),
    ))
}
```

See [Gestures](../06-advanced/02-gestures.md) for the full gesture vocabulary.

`hittable` controls whether pointer events hit a view or pass through behind it without altering visuals:

```rust
use waterui::prelude::*;

fn decoration() -> impl View {
    let interactive = Binding::bool(true);

    vstack((
        text!("Click through me").hittable(false),
        button("Maybe").action(|| {}).hittable(interactive),
    ))
}
```

On desktop platforms, `.window_drag_region()` marks a view's unclaimed points as a native window-dragging area while keeping interactive descendants clickable.

### `disabled`

`disabled` installs a `Disabled` scope into the subtree's environment instead of dimming opacity blindly:

```rust
use waterui::prelude::*;

fn submit_form() -> impl View {
    let is_submitting = Binding::bool(false);
    let name = Binding::container(Str::default());

    vstack((
        TextField::new("Name", &name),
        button("Submit").action(|| {}),
    ))
    .disabled(is_submitting)
}
```

Controls inside the subtree adopt their platform's disabled appearance, stop hit-testing, and report the disabled state to assistive technologies. Nested `.disabled(...)` scopes OR-combine reactively, so an inner control remains disabled while any enclosing scope is disabled.

### `selected` and `interaction_state`

`selected(signal)` sets `InteractionState::SELECTED` on the modified control so its style's selected state applies and assistive technology announces it.

`interaction_state(&binding)` reports a control's live `InteractionState` flags (`HOVERED`, `FOCUSED`, `PRESSED`, `DRAGGED`, `SELECTED`, `DISABLED`) into a `Binding<InteractionState>` so surrounding chrome can react:

```rust
use waterui::interaction::InteractionState;
use waterui::prelude::*;

fn chip() -> impl View {
    let state = binding(InteractionState::empty());
    let ring = state.map(|s: InteractionState| {
        if s.contains(InteractionState::FOCUSED) { 1.0_f32 } else { 0.0 }
    });
    let selected = Binding::bool(false);

    button("Filter")
        .action(|| {})
        .selected(selected)
        .interaction_state(&state)
        .overlay(Color::blue().size(8.0, 8.0).clip(Circle).opacity(ring))
        .alignment(Alignment::TopTrailing)
}
```

### Drag and drop, keyboard, and menus

`draggable(payload)` and `drop_destination(handler)` transfer typed values (`Str`, `Url`, `Files`, or custom `Transferable` types) between views; see [Drag and drop](../06-advanced/10-drag-drop.md). `on_key_press(handler)` intercepts keys unconsumed by focused descendants (`Key`, `KeyPress`, `KeyHandling`, `Modifiers`, and `NamedKey` are all in the prelude), and `focused(&binding, value)` binds focus; see [Keyboard and focus](../06-advanced/09-keyboard-focus.md). `context_menu` is covered in [Menus](../03-ui/09-menus.md).

## Stateful event handlers

Handlers pull state from the environment using the same extractors as `use_env`. `.state(&value)` injects a cloneable value into the environment so `State<T>` (or a bare `#[state]` type) can extract it:

```rust
use waterui::prelude::*;

fn hoverable() -> impl View {
    let count = Binding::i32(0);
    let is_hovered = Binding::bool(false);

    text("Hover me")
        .padding()
        .on_hover(
            |hovered: bool,
             State(count): State<Binding<i32>>,
             State(is_hovered): State<Binding<bool>>| {
                if hovered {
                    *count.get_mut() += 1;
                }
                is_hovered.set(hovered);
            },
        )
        .state(&count)
        .state(&is_hovered)
}
```

One `.state(&value)` per injected value, one extractor parameter per value you read back. Within a single modifier chain, `.state(...)` may sit before or after the handler and resolves to the same environment; state installed inside a view's own `body()` is invisible to handlers attached outside it. Missing state is a contract violation (panicking in debug builds, logging and skipping the handler in release). Handlers take up to eight parameters; bundle larger state into one `#[state] #[derive(Clone)]` struct.

`on_hover` delivers `true` on enter and `false` on exit as the first argument. For separate callbacks or pointer coordinates, `on_hover_enter`, `on_hover_exit`, `on_hover_move` (delivering `HoverEvent`), and the generic `event(target, handler)` live alongside it (`waterui::event`).

## Feedback modifiers

```rust
use waterui::cursor::CursorStyle;
use waterui::prelude::*;

fn feedback() -> impl View {
    let unread = Binding::u32(5);
    let saved = Binding::i32(0);

    vstack((
        text!("Click me")
            .cursor(CursorStyle::PointingHand)
            .tooltip("Opens the detail view"),
        text!("Inbox").badge(unread),
        text!("Alerts").badge(BadgeValue::Dot),
        text!("Beta").badge(BadgeValue::text("NEW")).color(Color::blue()),
        text!("Saved").sensory_feedback(Feedback::Success, &saved),
    ))
}
```

- `cursor(style)` accepts a `CursorStyle` or reactive signal and reverts when the pointer leaves the view.
- `tooltip(text)` takes `impl IntoText` (localized literal or reactive signal) without affecting layout; an empty string suppresses the tooltip.
- `badge(value)` accepts `impl IntoSignal<BadgeValue>`. `BadgeValue` (in the prelude) has `BadgeValue::Hidden`, `BadgeValue::Dot`, `BadgeValue::Count(u32)` (`BadgeValue::count(u32)` and `From<u32>` map `0` to `Hidden`), and `BadgeValue::Text(Text)` (`BadgeValue::text(impl IntoText)`). Chain `.color(...)` on the returned `Badge` to override the default `Error` color slot.
- `sensory_feedback(feedback, &trigger)` (requires the `haptics` feature) triggers `Feedback` whenever `trigger` changes to a distinct value, ignoring initial mount and consecutive equal updates. For imperative haptics inside a gesture or button handler, use `Haptic` (`waterui::haptic`, also in the prelude when `haptics` is enabled).

## Lifecycle modifiers

```rust
use waterui::event::LifeCycle;
use waterui::prelude::*;

fn lifecycle_hooks() -> impl View {
    vstack((
        text!("A").on_appear(|| waterui::log::info!("visible")),
        text!("B").on_disappear(|| waterui::log::info!("removed")),
        text!("C").lifecycle(LifeCycle::Appear, || waterui::log::info!("same as on_appear")),
    ))
}
```

`body()` running does not guarantee a view is on screen (virtualized containers may build rows ahead of time). Use `on_appear` for work that begins when the view mounts. `on_disappear` fires when the view leaves the hierarchy rather than when hidden or dropped; release drop-scoped resources with `.retain(...)`. Lifecycle handlers are one-shot (`HandlerOnce`).

`on_change(&signal, handler)` watches a signal for the view's lifetime and collapses consecutive equal values (`PartialEq + Clone`), passing the new value first followed by extractors:

```rust
use waterui::prelude::*;

fn search() -> impl View {
    let query = Binding::container(Str::default());
    let last_seen = Binding::container(Str::default());

    TextField::new("Search", &query)
        .on_change(
            &query,
            |value: Str, State(last_seen): State<Binding<Str>>| {
                waterui::log::info!("Search changed to: {value}");
                last_seen.set(value);
            },
        )
        .state(&last_seen)
}
```

`task(handler)` takes a one-shot handler (`HandlerOnce`) returning a `Future<Output = ()>`: it starts when the view appears, supports environment extractors, and cancels automatically when the view disappears. `task_for(&key, handler)` restarts the future whenever `key` changes, cancelling the previous future first:

```rust
use waterui::prelude::*;

fn loading(query: Binding<Str>, results: Binding<Str>) -> impl View {
    vstack((
        text!("Loading...").task(|| async {
            waterui::log::info!("started on appear");
        }),
        text!("{results}")
            .task_for(
                &query,
                |q: Str, State(out): State<Binding<Str>>| async move {
                    out.set(q);
                },
            )
            .state(&results),
    ))
}
```

## Environment, capture, and identity modifiers

```rust
use waterui::CaptureHandle;
use waterui::prelude::*;
use waterui::text::Text;

fn identity<G: 'static>(guard: G) -> impl View {
    let snapshot = CaptureHandle::<Text>::new();

    vstack((
        // Explicit type erasure when a heterogeneous set is open at runtime
        AnyView::new(text!("Hello")),
        // Keep a guard alive for the view's lifetime
        text!("Watching").retain(guard),
        // Wrap in a NavigationView without colliding with Text::title()
        text!("Body").navigation_title("Settings"),
        // Block screenshots of sensitive content
        text!("Secret").secure(),
        // Request HDR range for this subtree
        text!("Sunset").dynamic_range(DynamicRange::High),
        // Wire an offscreen capture handle without altering layout (`capture` feature)
        text!("Exportable").capture(&snapshot).state(&snapshot),
    ))
}

fn size_picker() -> impl View {
    let size = binding("Medium");

    // `tag` pairs a view with the selection value a Picker or List reads
    Picker::new(
        "Size",
        vec![text("Small").tag("Small"), text("Medium").tag("Medium")],
        &size,
    )
}
```

- `tag(value)` returns a `TaggedView`, which is not a `View` itself: `Picker` (`PickerItem<T>`) and selectable static list rows consume it. See [Forms](../03-ui/04-forms.md) and [Lists](../03-ui/05-lists.md).
- `capture(&handle)` (requires the `capture` feature) wires a `CaptureHandle<V>` to the active backend's offscreen `ViewRenderer` when the view dispatches, keeping `V` statically typed without erasing to `AnyView`.
- `dynamic_range(range)` takes `impl IntoSignal<DynamicRange>` (`DynamicRange::Standard` or `DynamicRange::High`, in the prelude).
- `frame_rate(rate)` joins the window's refresh-rate vote (`impl IntoSignal<Option<FrameRate>>`) while mounted and visible.
- `on_animation_frame(active, handler)` runs a handler once per window frame while the view is visible and `active` is true. See [the animation chapter](../06-advanced/01-animation.md#running-code-on-every-frame).
- `transition(t)` attaches structural insertion/removal animations inside `when`, `watch`, or `ForEach` boundaries; see [Animation](../06-advanced/01-animation.md).
- `with(value)`, `install(plugin)`, `hooks(hooks)`, and `metadata(key)` extend environment values, plugins, native hooks, and custom metadata; see [the Environment chapter](03-environment.md) and [Library authoring](../08-internals/05-library-authoring.md).

## Accessibility modifiers

Accessibility modifiers attach strict `Metadata` read by platform screen readers (`VoiceOver`, `TalkBack`, `AT-SPI`, `UI Automation`) and `waterui-testing`:

```rust
use waterui::accessibility::AccessibilityRole;
use waterui::prelude::*;

fn labelled() -> impl View {
    let unread = Binding::i32(3);
    let summary = unread.map(|n| Str::from(format!("{n} unread messages")));

    vstack((
        text!("Star")
            .a11y_label("Favorite")
            .a11y_hint("Toggles favorite status")
            .a11y_role(AccessibilityRole::Button),
        text!("Inbox").a11y_label(summary).a11y_live(LiveRegion::Polite),
        text!("Save").a11y_id("save-button"),
        text!("Decoration").a11y_hidden(true),
    ))
}
```

| Modifier | What it sets |
|----------|--------------|
| `a11y_label` | Spoken name; accepts `impl IntoText` (localized literal or reactive signal) |
| `a11y_value` | Node's semantic content announced after the label; accepts `impl IntoText` |
| `a11y_hint` | Describes the result of acting on the view; accepts `impl IntoText` |
| `a11y_role` | `AccessibilityRole` |
| `a11y_id` | Stable automation identifier for `waterui-testing` and UI tests, hidden from users |
| `a11y_hidden` | Hides the view from assistive technologies (`impl IntoSignal<bool>`) |
| `a11y_state` | Static or reactive `AccessibilityState` (`impl IntoSignal<AccessibilityState>`) |
| `a11y_live` | Live-region announcement politeness (`impl IntoSignal<LiveRegion>`) |
| `a11y_action` | Named custom accessibility action (chainable in declaration order) |
| `a11y_adjustable` | Increment and decrement handlers for adjustable controls |
| `a11y_geometry` | Reported rectangle: `Response` (default), `Allocation`, or `Region(Rect)` |
| `a11y_children` | `AccessibilityChildren::Automatic`, `ExcludeDescendants`, or `Combine` |

Always label icon-only controls so screen readers have something meaningful to announce. See [Accessibility](../06-advanced/05-accessibility.md) for the complete model.

## Filter modifiers

Image and view filters live on `FilterViewExt`, re-exported by `waterui::prelude::*` when the `effects` feature is enabled (implied by the default `gpu` feature; custom GPU `.effect(...)` requires `gpu`). Numeric parameters accept `impl IntoSignalF32` (and angle parameters take `impl IntoSignal<Angle>`), so reactive signals animate filters without rebuilding the view:

```rust
use waterui::prelude::*;

fn blurred(content: impl View) -> impl View {
    let blur_amount = Binding::f32(0.0);
    content.blur(blur_amount)
}
```

Alongside the general `.filter(filter)` and `.effect(effect)`, `FilterViewExt` defines 66 named shortcuts covering color grading, blurs, sharpening, convolution and morphology kernels, photo presets, distortions, halftones, and image transitions. See [Filters](../05-graphics/04-filters.md) for parameter ranges and composition rules.

## Modifier order

Each modifier wraps the previous view, so order changes layout and hit areas:

```rust
use waterui::prelude::*;

fn ordered() -> impl View {
    vstack((
        // Background covers the padded area
        text!("Hello").padding().background(Color::red()),
        // Padding sits outside the background
        text!("Hello").background(Color::red()).padding(),
    ))
}
```

Apply layout modifiers (`padding`, `size`, `width`) before visual modifiers (`background`, `border`, `clip`, `shadow`), and attach gestures after both so the hit target matches what appears on screen. Lifecycle hooks can sit anywhere in the chain.

## Modifier index

Every method of `ViewExt` (`waterui/src/view.rs`) and `FilterViewExt` (`waterui/components/visual/graphics/src/effects/filter_view.rs`):

| Category | Modifiers |
|----------|-----------|
| Layout | `padding`, `padding_with`, `padding_horizontal`, `padding_vertical`, `padding_on`, `width`, `height`, `ideal_width`, `ideal_height`, `size`, `min_width`, `max_width`, `min_height`, `max_height`, `min_size`, `max_size`, `alignment`, `horizontal_alignment_guide`, `vertical_alignment_guide`, `aspect_ratio`, `layout_priority`, `report_size`, `ignore_safe_area` |
| List layout (`list`, default) | `list_style`, `list_min_row_height`, `list_row_deletable`, `list_row_insets`, `swipe_actions` |
| Visual | `background`, `material_group`, `foreground`, `font`, `muted`, `tint`, `control_size`, `icon_size`, `text_selectable`, `opacity`, `visible`, `overlay`, `shadow`, `border`, `border_with`, `border_shape`, `clip`, `mask`, `floating`, `dynamic_range`, `transition`, `frame_rate` |
| Control styles | `button_style`, `toggle_style` (`toggle`, default), `picker_style` (`picker`, default), `text_field_style` (`text-field`, default) |
| Transform | `scale`, `scale_xy`, `scale_from`, `scale_xy_from`, `rotation`, `rotation_from`, `offset` |
| Interaction | `on_tap`, `on_long_press`, `gesture`, `hittable`, `window_drag_region`, `disabled`, `selected`, `interaction_state`, `state` |
| Feedback | `cursor`, `tooltip`, `badge`, `sensory_feedback` (`haptics` feature) |
| Event | `event`, `on_hover`, `on_hover_enter`, `on_hover_move`, `on_hover_exit`, `on_key_press` ([keyboard](../06-advanced/09-keyboard-focus.md)), `focused` |
| Lifecycle | `lifecycle`, `on_appear`, `on_disappear`, `on_change`, `on_animation_frame`, `task`, `task_for` |
| Presentation | `context_menu` (`menu`, default; [menus](../03-ui/09-menus.md)), `anchored_overlay`, `sheet`, `dialog` (`dialog`, default), `snackbar_host`, `snackbar_host_with_icons` (`snackbar`, default; [overlays](../03-ui/10-overlays.md)), `navigation_title` (`navigation`, default; [navigation](../03-ui/07-navigation.md)) |
| Drag and drop | `draggable`, `drop_destination` ([drag and drop](../06-advanced/10-drag-drop.md)) |
| Accessibility | `a11y_label`, `a11y_value`, `a11y_hint`, `a11y_role`, `a11y_id`, `a11y_hidden`, `a11y_state`, `a11y_live`, `a11y_action`, `a11y_adjustable`, `a11y_geometry`, `a11y_children` |
| Environment, capture, and identity | `with`, `install`, `hooks`, `metadata`, `retain`, `tag`, `secure`, `capture` (`capture` feature) |
| Filter (`FilterViewExt`, `effects`; `effect` needs `gpu`) | `filter`, `effect`, `blur`, `brightness`, `exposure`, `gamma`, `contrast`, `saturation`, `vibrance`, `grayscale`, `hue_rotation`, `invert`, `sobel`, `prewitt`, `median3x3`, `convolution3x3`, `convolution5x5`, `morphology_min`, `morphology_max`, `morphology_gradient`, `photo_effect_mono`, `photo_effect_noir`, `photo_effect_chrome`, `photo_effect_instant`, `photo_effect_fade`, `photo_effect_process`, `photo_effect_tonal`, `photo_effect_transfer`, `sepia`, `sharpen`, `temperature_tint`, `highlights_shadows`, `motion_blur`, `vignette`, `white_point`, `zoom_blur`, `gaussian_blur`, `color_matrix`, `bloom`, `gloom`, `unsharp_mask`, `bump_distortion`, `pinch_distortion`, `twirl_distortion`, `vortex_distortion`, `perspective_transform`, `perspective_correction`, `pixellate`, `crystallize`, `edge_work`, `dot_halftone`, `line_halftone`, `kaleidoscope`, `mirror_tile`, `blend_with_image`, `masked_blur`, `transition_to_image`, `swipe_transition_to_image`, `radial_transition_to_image`, `zoom_transition_to_image`, `displacement_transition_to_image`, `displacement_warp`, `guided_smooth`, `depth_aware_blur`, `temporal_denoise`, `replace_background`, `lut_color_grade`, `tone_curve` |

Next: [Building UIs](../03-ui/01-text.md), which puts views, state, environment, and modifiers to work on text, layout, controls, forms, and navigation.
