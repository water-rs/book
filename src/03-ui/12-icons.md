# Icons and SVG

> **In this chapter, you will:**
> - Pick a portable icon-set crate (`waterui-icons-lucide`, `waterui-icons-material-icon`, or `waterui-icons-fontawesome7`) and render its `Icon` views
> - Size, recolor, RTL-mirror, and label icons with `.icon_size(...)`, `.foreground(...)`, `.auto_mirror(...)`, and `.a11y_label(...)`
> - Use type-safe Apple `SfSymbol` behind `#[cfg(target_vendor = "apple")]` without relying on a cross-platform system-icon fallback
> - Draw custom vector artwork with `waterui::svg::Svg` (`Svg::new`, `Svg::from_path`, `.stroked()`, and `Svg::drawing`)

An icon in WaterUI is an ordinary view. Rather than passing string names to a runtime lookup table, you depend on an icon-set crate that exports one `snake_case` function per icon returning `waterui::icon::Icon`. That view fits directly into a stack, a `Label`, a button, or a toolbar item.

## Portable icon sets

Icon packs ship as separate crates so your binary pays only for the set you choose. Pick one set per application and match it to your design language (for example, Material icons with a Material 3 theme):

| Crate | Set | Default rendering |
|---|---|---|
| `waterui-icons-lucide` | Lucide (stroke icons) | SVG (`svg` feature, default) |
| `waterui-icons-material-icon` | Material Design Icons (Pictogrammers) | SVG (`svg` feature, default; optional webfont) |
| `waterui-icons-fontawesome7` | Font Awesome 7 Free | Webfont glyph (`webfont` default; `svg` optional) |

Add the chosen crate to your app's `Cargo.toml` and import it under a short alias. Function names use `snake_case` (`arrow-left` becomes `arrow_left()`):

```rust,ignore
use waterui::prelude::*;
use waterui_icons_lucide as lucide;
use waterui_icons_material_icon as mdi;

fn toolbar() -> impl View {
    hstack((
        lucide::house(),
        lucide::settings(),
        mdi::account_circle(),
        mdi::check_circle(),
    ))
    .spacing(16.0)
}
```

Because icon-set crates are standalone dependencies rather than facade re-exports, blocks that import them are marked `ignore` here; see `examples/icons` in the WaterUI repository for a full compiled sample.

Every pack function returns `waterui::icon::Icon`, regardless of whether the pack is configured for SVG paths or webfont glyphs. Switching between webfont and SVG rendering is a Cargo feature toggle rather than a type change. Icon names follow each upstream catalog, so names differ across sets (Lucide names its home icon `house()`, Material names it `home()`).

### Size, color, and RTL mirroring

Portable icons take their color from `.foreground(...)` and their size from the shared `IconSize` environment channel installed via `.icon_size(...)` (defaulting to `24.0` points, `waterui::icon::DEFAULT_ICON_SIZE`). Both accept reactive signals:

```rust,ignore
use waterui::prelude::*;
use waterui::theme::color::Accent;
use waterui_icons_lucide as lucide;
use waterui_icons_material_icon as mdi;

fn status_row() -> impl View {
    hstack((
        mdi::check_circle().foreground(Color::srgb_hex("#10B981")),
        lucide::star().foreground(Accent),
        mdi::delete().icon_size(20.0),
        lucide::arrow_left().auto_mirror(false),
    ))
    .spacing(16.0)
}
```

Untinted icons inherit the surrounding `Foreground` color, so they automatically adapt to light mode, dark mode, and ancestor `.foreground(...)` overrides. Reach for theme tokens from [Styling](11-styling.md) before hardcoding hex values.

Directional icons in icon packs mirror horizontally under `LayoutDirection::RightToLeft` by default without altering accessibility semantics. Call `.auto_mirror(bool_or_signal)` on an `Icon` to override that behavior.

When rendering raw path data directly through the `waterui` facade without an icon-pack crate, use `waterui::svg::Svg::from_path(d, width, height)` with `.foreground(...)` and `.size(...)`:

```rust
use waterui::prelude::*;
use waterui::svg::Svg;
use waterui::theme::color::Accent;

/// Material "home" path data, 24 by 24.
const HOME: &str = "M10 20v-6h4v6h5v-8h3L12 3 2 12h3v8z";

fn home_icons() -> impl View {
    hstack((
        Svg::from_path(HOME, 24.0, 24.0)
            .foreground(Accent)
            .size(20.0, 20.0),
        Svg::from_path(HOME, 24.0, 24.0)
            .foreground(Color::red())
            .size(28.0, 28.0),
    ))
    .spacing(12.0)
}
```

### Webfont glyphs (`IconGlyph`)

Font Awesome defaults to webfont rendering with `fa::solid::house()`, `fa::regular::heart()`, and `fa::brands::github()`, backed by bundled Font Awesome fonts (`fa-solid-900.ttf`, `fa-regular-400.ttf`, `fa-brands-400.ttf`). Enabling its `svg` feature switches those same functions to SVG geometry with no font file required. Font Awesome Free icons are licensed under CC BY 4.0 and require attribution.

`waterui::icon::IconGlyph` is public for custom icon fonts. Build one with `IconGlyph::new(codepoint, font_family)`, set a fallback point size with `.with_font_size(size)` (used when no `.icon_size(...)` is active), enable RTL mirroring with `.with_auto_mirror(bool)`, and color it with `.foreground(...)`:

```rust
use waterui::icon::IconGlyph;
use waterui::prelude::*;

const HOME: IconGlyph = IconGlyph::new('\u{e88a}', "MaterialIcons-Regular");

fn big_red_home() -> impl View {
    HOME.with_font_size(32.0).foreground(Color::red())
}
```

## Accessibility labels

`Icon` and `IconGlyph` are hidden from assistive technology (decorative) by default so screen readers never speak private-use Unicode codepoints or raw icon names. Inside labeled controls such as `button(label("Delete").icon(mdi::delete()))`, only the semantic control label is announced.

When a standalone icon conveys meaning on its own, attach `.a11y_label(...)`. That promotes the icon into a single `AccessibilityRole::Image` leaf with your localized label:

```rust
use waterui::prelude::*;
use waterui::svg::Svg;

const TRASH: &str = "M6 19c0 1.1.9 2 2 2h8c1.1 0 2-.9 2-2V7H6v12zM19 4h-3.5l-1-1h-5l-1 1H5v2h14V4z";

fn delete_icon() -> impl View {
    Svg::from_path(TRASH, 24.0, 24.0)
        .size(24.0, 24.0)
        .a11y_label("Delete")
}
```

For standalone `Svg::new(...)` documents, a root `<title>` element supplies the accessible label automatically unless an explicit `.a11y_label(...)` overrides it. See [Accessibility](../06-advanced/05-accessibility.md) for full details.

## Apple SF Symbols (`SfSymbol`)

WaterUI deliberately has no cross-platform `SystemIcon` type or fallback. Apple platforms ship SF Symbols as part of the OS, whereas Android and desktop Linux have no OS-supplied icon catalog. Rather than substituting a bundled font under a "system icon" name or shipping a cross-platform type that panics on Android, WaterUI keeps Apple's catalog strictly behind `#[cfg(target_vendor = "apple")]`.

`SfSymbol` lives in `waterui-backend-core` and is re-exported by both `waterui-apple` and `hydrolysis` on Apple targets (and absent at compile time everywhere else). Every symbol is an associated constant generated from Apple's `name_availability.plist` (`SfSymbol::HOUSE`, `SfSymbol::GEARSHAPE`, `SfSymbol::SQUARE_AND_ARROW_UP`) and gated against your build's Apple deployment target, so nonexistent or too-new symbols fail to compile. There is no string constructor. Both `waterui-apple` and `hydrolysis` realize `SfSymbol` on macOS and iOS through the OS symbol catalog.

When one codebase wants SF Symbols on Apple and a portable icon set elsewhere, pair a target-scoped dependency in `Cargo.toml` with `#[cfg]`-selected sibling functions (do not put `#[cfg]` inside a stack tuple, because tuple arity cannot vary by `cfg`):

```toml
[target.'cfg(target_vendor = "apple")'.dependencies]
waterui-backend-core = { version = "0.6", default-features = false }

[target.'cfg(not(target_vendor = "apple"))'.dependencies]
waterui-icons-lucide = "0.5"
```

```rust,ignore
use waterui::prelude::*;

#[cfg(target_vendor = "apple")]
fn settings_icon() -> impl View {
    waterui_backend_core::SfSymbol::GEARSHAPE
}

#[cfg(not(target_vendor = "apple"))]
fn settings_icon() -> impl View {
    waterui_icons_lucide::settings()
}
```

If you want identical icons on every platform, skip `SfSymbol` entirely and use one portable icon-set crate.

## Drawing with `Svg`

SVG-backed icons build on `waterui::svg::Svg` (from `waterui-svg`, re-exported when the facade's default `gpu` feature is enabled). `Svg` parses markup once with `usvg` and records vector commands onto `Canvas`, so the same artwork renders identically across every backend. By default `Svg` never queries OS fonts and drops `<text>` elements; convert text to outlines in your design tool (or enable `waterui-svg`'s optional `text` feature and pass an explicit `fontdb::Database` to `Svg::fonts`).

`Svg` has two constructors and a stroke modifier:

| API | Input | Use for |
|---|---|---|
| `Svg::new(markup)` | Full SVG document (`<svg ...>...</svg>`) | Multi-color illustrations and custom artwork |
| `Svg::from_path(d, width, height)` | SVG path `d` attribute and viewBox size | Filled single-path icons |
| `Svg::from_path(d, width, height).stroked()` | Path `d` attribute and viewBox size | Outline icons (`stroke-width: 2`, round caps/joins, `fill: none`) |

Every `currentColor` reference in full SVG markup, as well as the fill or stroke of `Svg::from_path(...)`, resolves live from the environment's `Foreground` color (so `.foreground(...)` recolors the drawing in place without re-parsing). Literal colors inside a full SVG document stay as authored.

```rust
use waterui::prelude::*;
use waterui::svg::Svg;

const MENU: &str = "M3 12h18M3 6h18M3 18h18";

const BADGE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
  <circle cx="12" cy="12" r="10" fill="currentColor"/>
  <path d="M8 12l3 3 5-6" fill="none" stroke="#ffffff" stroke-width="2"/>
</svg>"##;

fn artwork() -> impl View {
    hstack((
        Svg::from_path(MENU, 24.0, 24.0).stroked(),
        Svg::new(BADGE)
            .foreground(Color::srgb_hex("#3B82F6"))
            .size(32.0, 32.0),
    ))
    .spacing(16.0)
}
```

Keep `.size(width, height)` and `Svg::viewbox(width, height)` distinct: `.viewbox(w, h)` declares the drawing's own coordinate system and ideal size, while `.size(w, h)` from `ViewExt` scales the rendered SVG either down or up to fit your layout box.

For artwork longer than a short path, place the SVG in its own file and embed it with `Svg::new(include_str!("logo.svg"))`. Invalid SVG markup passed to `Svg::new` triggers a contract violation (panics in debug builds, draws nothing in release). If you need a pre-recorded vector `Drawing` to composite manually on a canvas, call `svg.drawing(tint_color)`, which returns `Result<Drawing, usvg::Error>`.

## Where to go next

- [Colors, themes, and styles](11-styling.md) covers theme color tokens and foreground inheritance.
- [Buttons and controls](03-controls.md) shows how `label("...").icon(...)` pairs icons with controls.
- [Accessibility](../06-advanced/05-accessibility.md) covers accessible labels and decorative hiding.
- Next in the book: [Assets and fonts](../04-rich/05-assets.md).
