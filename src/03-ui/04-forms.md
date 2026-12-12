# Forms and data entry

> **In this chapter, you will:**
> - Generate a full form from a Rust struct with `#[form]` and customize fields with `#[form(...)]` attributes
> - Project individual field bindings or implement `FormBuilder` manually for custom layouts
> - Use `Picker` (including radio groups and wheel pickers), `DatePicker`, `Calendar`, `MultiDatePicker`, `ColorPicker`, `FilePicker`, and `SecureField`
> - Validate individual controls or entire forms with `ValidatableView` and surface errors in `AccessibilityState`
> - Read form data safely in submit handlers

In most data-entry screens, a field's Rust type already implies its control: a `bool` is a toggle, a date is a date picker, a secret is a masked field. Putting `#[form]` on a struct maps each field to a matching control, derives a label from the field name, and wires two-way bindings back into the struct. Whenever you need custom layout or controls, those same components stand on their own.

![WaterUI form preview with field toggle stepper slider and accent color swatch](../assets/visuals/03-ui/forms-data-entry-sample.png)

*A Hydrolysis preview of stable WaterUI data-entry controls used by forms. [Example source](https://github.com/water-rs/book/tree/main/examples/book-visuals).*

## A form from a struct

`#[form]` derives `Default`, `Clone`, `Debug`, `FormBuilder`, and `Project` for a struct with named fields. `form(&binding)` returns a `Form<T>` view backed by that binding:

```rust
use waterui::prelude::*;

#[form]
pub struct UserProfile {
    #[form(label = "Display Name", prompt = "Enter your full name")]
    pub name: String,
    #[form(secure, prompt = "API token")]
    pub api_token: Str,
    #[form(range = 0.0..=1.0, step = 0.05)]
    pub volume: f64,
    pub active: bool,
    #[form(range = 1..=100, step = 1)]
    pub level: i32,
    #[form(skip)]
    pub revision: u64,
}

fn profile_editor() -> impl View {
    let profile = UserProfile::binding();
    form(&profile)
}
```

`UserProfile::binding()` constructs a `Binding<UserProfile>` initialized from `Default`. To pre-fill a form with existing data, wrap the value in `Binding::container`:

```rust
use waterui::prelude::*;

# #[form] pub struct UserProfile { pub name: String }
fn edit_profile(initial: UserProfile) -> impl View {
    let profile = Binding::container(initial);
    form(&profile)
}
```

The macro stacks one control per non-skipped field in a `vstack`. By default, a field's label comes from converting its `snake_case` identifier to `Title Case`. Rust doc comments (`///`) are never turned into placeholder text; configure field presentation explicitly with `#[form(...)]` attributes:

| Attribute | Effect |
|---|---|
| `#[form(label = "...")]` | Custom localized field label |
| `#[form(prompt = "...")]` | Placeholder prompt shown while empty |
| `#[form(secure)]` | Render a `Str`, `String`, or `Secure` field with `SecureField` |
| `#[form(range = min..=max)]` | Inclusive bounds for `Stepper`, `Slider`, or `DatePicker` |
| `#[form(step = s)]` | Step increment for `Stepper` or `Slider` |
| `#[form(skip)]` | Omit non-UI fields from the form view while keeping them in `Project` |

### Type-to-control mapping

`FormBuilder` is implemented for these built-in field types:

| Rust type | Control | Default configuration |
|---|---|---|
| `String`, `Str` | `TextField` | Plain text (or `SecureField` with `#[form(secure)]`) |
| `Secure` | `SecureField` | Masked password input |
| `bool` | `Toggle` | Platform default toggle style |
| `i32` | `Stepper` | Range `i32::MIN..=i32::MAX` |
| `f64`, `f32` | `Slider` | Range `0.0..=1.0` |
| `Color` | `ColorPicker` | Without alpha or HDR |
| `Date`, `Time`, `DateTime` | `DatePicker` | Presentation chosen from the `jiff` civil type |

Other types (`u32`, `i64`, `Option<T>`, enums) have no default `FormBuilder` impl and will not compile in a derived form unless skipped with `#[form(skip)]` or wrapped in a type that implements `FormBuilder`. Nested `#[form]` structs compose automatically because each field delegates to its own `FormBuilder` impl.

## Driving fields yourself

`Project` splits a `Binding<Struct>` into one `Binding` per field so you can arrange controls in any container, order, or custom layout:

```rust
use waterui::prelude::*;

#[form]
struct Settings {
    display_name: Str,
    volume: f64,
    notifications: bool,
}

fn settings_panel(settings: &Binding<Settings>) -> impl View {
    let fields = settings.project();
    vstack((
        field("Display name", &fields.display_name),
        slider("Volume", &fields.volume),
        toggle("Notifications", &fields.notifications),
    ))
}
```

`field` takes `&Binding<Str>` (or `&Binding<StyledStr>`), so declaring `display_name: Str` avoids converting from `String` when building controls manually.

Every control in this chapter requires a label at construction for assistive technology. When surrounding layout already labels a control, call `.hide_label()` to remove the visible chrome while preserving its accessible name (see [Accessibility](../06-advanced/05-accessibility.md)).

### Implementing `FormBuilder` yourself

Implement `FormBuilder` when a custom type needs its own layout or binds a field type without a built-in mapping. The trait uses a generic associated type `View<L: LabelKind>` so static dispatch preserves the concrete label type:

```rust,ignore
pub trait FormBuilder: Sized + 'static {
    type View<L: LabelKind>: View;

    fn view<M, L: IntoLabel<M>>(binding: &Binding<Self>, label: L) -> Self::View<L::Kind>;

    fn binding() -> Binding<Self>
    where
        Self: Default + Clone,
    {
        Binding::default()
    }
}
```

`binding()` has a default implementation, so you only write `view`. `form(&binding)` passes an empty title label for top-level structs, while a parent `#[form]` passes the field's label when nesting your type inside another form:

```rust
use waterui::form::secure::Secure;
use waterui::prelude::*;

#[derive(Default, Clone, Project)]
struct LoginForm {
    username: Str,
    password: Secure,
}

impl FormBuilder for LoginForm {
    type View<L: LabelKind> = VStack<((TextField<TitleLabel>, SecureField<TitleLabel>),)>;

    fn view<M, L: IntoLabel<M>>(binding: &Binding<Self>, _label: L) -> Self::View<L::Kind> {
        let fields = binding.project();
        vstack((
            field("Username", &fields.username).prompt("you@company.org"),
            secure("Password", &fields.password).prompt("Password"),
        ))
    }
}

fn login() -> impl View {
    form(&LoginForm::binding())
}
```

`vstack(contents)` returns `VStack<(C,)>`, which accounts for the outer single-element tuple in `type View`.

## Picker

`Picker` chooses one value from a list of tagged options. Build each option with `text(label).tag(value)`, where the tag type implements `Ord + Clone`. `PickerItem<T>` is nameable, so a fixed array works without allocating a `Vec`:

```rust
use waterui::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Plan {
    Free,
    Pro,
    Team,
}

fn plan_picker(plan: &Binding<Plan>) -> impl View {
    let items = [
        text("Free").tag(Plan::Free),
        text("Pro").tag(Plan::Pro),
        text("Team").tag(Plan::Team),
    ];
    picker("Plan", items, plan).menu()
}
```

`Picker::new` (and the prelude free function `picker`) maps your tag values to internal stable IDs and back automatically. The items argument accepts any `impl IntoSignal<Vec<PickerItem<T>>>` (or an array convertible to it), so a dynamic option list can be driven by a `Computed` without rebuilding the picker.

Presentation is controlled through `PickerStyle`, never a separate component type:

| `PickerStyle` | Shorthand | Appearance |
|---|---|---|
| `Automatic` | (default) | Platform default (menu button on iOS, pop-up button on macOS) |
| `Menu` | `.menu()` | Button that opens a dropdown menu |
| `Radio` | `.radio()` | Vertical radio button group on every platform (including iOS) |
| `Segmented` | `.segmented()` | Horizontal mutually exclusive segments filling offered width |
| `Wheel` | `.wheel()` | Scrollable vertical drum with a centered selection band (`UIPickerView` on iOS) |

You can set a default style for an entire subtree with `ViewExt::picker_style(PickerStyle::...)`; an explicit `.style(...)` or shorthand on a picker overrides the ambient style.

## Dates and the calendar

`DatePicker::new(label, &binding)` adapts to the binding's type: `Date`, `Time`, or `DateTime` (re-exported from `jiff` under `waterui::form::picker::date`, so you do not need a direct `jiff` dependency):

```rust
use waterui::form::picker::date::{Date, DatePicker, DateTime, DateTimePickerComponents, Time};
use waterui::prelude::*;

fn birthday(date: &Binding<Date>) -> impl View {
    DatePicker::new("Birthday", date)
}

fn alarm(time: &Binding<Time>) -> impl View {
    DatePicker::new("Alarm", time).seconds()
}

fn deadline(due: &Binding<DateTime>) -> impl View {
    DatePicker::new("Due", due).components(DateTimePickerComponents::DateHourMinuteAndSecond)
}

fn departure(date: &Binding<Date>, earliest: Date, latest: Date) -> impl View {
    DatePicker::new("Departure", date).range(earliest..=latest)
}
```

`.seconds()` is available on `Time` and `DateTime` pickers to include seconds. `.components(...)` takes a typed enum matching the bound type (`DatePickerComponents`, `TimePickerComponents`, or `DateTimePickerComponents`). `.range(start..=end)` accepts a `RangeInclusive<T>` or signal of one and clamps values to that span.

For a full month grid instead of a compact control, use `Calendar::new(label, &date)`. The calendar owns its displayed month by default; attach `.visible_month(&binding)` only when you need to observe or drive month navigation from outside. `.decorated(dates)` marks dates with passive indicator dots from a `BTreeSet<Date>` or signal of one:

```rust
use std::collections::BTreeSet;

use waterui::form::picker::date::Date;
use waterui::prelude::*;

fn trip_calendar(
    trip: &Binding<Date>,
    visible_month: &Binding<Date>,
    booked: BTreeSet<Date>,
) -> impl View {
    Calendar::new("Trip date", trip)
        .visible_month(visible_month)
        .decorated(booked)
}
```

`MultiDatePicker::new(label, &dates)` selects multiple dates into a `Binding<BTreeSet<Date>>` and shares `.visible_month(...)`, `.range(...)`, and `.decorated(...)`:

```rust
use std::collections::BTreeSet;

use waterui::form::picker::date::Date;
use waterui::prelude::*;

fn availability(days: &Binding<BTreeSet<Date>>, visible_month: &Binding<Date>) -> impl View {
    MultiDatePicker::new("Available days", days).visible_month(visible_month)
}
```

## Color and files

`ColorPicker::new(label, &binding)` edits a `Binding<Color>`. Chain `.with_alpha()` for opacity and `.with_hdr()` for extended-range colors:

```rust
use waterui::prelude::*;

fn accent_picker() -> impl View {
    let accent = Binding::container(Color::srgb_hex("#4A84F6"));
    ColorPicker::new("Accent color", &accent).with_alpha()
}
```

`FilePicker::new(label, &urls)` renders a button that opens the platform file dialog and writes chosen paths into a `Binding<Vec<Url>>`. By default it selects at most one file and returns URLs to the original locations. Chain `.max_count(n)` to allow multiple selections and `.import()` to copy selected files into the app's sandboxed cache directory first:

```rust
use waterui::Url;
use waterui::prelude::*;

fn attachments(files: &Binding<Vec<Url>>) -> impl View {
    FilePicker::new("Attachments", files).import().max_count(5)
}
```

Choosing files replaces the vector; cancelling the dialog leaves it untouched. On `wasm32`, no native file dialog is available, so pressing the button logs an error and leaves the binding unchanged.

## Secure fields

`SecureField` masks typed input and stores it in `Secure`, which redacts itself in `Debug` output (`Secure(****)`) and zeroes its buffer on drop. `SecureField` defaults to `ContentType::Password` and shares `.prompt(...)`, `.content_type(...)`, `.submit_label(...)`, and `.on_submit(...)` with `TextField`:

```rust
use waterui::form::secure::{ContentType, Secure, SubmitLabel};
use waterui::prelude::*;

fn signup_password() -> impl View {
    let password = Binding::container(Secure::default());
    secure("New password", &password)
        .prompt("At least 12 characters")
        .content_type(ContentType::NewPassword)
        .submit_label(SubmitLabel::Done)
        .on_submit(|| waterui::log::debug!("password submitted"))
}
```

Call `Secure::expose()` to borrow the raw `&str` only at the point you hand it to authentication code.

> **Warning:** Never log or persist the exposed string. Pass it straight to your auth client and let the `Secure` drop.

## Validation

A `Validator<T>` checks a value and returns `Result<(), Self::Err>`. Combine validators with `.and(...)` (short-circuits on the first failure) and `.or(...)` (passes if either succeeds, returning both errors otherwise). Closures `Fn(T) -> Result<(), E>` implement `Validator<T>` automatically, alongside the built-in `Range<T>` and `Required`:

| Validator | Accepts |
|---|---|
| `Range<T>` (`18..100`) | Values inside the half-open range (`T: Ord + Display`, so not `f64`) |
| `Required` | `Some(_)` for `Option<T>`, and non-blank text for `&str`, `Str`, `String`, and `Secure` |

```rust
use waterui::form::valid::{Required, Validator};

let age = 18i32..100;
assert!(age.validate(42).is_ok());
assert!(age.validate(7).is_err());

assert!(Required.validate("reader").is_ok());
assert!(Required.validate("   ").is_err());

let working_age = (0i32..100).and(18i32..65);
assert!(working_age.validate(30i32).is_ok());
assert!(working_age.validate(70i32).is_err());
```

### Attaching a validator to a control or form

`ValidatableView::new(control, validator)` wraps any `Validatable` view and observes its binding reactively. When the current value fails validation, `ValidatableView` sets `AccessibilityState::invalid(Some(reason))` on the control so screen readers announce the error, and displays the failure message visually below the control (hiding that duplicate text from the accessibility tree). While the value is valid, the invalid state clears and the visual error row is omitted entirely.

Six view types implement `Validatable`:
- `TextField` (`StyledStr`; wrap plain-text validators with `Plain(...)`)
- `SecureField` (`Secure`)
- `Stepper` (`i64`)
- `Slider` (`f64`)
- `DatePicker` (`DateTime`)
- `Form<T>` (`T`; validates an entire `#[form]` struct at once)

```rust
use waterui::form::secure::Secure;
use waterui::form::valid::{Plain, Required, ValidatableView};
use waterui::prelude::*;

fn name_field(name: &Binding<Str>) -> impl View {
    ValidatableView::new(field("Name", name), Plain(Required))
}

fn password_field(password: &Binding<Secure>) -> impl View {
    ValidatableView::new(secure("Password", password), Required)
}

fn age_stepper(age: &Binding<i32>) -> impl View {
    ValidatableView::new(stepper("Age", age), 18i64..100)
}
```

`waterui-form` also has two optional features that the top-level `waterui` facade does not forward: `regex-validation` (implements `Validator` for `regex::Regex`) and `password-hash` (adds bcrypt `Secure::hash`). To enable either, add `waterui-form` directly at the matching version with that feature turned on; Cargo unifies features across the dependency graph.

## Submitting a form

Because a form edits a `Binding<T>`, your submit button reads the current struct once inside its action handler with `.snapshot()`. Never call `.snapshot()` in the view body itself; pass projected bindings to `text!` or controls so they stay reactive:

```rust
use waterui::prelude::*;

#[form]
pub struct Registration {
    #[form(prompt = "Choose a handle")]
    pub username: String,
    #[form(prompt = "name@domain.org")]
    pub email: String,
    #[form(range = 13..=120)]
    pub age: i32,
    pub newsletter: bool,
}

fn registration_form() -> impl View {
    let form_data = Registration::binding();
    let fields = form_data.project();

    vstack((
        text("Create account").title(),
        form(&form_data),
        text!("Signing up as {username}", username = fields.username.clone()),
        button("Register")
            .bordered_prominent()
            .action(|State(data): State<Binding<Registration>>| {
                let registration = data.snapshot();
                waterui::log::info!(
                    username = %registration.username,
                    newsletter = registration.newsletter,
                    "registration submitted"
                );
            })
            .state(&form_data),
    ))
}
```

`text!` subscribes to `fields.username` and updates as you type, while `.state(&form_data)` passes the binding to the submit handler. See [Buttons and controls](03-controls.md) for handler extraction and single-flight `.action_async()`.

## Where to go next

Next, [Lists and collections](05-lists.md) covers lazy rows, sections, selection, and tables for growing data sets. For focus management and keyboard handling across form fields, see [Keyboard and focus](../06-advanced/09-keyboard-focus.md).
