# Plugins

> **In this chapter, you will:**
> - Package a cross-cutting concern as a `Plugin` and install it into an `Environment`
> - Scope a plugin to the whole application or to a single view subtree
> - Expose installed values to views through `#[state]` and custom `Extractor` implementations
> - Disambiguate multiple values of the same type with keyed storage (`Environment::store` and `query`)
> - Understand how native view plugins (`AppleView` and `AndroidView`) and `waterkit` crates extend WaterUI with platform capabilities

Theming, analytics, localization catalogs, and ambient control settings all cut across a view tree. Scattering `env.insert(...)` calls through view code hides what an application depends on. A plugin packages one concern as a typed value that knows how to install itself into an [`Environment`](../02-core/03-environment.md).

## The `Plugin` trait

`Plugin` is re-exported at the facade root as `waterui::Plugin` (it is not in the prelude):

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

Both methods have defaults: `install` inserts the plugin keyed by its own concrete type, and `uninstall` removes that entry. Override `install` when a plugin needs to insert a different service type, populate multiple slots, or derive signals from what is already in the environment. Even an empty `impl Plugin for T {}` is useful as a feature marker:

```rust
use waterui::Plugin;
use waterui::prelude::*;

struct DebugOverlay;
impl Plugin for DebugOverlay {}

fn marker_roundtrip() {
    let mut env = Environment::new();
    env.install(DebugOverlay);
    assert!(env.get::<DebugOverlay>().is_some());
}
```

## Installing plugins

### For the whole application

`Environment::install(&mut self, plugin: impl Plugin) -> &mut Self` calls `plugin.install(self)` and returns the environment so installations chain. Install app-wide plugins on the `Environment` your `app` function receives before passing it to `App::new(env).window(...)` (see [Project structure](../01-getting-started/04-project-structure.md)):

```rust
use waterui::color::Srgb;
use waterui::prelude::*;
use waterui::theme::{ColorScheme, ColorSettings, Theme};

fn home() -> impl View {
    text("Hello")
}

pub fn app(mut env: Environment) -> App<impl Windows> {
    env.install(
        Theme::new()
            .color_scheme(ColorScheme::Dark)
            .colors(ColorSettings::new().accent(Srgb::from_hex("#0066CC"))),
    );
    App::new(env).window(Window::new("Home", home))
}
```

`Theme` is the framework's built-in theme plugin. It installs only the parts you specify (color scheme, `ColorSettings`, `FontSettings`) and leaves every other slot untouched. Each color setter takes `impl IntoSignal<WorkingColor>`, accepting either a static color or a reactive signal that restyles the app when it changes.

### For one subtree

`ViewExt::install(self, plugin: impl Plugin) -> impl View` clones the environment, runs `plugin.install` on the clone, and attaches it to the wrapped view. Sibling and ancestor views keep the original environment:

```rust
use waterui::color::Srgb;
use waterui::prelude::*;
use waterui::theme::{ColorScheme, ColorSettings, Theme};

fn dark_section() -> impl View {
    vstack((
        text("This section uses the dark color scheme"),
        text("So does everything inside it"),
    ))
    .install(
        Theme::new()
            .color_scheme(ColorScheme::Dark)
            .colors(ColorSettings::new().background(Srgb::from_hex("#1E1E1E"))),
    )
}
```

Several built-in modifiers work through the same mechanism: `.foreground(color)` installs a `ForegroundOverride` plugin into the subtree, and ambient settings such as `ControlSize`, `DefaultFont`, `ToggleStyle`, `PickerStyle`, `TextFieldStyle`, `ListStyle`, `TextSelectable`, `IconSize`, and `TranslationCatalog` all implement `Plugin`. See [Styling](../03-ui/11-styling.md) for the theme tokens views consume.

## Building a plugin

### A configuration plugin with `#[state]`

When a plugin's job is to expose a single `Clone` configuration or model to views and action handlers, annotate the type with `#[state]` (in the prelude). The macro implements `Extractor` by reading `State<Self>` from the environment, so a plugin installs `State(self)` and views extract `Branding` directly as a parameter to `use_env` or event handlers:

```rust
use waterui::Plugin;
use waterui::env::use_env;
use waterui::prelude::*;

#[state]
#[derive(Clone)]
pub struct Branding {
    pub app_name: Str,
    pub support_url: Str,
}

impl Plugin for Branding {
    fn install(self, env: &mut Environment) {
        env.insert(State(self));
    }

    fn uninstall(self, env: &mut Environment) {
        env.remove::<State<Self>>();
    }
}

fn footer() -> impl View {
    use_env(|branding: Branding| {
        vstack((
            text(branding.app_name),
            text(branding.support_url),
        ))
    })
}

fn install_branding(env: &mut Environment) {
    env.install(Branding {
        app_name: "WaterUI 水UI ウォーターUI 워터UI".into(),
        support_url: "https://github.com/water-rs/waterui/issues".into(),
    });
}
```

`#[state]` uses the same `State<T>` channel as `.state(&value)` and `App::state(&value)`, so tests and callers can also supply `Branding` directly with `.state(&branding)` without invoking the plugin.

If the value was never installed, `use_env` records a contract violation: debug
builds panic, and release builds log the error and render nothing. Install
required plugins before the first frame, or extract `Option<Branding>` when the
value is optional.

For colors, use the built-in theme tokens in `waterui::theme::color` (`Accent`, `Foreground`, `Surface`, and peers) installed through `Theme` rather than a custom config struct; theme tokens resolve reactively and track system appearance changes.

### A service plugin with a custom `Extractor`

When the installer type differs from the service that views depend on, or when you want to store the service directly in `Environment` without `State<T>`, override `install` and implement `waterui::extract::Extractor` on the service:

```rust
use waterui::extract::Extractor;
use waterui::env::use_env;
use waterui::prelude::*;
use waterui::{Error, Plugin};

#[derive(Clone)]
pub struct AnalyticsService {
    endpoint: String,
}

impl Extractor for AnalyticsService {
    fn extract(env: &Environment) -> Result<Self, Error> {
        env.get::<Self>()
            .cloned()
            .ok_or_else(|| Error::msg("AnalyticsService is not installed in the environment"))
    }
}

impl AnalyticsService {
    pub fn track(&self, event: &str) {
        waterui::log::info!(endpoint = %self.endpoint, event, "analytics");
    }
}

pub struct AnalyticsPlugin {
    endpoint: String,
}

impl AnalyticsPlugin {
    pub fn new(endpoint: impl Into<String>) -> Self {
        Self {
            endpoint: endpoint.into(),
        }
    }
}

impl Plugin for AnalyticsPlugin {
    fn install(self, env: &mut Environment) {
        env.insert(AnalyticsService {
            endpoint: self.endpoint,
        });
    }

    fn uninstall(self, env: &mut Environment) {
        env.remove::<AnalyticsService>();
    }
}

fn tracked_button() -> impl View {
    use_env(|analytics: AnalyticsService| {
        button("Purchase").action(move || analytics.track("purchase_clicked"))
    })
}
```

Separating `AnalyticsPlugin` from `AnalyticsService` decouples views from how the service was constructed and lets tests insert a fake `AnalyticsService` straight into the environment. Emit diagnostics through `waterui::log` (the facade's re-export of `tracing`) rather than printing to stdout.

## Lifecycle

Installation runs once: immediately at `env.install(...)` for an app-wide plugin, or when the wrapped view is built for a subtree `.install(...)`. Every view reading that environment sees the installed values. `uninstall(self, env)` reverses installation; whenever you override `install` to insert different or multiple types, override `uninstall` to remove those same entries:

```rust
use waterui::Plugin;
use waterui::prelude::*;

struct FeatureFlags {
    new_checkout: bool,
}

impl Plugin for FeatureFlags {}

fn toggle_flags() {
    let mut env = Environment::new();
    env.install(FeatureFlags { new_checkout: true });
    assert!(env.get::<FeatureFlags>().is_some());

    FeatureFlags { new_checkout: true }.uninstall(&mut env);
    assert!(env.get::<FeatureFlags>().is_none());
}
```

Because `Environment` is a type-indexed map, installing the same type a second time replaces the earlier entry. That is how defaults get overridden; subtree installs override only for that subtree because they mutate a cloned environment.

## Keyed storage

When you need several values of the same Rust type with distinct roles, key them with zero-sized marker types. `Environment::store::<K, V>(self, value) -> Self` consumes and returns the environment; `query::<K, V>(&self) -> Option<&V>` reads the value back:

```rust
use waterui::prelude::*;

struct ApiBaseUrl;
struct CdnBaseUrl;

fn urls() {
    let env = Environment::new()
        .store::<ApiBaseUrl, _>("https://crates.io/api/v1".to_string())
        .store::<CdnBaseUrl, _>("https://static.crates.io".to_string());

    assert_eq!(
        env.query::<ApiBaseUrl, String>().map(String::as_str),
        Some("https://crates.io/api/v1"),
    );
    assert!(env.query::<CdnBaseUrl, String>().is_some());
}
```

`ApiBaseUrl` and `CdnBaseUrl` are never instantiated; they exist strictly as type keys. Font slots in the theme system use this exact storage (`Store<Token, Computed<ResolvedFont>>`).

## Plugins vs. view hooks

Plugins configure `Environment`: theme slots, services, catalogs, and options such as `waterui-map-gpu`'s `MapGpu` plugin. Intercepting and replacing a component's rendering, such as turning a Markdown `mermaid` fence into a diagram, is handled separately by subtree-scoped `Hook`s attached with `ViewExt::hooks(...)`. The [Resolvers and hooks](08-resolvers.md) chapter covers `Hook`, `HookableView`, and `HookableParent` in detail.

## Native view plugins and the ecosystem

Some platform capabilities cannot be drawn portably: a system payment button, an OS camera preview, or a third-party native SDK banner must mount an actual platform control. WaterUI exposes backend-provided view contracts for third-party crates so they stay outside the core component list while still dispatching statically without unnecessary boxing:

- On Apple platforms (`waterui-apple`), a plugin implements `AppleContent` against `objc2` (`NSView` on macOS, `UIView` on iOS) and places it in a view tree with `AppleView<T>`. `AppleMount` supplies the `Environment`, `MainThreadMarker`, reactive `bind`/`watch` helpers whose guards drop with the view, and an `AppleInvalidator` for notifying layout or display changes.
- On Android (`hydrolysis`), a plugin implements `AndroidContent` against `jni` (`android.view.View`) and wraps it in `AndroidView<T>`, which receives host `Activity` transitions through `AndroidLifecycle` (`Start`, `Resume`, `Pause`, `Stop`, `Destroy`).

Both reach their backend through `NativeBackend::provided` (static dispatch) and `provided_dyn` (erased dispatch), answer `ProvidedSemantics` on headless test runtimes without allocating a native view, and report a contract violation if they ever reach an incompatible backend.

### Official plugin example: `waterui-payment-button`

The official [`water-rs/payment-button`](https://github.com/water-rs/payment-button) crate is a complete native view plugin built on these contracts. It exposes a single cross-platform `PaymentButton` view (`PaymentButtonType`, `PaymentButtonStyle`, `.corner_radius(...)`, `.on_press(...)`) backed by `PKPaymentButton` via `AppleView` on macOS and iOS and Google Pay's `PayButton` via `AndroidView` on Android. On unsupported platforms (Linux, Windows, Web), `PaymentButton` is intentionally omitted so an application that uses it fails to compile rather than shipping a non-compliant fake button.

Native plugins also declare their platform packaging requirements in `Cargo.toml` so `water build` and `water package` wire entitlements, Kotlin helpers, Maven coordinates, manifest entries, and R8 keep rules automatically. From `waterui-payment-button`'s manifest:

```toml
# Request Apple Pay merchant IDs from [app_values] in the app's Water.toml
[[package.metadata.waterui.app-value]]
key = "apple_pay_merchant_ids"

[package.metadata.waterui.android]
kotlin-sources = ["android/PayButtonHelper.kt"]
maven = ["com.google.android.gms:play-services-wallet:20.0.0"]

[[package.metadata.waterui.android.meta-data]]
name = "com.google.android.gms.wallet.api.enabled"
value = true

[[package.metadata.waterui.android.keep]]
class = "dev.waterui.payment.PayButtonHelper"
members = [
    "public static android.view.View createContainer(android.content.Context, int, int, float, java.lang.String, long)",
    "public static void updateContainer(android.view.View, int, int, float, java.lang.String, long)",
    "public static void detachContainer(android.view.View)",
    "public static native void nativeOnClick(long)",
]
```

### Companion crates: `waterkit` and split components

Non-UI platform capabilities live in the [`waterkit`](https://github.com/water-rs/waterkit) 0.4 workspace rather than inside `waterui`. You can pull individual focused crates (such as `waterkit-location`, `waterkit-biometric`, `waterkit-permission`, `waterkit-secret`, `waterkit-notification`, `waterkit-store`, `waterkit-wallet`, `waterkit-bluetooth`, `waterkit-nfc`, or `waterkit-speech`) or depend on the `waterkit` umbrella crate with only the features you need:

```toml
[dependencies]
waterkit = { version = "0.4", default-features = false, features = ["location", "biometric", "permission"] }
```

The `waterui` facade already re-exports a few `waterkit` crates when their features are enabled (such as `waterkit-haptic` under `waterui::haptic` with the `haptics` feature and `waterkit-hotkey` under `waterui::hotkey` with the `hotkey` feature). Other independent component crates plug into an app through either a `Plugin` or a `Hook`:

- `waterui-map-gpu` provides the `MapGpu` plugin (`env.install(MapGpu::new(...))` or `.install(MapGpu::new(...))`) to configure GPU vector map rendering on self-drawn backends without touching Apple's native MapKit bridge (see [Maps](../04-rich/02-maps.md)).
- `waterui-mermaid` provides the `MermaidFences` hook. Attached to a Markdown view with `.hooks(MermaidFences)`, it renders `mermaid` and `mmd` fenced code blocks as vector diagrams and declines every other fence so ordinary code blocks keep their default rendering.

## Guidelines

Keep each plugin focused on one concern so installing several plugins never creates hidden coupling. When setup requires build-time options, split the installer struct from the runtime service struct so views depend only on the service, and make installed values extractable with `#[state]` or `impl Extractor` instead of making callers reach for `env.get::<T>()`.

Avoid I/O inside `install`; configure the environment and let methods on the installed service run work on demand. Document every type your plugin inserts into the environment, because that set is the plugin's public contract.

---

Next: [Resolvers and hooks](08-resolvers.md), the machinery that turns a token like `theme::color::Accent` into a reactive signal and lets a hook intercept a component before it renders.
