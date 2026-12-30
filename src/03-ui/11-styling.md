# Colors, themes, and styles

> **In this chapter, you will:**
> - Style views with semantic theme tokens from `waterui::theme::color` and `ViewExt::muted()`
> - Construct colors in sRGB, Display P3, and OKLCH, transform them, drive them reactively, and opt into HDR
> - Install a `Theme` for dark mode, custom colors, and typography, and seed platform defaults in `Water.toml`
> - Paint backgrounds with colors, gradients, `Material`, and `Glass`, and draw or clip views with shapes
> - Apply borders, shadows, floating surfaces, cards, and Hydrolysis themes (`hydrolysis-m3` and `hydrolysis-glass`)

A WaterUI screen should look right before you add styling modifiers. Plain `text!("Hello")` renders dark on light in light mode, light on dark in dark mode, and follows the platform's own palette. Each backend supplies theme tokens such as `Foreground` and `Surface`, so your views describe what *role* a color plays rather than hardcoding a hex value.

Reach for a theme token first, and reach for a concrete color only when the design genuinely requires a specific hue. A screen built from `Foreground`, `MutedForeground`, `Surface`, `Border`, and `Accent` adapts automatically to light mode, dark mode, native platform palettes, Material 3, and Glass themes with no conditional branches. If default styling looks wrong on a backend, treat it as a backend bug rather than papering over it with hardcoded colors.

## Theme tokens

Theme color tokens live in `waterui::theme::color`. The prelude re-exports the `theme` module, so you can either import specific tokens (`use waterui::theme::color::{Accent, AccentForeground, Surface};`) or qualify them as `theme::color::Surface`:

```rust
use waterui::prelude::*;
use waterui::theme::color::{Accent, AccentForeground};

fn sync_status() -> impl View {
    vstack((
        text!("Sync"),
        text!("Last run: never").caption().muted(),
    ))
}

fn banner() -> impl View {
    text!("Heads up")
        .foreground(AccentForeground)
        .padding()
        .background(Accent)
}
```

`.foreground(...)` sets the inherited foreground color for a subtree. `ViewExt::muted()` is shorthand for `.foreground(theme::color::MutedForeground)`, and `.foreground(theme::color::Foreground)` restores primary text below a muted subtree. Every token is a zero-sized unit struct that also implements `View` and converts into `Color`, so `Surface.size(80.0, 40.0)` paints a themed rectangle and any modifier taking `impl IntoSignal<Color>` accepts a token directly.

The prelude already exports a `Border` struct for view borders (`waterui::border::Border`), so qualify or selectively import `waterui::theme::color::Border` when referring to the border color token.

| Token | Role |
|---|---|
| `Background` | Window or page background |
| `Surface` | Elevated surfaces: cards, sheets |
| `SurfaceVariant` | Alternate surface |
| `Border` | Borders and dividers |
| `Foreground` | Primary text and icons |
| `MutedForeground` | Secondary and dimmed text |
| `TertiaryForeground` | Fainter than muted, such as out-of-month calendar dates |
| `DisabledForeground` | Text and glyphs of disabled controls |
| `Accent` | Interactive emphasis |
| `AccentContainer` | Container paired with the accent |
| `AccentForeground` | Foreground drawn on `Accent` |
| `Tertiary` | Complementary emphasis accent |
| `TertiaryContainer` | Container paired with `Tertiary` |
| `SelectionContainer` | Fill painted behind a selected item |
| `SelectionForeground` | Foreground drawn on `SelectionContainer` |
| `UnemphasizedSelection` | Selection fill when its control does not have focus |
| `Error` | Destructive and error emphasis: badges, destructive buttons, validation |
| `ErrorForeground` | Foreground drawn on `Error` |
| `Scrim` | Dimming backdrop behind a modal layer |

Pair container and foreground tokens together: draw `AccentForeground` on `Accent`, `ErrorForeground` on `Error`, and `SelectionForeground` on `SelectionContainer` so contrast holds across every theme.

Resolving a token that no backend or theme installed is a contract violation (a debug build panics naming the token; a release build logs the error and falls back to opaque black). In a running app, hosts install baseline tokens and the active style's tokens before calling `app(env)`. You hit that panic only in tests that construct a bare `Environment::new()` without installing a theme. See [the resolvers chapter](../06-advanced/08-resolvers.md) for custom token resolution and non-panicking probes.

### Tinting controls

`.tint(color)` changes the emphasis color drawn by controls inside a subtree (buttons, toggles, sliders, progress indicators) instead of `Accent`. The nearest `.tint(...)` wins, and because `.tint(...)` accepts `impl IntoSignal<Color>`, updating a reactive tint updates controls in place:

```rust
use waterui::prelude::*;
use waterui::theme::color::Error;

fn confirm_row() -> impl View {
    vstack((
        button("Delete account").action(|| {}).tint(Error),
        button("Save").action(|| {}),
    ))
}
```

## Concrete colors

When a design calls for an explicit hue, construct a `Color` in the color space that fits your authoring model:

```rust
use waterui::prelude::*;

fn palette() -> Vec<Color> {
    vec![
        Color::srgb(59, 130, 246),          // 0-255 integers
        Color::srgb_f32(0.23, 0.51, 0.96),  // 0.0-1.0 floats
        Color::srgb_hex("#3B82F6"),         // panics on malformed input
        Color::srgb_u32(0x3B82F6),          // packed 0xRRGGBB
        Color::p3(0.20, 0.50, 1.0),         // Display P3, wider than sRGB
        Color::oklch(0.65, 0.19, 255.0),    // lightness, chroma, hue in degrees
        Color::transparent(),
        Color::blue(),                      // named palette color
    ]
}
```

OKLCH works well for UI palettes because lightness, chroma, and hue move independently, so contrast stays predictable when you adjust tones. `Color::srgb_hex` panics on malformed strings; parse runtime input with `Color::try_srgb_hex`:

```rust
use waterui::color::HexColorError;
use waterui::prelude::*;

fn parse_user_color(input: &str) -> Result<Color, HexColorError> {
    Color::try_srgb_hex(input)
}
```

For compile-time constants, use `Srgb` (its `new` constructor takes `0.0..=1.0` floats, and `Srgb::from_hex` is `const`). `Srgb` is itself a `View` and a valid input to `.foreground(...)` and `.background(...)`:

```rust
use waterui::color::Srgb;
use waterui::prelude::*;

const BRAND: Srgb = Srgb::from_hex("#3B82F6");
const PAPER: Srgb = Srgb::new(0.98, 0.97, 0.95);

fn brand_label() -> impl View {
    text!("WaterUI").foreground(BRAND).padding().background(PAPER)
}
```

Named palette colors exist as both unit structs and lowercase `Color` constructors: `Red`, `Pink`, `Purple`, `DeepPurple`, `Indigo`, `Blue`, `LightBlue`, `Cyan`, `Teal`, `Green`, `LightGreen`, `Lime`, `Yellow`, `Amber`, `Orange`, `DeepOrange`, `Brown`, `Grey`, and `BlueGrey`. `DeepOrange` and `Color::deep_orange()` are the same color.

### Transforming colors

Color transforms return a new `Color`. `lighten`, `darken`, `saturate`, `desaturate`, and `hue_rotate` operate in OKLCH so lightness edits stay perceptually uniform:

```rust
use waterui::prelude::*;

fn swatches() -> impl View {
    let brand = Color::srgb_hex("#3B82F6");
    hstack((
        brand.clone().size(48.0, 48.0),
        brand.clone().lighten(0.15).size(48.0, 48.0),
        brand.clone().darken(0.15).size(48.0, 48.0),
        brand.clone().desaturate(0.5).size(48.0, 48.0),
        brand.clone().hue_rotate(Angle::degrees(40.0)).size(48.0, 48.0),
        brand.clone().mix(Color::red(), 0.5).size(48.0, 48.0),
        brand.with_opacity(0.4).size(48.0, 48.0),
    ))
}
```

`lighten` and `darken` take a lightness delta in `0.0..=1.0`, `saturate` and `desaturate` scale chroma, `hue_rotate` takes an `Angle`, and `mix(other, factor)` interpolates linearly in the working space (linear Display P3). A bare `Color` expands to fill its proposal, which is why each swatch specifies `.size(...)`.

Keep color opacity and view opacity distinct: `Color::with_opacity(signal)` bakes alpha into the color itself, while `.opacity(signal)` on a view fades the rendered subtree as a unit.

### Reactive colors

Color-taking modifiers (`.fill(...)`, `.background(...)`, `.foreground(...)`, `.tint(...)`, `.border(...)`, `Shadow::color(...)`, `Glass::tint(...)`, `Badge::color(...)`, `Avatar::ring(...)`) accept `impl IntoSignal<Color>` directly. Pass a reactive color signal without any wrapper:

```rust
use waterui::prelude::*;
use waterui::theme::color::SelectionContainer;

fn status_and_row(online: &Binding<bool>, selected: &Binding<bool>) -> impl View {
    let dot_fill = online.select(Color::green(), Color::grey());
    let row_fill = selected.select(Color::from(SelectionContainer), Color::transparent());

    vstack((
        Circle.fill(dot_fill).size(16.0, 16.0),
        text!("Inbox").padding().background(row_fill),
    ))
}
```

Passing a signal updates the native color in place. Calling `.snapshot()` instead freezes the color at build time (see [the reactive chapter](../02-core/02-reactive.md)).

### HDR and dynamic range

`color.with_headroom(h)` marks a color as extended-range (scaling channels past SDR white). Opt a subtree into HDR output with `.dynamic_range(DynamicRange::High)`, or clamp a subtree back to SDR (useful for avatars or screenshots) with `.dynamic_range(DynamicRange::Standard)`. `.dynamic_range(...)` accepts `impl IntoSignal<DynamicRange>`, so it can be static or reactive:

```rust
use waterui::prelude::*;

fn glow() -> impl View {
    hstack((
        Color::srgb_hex("#FF4D00")
            .with_headroom(1.0)
            .size(80.0, 80.0)
            .dynamic_range(DynamicRange::High),
        Color::srgb_hex("#FF4D00")
            .with_headroom(1.0)
            .size(80.0, 80.0)
            .dynamic_range(DynamicRange::Standard),
    ))
}
```

## Installing a theme

`Theme` is a builder and a `Plugin`. Install it on `env` in `app(mut env)` for app-wide overrides, or attach `.install(theme)` to a view to scope it to a subtree. Only the slots you set are overridden; every untouched slot keeps the ambient host or style value.

`.color_scheme(...)` takes a reactive signal over `ColorScheme` (`Light` or `Dark`) to switch between light and dark mode at runtime without rebuilding views:

```rust
use waterui::prelude::*;

fn root(dark: Binding<bool>) -> impl View {
    vstack((
        text!("Appearance").title(),
        toggle("Dark mode", &dark),
    ))
}

pub fn app(mut env: Environment) -> App<impl Windows> {
    let dark = Binding::bool(false);
    env.install(Theme::new().color_scheme(dark.select(ColorScheme::Dark, ColorScheme::Light)));
    App::new(env).window(Window::new("Appearance", move || root(dark.clone())))
}
```

Leave `.color_scheme(...)` unset to follow the host system appearance. Installing a `.color_scheme(...)` on a subtree re-derives scheme-dependent tokens for that subtree, whereas explicit `ColorSettings` overrides stay fixed unless you supply a reactive signal:

```rust
use waterui::color::Srgb;
use waterui::prelude::*;
use waterui::text::font::{FontWeight, ResolvedFont};

fn root(dark: Binding<bool>) -> impl View {
    vstack((
        text!("Branded").title(),
        toggle("Dark mode", &dark),
    ))
}

pub fn app(mut env: Environment) -> App<impl Windows> {
    let dark = Binding::bool(false);
    let accent = dark.select(
        Srgb::from_hex("#7AA2FF").resolve(),
        Srgb::from_hex("#0057FF").resolve(),
    );
    env.install(
        Theme::new()
            .color_scheme(dark.select(ColorScheme::Dark, ColorScheme::Light))
            .colors(ColorSettings::new().accent(accent))
            .fonts(
                FontSettings::default_scale()
                    .title(ResolvedFont::new(30.0, FontWeight::Bold)),
            ),
    );
    App::new(env).window(Window::new("Branded", move || root(dark.clone())))
}
```

`ColorSettings` has one setter per token in the table above (`.background(...)`, `.surface(...)`, `.error(...)`, `.error_foreground(...)`, `.scrim(...)`, and the rest). Each takes `impl IntoSignal<WorkingColor>`; a constant `Srgb` converts automatically, and inside `.select(...)` call `.resolve()` on each `Srgb`. `FontSettings` has `.body`, `.title`, `.headline`, `.subheadline`, `.caption`, and `.footnote`, plus `FontSettings::default_scale()` to start from the full default scale.

To inspect the active appearance, read `waterui::theme::current_color_scheme(&env)` (or `installed_color_scheme(&env)` when an environment might omit it). To observe the host OS's live appearance regardless of any `Theme::color_scheme(...)` override, read `waterui::theme::system_color_scheme(&env)` or extract `SystemColorScheme` directly in a handler or view.

### Seeding platform resources from `Water.toml`

Values needed before Rust executes (launch screen background, Android window theme, Apple `AccentColor` asset) live in the `[theme]` table of `Water.toml` as `#RRGGBB` hex strings:

```toml
[theme]
background = "#0B0B0F"
surface = "#15151C"
surface_variant = "#1E1E28"
border = "#2A2A36"
foreground = "#F5F5F7"
muted_foreground = "#A0A0AE"
accent = "#4A84F6"
accent_foreground = "#FFFFFF"
```

The CLI validates these colors when staging native projects (see [Project structure and Water.toml](../01-getting-started/04-project-structure.md)). Keep runtime `Theme` overrides aligned with `[theme]` so startup chrome matches the first rendered frame.

## Backgrounds, materials, and glass

`.background(...)` accepts three kinds of values:

- any `View` (a color, a theme token, a gradient, a filled shape, an image) or reactive `Color` signal
- a `Material`, the platform's frosted blur pane
- a `Glass`, the Liquid Glass surface

```rust
use waterui::prelude::*;
use waterui::theme::color::Surface;

fn surfaces() -> impl View {
    vstack((
        text!("Solid").padding().background(Surface),
        text!("Frosted")
            .padding()
            .background(Material::Regular)
            .clip(RoundedRectangle::new(12.0)),
        text!("Glass").padding().background(Glass::regular()),
    ))
}
```

Gradients live in `waterui::gradient` (`Gradient`, `GradientStops`, and `MeshGradient` are in the prelude) and work anywhere a view does. Stops take `Color` values (including theme tokens and reactive signals) and `UnitPoint` anchors where `(0.0, 0.0)` is top-leading:

```rust
use waterui::prelude::*;

fn hero() -> impl View {
    let rose = Color::srgb_hex("#FF4D80");
    let sky = Color::srgb_hex("#4D9FFF");

    text!("Hello").padding().background(Gradient::linear(
        [rose, sky],
        UnitPoint::TOP_LEADING,
        UnitPoint::BOTTOM_TRAILING,
    ))
}
```

See [the gradients chapter](../05-graphics/06-gradients.md) for radial, angular, mesh, and animated gradients.

### `Material`

`Material` has five levels: `UltraThin`, `Thin`, `Regular` (default), `Thick`, and `UltraThick`. `Regular`, `Thick`, and `UltraThick` blur the window's own content behind the view, clipped to the view's shape — including on Android's `hwui` painter, where they lower to quarter-resolution `RenderNode` backdrop captures. `UltraThin` and `Thin` blend what lies *behind the window*: Apple backends realize them on views as well (behind-window on macOS, in-window on iOS), whereas Hydrolysis supports `UltraThin` and `Thin` only on `Window::background(...)` (see [the windows chapter](08-windows.md)) and panics if used on an interior view. Custom WGSL `ChromeMaterial` backdrops — what `hydrolysis-glass` uses — have no `hwui` pipeline; requesting one on that painter is a contract violation.

### `Glass` and `GlassStyle`

Liquid Glass has its own optical parameters, so it is a dedicated `Glass` type rather than a `Material` thickness. Construct it with `Glass::regular()` (`GlassStyle::Regular`) or `Glass::clear()` (`GlassStyle::Clear`, meant for floating controls over media), and configure `.interactive(bool)`, `.tint(impl IntoSignal<Color>)`, and `.shape(impl Shape)`:

```rust
use waterui::prelude::*;
use waterui::theme::color::Accent;

fn glass_toolbar() -> impl View {
    hstack((
        text!("Save").padding().background(
            Glass::clear()
                .interactive(true)
                .tint(Accent)
                .shape(RoundedRectangle::new(16.0)),
        ),
        text!("Share").padding().background(Glass::regular()),
    ))
    .spacing(8.0)
    .material_group()
}
```

`Glass` defaults to a capsule outline. Always pass a shape via `.shape(...)` rather than calling `.clip(...)`, because clipping over glass cuts off its edge refraction. Apple backends project `Glass` onto `UIGlassEffect` / `NSGlassEffectView`; Hydrolysis renders it through the active style's backdrop material pass (such as `hydrolysis-glass`).

`.material_group()` groups glass and material surfaces inside a subtree so members share one capture of what lies behind the group (none sees another) and supporting styles can merge adjacent shapes when they come close.

## Shapes

A shape describes an outline, not a view. Turn a shape into a view with `.fill(paint)` or `.stroke(paint, width)` from `ShapeExt` (where `paint` is any `Color`, theme token, reactive color signal, or `Gradient`, and `width` is `impl IntoSignalF32`), or clip any view with `.clip(shape)`. To alpha-mask a view with another view (such as gradient-filled text), use `.mask(mask_view)`:

```rust
use waterui::prelude::*;
use waterui::shape::{CornerRadii, CornerRadius};
use waterui::theme::color::{Accent, Surface, SurfaceVariant};

fn shapes() -> impl View {
    hstack((
        Circle.fill(Accent).size(48.0, 48.0),
        Capsule.stroke(SurfaceVariant, 2.0).size(96.0, 32.0),
        RoundedRectangle::new(12.0).fill(Surface).size(120.0, 48.0),
        RoundedRectangle::new(CornerRadius::fraction(0.25))
            .fill(Surface)
            .size(48.0, 48.0),
        RoundedRectangle::new(CornerRadii::new(12.0, 12.0, 0.0, 0.0))
            .fill(Surface)
            .size(80.0, 48.0),
        Color::blue().size(48.0, 48.0).clip(Circle),
    ))
}
```

The built-in shapes are `Rectangle`, `RoundedRectangle`, `Circle`, `Ellipse`, `Capsule`, and custom `Path`.

`RoundedRectangle::new(radius)` takes logical points by default (`12.0` stays a 12 pt radius at any size, clamped to half the shorter side). Pass `CornerRadius::fraction(0.25)` when the radius should scale as a fraction of the shorter side (`0.5` is fully rounded; for pill shapes at any size, prefer `Capsule`). Pass `CornerRadii::new(top_leading, top_trailing, bottom_leading, bottom_trailing)` in reading order (not clockwise) when corners differ.

Custom `Path` coordinates are unit-space (`0.0..=1.0` fractions of the bounds, stretched to fit). Builder methods consume `self`:

```rust
use waterui::prelude::*;
use waterui::shape::Path;
use waterui::theme::color::Accent;

fn triangle() -> impl View {
    Path::new()
        .move_to(0.5, 0.0)
        .line_to(1.0, 1.0)
        .line_to(0.0, 1.0)
        .close()
        .fill(Accent)
        .size(64.0, 64.0)
}
```

`quad_to`, `cubic_to`, and `arc` add curves. Built-in shapes also support smooth parameter morphing via `.morph_to(...)`; see [the animation chapter](../06-advanced/01-animation.md).

## Borders, shadows, floating surfaces, and cards

### Borders and shadows

`Border` and `Shadow` both accept reactive signals for colors and metrics. `.border(color, width)` strokes square edges; `.border_shape(shape, color, width)` strokes any shape outline; `.border_with(Border::new(color, width)...)` adds `.corner_radius(points)`, `.shape(shape)`, or `.edges(EdgeSet)`.

`Shadow::new(radius)` starts a shadow with a blur radius and automatically inherits the caster's `.clip(...)` silhouette (falling back to a rectangle when unclipped). Chain `.color(...)`, `.offset(x, y)`, and `.silhouette(shape)` as needed:

```rust
use waterui::prelude::*;
use waterui::theme::color::{Border as BorderColor, Foreground, Surface};

fn tile() -> impl View {
    let shape = RoundedRectangle::new(12.0);

    text!("Tile")
        .padding()
        .background(shape.fill(Surface))
        .border_with(Border::new(BorderColor, 1.0).corner_radius(12.0))
        .shadow(
            Shadow::new(12.0)
                .color(Color::from(Foreground).with_opacity(0.15))
                .offset(0.0, 4.0)
                .silhouette(shape),
        )
}
```

### Floating surfaces

`.floating()` promotes a view to the platform's elevated floating layer while preserving the semantic identity of the control inside (a floating button remains a button):

```rust
use waterui::prelude::*;

fn floating_actions() -> impl View {
    hstack((
        button("Compose").action(|| {}).floating(),
        button("Share").action(|| {}).floating(),
    ))
    .spacing(12.0)
}
```

Apple backends realize `.floating()` with native floating chrome; Hydrolysis delegates it to the active style package's floating surface treatment (including interaction-driven elevation changes).

### Cards

`Card` groups content with an optional title and subtitle under `CardStyle::Automatic`, `Elevated`, `Filled`, or `Outlined`:

```rust
use waterui::prelude::*;

fn plan_card() -> impl View {
    card(text!("Unlimited projects and 50 GB of storage"))
        .title("Pro")
        .subtitle("Billed monthly")
        .style(CardStyle::Outlined)
}
```

Each Hydrolysis style package provides its own card chrome; in a minimal environment with no card theme installed, `Card` falls back to laying out its title, subtitle, and body cleanly without synthetic chrome.

## Style is an attribute

WaterUI keeps component semantics fixed and selects presentation through attributes, theme tokens, or platform defaults rather than parallel widget types:

```rust
use waterui::prelude::*;

fn preferences(notify: &Binding<bool>) -> impl View {
    vstack((
        toggle("Notifications", notify),
        Toggle::new("Remember me", notify).checkbox(),
        button("Save")
            .style(ButtonStyle::BorderedProminent)
            .action(|| {}),
    ))
}
```

`Toggle` covers switches and checkboxes, `Picker` covers menus, radios, and segmented controls, `Button` carries emphasis in `ButtonStyle`, and `.control_size(ControlSize)` sets an ambient control size (`ExtraSmall`, `Small`, `Medium`, `Large`, `ExtraLarge`) over a subtree.

## Hydrolysis themes: `hydrolysis-m3` and `hydrolysis-glass`

Hydrolysis renders every pixel itself and separates drawing mechanics from visual design through pluggable `hydrolysis::Style` packages. Two first-party style packages ship alongside WaterUI. `hydrolysis-m3` (`Material3`) implements Material Design 3 widget metrics, motion, elevation, and Material You color schemes. `hydrolysis-glass` (`Glass`) draws translucent backdrop-refracting glass chrome on Cherenkov backdrop materials, with rim highlights and `.material_group()` shape merging.

Choose the theme in `Water.toml` under `[hydrolysis] theme` (`"material3"` or `"glass"`), override per run with `water run --theme material3|glass`, or preview either theme directly:

```bash
water preview my_view --backend hydrolysis --theme material3 --output preview-m3.png
water preview my_view --backend hydrolysis --theme glass --output preview-glass.png
```

Because your views use portable `waterui::theme::color::*` tokens, switching between `material3`, `glass`, and native Apple backends requires no view changes.

When driving Hydrolysis directly from Rust (or overriding the managed runner's style by installing `hydrolysis::RuntimeStyle::new(style)` in `app(mut env)`), construct either style directly:

```rust,ignore
use hydrolysis_m3::{Argb, Material3, MaterialColorMode, MaterialColorSource};

// Baseline Material 3 light/dark defaults
let defaults = Material3::defaults();

// Seed-generated Material You scheme
let light = Material3::with_seed(Argb(0xFF6750A4));
let dark = Material3::with_seed_mode(Argb(0xFF6750A4), MaterialColorMode::Dark);

// Paired light/dark schemes from one source
let source = MaterialColorSource::new(Argb(0xFF6750A4));
let schemes = source.schemes();
let picked = Material3::with_color_schemes(&schemes, MaterialColorMode::Light);
```

Material-specific role tokens (`Primary`, `OnPrimary`, `PrimaryContainer`, `SurfaceContainerHighest`, `OnSurfaceVariant`, and others) live in `hydrolysis_m3::color`; use them only when a screen is deliberately Material-specific.

For the glass theme, construct `hydrolysis_glass::Glass` for an appearance and optional translucency level:

```rust,ignore
use hydrolysis_glass::{Glass, Translucency};
use waterui::theme::ColorScheme;

let light = Glass::light();
let dark = Glass::dark();
let matched = Glass::for_scheme(ColorScheme::Dark).with_translucency(Translucency::DEFAULT);
```

## Where to go next

- [Icons and SVG](12-icons.md) covers portable icon-set crates, Apple-only `SfSymbol`, and `waterui::svg::Svg`.
- [Sheets, dialogs, popovers, and snackbars](10-overlays.md) covers modal and transient surfaces.
- [Animated gradients](../05-graphics/06-gradients.md) and [filters](../05-graphics/04-filters.md) go deeper into GPU fills and post-processing.
- [Accessibility](../06-advanced/05-accessibility.md) covers contrast, reduced motion, and assistive technology semantics.
