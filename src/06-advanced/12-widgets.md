# Home-screen widgets

> **In this chapter, you will:**
> - Declare a home-screen widget with `#[waterui::widget]` and read its family, size, and shared store from `WidgetContext`
> - Author snapshots with `use waterui::widgets::prelude::*;`, and see why an app `View` fails to compile there
> - Build dated `Timeline` entries, live `DateText` clocks, and reload policies
> - Persist data across app and extension processes with `WidgetStore`, `shared_store`, and `reload`
> - Handle taps with `link` and `#[waterui::widget_intent]` actions

A home-screen widget does not run inside your app process. The operating system asks a separate extension process for a snapshot, caches it, and draws it later, often hours after your code ran. A `View` is a live tree tied to reactive signals and native views, neither of which can cross that process boundary. Instead, a widget function returns plain, resolved snapshot values, and the platform renders them through its native widget toolkit.

The authoring surface lives in `waterui::widgets`, behind the `widgets` Cargo feature:

```toml
[dependencies]
waterui = { version = "0.6", features = ["widgets"] }
```

## Platform support

The `water` CLI packages widgets as a WidgetKit extension on Apple platforms:

- macOS, iOS, and the iOS Simulator are supported on ARM64; Intel Apple targets are rejected.
- Packaging requires a macOS host because the CLI compiles the generated Swift sources with `swiftc` and signs the extension with `codesign`.
- Lock-screen accessory families (`accessoryCircular`, `accessoryRectangular`, and `accessoryInline`) are rejected when packaging for macOS; the build fails naming each offending widget kind and family.
- The extension inherits your app's deployment target, with a minimum floor of 26.0 on macOS and iOS (or higher if set under `[apple.deployment-targets]` in `Water.toml`).
- `water` automatically provisions an App Group container (`group.<bundle_id>`, recorded under `WaterUIWidgetAppGroup` in `Info.plist`) on both the host app and the extension so `WidgetStore` shares data between them.

On Android, `WidgetStore::shared()` resolves app-private storage (`<filesDir>/waterui-widgets`) and `reload` targets `AppWidgetManager`, though automatic extension packaging is currently Apple-only. On Windows, Linux, and the web, `#[waterui::widget]` functions compile cleanly without generating an extension.

## A first widget

Attach `#[waterui::widget]` to a free function. The function takes either no parameters or a single `WidgetContext` (by value or by reference) and returns any `IntoTimeline`. Every `WidgetContent` implements `IntoTimeline` as a single-entry timeline dated now; you can also return a `TimelineEntry` or a full `Timeline`.

```rust
#[waterui::widget(name = "Steps", description = "Today's step count")]
fn steps() -> impl waterui::widgets::WidgetContent {
    use waterui::widgets::prelude::*;

    vstack((
        text("Steps").headline(),
        text("6,241").large_title(),
    ))
    .alignment(HorizontalAlignment::Leading)
}
```

Keep widget imports cleanly separated from app view imports:
- `waterui::widgets::*` exports only collision-free widget-specific types (`WidgetContext`, `WidgetFamily`, `WidgetContent`, `WidgetStore`, `Timeline`, `TimelineEntry`, `Date`, `ReloadPolicy`, `shared_store`, `reload`, `reload_all`, and similar), so you can glob-import it right beside `use waterui::prelude::*;` at the top of an application file.
- `waterui::widgets::prelude::*` exports the widget authoring vocabulary (`vstack`, `hstack`, `zstack`, `text`, `spacer`, `image_system`, `Color`, `Font`, `WidgetExt`, `HorizontalAlignment`, and peers). Import it inside a dedicated widget module or inside your `#[waterui::widget]` function body so its `text`, `vstack`, and `Color` do not collide with `waterui::prelude::*`.

The `#[waterui::widget]` attribute accepts four arguments:

| Argument | Required | Meaning |
| --- | --- | --- |
| `name = "..."` | yes | Title shown in the widget gallery |
| `description = "..."` | yes | Subtitle shown in the widget gallery |
| `kind = "..."` | no | WidgetKit configuration kind; defaults to the function name |
| `families = [systemSmall, ...]` | no | Supported families; defaults to `systemSmall`, `systemMedium`, `systemLarge` |

`families` takes bare `WidgetFamily` case names: `systemSmall`, `systemMedium`, `systemLarge`, `systemExtraLarge`, `accessoryCircular`, `accessoryRectangular`, and `accessoryInline`. An empty list, unknown name, or duplicate argument fails at compile time.

## The closed content surface

`WidgetContent` is implemented only by the widget schema's node types, strings, and `Date`, so nothing outside this closed set can enter a snapshot:

| Constructor | Node | Notes |
| --- | --- | --- |
| `text(..)` | `Text` or `DateText` | `&'static str` is localized; `String` / `Str` is verbatim; `Date` yields a live `DateText` (`.relative()`, `.offset()`, `.timer()`, `.date()`, `.time()`). Styled with `.large_title()`, `.title()`, `.headline()`, `.body()`, `.caption()`, `.bold(bool)`, `.foreground(Color)` / `.color(Color)`, `.font(..)`, `.line_limit(..)` |
| `image_system(..)` / `image_data(..)` (or `Image::system` / `Image::data`) | `Image` | SF Symbol name or encoded PNG bytes; `.foreground(Color)` / `.color(Color)` tints template images |
| `vstack` / `hstack` / `zstack` | `Stack` | `.spacing(..)`; `.alignment(..)` on `VStack`/`HStack`, `.horizontal_alignment(..)` and `.vertical_alignment(..)` on `ZStack` |
| `spacer()` / `spacer_min(f32)` | `Spacer` | Flexible space inside a stack |
| `Shape::circle()`, `rectangle()`, `rounded_rectangle(r)`, `capsule()`, `ellipse()` | `Shape` | `.fill(Color)` |
| `fill(color)` or a `Color` | `Color` | Paints its bounds |
| `link(url, content)` | `Link` | Opens a URL when tapped |
| `intent(&action, content)` | `Intent` | Executes a declared `WidgetIntent` when tapped |

Every `WidgetContent` node also implements `WidgetExt`, which mirrors `ViewExt` with `.padding()`, `.padding_with(EdgeInsets::...)`, `.padding_horizontal(..)`, `.padding_vertical(..)`, `.width(..)`, `.height(..)`, `.size(..)`, `.min_width(..)`, `.max_width(..)`, `.min_height(..)`, `.max_height(..)`, `.alignment(..)`, `.background(..)` (lifted into WidgetKit's container background at the widget root), and `.a11y_label(..)`.

Colors are `Color::srgb(r, g, b)`, `Color::srgb_u8(r, g, b)`, or the appearance-aware semantic colors `Color::PRIMARY`, `Color::SECONDARY`, and `Color::ACCENT`. Fonts use `Font::style(FontStyle::...)` (or the `.headline()` / `.large_title()` shorthands on `Text`) or `Font::system(size, FontWeight::...)`.

Stack children accept a tuple of up to 12 `WidgetContent` values, or a `Vec`, fixed array, or `Option` of a single content type. An `Option` implements `WidgetChildren` (zero or one child), not `WidgetContent`, so it cannot sit inside a tuple directly. When children vary by type or condition, call `.into_node()` on each and collect them into a `Vec<Node>`:

```rust
use waterui::widgets::prelude::*;

#[waterui::widget(name = "Steps by language", description = "Today's step count, translated")]
fn translated_steps(context: &WidgetContext) -> impl WidgetContent {
    let rows = ["今日の歩数", "오늘 걸음", "今日步数"]
        .map(|label| text(label).font(Font::system(13.0, FontWeight::Medium)));
    let mut children = vec![
        text(String::from("6,241"))
            .large_title()
            .into_node(),
    ];
    if context.display_size().width > 150.0 {
        children.push(vstack(rows).spacing(4.0).into_node());
    }
    vstack(children).spacing(8.0).padding()
}
```

### Why an app `View` fails to compile

Nothing in `waterui::prelude` implements `WidgetContent`. Passing an app `Text`, `Button`, or `VStack` into a widget fails at compile time with a diagnostic naming the disallowed type, listing the admitted widget node kinds, and pointing you to `waterui::widgets::prelude::*`. Unsupported views fail at compile time instead of being silently dropped by the extension.

## Choosing layout per family

`WidgetContext` reports what the host knows when requesting a timeline: `family()` returns the `WidgetFamily`, `display_size()` returns a `Size` (`width` and `height` in `f64` points), and `shared_store()` returns the `WidgetStore`. Because `WidgetFamily` is `#[non_exhaustive]`, match arms need a wildcard fallback. Convert differing branch types to `Node` with `.into_node()`:

```rust
use waterui::widgets::prelude::*;

#[waterui::widget(
    name = "Next event",
    description = "What is coming up",
    families = [systemSmall, systemMedium, accessoryInline]
)]
fn next_event(context: WidgetContext) -> Node {
    match context.family() {
        WidgetFamily::AccessoryInline => text("Design review at 15:00").into_node(),
        _ => hstack((
            image_system("calendar")
                .foreground(Color::ACCENT)
                .a11y_label("Calendar"),
            vstack((
                text("Design review").headline(),
                text("15:00").foreground(Color::SECONDARY),
            ))
            .alignment(HorizontalAlignment::Leading),
        ))
        .spacing(8.0)
        .padding()
        .into_node(),
    }
}
```

Because this widget declares `accessoryInline`, packaging an app that links it for macOS will fail; keep lock-screen families on iOS-only widgets or gate them with `#[cfg(target_os = "ios")]`.

## Timelines, live dates, and reload policies

Widgets cannot animate arbitrarily or hold live signals between runs. Instead, you return a `Timeline` of dated `TimelineEntry` snapshots paired with a `ReloadPolicy`, and use `DateText` (`text(date).relative()`, `.timer()`, `.offset()`, `.date()`, or `.time()`) whenever the host should keep a countdown or relative timestamp ticking without waking your Rust code:

- `TimelineEntry::new(date, content)` creates one entry. `date` accepts `Date`, `SystemTime`, or an `f64` Unix timestamp.
- `Timeline::new(entries)` takes anything converting into `Vec<TimelineEntry>`, and `.policy(...)` sets the reload policy. Always provide at least one entry; an empty timeline is rejected by the extension.
- `Date::now()`, `Date::unix_timestamp(seconds)`, and `Date + Duration` / `Date - Duration` construct instants.
- `ReloadPolicy::AtEnd` (default) asks for a fresh timeline after the final entry's date passes, `ReloadPolicy::Never` keeps the timeline indefinitely until your app calls `reload`, and `ReloadPolicy::After { date }` requests a refresh after a specific instant.

```rust
use std::time::Duration;

use waterui::widgets::prelude::*;

fn forecast(label: &'static str, updated: Date) -> impl WidgetContent {
    vstack((
        text("Forecast").foreground(Color::SECONDARY),
        text(label).headline(),
        spacer(),
        text(updated).relative().caption(),
    ))
    .alignment(HorizontalAlignment::Leading)
    .padding()
}

#[waterui::widget(name = "Forecast", description = "Three hours ahead")]
fn forecast_widget() -> Timeline {
    let now = Date::now();
    Timeline::new([
        TimelineEntry::new(now, forecast("Sunny", now)),
        TimelineEntry::new(now + Duration::from_secs(3600), forecast("Cloudy", now)),
        TimelineEntry::new(now + Duration::from_secs(7200), forecast("Rain", now)),
    ])
    .policy(ReloadPolicy::After {
        date: now + Duration::from_secs(10_800),
    })
}
```

The widget function runs in the extension process whenever the OS asks for a timeline, snapshot, or placeholder (the latter two display the first entry). Its return value serializes across the FFI boundary to SwiftUI.

## Shared state and reload

Because the app and its widget extension run in separate processes, they communicate through `WidgetStore`, a JSON key-value store backed by atomic write-and-rename files in the shared container:

- Inside a widget function, call `context.shared_store()` and read values with `store.get::<T>(key)` (returning `Option<T>`) or `store.try_get::<T>(key)` (distinguishing missing keys from I/O or JSON errors).
- Inside your app, open the same container with `waterui::widgets::shared_store()?`, write values with `store.set("steps", &6_241_u32)?`, and ask the OS to refresh visible widgets with `waterui::widgets::reload("steps")` (matching the widget's `kind`) or `waterui::widgets::reload_all()`.

```rust
use waterui::widgets::{WidgetContext, WidgetContent, WidgetStoreError};

#[waterui::widget(name = "Daily steps", kind = "steps", description = "Steps synced from the app")]
fn daily_steps(context: &WidgetContext) -> impl WidgetContent {
    use waterui::widgets::prelude::*;

    let steps: u32 = context.shared_store().get("steps").unwrap_or(0);
    vstack((
        text("Steps").headline(),
        text(format!("{steps}")).large_title(),
    ))
    .alignment(HorizontalAlignment::Leading)
    .padding()
}

fn record_steps(total: u32) -> Result<(), WidgetStoreError> {
    let store = waterui::widgets::shared_store()?;
    store.set("steps", &total)?;
    waterui::widgets::reload("steps");
    Ok(())
}
```

## Taps and intents

A `link(url, content)` region opens a URL when tapped (invalid URLs fail loudly in the extension). To execute Rust code in the extension without launching the app, declare a `WidgetIntent`.

Put `#[waterui::widget_intent]` on a concrete (non-generic) struct or enum. The macro derives `Serialize` and `Deserialize` through `waterui::widgets::serde` so your crate needs no `serde` dependency of its own, and registers the type as a Swift `AppIntent`. Implement `WidgetIntent` on the type: `perform(self, store: &WidgetStore)` runs synchronously in the extension with both the action's fields and direct access to the shared `WidgetStore`:

```rust
use waterui::widgets::prelude::*;

#[waterui::widget_intent(name = "Mark done", kind = "mark-done")]
struct MarkDone {
    task: u32,
}

impl WidgetIntent for MarkDone {
    fn perform(self, store: &WidgetStore) {
        if let Err(error) = store.set(&format!("task_{}_done", self.task), &true) {
            waterui::log::error!(task = self.task, %error, "failed to save widget task state");
        }
    }
}

#[waterui::widget(name = "Task", description = "Complete a task")]
fn task() -> impl WidgetContent {
    hstack((
        text("Write the report"),
        spacer(),
        intent(
            &MarkDone { task: 7 },
            image_system("checkmark.circle").a11y_label("Mark done"),
        ),
    ))
    .spacing(8.0)
    .padding()
}
```

`#[waterui::widget_intent]` accepts `name` (required), `kind` (defaults to the type name; set it explicitly to avoid collisions and keep it stable, since the generated Swift type name hashes the kind with SHA-256), and `description` (defaults to `name`). Only types attributed with `#[waterui::widget_intent]` implement `DeclaredWidgetIntent` and compile inside `intent(...)`.

## What `water` generates

You never maintain an Xcode extension target by hand. When `water` builds or packages an Apple app, it inspects the `waterui_meta_widget_*` and `waterui_meta_intent_*` records emitted into your crate's artifact:

- If no widget records exist, no extension is generated.
- Otherwise, `water` generates the `WidgetBundle` entry point and `AppIntent` wrappers, compiles them alongside `waterui-widgets`'s SwiftUI sources into an `.appex`, configures the shared App Group entitlement and `WaterUIWidgetAppGroup` key on both bundles, and signs the extension inside the app's `PlugIns` directory.
- The extension links the same Rust library as your app (static archive in packaged builds, shared runtime library in development builds) so the exported `waterui_widget_*` and `waterui_intent_*` symbols resolve directly.

Build and package with the standard commands from [CLI](../01-getting-started/01-cli.md) and [Packaging](../07-tools/07-packaging.md).

## See also

- [Platforms](../01-getting-started/05-platforms.md) for platform support tiers
- [Plugins](07-plugins.md) for other ways to extend an app with native capabilities
- [Embedding](13-embedding.md) for hosting WaterUI inside an existing native app
