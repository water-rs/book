# Layout: stacks, frames, and grids

> **In this chapter, you will:**
> - Arrange views vertically, horizontally, and in layers with `vstack`, `hstack`, and `zstack`
> - Size, pad, and measure views with `spacer`, `Divider`, frames, `AspectRatio`, alignment guides, and `.report_size`
> - Scroll content, drive scroll positions by coordinate or item identity, and lay out a `Grid`
> - Place views by coordinate, fractional point, or edge pins with `absolute`, and predict growth via `StretchAxis`
> - Build virtualized stacks from reactive collections with `BindingList` and `for_each`

WaterUI resolves layout through a proposal protocol: a parent proposes a size to each child, the child answers with the size it wants, and the parent places it. You compose interfaces from stacks, spacers, frames, and grids. Every value is a logical pixel (point or dp), the same unit as Figma and Sketch; each backend converts to device pixels.

Layout behaves identically on every backend. The rules in this chapter come from `docs/layout-spec.md` in the `waterui` repository, frozen at 0.5.0 and amended at 0.6.0 with response geometry so accessibility can separate a view's allocated box from its response rectangle. If a backend disagrees with the spec, the backend has a bug.

![WaterUI layout preview showing VStack HStack and ZStack composition](../assets/visuals/03-ui/layout-stack-sample.png)

*A Hydrolysis preview of WaterUI stack layout primitives. [Example source](https://github.com/water-rs/book/tree/main/examples/book-visuals).*

## Stacks

Three stacks handle most interfaces: `vstack` (top to bottom), `hstack` (leading to trailing), and `zstack` (layered back to front). Each takes a tuple of views.

### `vstack`: vertical layout

```rust
use waterui::prelude::*;

fn profile_card() -> impl View {
    vstack((
        text("Alice").bold(true),
        text("Software Engineer"),
        text("San Francisco"),
    ))
}
```

Default spacing is 10pt and default horizontal alignment is center. A stack never widens itself to match a proposal: a column of two labels is as wide as the wider label, wherever it sits. Adjust spacing and alignment with builder methods, or pass both to `VStack::new(alignment, spacing, children)`:

```rust
use waterui::prelude::*;

fn left_aligned() -> impl View {
    VStack::new(
        HorizontalAlignment::Leading,
        16.0,
        (text("Left-aligned"), text("Also left-aligned")),
    )
}

fn trailing_8pt() -> impl View {
    vstack((text("Item 1"), text("Item 2")))
        .trailing()
        .spacing(8.0)
}
```

Alignment takes a token or a method. `.leading()`, `.centered()`, and `.trailing()` are shorthands for `.alignment(Leading)`, `.alignment(Center)`, and `.alignment(Trailing)`. Tokens convert only into the axis they belong to, so `vstack(..).alignment(Top)` fails to compile: a column aligns horizontally. Leading is the left edge in left-to-right locales and the right edge in right-to-left locales.

### `hstack`: horizontal layout

```rust
use waterui::prelude::*;

fn toolbar() -> impl View {
    hstack((
        text("WaterUI"),
        spacer(),
        button("Settings").action(|| {}),
    ))
}
```

An `hstack` mirrors those defaults on the horizontal axis: 10pt spacing and vertically centered children. Its alignment methods are `.top()`, `.centered()`, `.bottom()`, `.first_baseline()`, and `.last_baseline()`. The baseline guides align text baselines across different font sizes rather than aligning bounding boxes:

```rust
use waterui::prelude::*;

fn baseline_row() -> impl View {
    hstack((text("Total").bold(true), text("12 items")))
        .first_baseline()
        .spacing(20.0)
}
```

### When a stack runs out of room

When the children of an `hstack` or `vstack` want more space than the parent offers, the stack negotiates instead of squashing whichever child comes first. It probes every child for its minimum and maximum extent along the main axis. If every child can take what it wants, they all get it. If even the minimums exceed the offer, each child gets its minimum and the stack overflows without clipping. Otherwise the stack distributes space by priority bands, highest first. Within a band, the least flexible child (smallest gap between maximum and minimum) gets its offer first, and each child is measured once at that offer.

`.layout_priority(n)` sets the band; the default is `0`. Raise it on the child that should hold its size while siblings give way:

```rust
use waterui::prelude::*;

fn headline_row() -> impl View {
    hstack((
        text("你好，世界 / こんにちは世界 / 안녕하세요 세계").layout_priority(1),
        spacer(),
        button("Read").action(|| {}),
    ))
}
```

A `Spacer` defaults to the lowest possible priority so it absorbs only what ordinary children leave behind. Setting an explicit `layout_priority` replaces that default: a `Spacer` raised to `0` negotiates alongside other stretching children.

### `zstack`: layered layout

`zstack` stacks children along the depth axis, drawing the last tuple element on top. Its size is the union of its children's bounds:

```rust
use waterui::prelude::*;

fn badge() -> impl View {
    zstack((
        Color::blue(),
        text("Overlay").bold(true),
    ))
}
```

Pass an `Alignment` or call the two-dimensional shorthands (`.top_leading()`, `.top()`, `.top_trailing()`, `.leading()`, `.centered()`, `.trailing()`, `.bottom_leading()`, `.bottom()`, `.bottom_trailing()`):

```rust
use waterui::prelude::*;

fn corner_badge(image: impl View, dot: impl View) -> impl View {
    ZStack::new(Alignment::TopTrailing, (image, dot))
}

fn corner_badge_methods(image: impl View, dot: impl View) -> impl View {
    zstack((image, dot)).top_trailing()
}
```

`Alignment` pairs a horizontal guide with a vertical one. Its nine constants are `TopLeading`, `Top`, `TopTrailing`, `Leading`, `Center` (default), `Trailing`, `BottomLeading`, `Bottom`, and `BottomTrailing`; `Alignment::new(horizontal, vertical)` builds any other pair, including baselines. The same alignment tokens and methods work on `Frame`, `Grid`, and `overlay`.

## Reactive spacing and sizing

Stack spacing, grid spacing, every `Frame` dimension, `EdgeInsets` padding, and every `PinConstraints` edge accept either a plain number or a signal. When a signal changes, only that container's layout invalidates; the subtree is never rebuilt and child state stays intact:

```rust
use waterui::prelude::*;

fn adjustable_row() -> impl View {
    let gap = Binding::container(8.0_f32);
    let widen = gap.clone();

    vstack((
        button("Loosen").action(move || widen.add_assign(4.0)),
        hstack((text("Alice"), text("Bob"), text("Carol"))).spacing(gap),
    ))
}
```

Numeric inputs convert through `IntoSignalF32`, so `.spacing(8)`, `.spacing(8.0)`, `.spacing(a_computed)`, and `.spacing(a_binding)` all compile. See [Reactive state](../02-core/02-reactive.md) for how signals work.

## Spacer

`spacer()` is a flexible gap that expands to absorb leftover space. Inside an `hstack` it grows horizontally, inside a `vstack` it grows vertically, and inside a `zstack` it claims nothing:

```rust
use waterui::prelude::*;

fn pushed_to_the_edge() -> impl View {
    hstack((
        text("Title"),
        spacer(),
        button("Done").action(|| {}),
    ))
}

fn centered_with_a_floor() -> impl View {
    hstack((spacer_min(20.0), text("Centered"), spacer_min(20.0)))
}
```

`spacer_min(20.0)` keeps at least 20pt on the stack's main axis even when space is tight. Multiple spacers split leftover space using the same negotiation rule as other children.

## Divider

`Divider` is a unit struct, written without parentheses. It draws a 1pt hairline in the theme's `Border` color, oriented by its enclosing stack: horizontal inside a `vstack`, vertical inside an `hstack`. Outside a stack (or inside an axisless container like `zstack` or `Grid`) it draws as a 1pt horizontal rule:

```rust
use waterui::prelude::*;

fn sectioned() -> impl View {
    vstack((
        text("Section 1"),
        Divider,
        text("Section 2"),
    ))
}
```

## Padding

`.padding()` insets a view by 14pt on every edge. `.padding_with(..)` takes any `impl IntoSignal<EdgeInsets>`, `.padding_horizontal(v)` and `.padding_vertical(v)` pad a single axis, and `.padding_on(edges, v)` pads any combination of `EdgeSet` edges:

```rust
use waterui::prelude::*;

fn padded() -> impl View {
    vstack((
        text("Default").padding(),
        text("All edges").padding_with(16.0),
        text("Named axes").padding_with(EdgeInsets::vertical(8.0).with_horizontal(16.0)),
        text("Top, leading, bottom, trailing").padding_with([4.0, 16.0, 12.0, 16.0]),
        text("Sides only").padding_horizontal(24.0),
        text("Top and leading").padding_on(EdgeSet::TOP | EdgeSet::LEADING, 12.0),
    ))
}
```

| You pass to `.padding_with(..)` | Meaning |
|---|---|
| a number, `16.0` | Equal inset on every edge |
| `[top, leading, bottom, trailing]` | Explicit edges in SwiftUI order (not CSS) |
| `EdgeInsets::vertical(v).with_horizontal(h)` or `EdgeInsets::symmetric(v, h)` | Named axis insets |
| an `EdgeInsets`, or a signal of one | Explicit or reactive insets |

Bare `(vertical, horizontal)` tuples do not convert to `EdgeInsets`; always name both axes with `EdgeInsets::vertical(..).with_horizontal(..)` or `EdgeInsets::symmetric(..)`. Insets use leading and trailing, so they mirror automatically in right-to-left locales. Negative insets are allowed and let a child extend beyond its padded box.

## Frame

A frame clamps the proposal a child receives to the constraints you declare. Every sizing shortcut on `ViewExt` takes a literal or reactive signal (`IntoSignalF32`) and returns a `Frame`, so you can chain dimensions and alignment directly on any view:

```rust
use waterui::prelude::*;

fn fixed() -> impl View {
    Color::blue().size(200.0, 100.0)
}

fn bounded() -> impl View {
    text("Bounded")
        .max_width(300.0)
        .max_height(200.0)
        .alignment(Alignment::BottomTrailing)
}

fn fill_the_width() -> impl View {
    Color::red().height(4.0).max_width(f32::INFINITY)
}

fn growing_width(content: impl View) -> impl View {
    let width = Binding::container(120.0_f32);
    let grow = width.clone();

    vstack((
        button("Grow").action(move || grow.add_assign(20.0)),
        content.width(width).top_leading(),
    ))
}
```

| Method | Effect |
|---|---|
| `.width(w)` / `.height(h)` | Pins minimum, ideal, and maximum on that axis |
| `.size(w, h)` | Pins both axes |
| `.min_width(w)` / `.min_height(h)` | Lower bound on one axis |
| `.max_width(w)` / `.max_height(h)` | Upper bound on one axis; `f32::INFINITY` opts into filling |
| `.min_size(w, h)` / `.max_size(w, h)` | Lower or upper bounds on both axes |
| `.ideal_width(w)` / `.ideal_height(h)` | Size requested when the parent proposes `None`, leaving the frame free to grow or shrink |
| `.alignment(a)` | Where the child sits inside the frame |

A frame stretches along an axis only when its maximum on that axis is `f32::INFINITY`; `.width(100.0)` and `.max_width(100.0)` never stretch. If a minimum exceeds a maximum on an axis, the minimum wins. A child larger than its frame overflows without clipping.

> **Tip:** Reach for a frame only when you need an explicit constraint. Most views have sensible natural sizes, and stacks distribute leftover room on their own.

### Aspect ratio

`.aspect_ratio(ratio)` returns an `AspectRatio` view defaulting to `ContentMode::Fit`, which shrinks the child to the largest box matching `width / height = ratio` inside the offer. Chain `.content_mode(ContentMode::Fill)` to cover the offer and overflow the long axis instead. The ratio accepts a signal:

```rust
use waterui::prelude::*;

fn thumbnail(photo: impl View) -> impl View {
    photo.aspect_ratio(16.0 / 9.0)
}

fn cover(photo: impl View) -> impl View {
    photo.aspect_ratio(1.0).content_mode(ContentMode::Fill)
}
```

### Reading committed size with `.report_size`

To build adaptive layouts driven by a container's actual placed width instead of platform checks, attach `.report_size(&Binding<Size>)`. The backend writes the committed size after layout only when it changes and never feeds it back into layout proposals:

```rust
use waterui::prelude::*;

fn adaptive_layout(narrow: impl Fn() -> AnyView + 'static, wide: impl Fn() -> AnyView + 'static) -> impl View {
    let size = Binding::container(Size::zero());
    when(size.map(|s| s.width > 600.0), wide)
        .otherwise(narrow)
        .max_width(f32::INFINITY)
        .report_size(&size)
}
```

## Alignment guides

Stacks align children along guides: `Leading`, `Center`, and `Trailing` horizontally, and `Top`, `Center`, `Bottom`, `FirstBaseline`, and `LastBaseline` vertically. Every view supplies defaults for each guide. `.horizontal_alignment_guide(..)` and `.vertical_alignment_guide(..)` override one guide for a single view without changing its size. The closure receives the measured `ViewDimensions` and returns the guide offset in points from the view's own leading or top edge:

```rust
use waterui::prelude::*;

fn hanging_label() -> impl View {
    vstack((
        text("Name"),
        text("Hangs half a label to the left")
            .horizontal_alignment_guide(HorizontalAlignment::Leading, |dimensions| {
                dimensions.size.width / 2.0
            }),
    ))
    .leading()
}
```

Inside a stack, guides are not clamped to the child's box: the stack honors a guide outside the child, expands its envelope to include it, and clips nothing. Grid cells clamp guides to the cell.

## Scrolling

Wrap content that can exceed its viewport in a scroll view:

```rust
use waterui::prelude::*;

fn long_page() -> impl View {
    scroll(vstack((
        text("Item 1"),
        text("Item 2"),
        text("Item 3"),
    )))
}
```

| Function | Direction |
|---|---|
| `scroll(content)` | Vertical |
| `scroll_horizontal(c)` | Horizontal |
| `scroll_both(c)` | Both directions |

All three live in the prelude. A scroll view claims the entire offer along its scrolling axis and hugs its content on the other axis unless the content itself stretches there. Content narrower or shorter than the viewport centers on that axis. For long, data-driven columns, wrap `VStack::for_each` in `scroll` so rows virtualize automatically (see [Dynamic children](#dynamic-children)). For platform-styled lists with sections, selection, and editing, see [Lists and collections](05-lists.md).

### Scrolling programmatically

Use `ScrollController` to drive scroll position from code, such as jumping back to the top, revealing a search result, or restoring a saved offset. `ScrollView` accepts either `&ScrollController<Point>` for content coordinates or `&ScrollController<Id>` to scroll to an item by identity inside any descendant `VStack::for_each`, `HStack::for_each`, or `ZStack::for_each` (even when wrapped in padding or headers):

```rust
use waterui::prelude::*;

fn jump_to_top(rows: impl View) -> impl View {
    let scroller = ScrollController::new(Point::zero());
    let jump = scroller.clone();
    let glide = scroller.clone();

    vstack((
        button("Back to top").action(move || jump.scroll_to(Point::zero())),
        button("Glide to 600").action(move || {
            glide.animate_to(Point::new(0.0, 600.0), Animation::default());
        }),
        scroll(rows).scroll_controller(&scroller),
    ))
}
```

`scroll_to` jumps in one frame. `animate_to` animates along the curve you pass: `Animation::default()` uses the backend's native smooth scroll, while any other `Animation` sets an explicit curve and duration. A later request or a user drag interrupts an in-flight animation. Every request bumps a generation counter, so asking for the same target again still scrolls after the user drags away.

`.position()` returns a read-only signal of `Option<ScrollPosition>` (`None` until the first layout pass). Once laid out, `ScrollPosition` gives you `offset()`, viewport and content sizes, `at_start()`, and `at_end()`:

```rust
use waterui::prelude::*;

fn is_at_end(controller: &ScrollController<Point>) -> impl Signal<Output = bool> {
    controller.position().map(|p| p.is_some_and(|p| p.at_end()))
}
```

If you only need the scroll offset (for example to elevate a header bar once content scrolls under it), bind a `Binding<Point>` with `ScrollView::report_offset(&binding)`.

## Grid

`Grid` distributes children into a fixed number of columns, one `grid_row` at a time. Both `grid` and `grid_row` are in the prelude. Rows can be a tuple (allowing different view types per row), an array, or a `Vec` when rows share a view type:

```rust
use waterui::prelude::*;

fn settings_grid() -> impl View {
    grid(2, (
        grid_row((text("Name"), text("Alice"))),
        grid_row((text("Age"), text("30"))),
        grid_row((text("City"), text("SF"))),
    ))
}
```

Given a finite width, every column receives `(width - spacing * (columns - 1)) / columns`; given an unbounded width, each column sizes to its widest cell. Each row is as tall as its tallest cell. Default spacing is 8pt in both directions and cells are centered. Short rows are legal:

```rust
use waterui::layout::grid::{Grid, GridRow};
use waterui::prelude::*;

fn three_columns<S: waterui::view::ViewSequence>(rows: Vec<GridRow<S>>) -> impl View {
    Grid::new(3, rows).spacing(16.0).top_leading()
}

fn properties(pairs: Vec<(&'static str, &'static str)>) -> impl View {
    let rows: Vec<_> = pairs
        .into_iter()
        .map(|(key, value)| grid_row((text(key), text(value))))
        .collect();
    Grid::new(2, rows)
}
```

`GridRow<S>` only groups cells while constructing the grid and carries no size or alignment of its own. Asking for zero columns is a contract violation (panics in debug builds, logs and falls back to 1 column in release builds).

`.spacing(gap)` sets both directions at once; `.horizontal_spacing(x)` and `.vertical_spacing(y)` set each axis independently, and all three take a plain number or a signal.

For a reactive, identity-keyed collection, `Grid::for_each(columns, data, builder)` diffs per item instead of rebuilding the grid. Inside a vertical `scroll(..)` (or a `scroll_both(..)`) it virtualizes rows so only the visible region materializes; call `.eager()` to realize every cell up front. Under a finite width the columns divide the width equally like a static grid; under an unspecified width (`scroll_both` asks for one) each column sizes to the widest cell realized in it so far, growing only as newly visible cells report wider natural widths:

```rust
use waterui::prelude::*;

#[derive(Clone, PartialEq, Identifiable)]
struct Photo {
    #[id]
    id: u64,
    title: Str,
}

fn photo_grid(photos: BindingList<Photo>) -> impl View {
    scroll(
        Grid::for_each(3, photos, |photo| text(photo.title))
            .horizontal_spacing(8.0)
            .vertical_spacing(12.0),
    )
}
```

See [Dynamic children](#dynamic-children) for the collections `for_each` accepts and how row identity works.

## Overlay and background

`.overlay(..)` layers a decoration on top of a base view, and `.background(..)` paints one behind. In both cases the base alone determines the layout size, so decorations never push neighbors around:

```rust
use waterui::prelude::*;

fn avatar_with_badge(avatar: impl View, dot: impl View) -> impl View {
    avatar.overlay(dot).top_trailing()
}

fn highlighted() -> impl View {
    text("Foreground content").padding().background(Color::blue())
}
```

The free function `overlay(base, decoration)` is equivalent to the method. Decorations anchor by their own matching corner: `.top_trailing()` puts the badge's top-trailing corner on the base's top-trailing corner. Reach for `zstack` instead when both layers should contribute to the layout size. `.background(..)` also accepts a `Material` or `Gradient`.

## Absolute positioning

When stacks and grids cannot express a layout (floating action buttons, map HUDs, custom overlays), wrap children in `absolute((...))` and place each with the `PositionExt` methods. `absolute` always fills the space offered and hands every child the full bounds; each child places itself:

```rust
use waterui::prelude::*;

fn floating_ui(fab: impl View) -> impl View {
    absolute((
        Color::grey(),
        text("Center").position_in(UnitPoint::CENTER),
        fab.position_in(UnitPoint::BOTTOM_TRAILING)
            .anchor(UnitPoint::BOTTOM_TRAILING)
            .offset(-16.0, -16.0),
    ))
}
```

| Method | Description |
|---|---|
| `.position(x, y)` | Place the child's center at absolute `(x, y)` coordinates (signal-capable) |
| `.position_in(unit)` | Place the child's center at a fractional `UnitPoint` in the parent |
| `.anchor(unit)` | Change which point of the child aligns to `.position` or `.position_in` |
| `.offset(dx, dy)` | Shift a `.position` or `.position_in` target by logical points (signal-capable) |
| `.pin(constraints)` | Position by distance from parent edges |

`UnitPoint` uses normalized coordinates where `(0.0, 0.0)` is top-leading and `(1.0, 1.0)` is bottom-trailing. Its nine constants are `TOP_LEADING`, `TOP`, `TOP_TRAILING`, `LEADING`, `CENTER`, `TRAILING`, `BOTTOM_LEADING`, `BOTTOM`, and `BOTTOM_TRAILING`; `UnitPoint::new(x, y)` accepts any coordinates, including values outside `0.0..=1.0`. Leading and trailing resolve against the layout direction before placement.

### Pin constraints

Pinning places a child by its distance from the parent's edges:

```rust
use waterui::prelude::*;

fn fill_with_inset(child: impl View) -> impl View {
    absolute((child.pin(PinConstraints::all(12.0)),))
}

fn corner_dot(dot: impl View) -> impl View {
    absolute((
        Color::grey(),
        dot.pin(
            PinConstraints::new()
                .trailing(12.0)
                .bottom(12.0)
                .width(28.0)
                .height(28.0),
        ),
    ))
}
```

Setting both `leading` and `trailing` derives the width; setting both `top` and `bottom` derives the height. An explicit `.width()` or `.height()` overrides the derived extent. With neither set, the child uses its own measured size. When both edges on an axis are set, `leading` and `top` determine the origin. Every pin constraint accepts a signal.

Choose `absolute` for a window-filling overlay layer. A content-sized `zstack` anchors its children to its own smaller envelope instead of the window bounds.

## Safe areas

Layout keeps content clear of notches, system bars, home indicators, and the software keyboard by default. A full-bleed layer opts out with `.ignore_safe_area(..)`. `EdgeSet` names edges (`ALL`, `NONE`, `TOP`, `BOTTOM`, `LEADING`, `TRAILING`, `HORIZONTAL`, `VERTICAL`), and `SafeAreaRegions` separates `CONTAINER` chrome from `KEYBOARD`:

```rust
use waterui::prelude::*;

fn backdrop() -> impl View {
    Color::blue().ignore_safe_area(EdgeSet::ALL)
}

fn editor_under_keyboard(editor: impl View) -> impl View {
    editor.ignore_safe_area(SafeAreaRegions::KEYBOARD.on(EdgeSet::BOTTOM))
}
```

A solid color, gradient, or material passed to `.background(..)` automatically extends under the safe area on any edge it touches without shifting the foreground content.

## `StretchAxis`

Every view declares a `StretchAxis` telling its parent whether it wants extra space beyond what it measured:

| Variant | Meaning |
|---|---|
| `None` | Content-sized |
| `Horizontal` | Fills available width, keeps intrinsic height |
| `Vertical` | Fills available height, keeps intrinsic width |
| `Both` | Fills all offered space |
| `MainAxis` | Fills along the parent stack's main axis |
| `CrossAxis` | Fills along the parent stack's cross axis |

Built-in views report:

| View | Axis |
|---|---|
| Text, buttons, content controls | `None` |
| Text field, slider, code block | `Horizontal` |
| Colors, shapes, GPU surfaces, `absolute`, `List` | `Both` |
| `Spacer` | `MainAxis` |
| `Divider` | `CrossAxis` |
| `ScrollView` | Its scrolling axis, plus the cross axis if its content stretches there |
| A frame with `max_*` set to `f32::INFINITY` | That axis |

A container adds no stretch of its own; it forwards the union of its children's stretch claims resolved against its axis. A `vstack` containing a `spacer()` stretches vertically, a `vstack` containing a `Color` stretches on both axes, and a column of text labels stretches on neither. Padding, background, overlay, and aspect-ratio wrappers forward their child's axis.

Stretch is the only mechanism by which a view claims surplus space, and a stack hands surplus space to stretchers only after content-sized children take what they need. Because a stack never stretches by itself, a screen that should fill its window must contain a stretcher: a `spacer()`, a `Color`, a `scroll` view, or a frame with `.max_width(f32::INFINITY)` / `.max_height(f32::INFINITY)`.

> **Tip:** When a view refuses to fill or refuses to shrink, check its stretch axis first. The complete negotiation algorithm and response geometry rules live in [the layout engine](../08-internals/03-layout-engine.md).

## Dynamic children

When a stack's children come from runtime data, pass a reactive collection (`BindingList<T>`, in the prelude) and a row closure to `VStack::for_each`, `HStack::for_each`, or `ZStack::for_each`. Items carry stable identity (`Identifiable`), so insertions, removals, and moves diff by id without rebuilding sibling rows. Never generate rows with `watch`:

```rust
use waterui::prelude::*;

#[derive(Clone, Identifiable)]
struct TodoItem {
    #[id]
    id: u64,
    title: Str,
}

fn scrolling_todos(items: BindingList<TodoItem>) -> impl View {
    scroll(
        VStack::for_each(items, |item| text(item.title))
            .spacing(8.0)
            .leading(),
    )
}

fn eager_todos(items: BindingList<TodoItem>) -> impl View {
    scroll(VStack::for_each(items, |item| text(item.title)).eager())
}
```

Inside a matching `ScrollView` (`scroll`, `scroll_horizontal`, or `scroll_both`), `VStack::for_each` and `HStack::for_each` virtualize along their stack axis. Only visible rows are realized, and ordinary stack modifiers (`.spacing`, `.leading`, `.padding`) still work. Outside a scroll view they stay eager; call `.eager()` to opt out of virtualization inside a scroll view as well.

For a runtime-length static set that does not change after construction, `collect()` into a stack. `VStack`, `HStack`, and `ZStack` implement `FromIterator` for any single concrete view type (unify differing branch types with `OneOf2`..`OneOf8` or `AnyView::new`):

```rust
use waterui::prelude::*;

fn tag_row(tags: Vec<&'static str>) -> impl View {
    let stack: HStack<_> = tags.into_iter().map(|tag| text(tag)).collect();
    stack.spacing(6.0)
}
```

### Animating membership

Attach `.transition(..)` and `.animation(..)` to a row to animate insertions and removals. `.transition(..)` must be the outermost modifier on the row (or on a `when`/`watch` branch); placing `.padding()`, `.width(..)`, or `.background(..)` outside it hides the transition. A removed row leaves hit-testing and accessibility immediately while its visual holds its slot until the exit animation finishes:

```rust
use std::time::Duration;
use waterui::prelude::*;

#[derive(Clone, Identifiable)]
struct Entry {
    #[id]
    id: u64,
    title: Str,
}

fn animated_rows(entries: BindingList<Entry>) -> impl View {
    VStack::for_each(entries, |entry| {
        text(entry.title)
            .transition(PropertyTransition::opacity())
            .animation(Animation::ease_in_out(Duration::from_millis(250)))
    })
    .spacing(4.0)
}
```

See [Animation](../06-advanced/01-animation.md) for transition types and animation curves.

## What to read next

- [Buttons and controls](03-controls.md), where these layouts arrange interactive widgets
- [Lists and collections](05-lists.md) for platform-styled, sectioned, editable lists
- [Modifiers](../02-core/04-modifiers.md) for the rest of `ViewExt`
- [The layout engine](../08-internals/03-layout-engine.md) for the full measurement and placement pipeline
