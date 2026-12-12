# Windows and the app lifecycle

> **In this chapter, you will:**
> - Declare single-window, multi-window, and resident applications with `App::new(env)` and `.window(...)`
> - Control what happens when the last window closes with `LastWindowPolicy`
> - Configure window chrome, drag regions, sizing, placement, backgrounds, and toolbars on `Window`
> - Open, close, and control windows at runtime with `WindowState`, `WindowManager`, and `WindowHandle`
> - Intercept close and quit requests, run shutdown hooks, and observe `AppPhase` transitions

A view describes what lives inside a window. Everything around it (title bars, size limits, when a second window opens, and what happens when the user quits) belongs to the application. WaterUI separates that into two types: `App` declares the program, and `Window` declares one top-level window.

The prelude re-exports the everyday types (`App`, `AppMenuBar`, `AppPhase`, `Windows`, `Window`, `WindowState`, `WindowTitleVisibility`, and `TitlebarSeparator`) along with the `app` and `window` modules. Import specialized types such as `WindowStyle`, `WindowHandle`, `WindowManager`, `LastWindowPolicy`, `CloseReply`, and `Quit` from `waterui::app` and `waterui::window`.

## The smallest app

`App::new(env)` starts an application with no windows, and `.window(...)` attaches each startup window. Because `App<W, M>` keeps each window's concrete view and toolbar types instead of erasing them, the entry point returns `App<impl Windows>` (or `App<impl Windows, impl AppMenuBar>` when it also attaches a menu bar):

```rust
use waterui::prelude::*;

pub fn app(env: Environment) -> App<impl Windows> {
    App::new(env).window(Window::new("", || text!("Hello, window")))
}
```

Passing an empty title (`""`) displays the application's own name from `Water.toml` (or leaves the title to the platform bundle when launched outside the `water` CLI).

## Declaring windows

`Window::new(title, content)` takes two arguments:

- `title`: anything implementing `IntoText` (string literals, `text!(...)`, and reactive strings localized through the active translation catalog).
- `content`: any `ViewBuilder`, typically a closure or function item.

Each window owns an internal `Binding<WindowState>` initialized to `WindowState::Normal`, so it opens on startup. Chain `.window(...)` for every startup window you want:

```rust
use waterui::prelude::*;

fn editor() -> impl View {
    text!("Editor")
}

fn inspector() -> impl View {
    text!("Inspector")
}

pub fn app(env: Environment) -> App<impl Windows> {
    App::new(env)
        .window(Window::new("Editor", editor))
        .window(Window::new("Inspector", inspector))
}
```

A runner opens every declared window whose state is not `Closed`, in declaration order, and none of them is structurally special.

`WindowState` has five variants: `Normal`, `Closed`, `Minimized`, `Maximized`, and `Fullscreen`. Its `Default` is `Closed`. Chain `.state(&binding)` when external code needs to read or drive the window's state: start the binding at `WindowState::Normal` for an open window, or `binding::<WindowState>(WindowState::default())` for a window that waits to open on demand. (Write the turbofish on `binding::<WindowState>(...)` when nothing downstream pins the type before it reaches `.state(...)`.)

## What happens when the last window closes

Desktop platforms disagree on this convention. Linux and Windows applications exit with their last window, while macOS applications commonly stay in the Dock with their menu bar active. WaterUI requires the application to declare its choice with `LastWindowPolicy`:

| Policy                           | Behavior                                                                                  |
|----------------------------------|-------------------------------------------------------------------------------------------|
| `Quit` (default, every platform) | Ends the application when its last window closes, and at startup if it declares none.     |
| `StayResident`                   | Keeps running with no open windows until the app quits explicitly or the system stops it. |

A menu-bar or tray application, or one that opens document windows on demand, declares no startup windows and stays resident:

```rust
use waterui::app::LastWindowPolicy;
use waterui::prelude::*;

pub fn app(env: Environment) -> App<impl Windows> {
    App::new(env).on_last_window_closed(LastWindowPolicy::StayResident)
}
```

iOS and Android have no windowless foreground state. Their runners reject an app with no startup window regardless of policy. Resident apps typically expose commands through the application menu bar; see [the menus chapter](09-menus.md).

## Shaping a window

`Window` is a builder whose methods consume and return the window. Because `Window<C, T>` keeps its content type `C` and toolbar type `T`, helper functions that return a configured window return `impl Windows` (or `Window<impl ViewBuilder, impl WindowToolbar>`):

| Method                                | What it configures                                                                 |
|---------------------------------------|------------------------------------------------------------------------------------|
| `.title(..)`                          | Window title (`impl IntoText`)                                                     |
| `.state(&binding)`                    | External `Binding<WindowState>`                                                    |
| `.default_size(Size)`                 | Initial content size (default `800×600` logical points)                            |
| `Window::frame`                       | External `Binding<Rect>` for position and size                                     |
| `.resizable(bool)` / `.closable(bool)`| Whether the user can resize or close the window (both default to `true`)           |
| `.min_size(..)` / `.max_size(..)`     | Explicit size limits (`impl IntoSignal<Size>`)                                     |
| `.style(..)`                          | `WindowStyle` or `Binding<WindowStyle>` (`Titled`, `Borderless`, `FullSizeContentView`) |
| `.title_visibility(..)`               | `WindowTitleVisibility` (`Visible`, `Hidden`) or binding                           |
| `.titlebar_separator(..)`             | `TitlebarSeparator` (`Automatic`, `None`, `Line`) or binding                       |
| `.background(..)`                     | `Color`, `Material`, `WindowBackground`, or `Binding<WindowBackground>`            |
| `.toolbar(view)`                      | Window-level toolbar chrome                                                        |
| `.level(..)`                          | `WindowLevel::Normal` or `AlwaysOnTop` (or signal)                                 |
| `.placement(selector, place)`         | Target `MonitorSelector` and frame callback                                        |
| `.activation(Activation)`             | Focus policy on show/click (`OnShow`, `OnClick`, `Never`)                          |
| `.resize_increments(..)`              | Step size while resizing (`impl IntoSignal<Size>`)                                 |
| `.icon(..)`                           | `WindowIcon`, `Option<WindowIcon>`, or binding                                     |
| `.attention(&binding)`                | External `Binding<Option<UserAttention>>`                                          |
| `.app_id(..)` / `.instance_name(..)`  | X11 `WM_CLASS` / Wayland `app_id` grouping                                         |
| `.present_mode(PresentMode)`          | `DisplaySynchronized` (default) or `Unsynchronized`                                |
| `.color_space(WindowColorSpace)`      | `Preferred(range)` or `Required(range)` over `Standard`, `WideGamut`, `HighDynamicRange` |

```rust
use waterui::background::Material;
use waterui::layout::{Rect, Size};
use waterui::prelude::*;
use waterui::window::{
    Monitor, MonitorSelector, WindowIcon, WindowLevel, WindowStyle,
};

fn palette_window(icon: WindowIcon) -> impl Windows {
    Window::new("Palette", || {
        vstack((
            hstack((text("Palette"), spacer(), button("Close").action(|w: waterui::window::WindowHandle| w.close())))
                .padding()
                .window_drag_region(),
            text("Tools"),
        ))
    })
    .style(WindowStyle::FullSizeContentView)
    .title_visibility(WindowTitleVisibility::Hidden)
    .titlebar_separator(TitlebarSeparator::None)
    .background(Material::UltraThin)
    .min_size(Size::new(320.0, 240.0))
    .max_size(Size::new(640.0, 480.0))
    .level(WindowLevel::AlwaysOnTop)
    .placement(MonitorSelector::Pointer, |monitor: &Monitor| {
        let area = monitor.visible_frame();
        Rect::new(area.origin(), Size::new(480.0, 320.0))
    })
    .toolbar(button("Refresh").action(|| waterui::log::info!("refresh palette")))
    .icon(icon)
}
```

`WindowIcon::new(width, height, rgba)` takes straight-alpha RGBA8 pixels (`width * height * 4` bytes) and returns `Result<WindowIcon, WindowIconError>`. Decode and validate icons where you load assets, since `app` returns `App` rather than `Result`.

### Titlebar chrome and drag regions

`WindowStyle` has three variants: `Titled` (default), `Borderless`, and `FullSizeContentView` (content extends under the title bar). `WindowTitleVisibility::Hidden` and `TitlebarSeparator::None` are orthogonal to `WindowStyle`: they hide the system title label (while preserving the title for Mission Control, the Window menu, and assistive technology) and remove the hairline separator on macOS so custom chrome like a tab strip sits cleanly in the titlebar band. Apply `.window_drag_region()` to any custom header view so dragging an unclaimed point inside it moves the window natively while interactive children (buttons, tabs, text fields) continue receiving input normally.

### Backgrounds and materials

Configure a frosted or transparent window with `.background(...)`, not `.style(...)`. `WindowBackground::Opaque` (default) paints the theme `Background`. A translucent `Color` creates a transparent window. Within-window `Material` levels (`Regular`, `Thick`, `UltraThick`) frost the window's own opaque background, while behind-window levels (`UltraThin`, `Thin`) let the desktop show through with platform blur where supported (macOS, Windows 11 22H2+ acrylic, KWin X11, and Wayland compositors advertising `ext-background-effect-v1`; other compositors tint without blur, and Android Hydrolysis falls back to opaque). Style, title visibility, titlebar separator, background, and icon are all reactive: changing their bindings or calling setters on `WindowHandle` updates the live window.

### Size limits, placement, and icons

Without `.min_size`, desktop backends derive a minimum by measuring content at a zero proposal so a window cannot shrink smaller than its content. `.placement(selector, place)` resolves `MonitorSelector` (`Primary`, `Pointer`, or `Focused`) every time the window shows, hands your callback a `Monitor` (`frame()`, `visible_frame()`, `scale_factor()`, `name()`), and applies the returned `Rect` (Hydrolysis desktop and GTK; Wayland honors only the size). Per-window icons apply on X11 and Windows; Wayland, macOS, iOS, and Android always use the application icon.

### Toolbars

`.toolbar(...)` scopes `LabelDisplayMode::IconOnly` onto its subtree (labels without an icon fall back to their title, and an individual `Label` can opt back in with `.title_only()` or `.title_and_icon()`). On macOS, each child of a window toolbar container becomes an independent `NSToolbarItem`. For portable per-screen toolbars across mobile, desktop, and web, use `NavigationView::navigation_toolbar` from [the navigation chapter](07-navigation.md).

### Surface presentation and color space

`.present_mode(PresentMode::Unsynchronized)` requests low-latency `Mailbox`/`Immediate` swapchain presentation (or `displaySyncEnabled = NO` on Hydrolysis macOS), panicking at surface creation on backends that only support display-synchronized output (`AppKit`, `UIKit`, Android, web, CPU). `.color_space(...)` sets `WindowColorSpace::Preferred(range)` (widest available up to `range`) or `WindowColorSpace::Required(range)` (panics if unmet) over `WindowColorRange::{Standard, WideGamut, HighDynamicRange}`.

## Opening and closing windows at runtime

WaterUI separates two common windowing patterns: single-instance secondary windows and unbounded multi-instance windows.

### Single-instance secondary windows

For a singleton panel such as Settings or Inspector, declare the window directly on `App` and attach a `Binding<WindowState>` that starts at `WindowState::Closed`:

```rust
use waterui::prelude::*;
use waterui::window::WindowStyle;

fn inspector_content() -> impl View {
    text!("Inspector")
}

pub fn app(env: Environment) -> App<impl Windows> {
    let inspector_state = binding::<WindowState>(WindowState::default());
    let button_state = inspector_state.clone();

    App::new(env)
        .window(Window::new("Main", move || {
            button("Open inspector")
                .action(|State(state): State<Binding<WindowState>>| state.set(WindowState::Normal))
                .state(&button_state)
        }))
        .window(
            Window::new("Inspector", inspector_content)
                .state(&inspector_state)
                .style(WindowStyle::Titled)
                .resizable(true),
        )
}
```

Writing `WindowState::Normal` while `Closed` creates the platform window; writing `WindowState::Normal` while already open restores and focuses it without creating a duplicate; writing `WindowState::Closed` (or closing via the title bar) destroys the platform window while keeping the declaration armed to reopen later.

### Multi-instance windows with `WindowManager`

For document or scratch windows where every action opens a new window (including under `LastWindowPolicy::StayResident` after all windows have closed), create a `(WindowManager<C, T>, WindowChannel<C, T>)` pair with `WindowManager::new()`. Register the `channel` on `App` via `.window(channel)` so the runner monomorphizes the window's content type, then call `window.show(&manager)` from any handler:

```rust
use waterui::app::LastWindowPolicy;
use waterui::prelude::*;
use waterui::window::WindowManager;

fn scratch_content() -> impl View {
    text!("Scratch")
}

pub fn app(env: Environment) -> App<impl Windows, impl AppMenuBar> {
    let (windows, channel) = WindowManager::new();

    App::new(env)
        .window(channel)
        .on_last_window_closed(LastWindowPolicy::StayResident)
        .menu_bar(Menu::new(
            "File",
            "New Window".action(move || {
                Window::new("Scratch", scratch_content).show(&windows);
            }),
        ))
}
```

`WindowManager` also implements `Extractor` via `State<Self>`, so you can attach `.state(&windows)` to `App` or a view and extract `manager: WindowManager<...>` inside nested handlers instead of cloning it into every closure. Showing a window after its paired `WindowChannel` was dropped without being given to a runner is a contract violation.

On iOS and iPadOS, the system creates windows as scenes rather than accepting programmatic window-open requests. Keep "New Window" commands out of iOS builds.

## Driving a window with its handle

Every backend installs a window's `WindowHandle` into the environment of its content, toolbar, and `on_close_request` handler. Handlers inside the window extract `WindowHandle` directly:

```rust
use waterui::prelude::*;
use waterui::window::{UserAttention, WindowHandle};

fn controls() -> impl View {
    vstack((
        button("Maximize").action(|window: WindowHandle| window.maximize()),
        button("Restore").action(|window: WindowHandle| window.restore()),
        button("Bring to front").action(|window: WindowHandle| window.focus()),
        button("Ask for attention").action(|window: WindowHandle| {
            window.request_attention(UserAttention::Informational);
        }),
    ))
}

pub fn controlled_window() -> impl Windows {
    Window::new("Controls", controls)
}
```

Code outside the window's view tree can call `window.handle()` before passing the `Window` to `App::window` or `Window::show`. `WindowHandle` is cheap to clone and exposes `close()`, `request_close()`, `minimize()`, `maximize()`, `fullscreen()`, `restore()`, `focus()`, `request_attention(UserAttention::Informational | Critical)`, `cancel_attention()`, `set_frame(Rect)`, `set_style(WindowStyle)`, `set_title_visibility(WindowTitleVisibility)`, `set_titlebar_separator(TitlebarSeparator)`, `set_background(...)`, and `set_icon(...)`.

`focus()` brings an existing window forward and requests keyboard focus (best-effort on some desktop window managers; on Wayland it requires a recent user-gesture activation token). Calling `focus()` before the window is realized or on headless runners panics, so invoke it from actions after the window is on screen.

`request_attention` stays active until the user focuses the window (at which point the backend resets the attention binding to `None`) or you call `cancel_attention()`.

## Confirming a close

A terminal with a running shell or an editor with unsaved buffers can intercept close requests with `Window::on_close_request`. The handler extracts from the window's environment and returns a future resolving to `CloseReply::Close` or `CloseReply::Cancel`:

```rust
use waterui::prelude::*;
use waterui::window::{CloseReply, WindowHandle};

pub fn editor_window(unsaved: Binding<bool>, confirm_discard: Binding<bool>) -> impl Windows {
    Window::new("Editor", || {
        vstack((
            text!("Editor"),
            button("Discard and close").action(|window: WindowHandle| window.close()),
        ))
    })
    .on_close_request(move || {
        let ask = unsaved.snapshot();
        // While set, the editor displays a "Discard changes?" confirmation UI.
        confirm_discard.set(ask);
        async move {
            if ask {
                CloseReply::Cancel
            } else {
                CloseReply::Close
            }
        }
    })
}
```

The title-bar close button, window-manager close events, the Close Window menu command, and `WindowHandle::request_close()` all route through `on_close_request`. One question is open per window at a time; extra requests arriving while it is unanswered are dropped. Writing `WindowState::Closed` or calling `WindowHandle::close()` closes immediately without asking (and cancels any pending question), which is how a confirmation prompt finishes closing the window. Quitting the application asks `App::on_quit_request`, not individual windows.

A window built with `.closable(false)` drops close requests before the handler runs (disabling the close button on macOS and Windows, and ignoring close requests on Linux). `on_close_request` runs on Hydrolysis desktop and AppKit; Android, UIKit, and web have no window close request, so the handler never runs there and `request_close()` panics.

## Quitting, shutdown work, and lifecycle phases

### Quitting and termination

`App::on_quit_request` mirrors `Window::on_close_request` at the application level. It runs before any *cancellable* quit (the Quit menu item, platform quit shortcut, `MenuItem::Quit`, or `Quit::request`) and returns a future resolving to `QuitReply::Quit` or `QuitReply::Cancel`. A *required* termination (`Quit::terminate`, a termination signal, the last window closing under `LastWindowPolicy::Quit`, or a Windows session shutdown) bypasses `on_quit_request` and supersedes any pending question.

`App::on_terminate` runs once when the application is actually ending, after `on_quit_request` returns `Quit` or immediately on a required termination. The runner awaits that future before exiting, so use it to flush state and release resources.

Both hooks run under the application environment. Attach shared models with `App::state` so handlers extract them bare:

```rust
use waterui::app::QuitReply;
use waterui::prelude::*;

#[waterui::state]
#[derive(Clone)]
struct Document {
    unsaved: Binding<bool>,
}

pub fn app(env: Environment) -> App<impl Windows> {
    let document = Document {
        unsaved: binding(false),
    };

    App::new(env)
        .window(Window::new("Document", || text!("Document")))
        .state(&document)
        .on_quit_request(|document: Document| {
            let unsaved = document.unsaved.snapshot();
            async move {
                if unsaved {
                    QuitReply::Cancel
                } else {
                    QuitReply::Quit
                }
            }
        })
        .on_terminate(|document: Document| async move {
            waterui::log::info!(unsaved = document.unsaved.snapshot(), "shutting down");
        })
}
```

A cancelled quit produces no automatic prompt, so pair `QuitReply::Cancel` with a dialog or status banner explaining why. To trigger quit from your own UI, extract `Quit`:

```rust
use waterui::app::Quit;
use waterui::prelude::*;

pub fn quit_controls() -> impl View {
    hstack((
        button("Quit").action(|quit: Quit| quit.request()),
        button("Quit Anyway").action(|quit: Quit| quit.terminate()),
    ))
}
```

`quit.request()` goes through `on_quit_request`; `quit.terminate()` skips `on_quit_request` and runs `on_terminate` directly, which prevents a "Quit Anyway" confirmation dialog from looping back into `on_quit_request`. For menu bars, declare `MenuItem::Quit` instead of building a custom Quit command; see [the menus chapter](09-menus.md).

iOS, Android, and web terminate processes without a desktop quit negotiation and install no `Quit` handle.

### Lifecycle phases (`AppPhase`)

For mobile and cross-platform persistence, observe `AppPhase` (`Active`, `Inactive`, `Background`) with `App::on_phase_change`. Multiple calls compose, and redundant notifications that do not change phase are deduplicated. On iOS, transitions to `AppPhase::Background` hold a `UIApplication` background task assertion while the hook future runs; on Android, `onStop` pumps local tasks within a bounded budget before returning.

The runner also installs `Computed<AppPhase>` in the environment so views can read the live phase via `use_env`:

```rust
use waterui::env::use_env;
use waterui::prelude::*;

#[waterui::state]
#[derive(Clone)]
struct Store;

impl Store {
    async fn save(&self) {}
}

pub fn app(env: Environment) -> App<impl Windows> {
    let store = Store;

    App::new(env)
        .state(&store)
        .on_phase_change(|phase: AppPhase, store: Store| async move {
            if phase == AppPhase::Background {
                store.save().await;
            }
        })
        .window(Window::new("Editor", || {
            use_env(|State(phase): State<Computed<AppPhase>>| {
                text(phase.map(|p| format!("{p:?}")))
            })
        }))
}
```

## iPadOS scenes

On iPadOS, the system creates and connects scenes on the user's behalf. Each connected scene instantiates a window from your declarations in order: the first scene uses the first window, the second uses the second, and additional scenes reuse the first declaration.

Each scene runs the window's content builder fresh. Modifiers attached inside that builder, such as `.snackbar_host()`, create per-scene instances so a snackbar shown in one scene appears only in that scene. Bindings captured from outside the builder are shared across scenes.

```rust
use waterui::prelude::*;

fn scene() -> impl View {
    vstack((
        text!("Every scene builds this content fresh."),
        button("Show snackbar").action(|manager: SnackbarManager| {
            manager.show(Snackbar::new("Only this scene's snackbar"));
        }),
    ))
    .padding()
    .snackbar_host()
}

pub fn app(env: Environment) -> App<impl Windows> {
    App::new(env).window(Window::new("Workspace", scene))
}
```

Windows mount only their own content, so attach `.snackbar_host()` to a root view whenever a window uses snackbars. Because iOS owns scene sizing and lifecycle, size limits and close requests do nothing there; design iPad layouts around adaptive containers from [the layout chapter](02-layout.md).

## Where to go next

Application menus, standard menu slots, and shortcuts are covered in [the menus chapter](09-menus.md). Sheets, dialogs, popovers, and snackbars are in [the overlays chapter](10-overlays.md). For running one app across desktop and mobile targets, see [the platforms chapter](../01-getting-started/05-platforms.md).
