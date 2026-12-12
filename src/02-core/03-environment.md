# The Environment

> **In this chapter, you will:**
> - Store and read typed values in `Environment`, WaterUI's overlay-chained dependency container
> - Extract services and state from views and handlers with `#[state]`, `State<T>`, and `use_env`
> - Scope values, state, and plugins to a subtree with `.with(...)`, `.state(...)`, and `.install(...)`
> - Understand causal host environment assembly, `SystemColorScheme`, and partial overrides through `Theme` and `ColorSettings`
> - Separate environment plugins from subtree rendering hooks (`.hooks(...)` and `.button_style(...)`)

A deeply nested button needs the current theme. A form field needs the locale. A detail screen needs the API client. Threading all of that through every view function's parameter list does not scale.

`Environment` solves this with a type-indexed container that flows down the view tree. Every view receives `&Environment` in `body()`, any view or handler can extract values from it, and any subtree can override a value for its own descendants. If you know React Context or SwiftUI's `@Environment`, this is the same pattern with Rust's `TypeId` as the key.

## How it works

Each type holds at most one visible value at the top of the lookup chain, so there are no string keys and no registration step. Inserting the same type with `insert` or `with` replaces earlier entries of that type; overlaying with `extending` layers a nearer value while keeping older entries accessible by position. If one type genuinely needs several named roles, see [`Store`](#several-values-of-one-type-with-store).

Internally, `Environment` is a structurally shared overlay chain backed by `Rc`. Cloning an `Environment` bumps a reference count, and `extending` creates an O(1) overlay without copying the underlying map, which is why per-view overrides stay cheap. Because of `Rc`, an `Environment` stays on the UI thread.

## Seeding an environment

The runtime passes an assembled `Environment` into your `app(env)` entry point. Seed application services on `App` with `App::state(&value)` (for extractable `#[state]` and `State<T>` values) or on `env` directly before constructing `App`:

```rust
use waterui::prelude::*;

#[state]
#[derive(Clone)]
struct ApiClient {
    base_url: Str,
}

fn root() -> impl View {
    "Hello, WaterUI!"
}

pub fn app(env: Environment) -> App<impl Windows> {
    let client = ApiClient {
        base_url: Str::from("https://crates.io/api/v1"),
    };
    App::new(env)
        .state(&client)
        .window(Window::new("Home", root))
}
```

`Environment` provides three ways to add values:

```rust
use waterui::prelude::*;

fn seed() -> Environment {
    let mut env = Environment::new();

    // `insert` mutates in place and replaces any earlier entry of the same type.
    env.insert(String::from("hello"));

    // `with` consumes `self` and returns the modified Environment for chaining.
    let env = env.with(42_i32).with(true);

    // `extending` borrows `&self` and returns an O(1) overlay without mutating `env`.
    let scoped = env.extending(3.5_f64);
    assert!(env.get::<f64>().is_none());
    assert_eq!(scoped.get::<f64>(), Some(&3.5));
    scoped
}
```

### Reading and removing

```rust
use waterui::prelude::*;

#[derive(Default)]
struct Settings {
    verbose: bool,
}

fn inspect(env: &mut Environment) {
    // `get` returns None when the type is absent.
    let _maybe: Option<&Settings> = env.get::<Settings>();

    // `get_or_insert_with` inserts the default on first access.
    let settings = env.get_or_insert_with(Settings::default);
    let _verbose = settings.verbose;

    // `remove` hides values inherited from parent overlays as well.
    env.remove::<Settings>();
    assert!(env.get::<Settings>().is_none());
}
```

`get_nth(index)` counts visible overlaid values of one type from the nearest overlay outwards, and `get_nth(0)` always matches `get`. Action handlers rely on this to bind repeated `State<T>` parameters positionally:

```rust
use waterui::prelude::*;

fn layered() {
    let env = Environment::new()
        .extending(1_i32)
        .extending(2_i32)
        .extending(3_i32);

    assert_eq!(env.get_nth::<i32>(0), Some(&3));
    assert_eq!(env.get_nth::<i32>(1), Some(&2));
    assert_eq!(env.get_nth::<i32>(2), Some(&1));
}
```

`env.layered_on(&parent)` replays one environment's overlays on top of another while preserving repeated same-typed entries. Backends use it during environment assembly; application code rarely calls it directly.

### Several values of one type with `Store`

`Store<K, V>` pairs a value with a zero-sized marker type `K`, letting one `V` occupy several distinct slots. `store` consumes and returns the environment; `query` reads a slot back:

```rust
use waterui::prelude::*;

struct Primary;
struct Secondary;

fn roles() {
    let env = Environment::new()
        .store::<Primary, _>(Color::blue())
        .store::<Secondary, _>(Color::srgb(255, 152, 0));

    let primary: Option<&Color> = env.query::<Primary, Color>();
    let secondary: Option<&Color> = env.query::<Secondary, Color>();
    assert!(primary.is_some() && secondary.is_some());
}
```

## Reaching the environment from a view

### Extractors and `#[state]`

Types implement `Extractor` (`waterui::extract::Extractor`) to be pulled from an `Environment` by both `use_env` and action handlers:

| Extractor | Behavior |
|-----------|----------|
| `#[state]` owned type `T` | Implements `Extractor` on your own `Clone` type over the `State<T>` channel, so you write `client: ApiClient` bare in signatures. |
| `State<T>` | Clones a foreign `Clone` type (`Binding<T>`, `u32`, `Rc<...>`) installed via `.state(&value)`, `App::state(&value)`, or `State(value)`. |
| `Environment` | Clones the entire environment. |
| `Option<E: Extractor>` | Turns a missing extraction into `None`. |
| `(A, B, ...)` | Combines up to eight extractors in one tuple. |
| Built-in context extractors | Types such as `SystemColorScheme`, `Dismiss`, `SnackbarManager`, `AccessibilityAnnouncer`, `Navigator<Route>`, and `DynamicHandler<V>`. |

Mark an owned `Clone` struct with `#[state]` (in `waterui::prelude::*`):

```rust
use waterui::prelude::*;

#[state]
#[derive(Clone)]
struct ApiClient {
    base_url: Str,
}
```

Both `#[state]` types and `State<T>` wrappers read from the `State<T>` channel populated by `.state(&value)` or `App::state(&value)`. A plain `env.insert(client)` without `State(...)` does not satisfy a `#[state]` or `State<T>` extractor, which keeps raw environment slots from colliding with injected state.

### `use_env`

`use_env` (`waterui::env::use_env`) builds a view from extracted values. Its closure runs once when the renderer evaluates the view's `body()`, not again on subsequent state updates (so pass reactive signals through the returned view rather than snapshotting them inside `use_env`):

```rust
use waterui::env::use_env;
use waterui::prelude::*;

#[state]
#[derive(Clone)]
struct ApiClient {
    base_url: Str,
}

fn endpoint() -> impl View {
    use_env(|client: ApiClient| text(client.base_url))
}
```

Extraction is fail-fast. When a required value is absent, the closure does not run: a debug build panics naming the missing type, and a release build logs the contract violation through `tracing` and renders nothing. Wrap the extractor in `Option<E>` when absence is valid, and use a tuple to extract several values at once:

```rust
use waterui::env::use_env;
use waterui::prelude::*;

#[state]
#[derive(Clone)]
struct ApiClient {
    base_url: Str,
}

fn endpoint_or_placeholder() -> impl View {
    use_env(|client: Option<ApiClient>| match client {
        Some(client) => text(client.base_url),
        None => text("Not configured"),
    })
}

fn endpoint_with_retries() -> impl View {
    use_env(|(client, State(retries)): (ApiClient, State<u32>)| {
        text(format!("{} (retries: {retries})", client.base_url))
    })
}
```

### From an action handler

Handlers accept the same extractors as parameters, so a button reaches injected state without capturing clones in a closure:

```rust
use waterui::prelude::*;

#[state]
#[derive(Clone)]
struct ApiClient {
    base_url: Str,
}

fn send_button() -> impl View {
    button("Send").action(|client: ApiClient| {
        waterui::log::info!("sending to {}", client.base_url);
    })
}
```

A handler resolves its parameters against the environment of the view that owns it, so the value must be installed on that view (via `.state(&value)`), an ancestor, or `App::state(&value)`. See [Controls](../03-ui/03-controls.md) for positional binding of repeated state types.

### Scoping values to a subtree

Use `.state(&value)` to scope an extractable `#[state]` or `State<T>` value to one subtree, and `.with(value)` (or the free function `waterui::env::with`) to scope a direct environment entry such as `LayoutDirection` or a custom environment marker. Each shadows any inherited entry of the same type for that subtree only:

```rust
use waterui::env::{use_env, with};
use waterui::prelude::*;

#[state]
#[derive(Clone)]
struct ApiClient {
    base_url: Str,
}

fn endpoint() -> impl View {
    use_env(|client: ApiClient| text(client.base_url))
}

fn staging_panel() -> impl View {
    let staging = ApiClient {
        base_url: Str::from("https://staging.crates.io/api/v1"),
    };
    endpoint().state(&staging)
}

fn rtl_panel(production: ApiClient) -> impl View {
    with(endpoint().state(&production), LayoutDirection::RightToLeft)
}
```

`ViewExt::install` scopes a [plugin](#plugins) to a subtree in the same way.

## Theme tokens, `SystemColorScheme`, and host assembly

Platform-adaptive colors and fonts live in the environment as reactive signals. Color slots (`Background`, `Surface`, `Foreground`, `MutedForeground`, `Accent`, `Error`, and the rest in `waterui::theme::color`) and font slots (`waterui::text::font`) resolve automatically when passed to modifiers:

```rust
use waterui::prelude::*;
use waterui::theme::color::{Background, Foreground};

fn themed() -> impl View {
    text!("Hello, World!")
        .foreground(Foreground)
        .background(Background)
}
```

Hosts assemble the environment in causal top-down order before calling `app(env)`. Every runtime (Apple, Hydrolysis on desktop/mobile/web, and the offscreen test harness) builds the base environment in layers:

1. Host platform signals and services (`SystemColorScheme`, `ReduceMotion`, window registries, resource context).
2. Framework baseline derivations (`ColorScheme` initially tracking `SystemColorScheme`, all 18 color slot derivations, `Scrim`, `FontSettings::default_scale()`, and default control styles).
3. The active style's tokens (on Hydrolysis, the chosen style package such as Material 3 or Glass; on Apple, live AppKit/UIKit system appearance colors).

When `app(env)` runs, `current_color_scheme(&env)`, `system_color_scheme(&env)`, `SystemColorScheme`, and every color and font slot already resolve. You never need to install a theme just to make `Foreground` work, and any override you install in `app(env)` wins over the host defaults.

A missing-token failure only occurs if you construct a bare `Environment::new()` by hand and resolve a token without a runtime: debug builds panic naming the missing slot, and release builds log the contract violation and fall back to opaque black (or `ColorScheme::Light`).

### Active scheme vs. `SystemColorScheme`

`waterui::theme::current_color_scheme(&env)` returns the active `Computed<ColorScheme>` for the current subtree, while `waterui::theme::system_color_scheme(&env)` returns the host OS's live appearance signal. `Theme::color_scheme(...)` and static styles update `current_color_scheme`, never `SystemColorScheme`.

`SystemColorScheme` is in `waterui::prelude::*` and implements both `Extractor` and `Signal<Output = ColorScheme>`, so views and handlers can observe the OS setting even inside a subtree pinned to dark mode:

```rust
use waterui::env::use_env;
use waterui::prelude::*;

fn os_appearance_label() -> impl View {
    use_env(|system: SystemColorScheme| {
        let label = system.map(|scheme| match scheme {
            ColorScheme::Dark => Str::from("OS: Dark"),
            ColorScheme::Light => Str::from("OS: Light"),
        });
        text(label)
    })
}
```

### Overriding tokens

`Theme` is a `Plugin` that installs only the slots you specify. `ColorSettings` holds optional `WorkingColor` signals per slot (`impl IntoSignal<WorkingColor>`), and `FontSettings` holds optional `ResolvedFont` signals per font slot:

```rust
use waterui::color::Srgb;
use waterui::prelude::*;

fn root() -> impl View {
    "Hello, WaterUI!"
}

fn brand_theme() -> Theme {
    Theme::new().colors(
        ColorSettings::new()
            .accent(Srgb::from_hex("#0066CC"))
            .accent_foreground(Srgb::from_hex("#FFFFFF")),
    )
}

pub fn app(mut env: Environment) -> App<impl Windows> {
    env.install(brand_theme());
    App::new(env).window(Window::new("Branded", root))
}
```

`Theme::color_scheme(...)` accepts either a static `ColorScheme` or a reactive signal (such as a dark-mode toggle). Installing a color scheme on `env` or on a subtree re-derives every scheme-dependent color slot for that subtree in place; explicit colors set via `ColorSettings` stay fixed across schemes:

```rust
use waterui::prelude::*;

fn pinned_dark() -> Theme {
    Theme::new().color_scheme(ColorScheme::Dark)
}
```

To restyle a single section, install a `Theme` on that subtree. Unspecified slots keep their inherited values:

```rust
use waterui::color::Srgb;
use waterui::prelude::*;
use waterui::theme::color::Error;

fn danger_zone() -> impl View {
    vstack((
        text("Danger zone").foreground(Error),
        text("Deleting your account cannot be undone."),
    ))
    .install(Theme::new().colors(ColorSettings::new().error(Srgb::from_hex("#B00020"))))
}
```

`Theme`, `ColorSettings`, `FontSettings`, `ColorScheme`, `SystemColorScheme`, and `Tint` are all in `waterui::prelude::*`. See [Styling](../03-ui/11-styling.md) for the full token catalog and Material 3 themes.

## Keeping guards alive with `retain`

RAII resources (signal watcher guards, subscriptions, channel handles) drop when the function that created them returns unless you tie them to a view with `.retain(...)`:

```rust
use waterui::prelude::*;

fn watching(data: Binding<i32>) -> impl View {
    let guard = data.watch(|value| {
        waterui::log::debug!("data changed: {}", value.into_value());
    });

    text!("Watching {data}").retain(guard)
}
```

`retain` wraps the view in `Metadata<Retain, Self>`. Chain `.retain(a).retain(b)` or pass a tuple to keep multiple values alive for the view's lifetime. If a side effect never fires, check whether its guard was dropped at the end of `body()`.

## Hooks: intercepting native payloads

Environment values carry data, theme tokens, and state. Replacing how a native view payload renders for a subtree uses a separate mechanism: hooks (`waterui::view::hook::Hook`), attached with `.hooks(...)` on a view rather than inserted into `Environment`.

For everyday control restyling, use the dedicated style modifiers built on hooks (`.button_style(...)`, `.toggle_style(...)`, and `.picker_style(...)`):

```rust
use waterui::prelude::*;

fn action_bar() -> impl View {
    hstack((
        button("Save").action(|| {}),
        button("Cancel").action(|| {}),
    ))
    .button_style(ButtonStyle::BorderedProminent)
}
```

When you need to intercept a native or `HookableView` payload directly (for example, rendering custom Markdown code fences), implement `Hook` for that payload's `Target` type and attach it with `.hooks(...)`:

```rust
use waterui::prelude::*;
use waterui::view::hook::Hook;
use waterui::widget::RichText;
use waterui::widget::code::CodeConfig;

#[derive(Clone)]
struct DiagramFences;

impl Hook for DiagramFences {
    type Target = CodeConfig;

    fn apply(&self, config: CodeConfig, _env: &Environment) -> Result<impl View, CodeConfig> {
        match config.info().map(core::ops::Deref::deref) {
            Some("diagram") => Ok(text("Diagram preview").padding().border(Color::blue(), 1.0)),
            _ => Err(config),
        }
    }
}

fn docs_page(markdown: &str) -> impl View + use<> {
    RichText::from_markdown(markdown).hooks(DiagramFences)
}
```

`.hooks(...)` accepts either a single `Hook` or a tuple of up to eight hooks with distinct target types. Inner `.hooks(...)` scopes are offered each payload before outer scopes; returning `Err(target)` passes the payload to the next scope or the backend. Because a hook's returned view is dispatched on the backend outside that hook's scope, a hook cannot recurse infinitely into itself. See [the View chapter](01-view.md#hooks-and-hookableview) for `HookableView`.

## Plugins

A `Plugin` (`waterui::Plugin`) bundles related environment setup (services, state, theme overrides, nested plugins) behind a single `.install(...)` call:

```rust,ignore
pub trait Plugin: Sized + 'static {
    fn install(self, env: &mut Environment) {
        env.insert(self);
    }

    fn uninstall(self, env: &mut Environment) {
        env.remove::<Self>();
    }
}
```

The default `install` stores the plugin value itself in `env`. Override `install` to configure several entries together, then install the plugin app-wide via `Environment::install` in `app(mut env)` or scope it to one subtree with `ViewExt::install`:

```rust
use waterui::Plugin;
use waterui::color::Srgb;
use waterui::prelude::*;

#[state]
#[derive(Clone)]
struct ApiClient {
    base_url: Str,
}

struct BrandPlugin {
    client: ApiClient,
    accent: Srgb,
}

impl Plugin for BrandPlugin {
    fn install(self, env: &mut Environment) {
        env.insert(State(self.client));
        env.install(Theme::new().colors(ColorSettings::new().accent(self.accent)));
    }
}

fn screen() -> impl View {
    let staging = BrandPlugin {
        client: ApiClient {
            base_url: Str::from("https://staging.crates.io/api/v1"),
        },
        accent: Srgb::from_hex("#0066CC"),
    };

    vstack((
        button("Deploy").action(|client: ApiClient| {
            waterui::log::info!("deploying via {}", client.base_url);
        }),
        text("Staging environment"),
    ))
    .install(staging)
}

pub fn app(env: Environment) -> App<impl Windows> {
    // For app-wide installation, declare `mut env` and call
    // `env.install(plugin)` before `App::new(env)`.
    App::new(env).window(Window::new("Deploy", screen))
}
```

See [the Plugins chapter](../06-advanced/07-plugins.md) for patterns on composing plugins across crates.

## Metadata

Some instructions attach directly to a single view node rather than flowing through `Environment`. `Metadata<T, C>` wraps a view `C` with a typed key `T: MetadataKey` while preserving `C`'s concrete type for static dispatch.

Every metadata key in WaterUI is strict: each backend explicitly realizes or handles every key it can receive, so an unhandled key is a contract violation rather than silently dropped behavior. You rarely construct `Metadata` directly; `ViewExt` modifiers build it for you (`.with(...)` and `.install(...)` wrap in `Metadata<Environment, V>`, `.retain(...)` wraps in `Metadata<Retain, V>`, and `.shadow(...)`, `.on_appear(...)`, and `.a11y_label(...)` each attach their own `MetadataKey`). Custom metadata keys for backends and component libraries live under `waterui::metadata` and are covered in [Library authoring](../08-internals/05-library-authoring.md).

Next: [Modifiers and ViewExt](04-modifiers.md), the chainable methods that size, style, and attach behavior to any view.
