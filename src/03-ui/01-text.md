# Text and typography

> **In this chapter, you will:**
> - Display static and reactive text with `text()` and `text!`, and know what hits the translation catalog
> - Style text with theme font tokens, direct font overrides, colors, decorations, and read-only text selection
> - Compose multi-style runs with `StyledStr` and render syntax-highlighted code with `code`
> - Render inline, block, and streaming Markdown alongside LaTeX math formulas

The text API has two entry points. `text()` converts a value into a `Text`; the `text!` macro interpolates named placeholders and looks the format string up in the translation catalog. Fonts, colors, decorations, and selectability are builder methods on the `Text` you get back.

![WaterUI typography preview with title headline caption and styled text](../assets/visuals/03-ui/text-typography-sample.png)

*A Hydrolysis preview of WaterUI text rendered with semantic typography and colors. [Example source](https://github.com/water-rs/book/tree/main/examples/book-visuals).*

## What `text()` localizes

`text()` accepts anything implementing `IntoText`, and that conversion decides whether the content is translated:

| Input | Behavior |
|---|---|
| `&'static str` | Looked up in the translation catalog (`Text::localized`) |
| `String`, `Str` | Rendered verbatim, never translated (`Text::verbatim`) |
| `StyledStr` | Rendered verbatim, keeping its per-chunk styling |
| `Computed<T>` / `Binding<T>` where `T: IntoText` | Reactive; re-resolves when the signal changes and when the locale changes |

```rust
use waterui::prelude::*;

fn greeting(name: &Binding<String>) -> impl View {
    vstack((
        text("Hello, World!"), // catalog key
        text(name.clone()),    // reactive, verbatim
    ))
}
```

`Text` sizes itself to its content and claims no extra space inside a stack. When a parent constrains its width, it wraps across lines. To cap the line count, call `.line_limit(...)` with a plain count like `.line_limit(1)`, a `NonZeroUsize`, or a reactive signal of `Option<NonZeroUsize>` that toggles the cap in place. A zero or negative count panics when the limit is read. Text past the limit truncates at the last visible line, and `.unlimited_lines()` lifts the cap:

```rust
use std::num::NonZeroUsize;
use waterui::prelude::*;

fn collapsible_summary(body: Str, expanded: &Binding<bool>) -> impl View {
    let limit = expanded.map(|open| (!open).then_some(NonZeroUsize::MIN));
    text(body).line_limit(limit)
}
```

## Reactive text with `text!`

`text!` captures named placeholders from the surrounding scope and re-evaluates when those signals change:

```rust
use waterui::prelude::*;

fn counter_label(count: &Binding<i32>) -> impl View {
    text!("Count: {count}")
}
```

Only named placeholders are accepted. Name a binding directly (`{count}`) or alias an expression with `name = expr`:

```rust
use waterui::prelude::*;

fn welcome(get_name: impl Fn() -> Str) -> impl View {
    text!("Hello, {name}", name = get_name())
}
```

> **Warning:** `text!` rejects positional `{}` placeholders. `text!("Count: {}", count)` fails to compile because every placeholder name is also the key a translator sees.

Format specifiers work like `format!`, so `text!("Value: {value:.2}")` rounds to two decimals while staying reactive. Reading a binding with `.snapshot()` and passing it to `format!` captures the value once at construction time and freezes the label. `text!` exists so the framework tracks the dependency for you.

## Displaying and formatting values

`Text::display` renders any signal whose output implements `Display`:

```rust
use waterui::prelude::*;

fn show_price(price: &Binding<f64>) -> impl View {
    Text::display(price.clone())
}
```

When `Display` does not match what you want on screen, implement `Formatter<T>` and pass it to `Text::format`. A formatter is `Clone` and defines one method, `fn format(&self, value: &T) -> Str`:

```rust
use waterui::prelude::*;
use waterui::text::Formatter;

#[derive(Clone)]
struct Dollars;

impl Formatter<f64> for Dollars {
    fn format(&self, value: &f64) -> Str {
        Str::from(format!("${value:.2}"))
    }
}

fn price(amount: &Binding<f64>) -> impl View {
    Text::format(amount.clone(), Dollars)
}
```

A `Formatter` sees only the value, never the locale, and `Text::format` does not re-run when the locale changes. For locale-aware output, use `text!` (which formats interpolated numbers for the active locale) or the number, currency, and date formatters in `waterui::locale` covered in [the i18n chapter](../06-advanced/06-i18n.md).

## Translation catalogs

Place TOML files under `i18n/` in your crate root. Keys are the exact format strings you pass to `text()` or `text!`:

```toml
# i18n/en.toml
"Count: {count}" = "Count: {count}"

# i18n/zh.toml
"Count: {count}" = "计数：{count}"

# i18n/ja.toml
"Count: {count}" = "カウント：{count}"

# i18n/ko.toml
"Count: {count}" = "개수: {count}"
```

The active `Locale` in the environment picks the file. A missing catalog or missing key is safe: lookup walks the locale's fallback chain, then `en.toml`, and falls back to the raw format string.

Plural placeholders use `{#count}` and resolve against a TOML table keyed by CLDR categories (`zero`, `one`, `two`, `few`, `many`, `other`). Two plural placeholders in one key form a dual plural keyed by `one_one`, `one_other`, `other_one`, and `other_other`. Homographs take a context, `text!("Right" @ "direction")`. See [the i18n chapter](../06-advanced/06-i18n.md) for the full grammar, locale switching, and right-to-left layout.

## Font tokens

Six semantic font tokens are builder methods on `Text`:

```rust
use waterui::prelude::*;

fn typography() -> impl View {
    vstack((
        text("Page Title").title(),
        text("Main heading").headline(),
        text("Section header").subheadline(),
        text("Body content").body(),
        text("Small note").caption(),
        text("Legal text").footnote(),
    ))
}
```

The same tokens exist as types in `waterui::prelude::font` (`font::Title`, `font::Headline`, `font::Subheadline`, `font::Body`, `font::Caption`, and `font::Footnote`). Pass them to `.font(...)` when selecting a slot dynamically or when scoping a default font onto a container:

```rust
use waterui::prelude::*;

fn labelled(is_note: bool) -> impl View {
    if is_note {
        text("Note").font(font::Caption)
    } else {
        text("Note").font(font::Body)
    }
}

fn metadata_block() -> impl View {
    vstack((
        text("Updated 2m ago"),
        text("Region: us-west"),
        text("Details").headline(), // explicit slot stays Headline
    ))
    .font(font::Caption)
}
```

Calling `.font(...)` on a container (`ViewExt::font`, which installs `DefaultFont`) changes the default font for unstyled `Text` inside that subtree while leaving text with an explicit slot untouched. Font slots and font modifiers also commute on `Text`, so `.bold(true).body()` and `.body().bold(true)` resolve identically.

Each token resolves through the environment, so a platform "Larger Text" setting flows into your screen automatically. Every backend installs the default type scale (`FontSettings::default_scale()`) for slots the theme leaves unset. Resolving a token against a bare `Environment::new()` that no backend or `Theme` initialized triggers a contract violation in debug builds and falls back to the slot default, so install a `Theme` first when testing against a hand-built environment.

Override slot metrics for your app through `FontSettings` and install them with `Theme::fonts`:

```rust
use waterui::prelude::*;
use waterui::text::font::{FontWeight, ResolvedFont};

fn compact_theme() -> Theme {
    Theme::new().fonts(
        FontSettings::new()
            .body(ResolvedFont::new(15.0, FontWeight::Normal))
            .title(ResolvedFont::new(22.0, FontWeight::SemiBold)),
    )
}
```

`ResolvedFont::with_typography_metrics(line_height, letter_spacing)` sets an explicit line height and tracking. Leaving line height unset uses the face's own metrics. [The environment chapter](../02-core/03-environment.md) shows how to install a theme.

### Direct font overrides

For fixed compositions like splash screens or hero headlines, start from a token and override what you need. Direct overrides opt out of the theme's scale, so stick to tokens for ordinary UI:

```rust
use waterui::prelude::*;

fn custom() -> impl View {
    text("Custom").font(
        font::Font::from(font::Body)
            .font_size(18.0)
            .weight(font::FontWeight::Medium)
            .line_height(24.0)
            .letter_spacing(0.5),
    )
}
```

Every `Font` modifier takes either a plain value or a reactive signal: `.font_size(..)`, `.weight(..)`, `.family(..)`, `.design(..)`, `.bold(..)`, `.monospaced(..)`, `.line_height(..)`, and `.letter_spacing(..)`. Calling `.font_size(..)` selects a new face and drops the slot's previous line height and letter spacing so smaller text does not inherit a larger face's line pitch. Chain `.line_height(..)` or `.letter_spacing(..)` after `.font_size(..)` when you want custom metrics.

`.family(..)` accepts a name, a `Str`, or a `Binding<Option<Str>>` whose `None` (`font::FontFamily::Inherited`) keeps the slot's family. `FontWeight` spans the nine standard weights from `Thin` (100) through `Black` (900), with `Normal` (400) as the default.

`Text` exposes the common modifiers directly, all reactive:

```rust
use waterui::prelude::*;

fn highlight(emphasized: &Binding<bool>) -> impl View {
    vstack((
        text("Large bold text").font_size(28.0).bold(true),
        text("May be italic").italic(emphasized.clone()),
        text("let answer = 42;").monospaced(true),
    ))
}
```

Because font sizing uses `.font_size(..)`, the two-argument frame modifier `.size(width, height)` from `ViewExt` stays available on `Text` without conflict.

`.bold(true)` requests the platform's bold face for that font rather than a fixed weight, so a body text style resolves to semibold on Apple platforms. Use `.weight(font::FontWeight::Bold)` when you want an exact weight of 700 on every backend. `.monospaced(true)` requests the platform's fixed-pitch design while preserving the slot, size, and weight.

## Color and alignment

`Text::color` and `Text::background_color` accept `impl IntoSignal<Color>`: a palette constructor, an sRGB value, a theme color token, or a signal of one:

```rust
use waterui::prelude::*;

fn status(accent: &Binding<Color>) -> impl View {
    vstack((
        text("Error message").color(Color::red()),
        text("Success").color(Color::green()),
        text("Highlighted").background_color(Color::yellow()),
        text("Themed").color(accent.clone()),
    ))
}
```

The palette constructors follow Material color names: `red`, `pink`, `purple`, `deep_purple`, `indigo`, `blue`, `light_blue`, `cyan`, `teal`, `green`, `light_green`, `lime`, `yellow`, `amber`, `orange`, `deep_orange`, `brown`, `grey`, and `blue_grey`.

Prefer theme tokens in product UI so colors track light mode, dark mode, and custom palettes. `.foreground(..)` sets the inherited foreground color for a subtree, and `.muted()` is shorthand for `.foreground(MutedForeground)`:

```rust
use waterui::prelude::*;
use waterui::theme::color::{Accent, MutedForeground};

fn labelled(caption: Str) -> impl View {
    vstack((
        text("Continue").foreground(Accent),
        text(caption).caption().foreground(MutedForeground),
        text("Last synced just now").caption().muted(),
    ))
}
```

`.color(Accent)` colors only that `Text`'s runs without changing the surrounding subtree. See [the styling chapter](11-styling.md) for the full list of color tokens.

`.text_align(..)` controls paragraph alignment for multi-line text and accepts a signal:

```rust
use waterui::prelude::*;

fn centered_paragraph(body: &Binding<String>) -> impl View {
    text(body.clone()).text_align(HorizontalAlignment::Center)
}
```

## Decorations and selection

`.underline(..)`, `.strikethrough(..)`, and `.italic(..)` on `Text` all take `impl IntoSignal<bool>`, so decorations toggle in place without rebuilding the view:

```rust
use waterui::prelude::*;

fn task_row(completed: &Binding<bool>, highlighted: &Binding<bool>) -> impl View {
    vstack((
        text("Ship release notes").strikethrough(completed.clone()),
        text("View changelog").underline(highlighted.clone()),
    ))
}
```

Static text is non-selectable by default so taps and drags pass through to surrounding buttons, list rows, and gesture recognizers. Opt in to read-only selection and copy on a single `Text` with `.selectable(..)`, or across a subtree with `ViewExt::text_selectable(..)` (which installs the `TextSelectable` environment plugin).

Both methods accept `impl IntoSignal<bool>`. An explicit `.selectable(..)` on a leaf overrides an enclosing `.text_selectable(..)`, and a nested `.text_selectable(..)` replaces an outer one:

```rust
use waterui::prelude::*;

fn diagnostics(error_code: Str, allow_copy: &Binding<bool>) -> impl View {
    vstack((
        text("Diagnostics").selectable(false),
        text(error_code),
    ))
    .text_selectable(allow_copy.clone())
}
```

## Concatenating and composing

You can concatenate `Text` values with `+` and `+=`, and each side keeps its own styling:

```rust
use waterui::prelude::*;

fn name_row(name: &Binding<String>) -> impl View {
    text("Name: ").bold(true) + text(name.clone())
}
```

The right-hand side takes any `IntoText`, including reactive signals and catalog keys, so concatenated text stays reactive and localized.

When you need explicit multi-run control, build a `StyledStr` chunk by chunk. Each chunk pairs a string with a `Style` holding font, foreground, background, italic, underline, and strikethrough:

```rust
use waterui::prelude::*;
use waterui::text::StyledStr;
use waterui::text::styled::Style;

fn intro() -> impl View {
    let mut styled = StyledStr::empty();
    styled.push("Bold intro: ", Style::default().bold(true));
    styled.push("normal continuation", Style::default());
    text(styled)
}
```

`StyledStr::on_tap(payload, handler)` attaches a tap action to a styled run. The payload is `impl IntoSignal<E>` and is read when the tap fires, so a `Binding` payload reports its current value rather than the value at construction time.

## Markdown and math

Markdown rendering is opt-in through the `flow-markdown` feature because it pulls in a CommonMark parser (`pulldown-cmark`) and a tree-sitter Markdown grammar:

```toml
waterui = { version = "0.6", features = ["flow-markdown"] }
```

Pick the entry point that fits your content: inline styling inside a single `Text`, a full laid-out document, or a live stream.

### Inline: `StyledStr::from_markdown`

Parses emphasis, strong text, strikethrough, inline code, and headings into a single `StyledStr`. Block breaks collapse into blank lines with no container layout, so it works anywhere a `Text` fits (labels, table cells, or compact rows):

```rust
use waterui::prelude::*;
use waterui::text::StyledStr;

fn release_note() -> impl View {
    text(StyledStr::from_markdown("**Bold** and *italic* with `code`"))
}
```

### Block: `RichText`

`RichText::from_markdown` parses a document into `RichTextElement` blocks (paragraphs, headings, lists, task items, quotes, images, links, code blocks, and tables) and lays them out as real views. Tables get per-column alignment and shared column widths across rows. Fenced code blocks render through the `code` widget. Images require the `image` feature on `waterui`; without it, Markdown images render nothing and log a contract violation:

```rust
use waterui::prelude::*;
use waterui::widget::RichText;

fn changelog(source: &str) -> impl View {
    RichText::from_markdown(source)
}
```

For static Markdown bundled with your crate, `include_markdown!` reads the file at compile time relative to the calling source file and expands to `RichText::from_markdown(include_str!(...))`. Call it bare from the prelude:

```rust,ignore
use waterui::prelude::*;

fn about() -> impl View {
    include_markdown!("../docs/about.md")
}
```

### Streaming: `flow_markdown`

When Markdown arrives incrementally, such as an assistant reply or a live log, `flow_markdown` re-parses with tree-sitter and patches only the affected blocks in a reactive list instead of rebuilding the whole document. Both the source and `.configuration(..)` accept signals (`impl IntoSignal<Str>` and `impl IntoSignal<FlowMarkdownConfig>`), and a bare `FlowMarkdownConfig` is already a constant signal:

```rust
use std::time::Duration;
use waterui::prelude::*;
use waterui::widget::FlowMarkdownConfig;

fn assistant_reply(source: &Binding<Str>) -> impl View {
    let config = FlowMarkdownConfig::default()
        .stream(FlowStreamMode::AppendOnly)
        .preset(FlowAnimationPreset::AssistantDefault)
        .token_fade_in(Some(Animation::ease_out(Duration::from_millis(180))));
    flow_markdown(source.clone()).configuration(config)
}
```

You can also chain `.preset(..)`, `.stream(..)`, `.override_animation(kind, policy)`, `.max_pending_bytes(..)`, `.table_policy(..)`, and `.token_fade_in(..)` directly on `FlowMarkdown`. `FlowAnimationPreset` has three variants: `AssistantDefault`, `Minimal`, and `None`. `FlowElementKind` covers `Text`, `Heading`, `ListItem`, `Quote`, `CodeBlock`, `Table`, `Image`, `Link`, and `Hr`, and `FlowAnimationPolicy` is `None`, `Fade(Animation)`, or `Typewriter { cps, batch_ms, fade_in }` (where `fade_in` is `Option<Animation>`).

### Mathematical formulas

Formula typesetting comes from `waterui-math` and is re-exported at `waterui::math`. Enable `math` for standalone LaTeX views, or `markdown-math` (which implies `flow-markdown` and `math`) so `$…$` and `$$…$$` inside `RichText` and `FlowMarkdown` render as typeset math instead of plain dollar signs. Both features stay outside `waterui`'s `all` feature set because they bundle an OpenType `MATH` layout engine, a LaTeX parser, MathCAT accessibility speech rules, and the `STIX Two Math` font:

```toml
waterui = { version = "0.6", features = ["math", "markdown-math"] }
```

`waterui::math::view::Math` takes any `impl IntoSignal<Str>` of LaTeX source, lays it out against an OpenType `MATH` table, draws it through `Canvas`, and publishes spoken math text to assistive technology:

```rust
use waterui::math::view::Math;
use waterui::prelude::*;

fn quadratic_formula(source: &Binding<Str>) -> impl View {
    vstack((
        Math::new(r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}")
            .display()
            .font_size(24.0),
        Math::new(source.clone()).inline(),
    ))
}
```

Use `.display()` for block equations, `.inline()` for text-style formulas, `.font_size(f32)` to set the em size, `.font_family(..)` to pick another installed OpenType `MATH` font, and `.color(..)` to override the foreground color.

## Syntax highlighting and code blocks

The `highlight` feature is on by default. It provides `DefaultHighlighter` (backed by `syntect`), `highlight_text`, and the `code` widget. `highlight_text` turns source into a `StyledStr` using the palette for the color scheme you pass:

```rust
use waterui::prelude::*;
use waterui::text::highlight::{DefaultHighlighter, Language, highlight_text};

fn code_view(source: &str) -> impl View {
    let mut highlighter = DefaultHighlighter::new(ColorScheme::Dark);
    text(highlight_text(Language::Rust, source, &mut highlighter))
        .font(font::Font::from(font::Body).monospaced(true))
}
```

`Language` covers 38 languages plus `Plaintext`, including Rust, Swift, Kotlin, Python, TypeScript, and Zig. It implements `FromStr` with aliases such as `c++`, `objc`, `shell`, and `yml`. The `Language` enum, `Highlighter` trait, and `HighlightChunk` exist even when `highlight` is disabled, so apps bringing their own highlighter keep the same vocabulary.

For a complete code block with a language header, themed surface, and copy button, use `code(language, content)` (or `Code::new`). `Code` delegates rendering to `NativeBackend` via `CodeConfig`, so each backend draws it natively and component crates (such as a Mermaid renderer) can intercept specific fence info tokens with a hook targeting `CodeConfig`:

```rust
use waterui::prelude::*;
use waterui::text::highlight::Language;
use waterui::widget::code;

fn snippet(source: &Binding<Str>, copied: &Binding<bool>) -> impl View {
    vstack((
        code(Language::Rust, "fn main() {}"),
        code("rust", source.clone()).on_copied({
            let copied = copied.clone();
            move |_| copied.set(true)
        }),
    ))
}
```

`language` takes any `impl Into<CodeLanguage>`: a typed `Language` or a raw string token such as `"rust"` or `"mermaid"`. Unknown tokens never panic; they render as `Language::Plaintext`, keep the original token in `CodeConfig::info`, and display that token in the header. `content` takes `impl IntoSignal<Str>`, so passing a `Binding<Str>` or `Computed<Str>` re-highlights in place without `watch` and follows changes to `CurrentColorScheme`.

The copy button writes to the system clipboard on Windows, Linux, macOS, iOS, Android, and the web. `Code` stays silent after copying unless you attach `.on_copied(|env| ..)` to notify the user. Inside Markdown (`RichText` and `FlowMarkdown`), code blocks automatically wire into the `CodeCopyFeedback` environment plugin, which `.snackbar_host()` installs when the default `snackbar` feature is enabled (see [overlays](10-overlays.md)).

## Quick reference

| Method / Function | Purpose |
|---|---|
| `text("...")` | Static text; `&'static str` is localized |
| `text!("Count: {n}")` | Reactive, localized text capturing `n` |
| `Text::display(sig)` | Render any `Signal<Output: Display>` |
| `Text::format(v, fmt)` | Formatted text through a `Formatter` |
| `.title()` / `.headline()` / `.subheadline()` / `.body()` / `.caption()` / `.footnote()` | Apply a theme font token |
| `.font(f)` | Apply a `Font` or token on `Text`, or set `DefaultFont` on a container |
| `.font_size(pt)` / `.weight(w)` / `.bold(sig)` / `.monospaced(sig)` | Direct reactive font overrides |
| `.italic(sig)` / `.underline(sig)` / `.strikethrough(sig)` | Toggle decorations reactively |
| `.selectable(sig)` / `view.text_selectable(sig)` | Opt in to read-only selection and copy on a leaf or subtree |
| `.color(c)` / `.background_color(c)` | Text foreground / background (accept signals) |
| `.text_align(a)` | Paragraph alignment for multi-line text |
| `.line_limit(n)` / `.unlimited_lines()` | Cap lines (plain count, `NonZeroUsize`, or a signal; `unlimited_lines()` lifts the cap) |
| `code(lang, src)` | Native-backed highlighted code block (`highlight` feature) |
| `RichText`, `include_markdown!`, `flow_markdown` | Inline, block, and streaming Markdown (`flow-markdown` feature) |
| `waterui::math::view::Math` | Standalone LaTeX formula rendering (`math` feature; `markdown-math` for Markdown) |

Next, [the layout chapter](02-layout.md) covers stacks, frames, grids, and scroll views for arranging text and other views on screen.
