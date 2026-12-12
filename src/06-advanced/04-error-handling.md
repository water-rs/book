# Error handling

> **In this chapter, you will:**
> - Distinguish `waterui::Error` (`anyhow::Error`) from the typed `ErrorView<E, B>` view wrapper
> - Return `Result<V, E>` and `Option<V>` directly as views
> - Render errors with `ErrorView`, `error_view`, `DefaultErrorView`, and `ResultExt`
> - Share reusable error layouts across your app by implementing `ErrorViewBuilder<E>`
> - Report caller bugs safely with `contract_violation!`

In backend or library code, you propagate errors with `?` until a boundary logs
or handles them. In UI code, handling a failure means rendering it so the user
understands what went wrong and what to do next. WaterUI models that directly:
`Result<V, E>` and `Option<V>` implement `View`, and `ErrorView` turns any Rust
error into a statically typed view without type erasure or hidden environment
lookups.

## `waterui::Error` versus `ErrorView`

Two error-related types appear throughout WaterUI:

| Path | What it is | Implements `View`? |
| --- | --- | --- |
| `waterui::Error` | Re-export of `anyhow::Error` from `waterui-core`. Used by `Extractor::extract` and general fallible logic. | No |
| `ErrorView<E, B>` (in prelude and `waterui::error`) | Statically typed view rendering an error `E` through a builder `B: ErrorViewBuilder<E>` (defaulting to `DefaultErrorView`). | Yes |

`waterui::error` and `waterui::widget::error` are aliases for the same module.
The prelude exports `ErrorView`, `error_view`, and `ResultExt`, while
`DefaultErrorView`, `ErrorViewBuilder`, `StdError`, and `BoxedStdError` live in
`waterui::error`.

## `Result` and `Option` are views

`Result<V, E>` implements `View` whenever both `V: View` and `E: View`, and
`Option<V>` implements `View` with `None` rendering empty. If a fallible helper
already produces a view on its error branch, return the `Result` directly:

```rust
use waterui::prelude::*;

fn lookup(name: &str) -> Result<Text, Text> {
    if name.is_empty() {
        Err(text("Enter a name"))
    } else {
        Ok(text(name.to_string()))
    }
}

fn greeting() -> impl View {
    lookup("Ada")
}
```

Ordinary Rust errors such as `std::io::Error` or `waterui::Error` do not
implement `View`. Wrap them with `ErrorView` or `ResultExt` instead.

## Wrapping errors with `ErrorView`

`ErrorView<E, B = DefaultErrorView>` wraps any error value `E` and renders it
through `B`. By default, `B` is `DefaultErrorView`, a zero-sized builder that
formats any `E: Display + 'static` as plain `Text`:

```rust
use std::io;
use waterui::prelude::*;

fn missing_file() -> ErrorView<io::Error> {
    error_view(io::Error::new(io::ErrorKind::NotFound, "File not found"))
}

fn from_std_error() -> ErrorView<io::Error> {
    ErrorView::from(io::Error::other("disk full"))
}
```

Because `ErrorView` preserves the concrete error type `E`, you can inspect or
unwrap it directly with `.error()` and `.into_error()` without downcasting:

```rust
use std::io;
use waterui::prelude::*;

let view = ErrorView::new(io::Error::new(io::ErrorKind::NotFound, "missing"));
assert_eq!(view.error().kind(), io::ErrorKind::NotFound);

let inner: io::Error = view.into_error();
assert_eq!(inner.kind(), io::ErrorKind::NotFound);
```

When you intentionally combine heterogeneous error types, wrap `waterui::Error`
(`anyhow::Error`) or `waterui::error::BoxedStdError` (`Box<dyn core::error::Error>`)
in `ErrorView::new(...)` and use `anyhow::Error::downcast_ref` if you need to
branch on a specific underlying type.

### Customizing one error view

Pass a closure to `ErrorView::with_builder` or chain `.builder(...)` onto
`error_view(...)` to replace `DefaultErrorView` with any custom view:

```rust
use std::io;
use waterui::prelude::*;

fn connection_error(err: io::Error) -> impl View {
    error_view(err).builder(|err| {
        let message = err.to_string();
        vstack((
            text("Connection problem").headline(),
            text!("{message}").muted(),
        ))
    })
}
```

`text!` interpolates identifiers from scope, so binding `message` first lets
the macro render it without creating a `Binding`. `.muted()` uses the theme's
`MutedForeground` token so the message stays legible in both light and dark
mode.

## Shaping `Result` values with `ResultExt`

`ResultExt` adds two methods to every `Result<T, E>`:

- `.error_view(|err| ...)` converts `Err(E)` into any `View` `V`, returning
  `Result<T, V>`.
- `.default_error_view()` converts `Err(E)` (for `E: Display + 'static`) into
  `ErrorView<E>`, returning `Result<T, ErrorView<E>>`.

```rust
use waterui::prelude::*;

fn load_data() -> Result<String, std::io::Error> {
    Ok("data".to_string())
}

fn my_view() -> impl View {
    load_data()
        .map(text)
        .error_view(|err| {
            let message = err.to_string();
            text!("Failed to load: {message}")
        })
}

fn default_rendered() -> impl View {
    load_data().map(text).default_error_view()
}
```

Both functions return a `Result` directly as `impl View`, with no manual
`match` or `AnyView` boxing.

## Reusable error layouts with `ErrorViewBuilder`

Any function `fn(E) -> V` implements `ErrorViewBuilder<E>` automatically, so a
plain helper function shares one error layout across your app with no type
erasure and no environment setup to forget:

```rust
use core::fmt::Display;
use waterui::prelude::*;

fn app_error<E: Display + 'static>(error: E) -> impl View {
    let message = error.to_string();
    vstack((
        text!("Error: {message}"),
        text("Please try again or contact support.")
            .caption()
            .muted(),
    ))
}

fn render_error<E: Display + 'static>(err: E) -> impl View {
    error_view(err).builder(app_error)
}

fn load_settings() -> Result<Str, std::io::Error> {
    Ok(Str::from("ready"))
}

fn settings_screen() -> impl View {
    load_settings().map(text).error_view(app_error)
}
```

If you need a stateful or configurable builder type (for instance one carrying a
retry callback), implement `waterui::error::ErrorViewBuilder<E>` directly on a
struct with `type Body` set to your concrete view type or `AnyView`.

## Errors and async loading

Inside a `Suspense` future, map both branches of a `Result` into views with
`ResultExt`:

```rust
use waterui::Error;
use waterui::prelude::*;

struct Profile {
    name: Str,
    bio: Str,
}

async fn get_profile() -> Result<Profile, Error> {
    Ok(Profile {
        name: Str::from("Ada"),
        bio: Str::from("Systems programmer"),
    })
}

async fn profile() -> impl View {
    get_profile()
        .await
        .map(|p| vstack((text(p.name), text(p.bio))))
        .error_view(|err| {
            let message = err.to_string();
            vstack((text("Could not load profile").headline(), text!("{message}").muted()))
        })
}

fn profile_screen() -> impl View {
    Suspense::new(profile()).loading(text("Loading profile..."))
}
```

See [Suspense and async views](03-suspense.md) for cancellation, `.task()`, and
`.task_for()`.

## Contract violations

Not every error belongs in user-facing UI. A *contract violation* is an invalid
state passed by caller code (such as an out-of-range opacity or a missing
`.state(&value)` injection) that should fail loudly during development without
crashing a shipped app. WaterUI reports these through
`waterui::contract_violation!`:

- In debug builds, it panics with the formatted message so bugs surface
  immediately during development and tests.
- In release builds, it logs the message through `tracing::error!` and lets the
  caller proceed with a defined fallback.

The active build mode comes from the crate invoking the macro, and your crate
needs no direct `tracing` dependency:

```rust
use waterui::contract_violation;

/// Opacity is a fraction in `0.0..=1.0`. Out-of-range inputs are a caller bug;
/// release builds clamp to the nearest valid value after logging.
fn opacity(value: f32) -> f32 {
    if !(0.0..=1.0).contains(&value) {
        contract_violation!("opacity {value} is outside 0.0..=1.0");
        return value.clamp(0.0, 1.0);
    }
    value
}
```

Use `Result` + `ErrorView` for expected runtime failures (network errors,
missing files, invalid user input). Use `contract_violation!` for broken API
preconditions, and keep `unreachable!` for invariants guaranteed by
construction.

WaterUI applies the same rule internally: if a button or gesture handler asks
for a `State<T>` that was never injected via `.state(...)`, extraction fails
with `waterui::handler::ExtractionError`, which panics in debug builds and logs
in release builds. Emit your own diagnostics through `waterui::log`
(`waterui::log::debug!`, `waterui::log::warn!`, `waterui::log::error!`), never
`println!`; run `water run --logs debug` to inspect debug output.

---

Next: [Accessibility](05-accessibility.md), including live announcements and
assistive roles so error messages reach screen-reader users too.
