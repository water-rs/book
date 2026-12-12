# Keyboard input and focus

> **In this chapter, you will:**
> - Handle key presses with `.on_key_press` and control bubbling with `KeyHandling`
> - Inspect `KeyPress` (layout-aware `Key`, physical `Code`, `Modifiers`, auto-repeat) and match portable `Shortcut` chords
> - Register system-wide global hotkeys with the opt-in `hotkey` feature
> - Drive and observe control focus through a single `Binding<Option<T>>`
> - Coordinate layout with the software keyboard and configure `KeyboardType` and `ContentType` on text fields

Pointer input flows through gestures; keyboard input relies on two separate
mechanisms that are easy to conflate. *Focus* decides which control receives
typed characters, while *key handlers* catch keys that the focused control chose
not to consume. That split lets a text field keep focus while an enclosing
overlay closes on Escape: the field ignores Escape, and the event bubbles out to
the overlay's handler. For application-wide menu commands, see
[the menus chapter](../03-ui/09-menus.md).

## Key handlers

`ViewExt::on_key_press` attaches an `OnKeyPress` handler to any view. The
handler takes `press: KeyPress` as its first parameter, followed by any
environment extractors, and returns a `KeyHandling`:

- `KeyHandling::Handled` consumes the key and stops bubbling.
- `KeyHandling::Ignored` lets the key continue to the next ancestor.

`Key`, `KeyHandling`, `KeyPress`, `Modifiers`, and `NamedKey` are all in the
prelude (`waterui::key` exports them alongside physical `Code`).

```rust
use waterui::prelude::*;

fn search_box() -> impl View {
    let open = binding::<bool>(true);
    let query = binding::<Str>(Str::default());

    field("Search", &query)
        .prompt("Search / 搜索 / 検索 / 검색")
        .on_key_press(|press: KeyPress, State(open): State<Binding<bool>>| {
            if *press.key() == Key::Named(NamedKey::Escape) {
                open.set(false);
                KeyHandling::Handled
            } else {
                KeyHandling::Ignored
            }
        })
        .state(&open)
}
```

Like gesture handlers in [the gestures chapter](02-gestures.md), trailing
parameters resolve from the environment: `State<T>` reads a value injected with
`.state(&value)` on the view or an ancestor.

`KeyHandling` is marked `#[must_use]`, so calling a helper that returns it and
ignoring the result raises a compiler warning instead of silently breaking key
routing.

### How a key travels

Each key goes to the focused view first. A single-line text field consumes
editing keys, Left/Right caret movement, and Return when `.on_submit(...)` is
attached. Keys the field does not use (Escape, Up/Down in a single-line field,
or Return without `on_submit`) bubble up the view tree, nearest ancestor first,
stopping at the first handler that returns `KeyHandling::Handled`. A handler
near the root therefore receives every key that no focused descendant claimed.

If a handler's environment extractors fail, the handler does not run: a debug
build panics naming the missing value, and a release build logs the error and
treats the key as `Ignored` so bubbling continues.

Always return `KeyHandling::Ignored` for keys you do not handle. Returning
`Handled` unconditionally swallows keys that ancestors and the platform expect
to receive.

## Reading a key press

`KeyPress` exposes four accessors:

| Accessor | Return type | Meaning |
| --- | --- | --- |
| `key()` | `&Key` | What the key means under the active layout and modifiers |
| `code()` | `Code` | Physical key position on the keyboard, independent of layout |
| `modifiers()` | `Modifiers` | Bitset of modifiers held alongside the key |
| `repeat()` | `bool` | Whether this event is an auto-repeat from a held key |

`Key`, `Code`, `Modifiers`, and `NamedKey` come from the W3C UI Events
vocabulary (`keyboard_types`), re-exported through `waterui::key`.

Match `Key` when you care about meaning (`Key::Named(NamedKey::Escape)` or
`Key::Character("k".into())`). Match `Code` when you care about physical
position: a WASD control scheme should match `Code::KeyW`, because on a French
AZERTY layout the same physical key produces `z`.

For portable command chords, prefer `Shortcut::new(...).command().matches(&press)`
over checking `Modifiers::META` manually. `Shortcut` maps `.command()` to
`META` on Apple platforms and `CONTROL` elsewhere, matches character keys
case-insensitively, and ignores lock flags like Caps Lock:

```rust
use waterui::key::Code;
use waterui::prelude::*;

fn step(selected: &Binding<i32>, delta: i32) -> KeyHandling {
    selected.set(selected.snapshot().saturating_add(delta));
    KeyHandling::Handled
}

fn on_key(press: KeyPress, State(selected): State<Binding<i32>>) -> KeyHandling {
    let reset = Shortcut::new('0').command();
    if reset.matches(&press) {
        selected.set(0);
        return KeyHandling::Handled;
    }

    // Held keys auto-repeat, which is helpful for stepping through rows.
    match (press.key(), press.code()) {
        (Key::Named(NamedKey::ArrowDown), _) | (_, Code::KeyS) => step(&selected, 1),
        (Key::Named(NamedKey::ArrowUp), _) | (_, Code::KeyW) => step(&selected, -1),
        _ => KeyHandling::Ignored,
    }
}

fn picker_panel() -> impl View {
    let selected = binding::<i32>(0);

    text!("Row {selected}")
        .padding()
        .on_key_press(on_key)
        .state(&selected)
}
```

Named functions work as handlers whenever their parameters match the event and
extractor signatures. Check `press.repeat()` when an action (such as toggling a
panel) should fire once per physical press rather than on every repeat tick.

When inspecting `press.modifiers()` directly, test flags with `.contains(...)`
(`Modifiers::SHIFT`, `CONTROL`, `ALT`, `META`). On Apple targets, Command is
`META` and Option is `ALT`.

### Local key handlers versus button and menu shortcuts

An `.on_key_press` handler only runs when the key reaches its view through the
focus chain. For button actions that should trigger regardless of which view
has focus, attach `button(...).keyboard_shortcut(Shortcut::new('s').command())`
so the backend arms the shortcut natively, or register an application command
in [the menus chapter](../03-ui/09-menus.md). Reserve `.on_key_press` for keys
scoped to an active panel or canvas, such as Escape to dismiss or arrow keys to
navigate rows.

## System-wide global hotkeys

Sometimes an app (a launcher, drop-down terminal, or capture tool) needs a
shortcut that fires even while another application holds keyboard focus. Enable
the opt-in `hotkey` feature on `waterui` (backed by `waterkit-hotkey`) so apps
that do not register OS hotkeys link none of the platform shortcut APIs:

```toml
waterui = { version = "0.6", features = ["hotkey"] }
```

The `waterui::hotkey` module (and the prelude when `hotkey` is enabled) exposes
`GlobalShortcut`, `GlobalHotkey`, `Hotkey`, `HotkeyModifiers`, `HotkeyKey`,
`HotkeyEvent`, and `HotkeyError`.

`GlobalShortcut::register` registers a chord with the operating system and runs
your callback on the local UI executor whenever the chord fires. You can pass
either a `Shortcut` or a physical `Hotkey::new(code, modifiers)`:

```rust
use waterui::hotkey::Code;
use waterui::prelude::*;
use waterui::task::spawn_local;

fn register_launcher_hotkeys(visible: Binding<bool>) {
    spawn_local(async move {
        let chord = Hotkey::new(Code::Backquote, HotkeyModifiers::CONTROL)
            .with_description("Toggle quick launcher");

        match GlobalShortcut::register(chord, move |_event| {
            visible.set(!visible.snapshot());
        })
        .await
        {
            Ok(handle) => {
                // Keep `handle` alive as long as the hotkey should remain active;
                // dropping it unregisters the OS shortcut automatically.
                let _ = handle;
            }
            Err(HotkeyError::Unsupported) => {
                waterui::log::debug!("global hotkeys are not supported on this platform");
            }
            Err(error) => waterui::log::warn!(%error, "could not register global hotkey"),
        }
    })
    .detach();
}
```

You can also pass a `Shortcut` directly, such as
`GlobalShortcut::register(Shortcut::new(ShortcutNamedKey::F12), ...)`. Dropping
the returned `GlobalShortcut` unregisters the shortcut from the OS and stops
its local listener task.

| Platform | Mechanism |
| --- | --- |
| macOS | Carbon `RegisterEventHotKey` |
| Windows | Win32 `RegisterHotKey` |
| Linux (Wayland) | XDG Desktop Portal `GlobalShortcuts` (shows `.with_description(...)` in desktop settings) |
| Linux (X11) | Root-window `GrabKey` |
| iOS, Android, WebAssembly | Unsupported (`Err(HotkeyError::Unsupported)`) |

Registration also returns `HotkeyError::AlreadyRegistered`,
`HotkeyError::PermissionDenied`, or `HotkeyError::UnmappableKey` when the OS
rejects a chord, so always handle the `Result` rather than unwrapping it.

## Focus

Focus is ordinary reactive state. Keep a `Binding<Option<T>>` where `None`
means nothing is focused and `T` identifies each focusable control (typically a
small enum). `ViewExt::focused(&binding, value)` binds one control to one enum
variant:

```rust
use waterui::prelude::*;

#[derive(Clone, PartialEq, Eq)]
enum Field {
    Username,
    Password,
}

fn sign_in() -> impl View {
    let focus = binding(None::<Field>);
    let username = binding::<Str>(Str::default());
    let password = binding::<Str>(Str::default());

    vstack((
        field("Username", &username)
            .on_submit({
                let focus = focus.clone();
                move || focus.set(Some(Field::Password))
            })
            .focused(&focus, Field::Username),
        field("Password", &password).focused(&focus, Field::Password),
        button("Start with the username").action({
            let focus = focus.clone();
            move || focus.set(Some(Field::Username))
        }),
    ))
}
```

The binding syncs both ways. Writing `Some(Field::Password)` focuses the
password field and blurs the username field because both observe the same
binding. When the user taps or tabs into a field, the binding updates to match
so you can react to it (for instance, displaying contextual help). Writing
`None` clears focus, and clearing a field that is not currently focused is
ignored so a stale write never steals focus from the active control.

Under the hood, `.focused(...)` attaches `Metadata<Focused>`, where
`waterui::component::focus::Focused` wraps a `Binding<bool>` mapped from your
`Binding<Option<T>>`. Setting the binding before the view mounts is safe:
backends apply pending focus requests once the view enters a window.

Keep focus in that single binding rather than maintaining a parallel tracker:
"Next" buttons, `on_submit` transitions, and jumping to the first invalid field
all reduce to `focus.set(...)`.

## The keyboard and layout

On devices with a software keyboard, safe areas split into two regions on each
edge: *container* (status bar, cutouts, home indicator) and *keyboard*. The
default layout rules handle both automatically:

- Views stay clear of every safe-area region they do not ignore, so a bottom
  composer bar rises above the software keyboard on its own.
- Scroll views touching the bottom edge extend beneath the keyboard while
  insetting their scrollable content, and focusing a field inside scrolls just
  enough to reveal it.
- Keyboard appearance and height transitions animate frame by frame with the
  platform keyboard without resizing the window surface.

A chat composer needs no manual keyboard listeners:

```rust
use waterui::prelude::*;

fn composer(draft: Binding<Str>) -> impl View {
    hstack((
        field("Message", &draft).prompt("Message / 消息 / メッセージ / 메시지"),
        button("Send").action(move || draft.set(Str::from(""))),
    ))
    .padding_with(12.0)
}

fn messenger() -> impl View {
    let draft = binding::<Str>(Str::default());
    vstack((scroll(text("Conversation")), composer(draft)))
}
```

When a view intentionally extends under the keyboard, ignore only the keyboard
band with `SafeAreaRegions::KEYBOARD.on(edges)` so the view still stays clear
of the home indicator and system bars:

```rust
use waterui::prelude::*;

fn full_height_editor() -> impl View {
    // Flow under the software keyboard while staying clear of the home indicator.
    text!("editor").ignore_safe_area(SafeAreaRegions::KEYBOARD.on(EdgeSet::BOTTOM))
}
```

`SafeAreaRegions` has three constants: `CONTAINER`, `KEYBOARD`, and `ALL`.
Passing a bare `EdgeSet` ignores every region on those edges, which is rarely
what you want on an input screen. See `examples/keyboard_panel` in the WaterUI
repository and [the layout chapter](../03-ui/02-layout.md) for more layout
details.

## Telling the system what a field holds

`TextField` accepts two orthogonal input hints imported from
`waterui::component::text_field`.

`KeyboardType` selects the software keyboard layout: `Text` (default), `Email`,
`URL`, `Number`, `Decimal`, and `PhoneNumber`. Desktop platforms without an
on-screen keyboard ignore it.

`ContentType` tells autofill, password managers, and OTP suggestions what the
field means: `Username`, `Password`, `NewPassword`, `EmailAddress`,
`PhoneNumber`, `OneTimeCode`, `PersonName`, `PostalAddress`, `PostalCode`, and
`CreditCardNumber`. A field with no content type is skipped by autofill, and
setting one also implies sensible default keyboard, capitalization, and
autocorrect behavior unless you override them.

```rust
use waterui::component::text_field::{ContentType, KeyboardType};
use waterui::prelude::*;

fn verification_code() -> impl View {
    let code = binding::<Str>(Str::default());

    field("Code", &code)
        .keyboard(KeyboardType::Number)
        .content_type(ContentType::OneTimeCode)
        .on_submit(|| {
            waterui::log::debug!("verification code submitted");
        })
}
```

Return-key behavior follows the field's line limit. Fields are single-line by
default (`line_limit` of 1): Return triggers `.on_submit(...)` if set, and
bubbles to key handlers otherwise. Calling `.line_limit(NonZeroUsize)` caps a
multi-line field while still honoring `.on_submit(...)`. Calling
`.disable_line_limit()` makes Return insert a newline instead of submitting.

### Input methods (IME)

Composition for Chinese, Japanese, and Korean text (marked text, candidate
bars, commit events) is managed by the platform text engine. WaterUI does not
expose raw IME callbacks: your code observes committed text through the field's
`Binding<Str>` and unconsumed keys through `.on_key_press`. Never assemble
typed text from `KeyPress` events yourself, and test text fields with CJK
strings alongside ASCII so wrapping, selection, and caret movement are verified
on multi-byte input.

## Where to go next

- [Gestures, hover, and haptics](02-gestures.md) covers pointer interactions.
- [Accessibility](05-accessibility.md) explains how focus, roles, and labels
  map onto the accessibility tree.
- [Menus](../03-ui/09-menus.md) covers application menu commands and their
  shortcuts.
