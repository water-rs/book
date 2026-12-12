# Your first app

> **In this chapter, you will:**
> - Create a project with `water create` and inspect the `app` entry point
> - Build a counter from an empty `src/lib.rs`, one concept per step
> - Hold mutable state in a `Binding` and display it reactively without snapshotting
> - Wire buttons to state with `.action(...)` and `.state(...)`
> - Render a preview PNG and run the same crate on your host, iOS, and Android

A counter is the smallest app that exercises every core piece of WaterUI: a
view tree, reactive state, and an event handler that mutates it. Building one
from scratch shows how those pieces fit together before moving on to the full
component catalog.

## Create the project

```bash
water create "My App"
cd my-app
```

The folder name is the kebab-case form of the display name. In an interactive
terminal `water create` prompts for a bundle identifier and defaults to
`dev.waterui.myApp`; pass `--bundle-id` to set it upfront.

Because WaterUI owns the program entry point and the CLI generates every native
host project in its build cache, your directory stays small:

```text
my-app/
  Water.toml
  Cargo.toml
  assets/
  src/lib.rs
```

The generated `src/lib.rs` holds a starter demo screen. Replace its contents as
you work through the steps below.
[Project structure and Water.toml](04-project-structure.md) explains every file
in the directory and [The water CLI](01-cli.md) covers the commands.

## Step 1: a minimal view

```rust
use waterui::app::{App, Windows};
use waterui::prelude::*;

fn root() -> impl View {
    "Hello, WaterUI!"
}

pub fn app(env: Environment) -> App<impl Windows> {
    App::new(env).window(Window::new("Hello", root))
}
```

- `use waterui::prelude::*;` imports `View`, `Environment`, `Window`,
  `Binding`, `State`, the layout and control constructors, and the macros.
- `fn root() -> impl View` builds the root view. `&'static str` implements
  `View`, so a plain string literal renders as text.
- `pub fn app(env: Environment) -> App<impl Windows>` is the entry point every
  backend calls. The backend supplies the root `Environment` with the platform
  theme, locale, and runtime services, and
  `App::new(env).window(Window::new("Hello", root))` registers one window
  titled `"Hello"` whose content comes from `root`.

That function is the only public entry point your crate needs. `water`
generates the native host and calls `app` for you; you never write FFI exports.
Run it on your host platform:

```bash
water run
```

Without `--platform`, `water run` builds for your current machine, launches the
app, and stays attached to stream its logs.

## Step 2: styled text

`text()` constructs a `Text` view that you configure by chaining modifiers:

```rust
use waterui::prelude::*;

fn root() -> impl View {
    text("Hello, WaterUI!").title().bold(true)
}
```

`.title()`, `.headline()`, `.subheadline()`, `.body()`, `.caption()`, and
`.footnote()` select semantic font slots that resolve against each platform's
type scale. Presets merge into the text's font rather than wiping out earlier
modifiers, so `.bold(true).title()` and `.title().bold(true)` produce the same
result.

`.font_size(24.0)`, `.bold(true)`, `.italic(true)`, `.underline(true)`, and
`.monospaced(true)` accept reactive signals as well as plain values, so a
`Binding` can drive any of them directly. Text sizing uses `.font_size(...)`
rather than `.size(...)`, so `ViewExt::size(w, h)` stays free for frame
dimensions. See [Text and typography](../03-ui/01-text.md).

Use `text()` for static strings and the `text!` macro whenever the string
depends on reactive state.

## Step 3: layout with stacks

`vstack` arranges children vertically; `hstack` arranges them horizontally from
the leading edge to the trailing edge. Both take a tuple so each child keeps
its concrete type with no boxing or trait objects:

```rust
use waterui::prelude::*;

fn root() -> impl View {
    vstack((
        text("Counter").title().bold(true),
        "A simple counting application",
    ))
}
```

Nest stacks freely: an `hstack` inside a `vstack` is the standard way to build
rows and columns. Layout sizing rules are covered in
[Layout: stacks, frames, and grids](../03-ui/02-layout.md).

## Step 4: reactive state

`Binding<T>` holds mutable reactive state. Any view that reads a binding
updates automatically when its value changes, with no manual refresh and no
tree diff pass:

```rust
use waterui::prelude::*;

fn root() -> impl View {
    let counter = Binding::i32(0);

    vstack((
        text("Counter").title().bold(true),
        text!("Count: {counter}"),
    ))
}
```

- `Binding::i32(0)` creates a `Binding<i32>`. Typed constructors exist for
  `i32`, `i64`, `isize`, `u32`, `u64`, `usize`, `f32`, `f64`, and `bool`. Other
  `Clone` types use `Binding::container(value)`, `Binding::default()`, or the
  free function `binding(value)` (which converts via `Into`, so you annotate
  the target type: `let name: Binding<String> = binding("Ada");`).
- `text!("Count: {counter}")` interpolates bindings in scope (or aliased
  expressions like `text!("Count: {n}", n = counter)`). It subscribes directly
  to `counter` and updates only that text node when `counter` changes.

> **Important:** never call `.snapshot()` on a signal inside a view body. It
> reads the value once and breaks the reactive dependency, and the code still
> compiles without warning. Pass signals directly to reactive APIs: `text!` for
> strings, `.map()` for derived values, and bindings for signal-accepting
> modifiers.

`.snapshot()` is the `Signal` method for taking a one-off read of the current
value. It belongs inside event handlers and `.map()` closures, where you want
the value at that moment. See [Reactive state](../02-core/02-reactive.md).

## Step 5: buttons and actions

```rust
use waterui::prelude::*;

fn root() -> impl View {
    let counter = Binding::i32(0);

    vstack((
        text("Counter").title().bold(true),
        text!("Count: {counter}"),
        hstack((
            button("Decrement")
                .action(|State(c): State<Binding<i32>>| c.sub_assign(1))
                .state(&counter),
            button("Increment")
                .action(|State(c): State<Binding<i32>>| c.add_assign(1))
                .state(&counter),
        )),
    ))
}
```

`button("Increment")` takes an `impl IntoLabel`. Passing a string literal sets
both the visible label and the accessibility label, so every button is
reachable by screen readers and `waterui-testing` by construction.

`.action(...)` registers the activation handler. Handler parameters are
extractors resolved from the button's environment, and `State<T>` extracts a
value of type `T` that was attached with `.state(&counter)`. Chain one
`.state(...)` per `State<T>` parameter. If a handler takes two `State<T>`
parameters of the same type, they bind positionally in `.state(...)` call
order.

For numeric bindings, `c.add_assign(1)` and `c.sub_assign(1)` mutate in place
and notify watchers (boolean bindings have `toggle()`, and collections have
`append(...)`). For arbitrary edits on a struct or vector, prefer
`c.with_mut(|v| ...)` over `*c.get_mut() = ...`. If you use `get_mut()`, never
bind the guard to a local variable: it snapshots on creation and only writes
back and notifies watchers when dropped.

An action that needs no environment state takes no arguments
(`.action(|| { ... })`). Once a screen passes two or three bindings around,
group them into a single `#[state] #[derive(Clone)]` struct, attach it once on
an enclosing container with `.state(&store)`, and extract it bare in plain
functions. See [Buttons and controls](../03-ui/03-controls.md).

### Button styles

Style is an attribute on `Button`, not a separate widget type. Every backend
renders `Button` in its native look for the style you pick:

```rust
use waterui::prelude::*;

fn buttons() -> impl View {
    vstack((
        button("Submit").bordered_prominent().action(|| {}), // primary
        button("Cancel").bordered().action(|| {}),           // secondary
        button("Learn more").link().action(|| {}),           // hyperlink
        button("Skip").plain().action(|| {}),                // no chrome
        button("Subtle").borderless().action(|| {}),
    ))
}
```

`.style(ButtonStyle::...)` accepts the same choice as a value. To disable a
control (or an entire subtree), attach `.disabled(...)` from `ViewExt` with a
`bool` or `bool` signal. Disabled controls take the platform's disabled
appearance, ignore input, and report their disabled state to assistive
technology:

```rust
use waterui::prelude::*;

fn submit() -> impl View {
    let busy = Binding::bool(false);
    button("Submit").action(|| {}).disabled(busy)
}
```

### Async actions

`.action_async(...)` takes a handler returning a future. The future runs on the
local executor without blocking the UI thread, and the button runs
single-flight: it disables itself and reports busy until the future completes
or drops. Chain `.pending(&saving)` to observe that state in your UI:

```rust
use waterui::prelude::*;

fn refresh() -> impl View {
    let status = Binding::container(Str::from("idle"));

    vstack((
        text!("Status: {status}"),
        button("Refresh")
            .action_async(|State(status): State<Binding<Str>>| async move {
                status.set_from("done");
            })
            .state(&status),
    ))
}
```

## Step 6: spacers

`spacer()` expands along its stack's main axis to absorb leftover space:

```rust
use waterui::prelude::*;

fn root() -> impl View {
    let counter = Binding::i32(0);

    vstack((
        text("Counter").title().bold(true),
        spacer(),
        text!("Count: {counter}").font_size(48.0),
        spacer(),
        hstack((
            button("Decrement")
                .bordered()
                .action(|State(c): State<Binding<i32>>| c.sub_assign(1))
                .state(&counter),
            spacer(),
            button("Increment")
                .bordered_prominent()
                .action(|State(c): State<Binding<i32>>| c.add_assign(1))
                .state(&counter),
        )),
    ))
}
```

The two spacers in the `vstack` pin the title to the top and the button row to
the bottom; the spacer inside the `hstack` pushes the two buttons to opposite
edges. Use `spacer_min(length)` when you want a flexible gap that never shrinks
below a minimum length.

## The complete counter

```rust
use waterui::app::{App, Windows};
use waterui::prelude::*;
use waterui::preview;

#[preview]
fn root() -> impl View {
    let counter = Binding::i32(0);

    vstack((
        text("Counter").title().bold(true),
        spacer(),
        text!("Count: {counter}").font_size(48.0),
        spacer(),
        hstack((
            button("Decrement")
                .bordered()
                .action(|State(c): State<Binding<i32>>| c.sub_assign(1))
                .state(&counter),
            spacer(),
            button("Increment")
                .bordered_prominent()
                .action(|State(c): State<Binding<i32>>| c.add_assign(1))
                .state(&counter),
        )),
    ))
    .padding()
}

pub fn app(env: Environment) -> App<impl Windows> {
    App::new(env).window(Window::new("Counter", root))
}
```

`.padding()` insets the stack by the default 14 points on every edge.
`#[preview]` exposes `root` to `water preview` so you can render it to a PNG
without launching the whole app:

```bash
water preview root --output counter.png
```

See [Previews](../07-tools/01-preview.md) for frame sizes, color schemes,
themes, and scenario capture.

## Running on other platforms

```bash
water run                      # host platform
water run --platform ios
water run --platform android
```

The same crate runs on each target with no `#[cfg]` branches. The Apple backend
renders the buttons as AppKit and UIKit controls; Android renders through
Hydrolysis. See [Platforms and backends](05-platforms.md) for backend selection
and platform rules.

## Next steps

Try adding a "Reset" button, or a second binding that controls the step size.
Then read [Project structure and Water.toml](04-project-structure.md) to learn
how a project is configured, or jump straight to
[The View system](../02-core/01-view.md) to see how `impl View` works under the
hood.
