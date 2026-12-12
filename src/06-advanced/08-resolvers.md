# Resolvers and hooks

> **In this chapter, you will:**
> - Follow how a design token like `theme::color::Accent` resolves to a reactive signal
> - Implement `Resolvable` for custom color and font tokens, and install signals or scheme derivations
> - Erase and transform resolvables with `AnyResolvable<T>` and `Map`
> - Intercept native and hookable views on a subtree with `Hook`, `HookList`, `ViewExt::hooks`, and `HookableParent`
> - Know when a signal still needs `Dynamic`, and when it does not

When you write `.foreground(theme::color::Accent)`, nothing in that expression holds RGB numbers. `Accent` is a zero-sized token that looks up its color in the `Environment` and returns a reactive signal. When the system switches to dark mode, that signal emits and the affected views repaint in place. Nothing is rebuilt and nothing is diffed.

![WaterUI custom color token preview with accent success highlight and foreground swatches](../assets/visuals/06-advanced/theme-color-resolver-sample.png)

*A Hydrolysis preview of custom color tokens resolved through the environment. [Example source](https://github.com/water-rs/book/tree/main/examples/book-visuals).*

`Resolvable`, `AnyResolvable`, `resolve`, and `view::hook` are all re-exported through the `waterui` facade, so every example in this chapter uses `waterui` alone.

## The `Resolvable` trait

```rust,ignore
pub trait Resolvable: Debug + Clone {
    type Resolved;

    fn resolve(&self, env: &Environment) -> impl Signal<Output = Self::Resolved>;
}
```

Returning a signal instead of a plain value is what makes tokens reactive. A backend injects a `Computed<WorkingColor>` that tracks system appearance, every view resolving the token subscribes to that signal, and a theme change fires directly into the affected leaves without rebuilding the tree.

```text
Backend                   Environment                 View
   |                           |                        |
   | 1. Computed signal        |                        |
   |-------------------------->|                        |
   | 2. Theme::install         |                        |
   |-------------------------->|                        |
   |                           | 3. Accent.resolve(env) |
   |                           |<-----------------------|
   |                           | 4. signal              |
   |                           |----------------------->|
   | 5. dark mode toggled      |                        |
   |-------------------------->| 6. signal fires        |
   |                           |----------------------->|
```

## What a color resolves to

Every color token resolves to `WorkingColor` (in `waterui::color`), the shared working-space representation used across all backends and the graphics engine: linear Display P3 components plus alpha. It provides `WorkingColor::BLACK`, `WHITE`, and `TRANSPARENT`, `WorkingColor::new([r, g, b, a])`, and `with_alpha`. You rarely assemble channels by hand because `Srgb`, `P3`, and `Oklch` convert into `WorkingColor`, and `waterui::color::working` provides perceptual helpers (`to_oklch`, `from_oklch`, `to_srgb`, `lerp`, `with_headroom`).

`Color`, the type accepted by view modifiers, wraps `AnyResolvable<WorkingColor>`. Any type implementing `Resolvable<Resolved = WorkingColor>` converts into `Color` via `Color::new(...)`, and the built-in tokens also implement `Signal` (and have constructors like `Color::accent()` and `Color::background()`), so a token, a `Color`, an `Srgb`, or a reactive `Computed<Color>` all work directly in `.foreground(...)`.

## The built-in color tokens

`waterui::theme::color` defines the built-in semantic tokens. Because `theme` is in the prelude, you can write `theme::color::Accent` (or `Color::accent()`) anywhere you have `use waterui::prelude::*;`. Each token is a zero-sized unit struct implementing `Resolvable<Resolved = WorkingColor>`, `ColorSlot`, `Signal`, and `View`:

- Surfaces: `Background`, `Surface`, `SurfaceVariant`, `Border`
- Text: `Foreground`, `MutedForeground`, `TertiaryForeground`, `DisabledForeground`
- Accent: `Accent`, `AccentContainer`, `AccentForeground`, `Tertiary`, `TertiaryContainer`
- Selection: `SelectionContainer`, `SelectionForeground`, `UnemphasizedSelection`
- Error and overlay: `Error`, `ErrorForeground`, `Scrim`

`Theme` is a `Plugin`. Each setter on `ColorSettings` takes `impl IntoSignal<WorkingColor>`, accepting both static colors and reactive signals, and installs each slot through `theme::install_color_signal::<Token>`.

When a slot should change automatically whenever a subtree overrides `ColorScheme`, install it with `theme::install_color_derivation::<Token>` and a `ColorDerivation` (`ColorDerivation::new(|scheme| ...)` or `ColorDerivation::per_scheme(light_signal, dark_signal)`). Unlike `install_color_signal`, which pins the slot's signal regardless of downstream scheme overrides, a derivation is re-evaluated whenever `Theme::new().color_scheme(...)` runs on a descendant subtree. `theme::system_color_scheme(env)` (and the `SystemColorScheme` extractor) always tracks the host OS appearance even inside a subtree whose `current_color_scheme(env)` was overridden.

Resolving an uninstalled token is a contract violation: a debug build panics with

```text
WaterUI color token `waterui_color::token::Accent` is not installed in the environment, so it resolves opaque black
```

and a release build logs the same message through `tracing` and resolves opaque black. `theme::current_color_scheme(env)` follows the same contract and falls back to `ColorScheme::Light`. To check whether a slot is present without triggering a contract violation, call `theme::installed_color_signal::<Token>(env)` or `theme::installed_color_scheme(env)`, which return `Option`.

Because a bare `Environment::new()` holds no theme slots, install a backend or a `Theme` before rendering themed views.

## Implementing your own token

A custom color token is a unit struct paired with `installed_color_signal` and `install_color_signal`, which are generic over any `'static` slot type:

```rust
use waterui::color::{Srgb, WorkingColor};
use waterui::prelude::*;
use waterui::theme::{install_color_signal, installed_color_signal};
use waterui::{Plugin, Resolvable, contract_violation};

#[derive(Debug, Clone, Copy)]
pub struct BrandColor;

impl BrandColor {
    pub fn color() -> Color {
        Color::new(Self)
    }
}

impl Resolvable for BrandColor {
    type Resolved = WorkingColor;

    fn resolve(&self, env: &Environment) -> impl Signal<Output = Self::Resolved> {
        installed_color_signal::<Self>(env).unwrap_or_else(|| {
            contract_violation!("BrandColor is not installed in the environment");
            Computed::constant(WorkingColor::BLACK)
        })
    }
}

pub struct BrandPlugin;

impl Plugin for BrandPlugin {
    fn install(self, env: &mut Environment) {
        let signal = Computed::constant(Srgb::new_u8(0, 122, 255).resolve());
        install_color_signal::<BrandColor>(env, signal);
    }
}

fn brand_title() -> impl View {
    text("Water")
        .foreground(BrandColor::color())
        .install(BrandPlugin)
}
```

The fallback matches the built-in contract: panic in debug builds, log and return black in release builds. `Srgb::resolve()` (with no arguments) is the inherent conversion into `WorkingColor`, distinct from `Resolvable::resolve(&self, env)`. Modifiers like `.foreground(...)` take `impl IntoSignal<Color>`, so wrapping the custom token with `Color::new(BrandColor)` (or `BrandColor::color()`) passes it straight into view code.

To make `BrandColor` follow dark mode automatically, derive its signal from `current_color_scheme(env)` inside `BrandPlugin::install`:

```rust
use waterui::color::{Srgb, WorkingColor};
use waterui::prelude::*;
use waterui::theme::{ColorScheme, current_color_scheme};

fn brand_for_scheme(env: &Environment) -> Computed<WorkingColor> {
    current_color_scheme(env)
        .map(|scheme| match scheme {
            ColorScheme::Light => Srgb::new_u8(0, 90, 200).resolve(),
            ColorScheme::Dark => Srgb::new_u8(100, 170, 255).resolve(),
        })
        .computed()
}
```

Pass `brand_for_scheme(env)` to `install_color_signal::<BrandColor>` in `BrandPlugin::install` instead of the constant signal.

## Fonts: slots and `ResolvedFont`

Font tokens follow the same pattern, resolving to `ResolvedFont` (size, weight, optional family and design, line height, and letter spacing). The theme's type scale has six slots in `waterui::text::font`: `Body`, `Title`, `Headline`, `Subheadline`, `Caption`, and `Footnote`. Each implements `FontSlot` (carrying a `FontSlot::DEFAULT` constant) and `Resolvable<Resolved = ResolvedFont>`.

Override slots through `FontSettings` on `Theme`. `FontSettings::default_scale()` populates all six slots with their defaults, while `FontSettings::new()` installs only the slots you set:

```rust
use waterui::prelude::*;
use waterui::text::font::{FontWeight, ResolvedFont};

fn app_theme() -> Theme {
    Theme::new().fonts(
        FontSettings::new()
            .body(ResolvedFont::new(17.0, FontWeight::Normal))
            .title(ResolvedFont::new(28.0, FontWeight::Bold)),
    )
}
```

Font slots live in keyed environment storage (`Store<Token, Computed<ResolvedFont>>`), written by `theme::install_font_signal::<Token>` and read by `env.query::<Token, Computed<ResolvedFont>>()`. Defining a custom font token follows the same structure as a color token, wrapped in `Font::new(...)`:

```rust
use waterui::prelude::*;
use waterui::text::font::{Font, FontWeight, ResolvedFont};
use waterui::{Resolvable, contract_violation};

#[derive(Debug, Clone, Copy)]
struct CodeFont;

impl Resolvable for CodeFont {
    type Resolved = ResolvedFont;

    fn resolve(&self, env: &Environment) -> impl Signal<Output = Self::Resolved> {
        env.query::<Self, Computed<ResolvedFont>>()
            .cloned()
            .unwrap_or_else(|| {
                contract_violation!("CodeFont is not installed in the environment");
                Computed::constant(ResolvedFont::new(14.0, FontWeight::Normal))
            })
    }
}

fn snippet() -> impl View {
    text("let x = 1;").font(Font::new(CodeFont))
}
```

Install the signal from a plugin with `theme::install_font_signal::<CodeFont>(env, signal)`. Unlike custom tokens, the six built-in font slots `expect` their slot to be present and panic in every build if no type scale was installed. Backends install the full scale automatically, and tests can install `FontSettings::default_scale()`.

## `AnyResolvable<T>`

Different sources can resolve to the same output type: an sRGB literal, a theme token, or a mapped token all produce `WorkingColor`. `AnyResolvable<T>` erases the concrete source type:

```rust
use waterui::AnyResolvable;
use waterui::color::{Srgb, WorkingColor};
use waterui::prelude::*;

fn sources() -> (AnyResolvable<WorkingColor>, AnyResolvable<WorkingColor>) {
    let from_srgb = AnyResolvable::new(Srgb::new_u8(255, 0, 0));
    let from_token = AnyResolvable::new(theme::color::Accent);
    (from_srgb, from_token)
}
```

`AnyResolvable<T>` implements `Resolvable<Resolved = T>`, and its inherent `resolve(&self, env)` method returns a concrete `Computed<T>` that you can store, clone, and pass around. Both `Color` and `Font` are built on top of `AnyResolvable`.

## The `Map` combinator

`waterui::resolve::Map<R, F>` derives a new resolvable value from an existing one while keeping reactivity intact:

```rust
use waterui::color::WorkingColor;
use waterui::prelude::*;
use waterui::resolve::Map;

fn translucent_accent() -> Color {
    Color::new(Map::new(theme::color::Accent, |color: WorkingColor| {
        color.with_alpha(0.5)
    }))
}
```

The closure runs on every emission of the underlying signal, so when `Accent` changes, the derived color updates with it. Built-in color methods such as `Color::lighten`, `Color::darken`, `Color::saturate`, and `Color::with_opacity` are implemented this way. Use those helpers for routine color adjustments, and reach for `Map` when you need a custom derivation over `WorkingColor` (paired with `waterui::color::working` helpers when working in Oklch).

## Hooks: intercepting views on a subtree

Resolvers supply reactive values through `Environment`. Hooks intercept native view payloads during dispatch, scoped to a view subtree through `ViewExt::hooks(...)`.

The traits live in `waterui::view::hook`:

```rust,ignore
pub trait Hook: Clone + 'static {
    type Target: NativeView + 'static;

    fn apply(&self, target: Self::Target, env: &Environment) -> Result<impl View, Self::Target>;
}

pub trait HookableView: NativeView + Sized + 'static {
    fn compose(self, env: &Environment) -> impl View;
}
```

A `Hook` names one `NativeView` payload as its `Target`. When `ViewExt::hooks(hook_or_tuple)` wraps a subtree, the backend decorates itself with that `HookList` (either a single `Hook` or a tuple of up to eight hooks) via `Backend::scoped`. Every payload dispatched inside that subtree is offered to the hooks in scope (innermost scope first, and tuple elements left to right).

On statically dispatched trees, matching a payload against each hook's `Target` compares `TypeId`s and constant-folds away at monomorphization time, so untouched view types pay zero overhead. When a hook matches and returns `Ok(view)`, that replacement view is dispatched to the outer backend (outside that hook's scope), so returning a view containing the same payload type never causes infinite recursion. When a hook returns `Err(target)`, the payload continues unchanged to the next hook or to the backend's default realization.

Putting two hooks for the same `Target` inside one tuple is a contract violation because order would be ambiguous; if you need layered interception, nest two `.hooks(...)` scopes or combine the logic in one hook.

### Writing and scoping a hook

`CodeConfig` (the payload behind fenced code blocks in Markdown and `code(...)` views) implements `HookableView`: if a hook claims it, the hook's view renders; if every hook declines, `CodeConfig::compose` draws the default syntax-highlighted code block. Here is a hook that turns `callout` fences into framed notices and leaves every other language untouched:

```rust
use waterui::prelude::*;
use waterui::text::code::CodeConfig;
use waterui::view::hook::Hook;

#[derive(Clone, Copy)]
struct CalloutFenceHook;

impl Hook for CalloutFenceHook {
    type Target = CodeConfig;

    fn apply(&self, config: CodeConfig, _env: &Environment) -> Result<impl View, CodeConfig> {
        if config.info().map(AsRef::<str>::as_ref) == Some("callout") {
            let body = config.content().clone();
            Ok(vstack((
                text("Note").headline(),
                text!("{body}"),
            ))
            .padding()
            .background(theme::color::Surface))
        } else {
            Err(config)
        }
    }
}

fn article(content: impl View) -> impl View {
    content.hooks(CalloutFenceHook)
}
```

This is the exact pattern `waterui-mermaid`'s `MermaidFences` uses to render `mermaid` and `mmd` fences as vector diagrams while declining every other code fence.

### Styled parents and `HookableParent`

Many controls are slotted parents: a `ButtonConfig<S>` or `ToggleConfig<S>` carries child views (its label) in the backend's typed child slot `S`, avoiding `AnyView` boxing. To let subtree style modifiers such as `.button_style(...)` and `.toggle_style(...)` intercept those controls without erasing their child slots in the common case, `waterui_core::backend` defines `HookableParent<S>`:

- When no active hook in scope targets the parent's `StyleTarget` (for example `ButtonStyleTarget`), or when the control already has an explicit `.style(...)` (`is_style_hookable() == false`), `offer_hookable_parent` short-circuits immediately and the control stays on the zero-cost typed path.
- Only when an active hook actually targets `StyleTarget` does `into_style_pending` wrap child slots into `HookSlot` values and offer `StyleTarget` to the hook. If every hook declines, `restore_pending` restores the original typed payload unchanged.

In application code, you rarely implement `HookableParent` directly; you benefit from it every time you scope a style with `.button_style(ButtonStyle::Bordered)` or `.toggle_style(ToggleStyle::Checkbox)`. Reach for a custom `Hook` when you are replacing a native payload's realization (such as custom Markdown fences or a pluggable browser engine), and use theme tokens or ambient modifiers like `.button_style(...)` whenever they already express what you need.

## When a signal still needs `Dynamic`

Like `watch`, `Dynamic` is an escape hatch rather than the default reactive tool. Most resolved signals never touch `Dynamic`: a `Computed<T>` passes straight into signal-taking modifiers, and `text!` subscribes directly to any signal in scope:

```rust
use waterui::env::use_env;
use waterui::prelude::*;
use waterui::text::font::Headline;
use waterui::{Resolvable, contract_violation};

#[derive(Debug, Clone, Copy)]
struct AppTitle;

impl Resolvable for AppTitle {
    type Resolved = Str;

    fn resolve(&self, env: &Environment) -> impl Signal<Output = Self::Resolved> {
        env.query::<Self, Computed<Str>>()
            .cloned()
            .unwrap_or_else(|| {
                contract_violation!("AppTitle is not installed in the environment");
                Computed::constant(Str::from(""))
            })
    }
}

fn title_bar() -> impl View {
    use_env(|env: Environment| {
        let title = AppTitle.resolve(&env).computed();
        text!("{title}").font(Headline)
    })
}
```

Store the signal with `env.store::<AppTitle, _>(Computed::constant(Str::from("WaterUI")))`. When it emits, only the text node updates.

Before reaching for `watch` or `Dynamic`, check whether a narrower tool fits:
- Reactive text belongs in `text!("{signal}")`, not `watch` plus `format!`.
- Reactive scalar or style values pass directly to modifiers or components accepting `impl IntoSignal<T>`.
- Changing sets of views belong in `ForEach`, `Lazy::for_each`, or `List`, which diff by identity rather than tearing down the whole container.

Use `Dynamic` only when the *structure* of the subtree changes depending on a value and none of those three apply. `Dynamic::new()` returns a `(DynamicHandler, Dynamic)` pair for imperative swaps, while `watch` (in the prelude) drives a `Dynamic` from a signal:

```rust
use waterui::prelude::*;

fn swappable() -> impl View {
    let (handler, view) = Dynamic::new();
    handler.set(text("Initial content"));
    vstack((
        view,
        // Each `set` replaces the entire subtree.
        button("Swap").action(move || handler.set(text("Updated content"))),
    ))
}
```

Every replacement tears down the previous subtree and drops any state it owned. Because a `Computed<V>` is not itself a `View` even when `V: View`, pass a signal of views to `watch(signal, |view| view)` explicitly when you genuinely need structural replacement.

---

Next, revisit [Plugins](07-plugins.md) to package your own design-system tokens, review [Reactive state](../02-core/02-reactive.md) for the signal rules behind `Dynamic`, or read [Styling](../03-ui/11-styling.md) for how built-in tokens wire into components.
