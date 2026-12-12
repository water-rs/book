# Menus, commands, and shortcuts

> **In this chapter, you will:**
> - Build a popup `Menu` from commands, dividers, and nested submenus
> - Configure a `Command` with state, disabled/selected signals, subtitles, roles, and shortcuts
> - Define keyboard shortcuts with `Shortcut`, `ShortcutKey`, and `ShortcutNamedKey`
> - Install an application menu bar with `App::menu_bar`, `StandardMenu` slots, `MenuItem::Quit`, and `MenuItem::CloseWindow`
> - Attach a `ContextMenu` with a custom preview, an interactive accessory, and `DismissContextMenu`

A menu in WaterUI declares what the user can do, not how a platform paints it. You write the commands once. The Apple backend realizes them as `NSMenu` and `UIMenu`; Hydrolysis draws popup and context menus itself and hands the application menu bar to the platform where one exists (the main menu on macOS, a Win32 menu bar on Windows). The same `Command` works across popup menus, the application menu bar, context menus, and a text field's selection menu, so shortcuts and disabled rules stay in one place.

## A popup menu

`Menu::new(label, items)` is a view that draws a trigger button and opens its items when activated. The `items` argument is anything implementing `MenuView`: a tuple, array, `Vec`, or `Option` of `Command`, `Button`, `Divider`, or a nested `Menu`.

```rust
use waterui::prelude::*;

fn sort_menu() -> impl View {
    let order: Binding<String> = binding("Name");

    Menu::new(
        "Sort by",
        (
            "Name"
                .action(|State(order): State<Binding<String>>| order.set("Name".to_string()))
                .state(&order),
            "Date"
                .action(|State(order): State<Binding<String>>| order.set("Date".to_string()))
                .state(&order),
            Divider,
            Menu::new(
                "More",
                "Size"
                    .action(|State(order): State<Binding<String>>| order.set("Size".to_string()))
                    .state(&order),
            ),
        ),
    )
}
```

`"Name".action(...)` comes from `CommandExt`, implemented for every `IntoLabel`. It returns a `Command`, not a `Button`. Use `"Name".command()` or `Command::builder(label)` when you want to construct the `CommandBuilder` explicitly.

A command's action is a handler like a button's: it extracts state from the environment, and `.state(&value)` on the command attaches local `State<T>` for that command. Attach `.state(...)` to individual commands rather than to the enclosing `Menu`.

Configure the trigger button with `Menu::style(ButtonStyle)` and `Menu::size(ControlSize)` (see [Buttons and controls](03-controls.md)).

A plain `Button` converts directly into a `Command` or `MenuItem`: it keeps its label and action and drops its button style and size. Once you chain `ViewExt::state(...)` onto a `Button`, the result is a wrapper view rather than a `Button`, so build stateful rows as `Command` values instead. `MenuItem` is the enum underneath (`Command`, `Divider`, `Menu`, `Quit`, `CloseWindow`); you only name it when assembling a `Vec<MenuItem>` manually or inserting `MenuItem::Quit` and `MenuItem::CloseWindow`.

## Command options

`Command` exposes builder methods for state, checkmarks, subtitles, destructive roles, and keyboard shortcuts:

| Method                | Effect                                                                               |
|-----------------------|--------------------------------------------------------------------------------------|
| `.disabled(signal)`   | Disables the command while the `bool` signal (`impl IntoSignal<bool>`) is `true`     |
| `.selected(signal)`   | Shows a checkmark while the `bool` signal (`impl IntoSignal<bool>`) is `true`        |
| `.subtitle(text)`     | Adds a secondary line under the label (`impl IntoText`, localized automatically)     |
| `.destructive()`      | Shorthand for `.role(ButtonRole::Destructive)` (platform destructive styling)        |
| `.shortcut(Shortcut)` | Arms a keyboard chord and displays its platform hint                                 |
| `.state(&value)`      | Installs `State<T>` into the command's action environment                            |

A command's `.disabled(...)` signal combines by logical OR with any enclosing `.disabled(...)` scope on ancestor views:

```rust
use waterui::prelude::*;

fn view_menu() -> impl View {
    let show_hidden: Binding<bool> = binding(false);
    let read_only: Binding<bool> = binding(true);

    Menu::new(
        "View",
        (
            "Show hidden files"
                .action(|State(flag): State<Binding<bool>>| flag.toggle())
                .state(&show_hidden)
                .selected(show_hidden.clone()),
            "Rename"
                .action(|| {})
                .shortcut(Shortcut::new(ShortcutNamedKey::F2))
                .disabled(read_only.clone()),
            Divider,
            "Delete"
                .command()
                .action(|| {})
                .destructive()
                .subtitle("Cannot be undone")
                .shortcut(Shortcut::new(ShortcutNamedKey::Delete).command()),
        ),
    )
}
```

## Shortcuts

`Shortcut::new(key)` accepts a `char` or a `ShortcutNamedKey`, and `.command()`, `.shift()`, `.option()`, and `.control()` add modifiers. Letters match case-insensitively, so Shift stays an explicit modifier:

```rust
use waterui::prelude::*;

let save = Shortcut::new('s').command();
let save_as = Shortcut::new('s').command().shift();
let delete = Shortcut::new(ShortcutNamedKey::Delete).command();

assert!(save.modifiers().command());
assert!(save_as.modifiers().shift());
assert_eq!(delete.key(), &ShortcutKey::Named(ShortcutNamedKey::Delete));
assert_eq!(
    "F5".parse::<ShortcutKey>(),
    Ok(ShortcutKey::Named(ShortcutNamedKey::F5))
);
assert!("Shift".parse::<ShortcutKey>().is_err());
```

`ShortcutKey` has two variants: `Character(char)` and `Named(ShortcutNamedKey)`. Unlike `NamedKey` (the full W3C `KeyboardEvent.key` vocabulary reported by keyboard events in [Keyboard input and focus](../06-advanced/09-keyboard-focus.md)), `ShortcutNamedKey` contains only keys a menu can actually arm (`F1` through `F24`, `Delete`, `Backspace`, `Enter`, `Escape`, `Tab`, arrow keys, `Home`, `End`, `PageUp`, `PageDown`, `Insert`, and so on). Modifier keys (`Shift`, `Control`) and dead keys cannot be constructed as a `ShortcutNamedKey`. To convert a runtime `NamedKey`, use `ShortcutNamedKey::try_from(key)` or `ShortcutKey::try_from(key)`, both of which return `Result<_, InvalidShortcutKey>` (`InvalidShortcutKey` lives in `waterui::component::menu`).

Passing a control character to `Shortcut::new(char)` (such as `'\t'` or `'\n'`) is a contract violation: use `ShortcutNamedKey::Tab` or `ShortcutNamedKey::Enter` instead. `str::parse::<ShortcutKey>()` parses either a single non-control character or an armable W3C key name and returns `InvalidShortcutKey` otherwise.

`ShortcutModifiers` (returned by `Shortcut::modifiers()`) exposes `command()`, `shift()`, `option()`, and `control()`. The `command` modifier maps to the platform's primary accelerator: Command on Apple platforms and Control elsewhere. `Shortcut` implements `Display` using the host's notation, so `Shortcut::new('p').command().shift()` formats as `⇧⌘P` on Apple and `Ctrl+Shift+P` elsewhere.

## The application menu bar

Attach a top-level menu bar with `App::menu_bar(...)`. Because `.menu_bar(...)` changes the application's menu-bar type parameter from `NoMenuBar` to `DeclaredMenuBar`, `app` returns `App<impl Windows, impl AppMenuBar>`. The argument implements `MenuBarView`: a single `Menu`, a tuple, array, or `Vec` of menus, an `Option`, or a `Computed<Vec<Menu<SemanticLabel>>>` for a bar that updates dynamically.

### Standard menu slots and macOS assembly

Tag standard top-level menus with `StandardMenu` (`File`, `Edit`, `View`, `Window`, `Help`) using `Menu::standard(slot, items)` (which uses the slot's default English title) or `.standard_menu(slot)` on `Menu::new(title, items)` (which keeps a custom or localized display title):

```rust
use waterui::prelude::*;

fn root() -> impl View {
    text("Editor")
}

pub fn app(env: Environment) -> App<impl Windows, impl AppMenuBar> {
    let word_wrap: Binding<bool> = binding(true);

    App::new(env)
        .window(Window::new("Editor", root))
        .menu_bar((
            Menu::standard(
                StandardMenu::File,
                (
                    "New"
                        .action(|| waterui::log::info!("new document"))
                        .shortcut(Shortcut::new('n').command()),
                    Divider,
                    MenuItem::CloseWindow,
                    MenuItem::Quit,
                ),
            ),
            Menu::standard(
                StandardMenu::View,
                "Word wrap"
                    .action(|State(flag): State<Binding<bool>>| flag.toggle())
                    .state(&word_wrap)
                    .selected(word_wrap.clone()),
            ),
            Menu::new(
                "Format",
                "Reformat"
                    .action(|| waterui::log::info!("reformat"))
                    .shortcut(Shortcut::new('f').command().shift()),
            ),
        ))
}
```

On macOS, backends assemble top-level menus in canonical HIG order (`App -> File -> Edit -> View -> [custom menus] -> Window -> Help`) and merge declared `Edit` and `Window` items into the system `Edit` and `Window` menus regardless of the localized display title you gave them.

Menu-bar actions run under the application environment, not a view's. Alongside per-command `.state(&value)`, `App::state(&value)` makes shared state available to every menu-bar command as well as `App::on_quit_request`, `App::on_terminate`, and `App::on_phase_change`.

### Quit and Close Window

`MenuItem::Quit` and `MenuItem::CloseWindow` are platform-owned commands and take no action closure. Each renders once with the platform's own label and accelerator:

- `MenuItem::Quit` triggers a cancellable quit through `waterui::app::Quit`, so `App::on_quit_request` still decides and `App::on_terminate` runs shutdown work. On macOS, the system application menu already includes Quit, so `MenuItem::Quit` never duplicates into the menu bar there (it can still appear in popup or mounted menus).
- `MenuItem::CloseWindow` closes the key window through the same path as its title-bar close button (running `Window::on_close_request` and obeying `.closable(false)`). When no menu declares it, macOS places Close in the standard Window menu; once you declare it, it appears only where you placed it.
- On platforms without application quit or user-closable windows (iOS, Android, web, and embedded hosts), both items are omitted with no accelerator armed, so portable menus can declare them unconditionally.

Never recreate Quit, Hide, or Hide Others as plain commands bound to `⌘Q`, `⌘H`, or `⌥⌘H`. Backends building a macOS menu bar reject those chords at runtime, and a custom Quit command would bypass `on_quit_request` and `on_terminate`.

`⌘W` is not reserved. WaterUI decides the Close Window shortcut once across the declared menu bar: `⌘W` when nothing else binds it, `⇧⌘W` when a command binds `⌘W` (such as Close Tab) and nothing binds `⇧⌘W`, and no chord when both are taken.

## Context menus

`.context_menu(...)` from `ViewExt` attaches a menu to any view. It opens on long press (touch or pen) or secondary click (pointer). Pass any `MenuView` directly for a standard menu:

```rust
use waterui::prelude::*;

fn note() -> impl View {
    let status: Binding<String> = binding("Nothing yet");

    vstack((
        text("Long press or right-click me")
            .padding()
            .context_menu((
                "Copy"
                    .action(|State(status): State<Binding<String>>| status.set("Copied".to_string()))
                    .state(&status),
                "Share"
                    .command()
                    .action(|State(status): State<Binding<String>>| status.set("Shared".to_string()))
                    .state(&status)
                    .subtitle("Sends a link"),
                Divider,
                "Delete"
                    .command()
                    .action(|State(status): State<Binding<String>>| status.set("Deleted".to_string()))
                    .state(&status)
                    .destructive(),
            )),
        text!("{status}"),
    ))
}
```

Pass a `ContextMenu` builder when you want a custom preview or an interactive accessory view:

- `.preview(view)` replaces the lifted source-view snapshot while the menu is open on iOS (or sits inside the popover when an accessory is present).
- `.accessory(view)` renders an interactive view alongside the commands. On macOS it is a pointer-interactive row inside the `NSMenu` (no keyboard text entry, fixed size while open, though `Binding`-driven updates still redraw in place); on iOS, a menu with an accessory presents the preview, accessory, and commands together in a native popover.

Choosing a command closes the context menu automatically; clicking inside an accessory does not. The accessory environment carries `DismissContextMenu`, which handlers extract bare:

```rust
use waterui::prelude::*;

fn message() -> impl View {
    text("Hello").padding().context_menu(
        ContextMenu::new((
            "Reply".action(|| {}),
            "Delete".command().action(|| {}).destructive(),
        ))
        .preview(text("Hello, in a larger preview").padding())
        .accessory(
            button("Like").action(|dismiss: DismissContextMenu| dismiss.dismiss()),
        ),
    )
}
```

Text fields also accept `.selection_menu(items)` using the same `MenuView` content; see [Buttons and controls](03-controls.md#selection-menu).

## Where to go next

Window toolbars and lifecycle hooks are in [Windows and the app lifecycle](08-windows.md). For in-view keyboard event handling, see [Keyboard input and focus](../06-advanced/09-keyboard-focus.md). For sheets, dialogs, popovers, and snackbars, continue to [Sheets, dialogs, popovers, and snackbars](10-overlays.md).
