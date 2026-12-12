# Conditional rendering

> **In this chapter, you will:**
> - Swap views reactively with `when`, `.or()`, and `.otherwise()`
> - Derive reactive boolean conditions without calling `.snapshot()`
> - Understand how branch switches deduplicate, rebuild subtrees, and drop branch-local state
> - Choose between `when`, `Option<impl View>`, `.visible()`, `OneOf2`..`OneOf8`, and `AnyView::new`

Rust's `if` and `else` run once while building the view tree. When the active branch depends on reactive state, use `when` so the rendered view tracks changes to the condition automatically. `when`, `OneOf2`..`OneOf8`, `AnyView`, and `watch` are all in `waterui::prelude`.

## Basic usage

`when` takes a boolean signal and a builder closure for the `true` branch:

```rust
use waterui::prelude::*;

fn maybe_message(show_message: &Binding<bool>) -> impl View {
    when(show_message.clone(), || text("This message is visible!"))
}
```

Without `.otherwise()`, a `false` condition renders nothing.

## Fallbacks and chains

`.otherwise()` supplies the `false` branch:

```rust
use waterui::prelude::*;

fn login_state(is_logged_in: &Binding<bool>) -> impl View {
    when(is_logged_in.clone(), || text("Welcome back!"))
        .otherwise(|| text("Please log in"))
}
```

Add intermediate branches with `.or()` and close the chain with `.otherwise()`:

```rust
use waterui::prelude::*;

fn status_text(state: &Binding<i32>) -> impl View {
    when(state.equal_to(0), || text("Loading..."))
        .or(state.equal_to(1), || text("Ready"))
        .or(state.equal_to(2), || text("Error"))
        .otherwise(|| text("Unknown state"))
}
```

Conditions evaluate in order and the first match wins. The chain combines into a single deduplicated `Computed<Option<usize>>` holding the winning branch index, so the host subscribes once and rebuilds only when the winning branch actually changes.

## Building conditions

`when` accepts any `impl IntoSignal<bool>`: a `Binding<bool>`, a `Computed<bool>`, a derived signal, or a plain `bool`:

```rust
use waterui::prelude::*;

fn examples(show: &Binding<bool>, count: &Binding<i32>, name: &Binding<Str>) -> impl View {
    vstack((
        // Boolean binding directly.
        when(show.clone(), || text("Visible")),
        // Negation: `!` on a Binding<bool> produces the inverted signal.
        when(!show.clone(), || text("Hidden content revealed")),
        // Predicates over a signal's value.
        when(count.condition(|n| *n > 0), || text("Count is positive")),
        when(name.condition(|s| s.is_empty()), || text("Please enter your name")),
        // Equality against a fixed value.
        when(count.equal_to(42), || text("The answer")),
    ))
}
```

Never call `.snapshot()` to build a condition. It reads the value once, drops the reactive dependency, and freezes the branch at build time. Use `.condition()`, `.equal_to()`, `.map()`, and the other `SignalExt` combinators inside view bodies; reserve `.snapshot()` for event handlers such as button actions.

### Static `bool` optimization

When every condition in a `when` chain is a plain `bool`, `WhenComplete` catches that before `IntoSignal` runs. It evaluates the chain once at build time into a static `OneOf2` view with no `Dynamic` host and no reactive subscription, and the unchosen branch closures never execute:

```rust
use waterui::prelude::*;

fn build_flavor() -> impl View {
    when(cfg!(debug_assertions), || text("Debug build"))
        .otherwise(|| text("Release build"))
}
```

A single reactive signal anywhere in the chain promotes the chain to the reactive `Dynamic` path.

## A plain `bool` and `Option`

`Option<V>` implements `View` whenever `V` does: `None` renders nothing and `Some(view)` renders `view`. For a one-time build decision, `bool::then` is concise:

```rust
use waterui::prelude::*;

fn unread_badge(unread: usize) -> impl View {
    (unread > 0).then(|| text("New"))
}
```

Because that decision runs once in Rust, it never updates later. A signal of `Option<impl View>` is not a view; when visibility changes over time, use `when` or `.visible()`.

## What a branch switch does

A reactive `when` chain lowers to `Dynamic::watch` over `chain.make_combined().distinct()`. Because `.distinct()` deduplicates the winning branch index (`Option<usize>`), updates that keep the same branch selected (for example changing `state` from `5` to `6` when both fall through to `.otherwise()`) do not rebuild the branch. When the winning branch index does change:

1. The newly matching branch closure runs and constructs a fresh view.
2. That view replaces the previous subtree, and the previous subtree is dropped.

State created inside a branch is discarded whenever that branch switches away. WaterUI never guesses component identity from call-site position; switching branches creates a new component instance. Hoist any state that must survive a toggle into a `Binding` owned by the parent:

```rust
use waterui::prelude::*;

fn settings_panel() -> impl View {
    let show_advanced = Binding::bool(false);
    // Owned by the parent so its value survives hiding and showing the slider.
    let quality = Binding::f64(0.5);

    vstack((
        toggle("Show advanced", &show_advanced),
        when(show_advanced.clone(), move || {
            slider("Quality", &quality).range(0.0..=1.0)
        }),
    ))
}
```

Keep branch closures cheap and side-effect free because they run on every branch switch. When tearing down and recreating a view is expensive (such as a `ParticleSystem` or a GPU view uploading textures), keep both views mounted and drive their `.opacity(...)` signals instead of swapping branches.

## When not to reach for `when`

`when` changes view structure. Most reactive UI changes values or attributes on existing views instead:

| What changes | Use | Avoid |
|---|---|---|
| Displayed text | `text!("{status}")` | `when` or `watch` switching between two `text()` calls |
| A live view parameter | signal-taking modifiers (e.g. `.opacity(amount.clone())`) | rebuilding the view |
| Collection membership | `ForEach`, `VStack::for_each`, or `List::for_each` | `watch` over a `Vec` |
| Visibility of a stateful subtree | `.visible(signal)` | `when` |
| Which view structure is mounted | `when` or `watch` | none |

Watching a `Vec` rebuilds the entire subtree on every edit. Represent dynamic lists with `BindingList` and `ForEach` or `List` so changes diff by identity (see [Lists and collections](05-lists.md)).

### `.visible()` keeps the subtree alive

`.visible(signal)` from `ViewExt` keeps the view mounted while a single boolean signal controls opacity, hit-testing, and accessibility visibility:

```rust
use waterui::prelude::*;

fn draft_banner(has_draft: &Binding<bool>) -> impl View {
    text("Draft saved").visible(has_draft.clone())
}
```

A hidden subtree still participates in layout and stays in memory. Use `.visible()` for frequent toggles that must preserve state, and `when` when absent content should leave the layout tree entirely.

## Many branches: `OneOf2`..`OneOf8` and `AnyView::new`

When switching on an enum whose arms return different concrete view types, you have two ways to unify the return type.

For two to eight distinct view types, wrap each arm in `OneOf2` through `OneOf8` (all in the prelude, with variants `A` through `H`). `OneOfN` keeps full static dispatch with no heap allocation or type erasure:

```rust
use waterui::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    List,
    Detail,
    Empty,
}

fn render_static(mode: Mode) -> impl View {
    match mode {
        Mode::List => OneOf3::A(text("Items")),
        Mode::Detail => OneOf3::B(button("Open").action(|| {})),
        Mode::Empty => OneOf3::C(vstack((text("Nothing here"), text("Add an item")))),
    }
}

fn screen(mode: &Binding<Mode>) -> impl View {
    watch(mode.clone(), render_static)
}
```

When you have more than eight distinct view types or need a concrete, non-generic return type (for example in a trait method or a stored callback), erase each arm with `AnyView::new(...)`:

```rust
use waterui::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    List,
    Detail,
    Empty,
}

fn render_erased(panel: Panel) -> AnyView {
    match panel {
        Panel::List => AnyView::new(text("Items")),
        Panel::Detail => AnyView::new(button("Open").action(|| {})),
        Panel::Empty => AnyView::new(vstack((text("Nothing here"), text("Add an item")))),
    }
}

fn panel_screen(panel: &Binding<Panel>) -> impl View {
    watch(panel.clone(), render_erased)
}
```

`watch` (the prelude shorthand for `Dynamic::watch`) rebuilds the returned subtree whenever the watched signal changes, so hoist any state that must survive a switch just as you do with `when`.

## Quick reference

| Pattern | Purpose |
|---|---|
| `when(cond, \|\| view)` | Render a view while `cond` is true |
| `when(cond, \|\| v).otherwise(\|\| w)` | Reactive if / else |
| `when(a, \|\| v).or(b, \|\| w).otherwise(\|\| x)` | Reactive if / else-if / else (deduplicated by branch index) |
| `when(flag_bool, \|\| v).otherwise(\|\| w)` | Static `bool` fold with no `Dynamic` host |
| `when(!binding, \|\| view)` | Render while a boolean binding is false |
| `when(sig.equal_to(val), \|\| view)` | Compare a signal against a value |
| `(flag).then(\|\| view)` | One-time build condition via `Option<V>` |
| `view.visible(sig)` | Hide visually and from hit-testing without unmounting |
| `OneOf2`..`OneOf8` | Zero-allocation static union of 2 to 8 concrete view types |
| `AnyView::new(view)` | Type-erased view when more than 8 branches or a concrete type is needed |
| `watch(sig, f)` | Structural swap driven by any reactive signal |

Next, move between screens with navigation stacks, tabs, and split views in [the navigation chapter](07-navigation.md).
