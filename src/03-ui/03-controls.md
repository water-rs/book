# Buttons and controls

> **In this chapter, you will:**
> - Give every control a semantic `Label`, customize its icon, and hide it visually without losing accessibility
> - Wire button actions to reactive state, single-flight async work with `.pending()`, and keyboard shortcuts
> - Scale controls individually with `.size()` or across a subtree with `.control_size()`, and attach `.tooltip()` hints
> - Use `Toggle` (including mixed-state checkboxes), `Slider`, `Stepper`, `TextField`, `progress`, and `loading`
> - Disable single controls or entire subtrees reactively with `.disabled()`

Every WaterUI control starts with a semantic label, configures itself through builder methods, and connects to state through a reactive binding or an action handler.

![WaterUI controls preview with buttons toggle slider stepper and progress](../assets/visuals/03-ui/controls-input-sample.png)

*A Hydrolysis preview of WaterUI controls rendered from real bindings. [Example source](https://github.com/water-rs/book/tree/main/examples/book-visuals).*

All of the free functions in this chapter (`button`, `toggle`, `slider`, `stepper`, `field`, `label`, `progress`, `loading`) and their types (`Button`, `ButtonStyle`, `Toggle`, `ToggleStyle`, `Slider`, `Stepper`, `TextField`, `TextFieldStyle`, `Label`, `LabelDisplayMode`, `ControlSize`, `Progress`, `Shortcut`) live in `waterui::prelude`.

## Labels come first

A control's label is semantic data, not decoration. Screen readers, voice control, command palettes, and `waterui-testing` queries all identify controls by their label, so every constructor puts it first.

Anything implementing `IntoLabel` works: `&'static str`, `String`, `Str`, `Text`, `StyledStr`, a `Binding` or `Computed` of those, or a `Label`:

```rust
use waterui::prelude::*;

fn save_button() -> impl View {
    button("Save").action(|| {})
}
```

Because `text!` returns a `Text`, a reactive button title needs no `watch`:

```rust
use waterui::prelude::*;

fn tap_counter(taps: &Binding<i32>) -> impl View {
    let title = taps.clone();
    button(text!("Taps: {title}"))
        .action(|State(taps): State<Binding<i32>>| *taps.get_mut() += 1)
        .state(taps)
}
```

To attach an icon to a label, call `label(...)` and chain `.icon(...)`. `.icon(...)` accepts any `View + Clone` (an icon glyph from a crate such as `waterui-icons-lucide` or `waterui-icons-material-icon`, an `SfSymbol` on Apple platforms, or any small composed view). `.trailing()` moves the icon after the text (`.leading()` is the default), and `.spacing(...)` and `.font(...)` adjust the layout:

```rust
use waterui::prelude::*;

fn add_button() -> impl View {
    let glyph = text("+").bold(true);
    button(label("Add item").icon(glyph)).action(|| {})
}
```

`Label::new(spoken_text, content)` is the general constructor for cases where the spoken label and visual content differ. It takes the semantic text assistive technology reads, paired with a builder closure returning the visual view (a closure because controls in virtualized containers may realize their label more than once):

```rust
use waterui::prelude::*;

fn account_button() -> impl View {
    button(Label::new("Verified account", || {
        hstack((
            text("Account"),
            Circle.fill(Color::green()).size(8.0, 8.0),
        ))
    }))
    .action(|| {})
}
```

`.icon()`, `.leading()`, `.trailing()`, `.spacing()`, and `.font()` apply only to semantic labels constructed with `label(...)`; calling them on a `Label::new` label panics. Style custom content inside the closure passed to `Label::new` instead. See [the icons chapter](12-icons.md) for icon packs and platform symbols.

### Hiding a label without losing it

`.hide_label()` collapses the visible label while keeping the semantic text in the accessibility tree and test queries. Use it when adjacent layout or an icon already communicates the control's meaning. It is available on `Button`, `Toggle`, `Slider`, `Stepper`, `TextField`, `Picker`, and other labeled controls:

```rust
use waterui::prelude::*;

fn rating_row(rating: &Binding<f64>) -> impl View {
    hstack((
        text("Rating"),
        slider("Rating", rating).hide_label(),
    ))
}
```

`LabelDisplayMode` names all five presentations: `Automatic`, `TitleAndIcon`, `TitleOnly`, `IconOnly`, and `Hidden` (`.hide_label()` is shorthand for `Hidden`). Set a mode on one control with `.label_style(...)`, or scope it across a subtree with `.install(LabelDisplayMode::...)`:

```rust
use waterui::prelude::*;

fn toolbar() -> impl View {
    hstack((
        button(label("Search").icon(text("?"))).action(|| {}),
        button(label("Add").icon(text("+"))).action(|| {}),
    ))
    .install(LabelDisplayMode::IconOnly)
}
```

An explicit `.label_style(...)` on a control overrides an enclosing scope. `IconOnly` hides the title only when the label has an icon; a text-only label keeps rendering its title.

### Two constructors per control

`Button::new`, `Slider::new`, and `Stepper::new` take a finished `Label`, while `button(...)`, `slider(...)`, and `stepper(...)` take any `IntoLabel`. `Toggle::new` and `TextField::new` accept `impl IntoLabel` directly, so `toggle(...)` and `field(...)` are shorter spellings of the same call. Prefer the lowercase free functions unless you already hold a `Label`.

### Control size

`ControlSize` (`ExtraSmall`, `Small`, `Medium`, `Large`, `ExtraLarge`) scales a control's height, padding, corner radius, and icon size together as one semantic choice. Eight controls accept `.size(ControlSize)`: `Button`, `Toggle`, `Menu`, `Slider`, `Picker`, `Stepper`, `TextField`, and `DatePicker`.

Call `ViewExt::control_size(ControlSize)` on a container to set an ambient size for its subtree. Descendant controls inherit that size unless they pass an explicit `.size(...)`; when neither is set, `Slider` defaults to `ExtraSmall` and the other seven default to `Small`:

```rust
use waterui::prelude::*;

fn compact_toolbar(enabled: &Binding<bool>, count: &Binding<i32>) -> impl View {
    hstack((
        button("Apply").action(|| {}),
        toggle("Auto", enabled),
        stepper("Count", count),
        button("Publish").size(ControlSize::Large).action(|| {}),
    ))
    .control_size(ControlSize::Small)
}
```

## Tooltips

Attach `.tooltip(...)` (any `impl IntoText`) to any view to show a hover, focus, or long-press hint without affecting layout. Passing an empty string suppresses the tooltip, so a reactive signal can hide or update it in place:

```rust
use waterui::prelude::*;

fn refresh_button() -> impl View {
    button(label("Refresh").icon(text("R")))
        .label_style(LabelDisplayMode::IconOnly)
        .action(|| {})
        .tooltip("Reload data from server")
}
```

## Button

### Simple action

A freshly constructed `button("...")` has no action and does not implement `View` until you attach `.action(...)` or `.action_async(...)`:

```rust
use waterui::prelude::*;

fn dismiss() -> impl View {
    button("Dismiss").action(|| {
        // Handle click.
    })
}
```

### Reactive state via `.state()` and `State<T>`

Action closures receive state by environment extraction rather than moving clones into every closure. Attach a binding with `.state(&value)` and extract it as `State<T>`:

```rust
use waterui::prelude::*;

fn increment(counter: &Binding<i32>) -> impl View {
    button("Increment")
        .action(|State(count): State<Binding<i32>>| {
            *count.get_mut() += 1;
        })
        .state(counter)
}
```

`get_mut()` returns a write-back guard that notifies watchers on drop, so read-modify-write fits in one statement.

Chain `.state()` once per value needed. Parameters of the same type bind positionally: the first `.state()` feeds the first parameter of that type, the second feeds the second:

```rust
use waterui::prelude::*;

fn discard_button(draft: &Binding<Str>, is_dirty: &Binding<bool>) -> impl View {
    button("Discard")
        .action(|State(draft): State<Binding<Str>>, State(dirty): State<Binding<bool>>| {
            draft.set(Str::default());
            dirty.set(false);
        })
        .state(draft)
        .state(is_dirty)
}
```

`.state()` is a `ViewExt` method, so it wraps the button in a generic view that no longer exposes button-specific builders: call it after `.action()`, `.style()`, `.size()`, and `.keyboard_shortcut()`.

### Owned state types with `#[state]`

`State<T>` wraps foreign types such as `Binding<T>`. Mark your own `Clone` types with `#[state]` so handlers take them bare without `State<...>`:

```rust
use waterui::prelude::*;

#[state]
#[derive(Clone)]
struct Editor {
    draft: Binding<Str>,
    saved: Binding<bool>,
}

fn save(editor: Editor) {
    editor.saved.set(true);
    waterui::log::debug!(len = editor.draft.snapshot().len(), "saved");
}

fn save_button(editor: &Editor) -> impl View {
    button("Save").action(save).state(editor)
}
```

Once a handler needs more than two or three bindings, group them into a `#[state]` struct, inject it once, and pass named handler functions.

### Environment extraction

Types registered as environment extractors are read directly from the environment with no `.state()` call, such as `NavigationController` inside a navigation stack:

```rust
use waterui::prelude::*;
use waterui::navigation::NavigationController;

fn back_button() -> impl View {
    button("Go back").action(|nav: NavigationController| nav.pop())
}
```

Register your own `Clone` extractor with `waterui::impl_extractor!(MyType)`, or read any installed `Clone` value with `Use<T>`. Environment extractors and `State<T>` parameters mix freely in the same handler. See [the environment chapter](../02-core/03-environment.md).

### Single-flight async actions

`.action_async(...)` spawns the returned future on the local executor and enforces single-flight execution. While the future is running, extra clicks are ignored, the button's interaction state reports disabled, and assistive technology reports busy. Attach `.pending(&Binding<bool>)` (before or after `.action_async`) to mirror the in-flight state into your own binding until the future completes or drops:

```rust
use waterui::prelude::*;

async fn fetch_from_server() -> Str {
    Str::from("payload")
}

fn fetch_button(result: &Binding<Str>, saving: &Binding<bool>) -> impl View {
    button("Fetch data")
        .action_async(|State(result): State<Binding<Str>>| async move {
            result.set(fetch_from_server().await);
        })
        .pending(saving)
        .state(result)
}
```

### Keyboard shortcuts

`.keyboard_shortcut(Shortcut)` binds a key chord directly to a mounted button. The shortcut fires whenever the button is mounted and enabled, respects modal occlusion (such as open dialogs or sheets), and carries over automatically if the `Button` is converted into a menu `Command`:

```rust
use waterui::prelude::*;

fn save_shortcut_button() -> impl View {
    button("Save")
        .keyboard_shortcut(Shortcut::new('s').command())
        .action(|| waterui::log::debug!("saved"))
}
```

`.command()` resolves to Command on Apple platforms and Control elsewhere. See [the menus chapter](09-menus.md) for `ShortcutNamedKey`, modifiers, and menu bar chords.

### Button styles

`ButtonStyle` expresses visual emphasis; each backend renders the matching native or themed presentation:

| Style | Use for |
|---|---|
| `Automatic` | Platform default |
| `Plain` | Low-emphasis actions |
| `Link` | Text links and URL navigation (shows pointing-hand cursor on pointer platforms) |
| `Borderless` | Toolbar buttons with hover and press feedback but no border |
| `Bordered` | Secondary actions |
| `BorderedProminent` | Primary screen action |
| `Glass` | Liquid Glass capsule floating over content |
| `GlassProminent` | Accent-filled Liquid Glass capsule |

On backends without Liquid Glass, `Glass` falls back to bordered and `GlassProminent` to bordered-prominent. Apply styles with `.style(...)` or the shorthands `.plain()`, `.link()`, `.borderless()`, `.bordered()`, and `.bordered_prominent()`:

```rust
use waterui::prelude::*;

fn cta_row() -> impl View {
    hstack((
        button("Continue").bordered_prominent().action(|| {}),
        button("Cancel").bordered().action(|| {}),
        button("Learn more").link().action(|| {}),
        button("Pay").style(ButtonStyle::GlassProminent).action(|| {}),
    ))
}
```

`ButtonStyle` is also a plugin. Installing one on a container sets the default for every button below that does not specify its own style:

```rust
use waterui::prelude::*;

fn toolbar_buttons() -> impl View {
    hstack((
        button("Undo").action(|| {}),
        button("Redo").action(|| {}),
    ))
    .install(ButtonStyle::Borderless)
}
```

To override only the spoken label while keeping the visual text unchanged, chain `.a11y_label(...)` from `ViewExt`. For a custom visual treatment that keeps tap activation, disabled gating, and accessibility intact, implement `CustomButtonStyle` (or `PrimitiveButtonStyle` when you also want to control activation via `ButtonTrigger`) and pass it to `Button::style` or `ViewExt::button_style`. Theme tokens, shapes, and materials used to build custom surfaces are in [the styling chapter](11-styling.md).

## Toggle

`Toggle` edits a `Binding<bool>`. `toggle(label, &binding)` and `Toggle::new(label, &binding)` accept any `IntoLabel`:

```rust
use waterui::prelude::*;

fn settings(wifi: &Binding<bool>, dark_mode: &Binding<bool>) -> impl View {
    vstack((
        toggle("Wi-Fi", wifi),
        Toggle::new("Dark mode", dark_mode).checkbox(),
    ))
}
```

`ToggleStyle` selects `Automatic`, `Switch` (sliding pill), or `Checkbox`, with `.switch()` and `.checkbox()` shorthands. `Automatic` checks for an ambient `ToggleStyle` installed in the environment first, then uses the platform default (`Switch` on iOS and Hydrolysis, `Checkbox` on macOS AppKit). Switch and checkbox report distinct accessibility roles (`SWITCH` vs `CHECKBOX`), which also affects UI tests. A switch with a visible label fills the width offered (label leading, switch trailing); a checkbox or a hidden-label toggle sizes to its content.

For "Select all" or parent checkboxes where only some child items are selected, chain `.mixed(impl IntoSignal<bool>)` on a checkbox. While the signal is `true`, the checkbox draws an indeterminate dash and reports `CheckedState::Mixed` to assistive technology; activating it writes `true` to the bound value:

```rust
use waterui::prelude::*;

fn select_all(all_selected: &Binding<bool>, some_selected: &Binding<bool>) -> impl View {
    toggle("Select all", all_selected)
        .checkbox()
        .mixed(some_selected.clone())
}
```

## Slider

`Slider` selects a numeric value from a range and is generic over `SliderValue` (`f32`, `f64`, and integer types). The default range for floats is `0.0..=1.0`; `.range(...)` and `.step(...)` both accept plain values or reactive signals:

```rust
use waterui::prelude::*;

fn volume_slider(volume: &Binding<f64>) -> impl View {
    slider("Volume", volume).range(0.0..=100.0)
}
```

`.step(n)` snaps increments anchored at the start of the range, and `.value_formatter(...)` formats the live readout shown above the thumb while dragging:

```rust
use waterui::prelude::*;

fn rating_slider(rating: &Binding<f64>) -> impl View {
    slider("Rating", rating)
        .range(0.0..=10.0)
        .step(0.5)
        .value_formatter(|value| Str::from(format!("{value:.1}")))
        .size(ControlSize::Large)
}
```

`.min_value_label(...)` and `.max_value_label(...)` add captions at either end of the track:

```rust
use waterui::prelude::*;

fn brightness_slider(brightness: &Binding<f64>) -> impl View {
    slider("Brightness", brightness)
        .min_value_label("Dark")
        .max_value_label("Bright")
}
```

A slider stretches horizontally to fill its offered width.

## Stepper

`Stepper` adjusts any `StepperValue` (`i32`, `u32`, `i64`, `usize`, and other integer types) with increment and decrement buttons:

```rust
use waterui::prelude::*;

fn item_stepper(count: &Binding<i32>) -> impl View {
    stepper("Items", count).range(1..=10).step(1)
}
```

By default a stepper shows its label and +/- buttons without printing the number inline. Add `.value_formatter(...)` (returning anything convertible to `StyledStr`, including `String` and `Str`) to render the current value next to the buttons without altering the semantic label:

```rust
use waterui::prelude::*;

fn temperature_stepper(temperature: &Binding<i32>) -> impl View {
    stepper("Temperature", temperature)
        .value_formatter(|v| format!("{v}°C"))
        .range(-20..=50)
        .step(5)
}
```

Both `.range(...)` (`impl IntoSignal<RangeInclusive<T>>`) and `.step(...)` (`impl IntoSignal<T>`) accept plain values or signals.

## TextField

`TextField` edits text through either `&Binding<Str>` or `&Binding<StyledStr>` (via the `TextFieldValue` trait). `field(label, &binding)` is shorthand for `TextField::new(label, &binding)`. `.prompt(...)` sets placeholder text shown when empty; keep the label distinct from the prompt because assistive technology announces the label:

```rust
use waterui::prelude::*;

fn username_field(username: &Binding<Str>) -> impl View {
    field("Username", username).prompt("Enter your name")
}
```

Because `TextField::new` and `field` accept both plain and styled bindings directly, rich text editing uses the same constructor:

```rust
use waterui::prelude::*;
use waterui::text::styled::StyledStr;

fn rich_field(value: &Binding<StyledStr>) -> impl View {
    field("Notes", value)
}
```

### Lines, keyboards, capitalization, and submission

`.line_limit(...)` accepts `impl IntoNonZeroUsizeSignal`: a plain count like `.line_limit(4)`, a `NonZeroUsize`, or a signal of `Option<NonZeroUsize>` to toggle the cap in place. Fields default to a single line, and `.unlimited_lines()` removes the cap so Return inserts a line break and the field grows with its content. A zero or negative count panics when the limit is read. A line-limited field rejects edits that would exceed the cap rather than truncating existing text.

`.on_submit(handler)` runs when the user presses Return or Enter in a line-limited field (in an unlimited multi-line field, Return inserts a newline instead). Without `on_submit`, Return bubbles to ancestors.

Input behavior enums live in `waterui::component::text_field` (outside the prelude):

- `.keyboard(KeyboardType)` requests `Text`, `Email`, `URL`, `Number`, `Decimal`, or `PhoneNumber` on platforms with software keyboards.
- `.content_type(ContentType)` declares autofill meaning (`Username`, `Password`, `NewPassword`, `EmailAddress`, `PhoneNumber`, `OneTimeCode`, `PersonName`, `PostalAddress`, `PostalCode`, `CreditCardNumber`) and automatically sets matching defaults for keyboard, capitalization, and autocorrection unless you override them.
- `.autocapitalization(Capitalization)` overrides capitalization with `None`, `Words`, `Sentences`, or `Characters`.
- `.autocorrect(bool)` toggles system autocorrection.
- `.submit_label(SubmitLabel)` sets the software keyboard's Return key label (`Return`, `Done`, `Go`, `Next`, `Search`, `Send`, `Join`, `Continue`).

```rust
use waterui::component::text_field::{Capitalization, ContentType, KeyboardType, SubmitLabel};
use waterui::prelude::*;

fn checkout_fields(
    code: &Binding<Str>,
    recipient: &Binding<Str>,
    price: &Binding<Str>,
    notes: &Binding<Str>,
) -> impl View {
    vstack((
        field("Verification code", code)
            .keyboard(KeyboardType::Number)
            .content_type(ContentType::OneTimeCode)
            .submit_label(SubmitLabel::Done)
            .on_submit(|| waterui::log::debug!("code submitted")),
        field("Recipient", recipient)
            .autocapitalization(Capitalization::Words)
            .autocorrect(false)
            .submit_label(SubmitLabel::Next),
        field("Price", price).keyboard(KeyboardType::Decimal),
        field("Notes", notes)
            .prompt("Delivery instructions")
            .unlimited_lines(),
    ))
}
```

### Field styling

`TextFieldStyle` selects the field's chrome: `Automatic` (the platform or installed theme's default appearance) or `Plain` (a borderless field with no bezel, border, or fill — input, focus, and accessibility behavior are unchanged). Apply it with `.style(TextFieldStyle::Plain)` or the `.plain()` shorthand, or scope a default across a subtree with `.text_field_style(TextFieldStyle::Plain)`:

```rust
use waterui::prelude::*;

fn search_bar(query: &Binding<Str>) -> impl View {
    field("Search", query).plain()
}
```

A plain field suits content-shaped containers such as an in-content search bar or an inline editor inside a list row.

### Selection menu

`.selection_menu(...)` appends custom items (`MenuView`: `Button`, `Command`, `Menu`, `Divider`, or collections of them) to the selected-text menu. Handlers extract `TextSelection` to inspect or edit the live selection at invocation time:

```rust
use waterui::prelude::*;

fn field_with_menu(value: &Binding<Str>) -> impl View {
    field("Snippet", value).selection_menu(button("Uppercase").action(
        |selection: TextSelection| {
            let upper = selection.selected_text().to_uppercase();
            selection.replace(&upper);
        },
    ))
}
```

`TextSelection` exposes `text()`, `range()` (UTF-8 byte offsets), `selected_text()`, `replace(&str)`, `select(range)`, and `styled_value()` for commands that restyle spans. Declare `Option<TextSelection>` when a handler should tolerate backends that do not provide one.

Password entry (`SecureField`), pickers, and validation live in [the forms chapter](04-forms.md).

## Progress and loading

`progress(value)` displays progress from `0.0` to `1.0` and accepts any `impl IntoSignal<f64>`. Its default presentation is a linear bar with a localized label and percentage readout:

```rust
use waterui::prelude::*;

fn download_bar(fraction: &Binding<f64>) -> impl View {
    progress(fraction.clone()).label("Downloading")
}
```

`.circular()` and `.linear()` switch geometry, and `.total(...)` interprets `value` as a count against a total instead of a `0.0..=1.0` fraction:

```rust
use waterui::prelude::*;

fn upload_ring(sent: &Binding<f64>, size: &Binding<f64>) -> impl View {
    progress(sent.clone())
        .total(size.clone())
        .circular()
        .label("Uploading")
}
```

For work with unknown duration, call `loading()` to render the platform's indeterminate spinner:

```rust
use waterui::prelude::*;

fn waiting() -> impl View {
    loading()
}
```

Unlike other controls, `Progress` takes its label via `.label(...)` because it ships with a default one. Linear progress stretches horizontally; circular and loading indicators size to themselves. `.four_color()` switches an indeterminate indicator to the Material four-color cycle.

## Disabling controls

Disabled state is a scoped environment property via `ViewExt::disabled(impl IntoSignal<bool>)`, not a per-control builder:

```rust
use waterui::prelude::*;

fn save_button(is_saving: &Binding<bool>) -> impl View {
    button("Save").action(|| {}).disabled(is_saving.clone())
}
```

`.disabled(...)` installs a `Disabled` scope, blocks hit-testing across the subtree, and reports disabled state to assistive technology. Nested scopes OR-combine so any `true` ancestor keeps descendants disabled, and flipping the signal re-enables controls in place without rebuilding the tree:

```rust
use waterui::prelude::*;

fn audio_panel(locked: &Binding<bool>, muted: &Binding<bool>, volume: &Binding<f64>) -> impl View {
    vstack((
        toggle("Mute", muted),
        slider("Volume", volume),
    ))
    .disabled(locked.clone())
}
```

Menu `Command` values are the one exception because they are data records passed to platform menus rather than mounted subtrees; `Command::disabled(...)` still combines with enclosing disabled scopes when resolved. See [the menus chapter](09-menus.md).

## Reference

| Control | Constructor | Value | Stretch axis |
|---|---|---|---|
| `Button` | `button(label)` / `Button::new(Label)` | action handler | None |
| `Toggle` | `toggle(label, &b)` / `Toggle::new(label, &b)` | `Binding<bool>` | Horizontal for a labeled switch, otherwise None |
| `Slider` | `slider(label, &b)` / `Slider::new(Label, &b)` | `Binding<T: SliderValue>` | Horizontal |
| `Stepper` | `stepper(label, &b)` / `Stepper::new(Label, &b)` | `Binding<T: StepperValue>` | Horizontal with a visible label, otherwise None |
| `TextField` | `field(label, &b)` / `TextField::new(label, &b)` | `Binding<Str>` or `Binding<StyledStr>` | Horizontal |
| `Progress` | `progress(value)` / `loading()` | `impl IntoSignal<f64>` | Horizontal when linear, otherwise None |

Labeled switches and steppers place their label on the leading edge and the control on the trailing edge with flexible space between. `Button` sizes to its label. These stretch rules are part of the layout specification covered in [the layout chapter](02-layout.md).

## Where next

Selection controls (`Picker`, `DatePicker`, `Calendar`, `ColorPicker`, `FilePicker`), `SecureField`, validation, and `#[form]` struct derivation live in [the forms chapter](04-forms.md). To customize control appearance across an app, see [the styling chapter](11-styling.md).
