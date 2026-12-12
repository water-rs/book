# Sheets, dialogs, popovers, and snackbars

> **In this chapter, you will:**
> - Present modal sheets with `Sheet`, `SheetDetent`, interactive drag dismissal, and the `Dismiss` extractor
> - Ask for confirmation with `Dialog` and `DialogAction` driven by a `Binding<bool>`
> - Host and trigger transient messages with `.snackbar_host()`, `SnackbarManager`, and `Snackbar`
> - Present popovers and tooltips relative to a view with `AnchoredOverlay`

Transient UI (a filter sheet, a "Delete this draft?" confirmation, a "File saved" toast, a popover hanging off a button) sits above the main window layout rather than inside a stack. You declare *what* to present and *when* via state you own; each backend decides how to realize it. Apple backends use native sheets, `NSAlert` / `UIAlertController`, and popovers, while Hydrolysis renders them on its modal and overlay layers.

| You want | Use | Feature |
|---|---|---|
| Modal arbitrary content (filters, forms, full-screen flows) | `Sheet` with `.sheet(...)` | always available |
| A confirmation question with structured actions | `Dialog` with `.dialog(...)` | `dialog` (default) |
| A brief auto-dismissing status message with optional undo | `Snackbar` via `.snackbar_host()` and `SnackbarManager` | `snackbar` (default) |
| Content positioned next to a specific view | `AnchoredOverlay` with `.anchored_overlay(...)` | always available |

All four are driven by bindings or environment handles. If you have not read [the reactive chapter](../02-core/02-reactive.md), start there first.

## Sheets

A `Sheet` presents arbitrary view content window-modally while its `Binding<bool>` is `true`. Attach it anywhere in the window with `.sheet(...)`:

```rust
use waterui::prelude::*;

fn filter_button() -> impl View {
    let open = binding(false);

    button("Filter")
        .action({
            let open = open.clone();
            move || open.set(true)
        })
        .sheet(
            Sheet::new(&open, || {
                vstack((
                    text("Filter options").headline(),
                    button("Done").action(|dismiss: Dismiss| dismiss.dismiss()),
                ))
                .spacing(12.0)
                .padding()
            })
            .detents([SheetDetent::Medium, SheetDetent::Large])
            .label("Filter options")
            .on_dismiss(|| waterui::log::debug!("sheet dismissed by user")),
        )
}
```

Each time `open` flips to `true`, the sheet calls its content builder freshly. While open, the sheet's subtree stays mounted with normal fine-grained reactivity; when dismissed, the subtree is dropped. Store state that must outlive dismissal in bindings captured from outside the closure.

Inside the sheet, handlers extract the unified `Dismiss` handle directly (`|dismiss: Dismiss| dismiss.dismiss()`). That same extractor works inside pushed `NavigationStack` pages and `AnchoredOverlay` popovers.

### Detents and interactive dragging

`SheetDetent` defines the heights a sheet can snap to:

| Detent | Height |
|---|---|
| `SheetDetent::Medium` | Roughly half the available window height (50%) |
| `SheetDetent::Large` (default) | Nearly full available height with sheet chrome (90%) |
| `SheetDetent::Fraction(f32)` | Custom fraction of available height in `0.0..=1.0` |
| `SheetDetent::Height(f32)` | Fixed height in logical points, clamped to available height |
| `SheetDetent::FullScreen` | Covers the entire window with no scrim gap or sheet margins |

Pass a slice or iterator to `.detents([...])`. Platforms that support interactive detents (`UISheetPresentationController` on iOS/iPadOS and the Hydrolysis sheet layer) let the user drag smoothly between every declared detent and swipe down to dismiss. Platforms with fixed-height sheets (such as macOS `NSWindow` sheets) size to the first declared detent. Passing an empty iterator keeps the default `[SheetDetent::Large]`.

### Dismissal and modality

While a sheet is presented, the content beneath it is inert to pointer, keyboard, and assistive technology; focus moves into the sheet and returns to the previously focused element on dismissal. One sheet presents per window at a time, and any second sheet waits in presentation order.

By default `.dismissible(true)` allows user-initiated dismissal via Escape, the platform back action, a scrim tap, or interactive swipe-down. Those user paths invoke `.on_dismiss(handler)` (if installed) and then write `false` to the presentation binding. Programmatically setting `open.set(false)` or calling `dismiss.dismiss()` closes the sheet directly without calling `.on_dismiss`. Set `.dismissible(false)` for mandatory flows or blocking progress screens that must close only from your own code.

Set `.label(impl IntoText)` to give the sheet's modal container a descriptive accessible name; without it, backends fall back to the localized `waterui.sheet.label` catalog entry.

## Dialogs

A `Dialog` is a window-modal alert driven by a `Binding<bool>`. Attach it to any view with `.dialog(...)`:

```rust
use waterui::prelude::*;

fn discard_button() -> impl View {
    let confirm = binding(false);

    button("Discard draft")
        .action({
            let confirm = confirm.clone();
            move || confirm.set(true)
        })
        .dialog(
            Dialog::new(&confirm, "Discard changes?")
                .message("Your edits will be lost.")
                .action(DialogAction::destructive("Discard", || {
                    waterui::log::debug!("draft discarded");
                }))
                .action(DialogAction::cancel("Keep editing", || {})),
        )
}
```

`Dialog::new(&Binding<bool>, impl IntoText)` clones the binding and accepts any `IntoText` title, so `&'static str` resolves through the translation catalog and `text!(...)` stays live while the dialog is up. `.message(impl IntoText)` adds supporting copy underneath.

### Actions and roles

Each `.action(...)` accepts a `DialogAction` (or a plain `Button`, which converts into `DialogAction` using its semantic text and role). `DialogAction` uses `Option<ButtonRole>` internally and has three convenience constructors:

| Constructor | Role | Behavior |
|---|---|---|
| `DialogAction::new(title, handler)` | `None` (default) | Ordinary confirmation. The first default action is primary and binds to Return on hardware keyboards. |
| `DialogAction::destructive(title, handler)` | `Some(ButtonRole::Destructive)` | Destructive confirmation, styled with error emphasis on Hydrolysis and native destructive chrome on Apple. |
| `DialogAction::cancel(title, handler)` | `Some(ButtonRole::Cancel)` | Dismissive answer. Escape, Android back, and a Hydrolysis scrim tap run this handler. |

You can also construct an action explicitly with `DialogAction::with_role(title, Option<ButtonRole>, handler)`.

Keep these behavioral contracts in mind:

- Titles take `IntoText`, not `IntoLabel`, because native alert buttons display text without icons.
- Handlers support standard environment extraction, just like button actions.
- Choosing an action runs its handler, then the backend writes `false` to the binding automatically.
- Declaration order is preserved within a role, while roles arrange in platform order: `Cancel` first, `Destructive` next, then ordinary confirmations.
- Declare at most one `Cancel` action. A second one triggers a contract violation (a panic in debug builds, logged in release).
- A dialog with no declared actions renders a single acknowledgment button with role `Cancel` (localized via `waterui.dialog.acknowledge`, falling back to `"OK"`).
- A dialog without a `Cancel` action cannot be dismissed by Escape or a scrim tap; the user must pick one of the declared buttons.

Writing `false` to the binding from Rust dismisses the dialog without invoking any handler. Like sheets, one dialog presents per window at a time, and background content stays inert while focus is trapped inside the dialog.

### Reacting to the answer

Carry the user's choice back into your UI through a binding captured by each action handler:

```rust
use waterui::prelude::*;

fn paste_with_confirmation() -> impl View {
    let confirm = binding(false);
    let status: Binding<Str> = binding("Nothing pasted yet");

    vstack((
        button("Paste").action({
            let confirm = confirm.clone();
            move || confirm.set(true)
        }),
        text(status.clone()),
    ))
    .dialog(
        Dialog::new(&confirm, "Paste multiple lines?")
            .message("The clipboard holds more than one line.")
            .action(DialogAction::new("Paste", {
                let status = status.clone();
                move || status.set(Str::from("Pasted"))
            }))
            .action(DialogAction::cancel("Cancel", {
                let status = status.clone();
                move || status.set(Str::from("Cancelled"))
            })),
    )
}
```

## Snackbars

A snackbar shows a brief status message with an optional action button, leading icon, or close button, then removes itself. Windows mount only their own content, so attach `.snackbar_host()` to a root view in any window that uses snackbars. Every built host creates its own isolated `SnackbarManager` and overlay stack (keeping multiple windows and iPadOS scenes separate), and descendant handlers extract `SnackbarManager` bare:

```rust
use waterui::prelude::*;

fn workspace() -> impl View {
    button("Save")
        .action(|manager: SnackbarManager| {
            manager.show(Snackbar::new("File saved"));
        })
        .snackbar_host()
}
```

`Snackbar::new` accepts any `IntoText` value, so string literals localize through the active translation catalog and reactive `text!(...)` stays live. `.action(label, handler)` takes an `IntoLabel`.

### Builder options

| Method | Effect |
|---|---|
| `.action(label, handler)` | Sets the action button; a second call replaces the first. |
| `.duration(Duration)` | Auto-dismiss delay. Defaults to 3 seconds (`DEFAULT_SNACKBAR_DURATION`); `Duration::ZERO` disables auto-dismiss. |
| `.position(SnackbarPosition)` | `BottomCenter` (default), `TopCenter`, `BottomLeading`, or `BottomTrailing`. |
| `.closeable()` | Adds a trailing close button (localized via `waterui.snackbar.close`). Pair with `Duration::ZERO` for persistent notices. |
| `.icon(\|\| view)` | Leading icon `ViewBuilder`. Pair with `.snackbar_host_with_icons::<I>()` and extract `SnackbarManager<I>`. |
| `.state(&value)` | Injects cloneable state for both `.action` and `.on_dismiss` handlers. |
| `.on_dismiss(handler)` | Runs once per presentation with `(reason: SnackbarDismissReason, ...extractors...)`. |

```rust
use core::time::Duration;

use waterui::prelude::*;

fn sticky_notice() -> impl View {
    button("Connect")
        .action(|manager: SnackbarManager| {
            manager.show(
                Snackbar::new("Connection restored")
                    .position(SnackbarPosition::TopCenter)
                    .duration(Duration::ZERO)
                    .closeable(),
            );
        })
        .snackbar_host()
}
```

Up to three snackbars can appear simultaneously per `SnackbarPosition`. When a fourth arrives at the same placement, the oldest one is evicted with `SnackbarDismissReason::Replaced`. Different placements maintain independent stacks. Call `manager.dismiss()` to remove the most recently shown snackbar programmatically.

### Undo with injected state

Attach app state with `.state(&value)` so both `.action` and `.on_dismiss` can extract it. `on_dismiss` receives `SnackbarDismissReason` first (`Action`, `Timeout`, `Closed`, `Replaced`, or `Programmatic`) and runs once after the exit presentation finishes:

```rust
use waterui::prelude::*;

fn delete_all_with_undo(items: &Binding<Vec<String>>) -> impl View {
    let items = items.clone();
    button("Delete all")
        .action(move |manager: SnackbarManager| {
            let removed = items.take();
            manager.show(
                Snackbar::new("Items deleted")
                    .state(&items)
                    .state(&removed)
                    .action(
                        "Undo",
                        |State(items): State<Binding<Vec<String>>>,
                         State(removed): State<Vec<String>>| {
                            items.set(removed);
                        },
                    )
                    .on_dismiss(
                        |reason: SnackbarDismissReason, State(removed): State<Vec<String>>| {
                            if reason != SnackbarDismissReason::Action {
                                waterui::log::debug!("{} items deleted for good", removed.len());
                            }
                        },
                    ),
            );
        })
        .snackbar_host()
}
```

### Accessibility and styling

Snackbar layout, surface chrome, spacing, and entrance/exit animations belong to each backend and its active theme rather than a separate snackbar theme struct. When assistive technology (such as VoiceOver or TalkBack) is active, `SnackbarHost` announces messages through `AccessibilityAnnouncer` and automatically extends non-zero auto-dismiss durations to at least 10 seconds (`ASSISTIVE_TECHNOLOGY_SNACKBAR_MIN_DURATION`) so users have enough time to hear the notice and reach its action or close buttons. Persistent snackbars (`Duration::ZERO`) remain persistent.

When the `flow-markdown` feature is enabled, markdown code blocks inside a `.snackbar_host()` subtree also use that host to report copy feedback automatically.

## Anchored overlays

A popover, tooltip, or dropdown belongs to a specific anchor view. Attach an `AnchoredOverlay` with `.anchored_overlay(...)`. While its `Binding<bool>` is `true`, the backend positions the overlay relative to the anchor above everything else in the window:

```rust
use waterui::metadata::anchored_overlay::{AnchorEdge, AnchoredOverlay, Clamp};
use waterui::prelude::*;

fn options_button() -> impl View {
    let open = binding(false);

    button("Options")
        .action({
            let open = open.clone();
            move || open.set(true)
        })
        .anchored_overlay(
            AnchoredOverlay::new(&open, || {
                vstack((
                    text("Rename, duplicate, archive"),
                    button("Close").action(|dismiss: Dismiss| dismiss.dismiss()),
                ))
            })
            .edge(AnchorEdge::Bottom)
            .gap(6.0)
            .clamp(Clamp::Window { margin: 8.0 }),
        )
}
```

The content argument is a builder closure invoked fresh on every presentation. Like `Sheet`, `AnchoredOverlay` installs a `Dismiss` handle into the overlay's environment so buttons inside it can close the popover without capturing the binding directly.

### Placement

By default, `AnchoredOverlay::new` centers content below the anchor with zero gap. It flips to the opposite edge when space runs out, clamps inside the window, and dismisses on outside interaction:

| Method | Values | Meaning |
|---|---|---|
| `.edge(...)` | `AnchorEdge::Top`, `Bottom`, `Leading`, `Trailing` | Preferred edge relative to the anchor (`Leading`/`Trailing` respect layout direction). |
| `.alignment(...)` | `EdgeAlignment::Start`, `Center`, `End` | Alignment along the chosen edge. |
| `.gap(f32)` | logical points | Distance between anchor and overlay. |
| `.flip(bool)` | `true`, `false` | Flip to the opposite edge when the preferred edge lacks room. |
| `.clamp(...)` | `Clamp::Off`, `Clamp::Window { margin }` | Keep the overlay inside the window with at least `margin` points of clearance. |
| `.dismissal(...)` | `Dismissal::OutsideInteraction`, `Dismissal::Manual` | Whether outside clicks/taps automatically write `false` to the binding. |

With `Dismissal::OutsideInteraction`, an outside pointer or touch down writes `false` while letting that event continue to its target. With `Dismissal::Manual`, only your binding or `Dismiss::dismiss()` closes the overlay.

### Reacting to the placed edge

When flipping is enabled, the overlay may land on the opposite edge from what you requested. Bind `.placed_edge(&binding)` to observe the edge the backend actually used:

```rust
use waterui::metadata::anchored_overlay::{AnchorEdge, AnchoredOverlay, Clamp};
use waterui::prelude::*;

fn help_icon() -> impl View {
    let shown = binding(false);
    let placed = binding(AnchorEdge::Top);

    text!("?")
        .on_tap({
            let shown = shown.clone();
            move || shown.set(true)
        })
        .anchored_overlay(
            AnchoredOverlay::new(&shown, {
                let placed = placed.clone();
                move || {
                    text(
                        placed
                            .map(|edge| match edge {
                                AnchorEdge::Bottom => "↑ Opens the help page",
                                _ => "Opens the help page ↓",
                            })
                            .computed(),
                    )
                }
            })
            .edge(AnchorEdge::Top)
            .gap(4.0)
            .clamp(Clamp::Window { margin: 2.0 })
            .placed_edge(&placed),
        )
}
```

The backend updates `placed` on every placement; initialize it to your preferred edge so the initial frame matches before layout completes.

## Where to go next

Context menus and popup menus live in [the menus chapter](09-menus.md). To control the colors, materials, shapes, and themes drawn on these surfaces, continue to [the styling chapter](11-styling.md).
