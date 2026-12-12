# Drag and drop

> **In this chapter, you will:**
> - Make a view a drag source with `.draggable(..)` and a drop target with `.drop_destination(..)`
> - Derive `Transferable` on your own types and know which types cross to other applications
> - Show hover feedback and read local drop coordinates with `DropInfo`, `.drop_hover(..)`, `.on_enter(..)`, and `.on_exit(..)`
> - Receive files dragged in from the operating system as `Files`
> - Inspect erased `DragPayload` values directly with `downcast_ref` and `platform_representation`

Moving typed data between views is separate from recognizing a pointer drag.
[`DragGesture`](02-gestures.md) reports pointer travel and velocity, but carries
no data. Drag and drop transfers a typed value from a source view to a
destination view, and for types with a pasteboard representation (`Str`, `Url`,
`Files`), across application boundaries on macOS and iOS.

Turn a view into a drag source with `.draggable(payload)`, turn a view into a
drop target with `.drop_destination(handler)`, and mark transferable types with
`Transferable`.

## A first drag

The smallest working pair transfers text. `Str` implements `Transferable`, so a
source carries a `Str` and the destination takes `Str` as its handler's first
argument:

```rust
use waterui::prelude::*;

fn text_transfer() -> impl View {
    let received: Binding<Str> = binding("Nothing yet");

    vstack((
        text("Drag me")
            .padding()
            .draggable(Str::from("你好 / こんにちは / 안녕하세요")),
        text!("{received}")
            .padding()
            .drop_destination(|text: Str, State(received): State<Binding<Str>>| {
                received.set(text);
            })
            .state(&received),
    ))
}
```

The backend owns the platform gesture that starts a drag (click-and-drag on
macOS and desktop platforms, long-press-and-drag on iOS and Android), so do not
layer a custom drag or long-press recognizer on top of `.draggable(..)`.

## The destination's type is its filter

A drop destination accepts only drags whose payload matches the type of its
handler's first argument. Any other drag passes straight by: enter and exit
callbacks do not fire, hover bindings stay `false`, and the drop handler never
runs. `|text: Str| ..` accepts text drags, `|files: Files| ..` accepts file
drags, and `|fruit: Fruit| ..` accepts only your `Fruit` type.

Parameters after the dropped value are standard environment extractors. Inject
bindings with `.state(&binding)` and read them through `State<T>` (or a
`#[state]` struct), and extract `DropInfo` from `waterui::drag_drop::DropInfo`
whenever you need the drop location in the destination's local coordinates.

## Transferable types

```rust,ignore
pub trait Transferable: Clone + 'static {}
```

WaterUI implements `Transferable` for three built-in types that map onto the
platform pasteboard:

| Type | Pasteboard representation |
| --- | --- |
| `Str` | Plain text |
| `Url` | URL |
| `Files` | List of file URLs |

On macOS and iOS, those three types travel to and from other applications. Your
own `Transferable` types stay strictly inside your process: they never touch the
pasteboard, and external apps cannot produce them.

Mark an application type transferable with `#[derive(Transferable)]` (exported
in `waterui::prelude::*` and `waterui::drag_drop`):

```rust
use waterui::prelude::*;

#[derive(Debug, Clone, PartialEq, Transferable)]
struct Fruit(&'static str);

fn fruit_card(name: &'static str) -> impl View {
    text(name).padding().draggable(Fruit(name))
}
```

You do not need `impl_constant!` for custom `Transferable` types. `.draggable`
takes `impl IntoDragPayload`, which already accepts any plain `T: Transferable`
value directly as well as reactive signals producing one.

### Carrying a value read at drag time

`IntoDragPayload` is also implemented for `Binding<T>`, `Computed<T>`, mapped
signals, and other signal wrappers whose output is `Transferable`. Passing a
signal reads its value when the user starts dragging rather than freezing the
value at view-construction time:

```rust
use waterui::prelude::*;

fn draft_chip() -> impl View {
    let draft: Binding<Str> = binding("Draft");
    text!("{draft}").padding().draggable(draft.clone())
}
```

## Hover feedback and drop coordinates

A destination draws no built-in highlight. Instead, it exposes hover and drop
hooks through `DropDestinationExt` (re-exported in the prelude):

- `.drop_hover(&binding)` sets a `Binding<bool>` to `true` when an accepted
  drag enters the view and `false` when it leaves.
- `.on_enter(handler)` and `.on_exit(handler)` accept full extractor handlers
  (`State<T>`, `#[state]`, and `DropInfo` on `on_enter`) and *chain* with
  previous callbacks rather than replacing them, so they compose cleanly with
  `.drop_hover(..)`.

Because `DropDestinationExt` is implemented directly on the
`Metadata<DropDestination, C>` returned by `.drop_destination(..)`, chain
`.drop_hover(..)`, `.on_enter(..)`, and `.on_exit(..)` immediately after
`.drop_destination(..)`. Inserting `.state(..)` or `.padding()` in between
changes the type and fails to compile:

```rust
use waterui::drag_drop::DropInfo;
use waterui::prelude::*;

#[derive(Debug, Clone, PartialEq, Transferable)]
struct Fruit(&'static str);

fn basket() -> impl View {
    let hovering: Binding<bool> = binding(false);
    let collected: Binding<Vec<String>> = binding(Vec::new());

    vstack((
        text!("{title}", title = hovering.select("Release to drop", "Basket")),
        text!("{count} items", count = collected.map(|items| items.len())),
    ))
    .padding()
    .drop_destination(
        |fruit: Fruit, info: DropInfo, State(collected): State<Binding<Vec<String>>>| {
            let point = info.location();
            waterui::log::debug!(x = point.x, y = point.y, fruit = fruit.0, "dropped");
            collected.get_mut().push(fruit.0.to_string());
        },
    )
    .drop_hover(&hovering)
    .on_enter(|info: DropInfo| {
        let point = info.location();
        waterui::log::debug!(x = point.x, y = point.y, "drag entered");
    })
    .on_exit(|| waterui::log::debug!("drag left"))
    .state(&collected)
}
```

## Files dragged in from the OS

Files dragged in from Finder, Explorer, or another application arrive as
`Files`, a list of URLs identifying the dropped items (`file://` URLs on desktop
and iOS, `content://` URIs granted to the activity on Android). `Files::urls()`
borrows them as `&[Url]` and `into_urls()` consumes the wrapper:

```rust
use waterui::drag_drop::Files;
use waterui::prelude::*;

fn file_drop_zone() -> impl View {
    let names: Binding<Vec<String>> = binding(Vec::new());
    let hovering: Binding<bool> = binding(false);

    vstack((
        text!("{title}", title = hovering.select("Release to add", "Drop files here")),
        text!("{count} files", count = names.map(|names| names.len())),
    ))
    .padding()
    .drop_destination(
        |files: Files, State(names): State<Binding<Vec<String>>>| {
            for url in files.urls() {
                names
                    .get_mut()
                    .push(url.filename().unwrap_or("untitled").to_string());
            }
        },
    )
    .drop_hover(&hovering)
    .state(&names)
}
```

`Url::filename()` returns the final path component, or `None` when the path ends
with `/`.

## Reading a payload directly

Application code rarely touches the type-erased payload because
`.drop_destination(..)` unwraps it automatically. Backend authors and testing
tools inspect `DragPayload` directly:

```rust
use waterui::Str;
use waterui::drag_drop::{DragPayload, PlatformRepresentation, TransferKind};

fn describe(payload: &DragPayload) -> &'static str {
    match payload.platform_representation() {
        PlatformRepresentation::Text(_) => "text",
        PlatformRepresentation::Url(_) => "url",
        PlatformRepresentation::Files(_) => "files",
        PlatformRepresentation::InProcess => "in-process value",
    }
}

let payload = DragPayload::new(Str::from("hello"));
assert_eq!(payload.kind(), TransferKind::Text);
assert!(payload.downcast_ref::<Str>().is_some());
assert_eq!(describe(&payload), "text");
```

- `DragPayload::new(value)` erases any `Transferable` value.
- `kind()` returns `TransferKind::Text`, `Url`, `Files`, or
  `InProcess(TypeId)`. `TransferKind::of::<T>()` computes the kind for a type,
  and `is_platform()` reports whether it maps to the platform pasteboard.
- `downcast_ref::<T>()` recovers `&T` when the stored type matches.
- `platform_representation()` borrows the pasteboard form or returns
  `PlatformRepresentation::InProcess`.

`DropDestination::new(handler)` and `Draggable::new(payload)` construct the
underlying metadata keys directly when building low-level metadata by hand;
application views should stay on `.draggable(..)` and `.drop_destination(..)`.

## Platform notes

On macOS and iOS, the Apple backend maps drag and drop onto
`NSDraggingSource`/`NSDraggingDestination` (macOS) and
`UIDragInteraction`/`UIDropInteraction` (iOS). `Str`, `Url`, and `Files` cross
to and from other apps; custom `Transferable` types remain in-process.

On Hydrolysis (Windows, Linux, Android), drags travel between views inside the
application, and files dragged from the desktop file manager arrive as `Files`
on drop.

## Where to go next

See `examples/drag_drop` in the WaterUI repository for a full fruit-basket demo
with drop coordinates and spring animations. For pointer gesture recognition
without transferring data, read [Gestures, hover, and haptics](02-gestures.md);
for keyboard and focus handling, read
[Keyboard input and focus](09-keyboard-focus.md).
