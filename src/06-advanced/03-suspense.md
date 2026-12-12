# Suspense and async views

> **In this chapter, you will:**
> - Show a loading indicator while a future runs, then swap in the resolved view with `Suspense`
> - Customize the loading view per instance or via a reusable app helper
> - Implement `SuspendedView` to read services from `Environment` inside async loaders
> - Choose between `Suspense`, `.task()`, `.task_for()`, `action_async`, and `spawn_local`
> - Understand `native-executor` and the opt-in `tokio` runtime feature, plus how `water preview` waits for suspended content

A view's `body` is synchronous, while network calls, disk reads, and database
queries are async. `Suspense` handles that boundary: it displays a loading
placeholder immediately, runs your future on the local UI executor once mounted,
and swaps in the resolved view when the future finishes.

## The `Suspense` component

`Suspense`, `SuspendedView`, and the `suspense(...)` helper are all in the
prelude (and also reachable at `waterui::widget::suspense`):

```rust
use core::time::Duration;
use waterui::prelude::*;
use waterui::task::sleep;

async fn fetch_greeting() -> impl View {
    sleep(Duration::from_millis(800)).await;
    text("Loaded")
}

fn greeting() -> impl View {
    Suspense::new(fetch_greeting())
}

fn greeting_shorthand() -> impl View {
    // `suspense(...)` is identical to `Suspense::new(...)`.
    suspense(fetch_greeting())
}
```

Any `'static` `Future<Output = V>` where `V: View` implements `SuspendedView`,
so plain `async fn` calls work without wrapper code. Use `waterui::task::sleep`
for delays inside async UI code; never call `std::thread::sleep`, which blocks
the UI thread and freezes rendering.

Under the hood, `Suspense` mounts a `Dynamic` view initialized with the loading
placeholder and attaches a `TaskHook` that runs the future when the view
appears. If the view unmounts before the future resolves, the task is cancelled
instead of running to completion in the background.

## Customizing the loading view

`Suspense::new(content)` displays `loading()` (the platform's indeterminate
progress spinner) by default, so an async screen is never blank out of the box.

Call `.loading(view)` to replace the placeholder with any `View`:

```rust
use core::time::Duration;
use waterui::prelude::*;
use waterui::task::sleep;

async fn fetch_data() -> impl View {
    sleep(Duration::from_millis(800)).await;
    text("Data loaded")
}

fn data_panel() -> impl View {
    Suspense::new(fetch_data()).loading(vstack((loading(), text("Loading data..."))))
}
```

If your application uses a shared branded placeholder everywhere, wrap
`Suspense::new` in a small helper function:

```rust
use waterui::prelude::*;

fn app_suspense<V: SuspendedView>(content: V) -> impl View {
    Suspense::new(content).loading(vstack((loading(), text("Please wait..."))))
}
```

## Implementing `SuspendedView`

```rust,ignore
pub trait SuspendedView: 'static {
    fn body(self, _env: Environment) -> impl Future<Output = impl View>;
}
```

Implement `SuspendedView` directly when an async loader needs services from the
environment, such as an API client, configuration struct, or locale. `Suspense`
clones the environment at mount time and passes it to `body`:

```rust
use waterui::log::warn;
use waterui::prelude::*;

/// An environment entry installed at the app root.
struct Endpoint(Str);

struct UserLoader {
    user_id: u32,
}

impl SuspendedView for UserLoader {
    async fn body(self, env: Environment) -> impl View {
        let Some(endpoint) = env.get::<Endpoint>() else {
            warn!(user_id = self.user_id, "no Endpoint in the environment");
            return AnyView::new(text("Service unavailable"));
        };
        // A real loader would await an HTTP call against `endpoint.0` here.
        AnyView::new(text(format!("User {} from {}", self.user_id, endpoint.0)))
    }
}

fn profile() -> impl View {
    Suspense::new(UserLoader { user_id: 42 })
}
```

When two return branches produce different view types, wrap them in `AnyView::new`
(or `OneOf2::A` / `OneOf2::B` when you want to avoid boxing). If a loader does
not read from `Environment`, skip the trait and pass an `async fn` or `async`
block directly.

## Failures are views too

`Result<V, E>` implements `View` whenever both `V` and `E` implement `View`.
Because `waterui::Error` (re-exported from `anyhow::Error`) and `std::io::Error`
implement `Display`, wrap them in `ErrorView` via `ResultExt::default_error_view`
or `ResultExt::error_view` so a failed future resolves straight to a view:

```rust
use waterui::Error;
use waterui::prelude::*;

async fn fetch_status() -> Result<String, Error> {
    Err(Error::msg("server unreachable"))
}

async fn status_view() -> impl View {
    fetch_status()
        .await
        .map(text)
        .error_view(|err| text(format!("Could not load status: {err}")))
}

fn status() -> impl View {
    Suspense::new(status_view())
}
```

See [Error handling](04-error-handling.md) for `ErrorView`, `error_view`, and
`ResultExt`.

## Choosing between `Suspense`, `.task()`, `.task_for()`, `action_async`, and `spawn_local`

Each async entry point ties work to a different lifetime:

| API | When it starts | When it cancels | Typical use |
|---|---|---|---|
| `Suspense::new(fut)` | When the view mounts | When the view unmounts | Placeholder view swapped for a loaded view |
| `.task(handler)` | When the view appears | When the view disappears | Filling reactive bindings for an already-mounted view |
| `.task_for(&key, handler)` | When the view appears, and on every distinct change to `key` | On the next change to `key`, or when the view disappears | Keyed live search or detail fetches tied to a signal |
| `Button::action_async(handler)` | When the button is pressed | Never (detached) | Mutations that should finish even if the user navigates away |
| `waterui::task::spawn_local(fut)` | Immediately when called | When its returned task handle is dropped (unless `.detach()` is called) | Ad-hoc async work inside a sync handler |

Both `.task(...)` and `.task_for(&key, ...)` take extractor handlers (not bare
futures) and only run once the view mounts, so building and discarding a view
never starts background work:

```rust
use core::time::Duration;
use waterui::prelude::*;
use waterui::task::sleep;

fn status_view() -> impl View {
    let status: Binding<Str> = binding("Loading...");

    // Runs when mounted; cancelled automatically on unmount.
    text!("{status}")
        .task(|State(status): State<Binding<Str>>| async move {
            sleep(Duration::from_millis(500)).await;
            status.set(Str::from("Ready"));
        })
        .state(&status)
}

fn keyed_loader(user_id: &Binding<u32>) -> impl View {
    let summary: Binding<Str> = binding("Waiting...");

    // Cancels the previous fetch and starts a new one whenever `user_id` changes.
    text!("{summary}")
        .task_for(
            user_id,
            |id: u32, State(summary): State<Binding<Str>>| async move {
                summary.set(Str::from(format!("Loading user {id}...")));
                sleep(Duration::from_millis(200)).await;
                summary.set(Str::from(format!("Loaded user {id}")));
            },
        )
        .state(&summary)
}

fn refresh_button() -> impl View {
    let status: Binding<Str> = binding("Idle");

    vstack((
        text!("{status}"),
        button("Refresh")
            // Detached: keeps running even if this button leaves the screen.
            .action_async(|State(status): State<Binding<Str>>| async move {
                status.set(Str::from("Refreshing..."));
                sleep(Duration::from_millis(500)).await;
                status.set(Str::from("Done"));
            })
            .state(&status),
    ))
}
```

## Executors and the opt-in `tokio` feature

Local tasks (`Suspense`, `.task`, `.task_for`, `action_async`, `spawn_local`)
run on the UI thread's `LocalExecutor`, so they can capture non-`Send` handles
like `Binding<T>` directly without locking, and they must never block. Heavy
CPU work belongs on `waterui::task::spawn`, which runs a `Send` future on the
global background executor; await its handle from a local task and write the
result into your `Binding` there.

Backends install the local executor when mounting your app's view tree, after
`main` and initial store construction have run. Calling `spawn_local` earlier
panics with `"Local executor not set"`. Because `Suspense`, `.task`,
`.task_for`, and event handlers all run after mount, starting async work there
always sees a live executor.

By default, WaterUI uses `native-executor` 0.8, which bridges directly to OS
event loops (Grand Central Dispatch on Apple platforms, the main looper on
Android, microtasks on WebAssembly, and a thread-pool polyfill on desktop
targets without a built-in system executor). Structured concurrency applies to
every spawn: dropping a task handle cancels it unless you await it or call
`.detach()`.

If your dependencies require a Tokio runtime (for example `reqwest`, `sqlx`, or
`tonic`), enable the opt-in `tokio` feature on `waterui` (unsupported on
`wasm32`):

```toml
[target.'cfg(not(target_arch = "wasm32"))'.dependencies]
waterui = { version = "0.6", features = ["tokio"] }
```

With `tokio` enabled, WaterUI installs a multi-thread Tokio runtime (with I/O
and timer drivers) as the global executor and enters its context on each
backend's main thread so Tokio APIs work inside local UI tasks too. If your
binary already creates its own Tokio runtime, register its handle before
launching the backend via `waterui::task::set_tokio_handle(handle)`, or fetch
WaterUI's active handle with `waterui::task::tokio_handle()`.

## Reloading when input identity changes

A single `Suspense` resolves once. When the input identity changes (a different
user ID or document) and you want to show the loading placeholder again while
re-fetching, wrap `Suspense` inside `watch`:

```rust
use core::time::Duration;
use waterui::prelude::*;
use waterui::task::sleep;

async fn load_name(id: u32) -> String {
    sleep(Duration::from_millis(300)).await;
    format!("User {id}")
}

fn user_profile(user_id: Binding<u32>) -> impl View {
    watch(user_id, |id: u32| {
        Suspense::new(async move { text(load_name(id).await) })
    })
}
```

When you want to keep the existing view on screen and only update bindings as
the key changes, prefer `.task_for(&user_id, ...)` over `watch` + `Suspense`,
since `watch` rebuilds its entire child subtree.

## Nesting

Suspended views can resolve to views containing nested `Suspense` boundaries so
each region renders as soon as its own data arrives:

```rust
use core::time::Duration;
use waterui::prelude::*;
use waterui::task::sleep;

fn feed() -> impl View {
    Suspense::new(async {
        sleep(Duration::from_millis(300)).await;

        vstack((
            text("Ada"),
            Suspense::new(async {
                sleep(Duration::from_millis(600)).await;
                text("2 posts")
            })
            .loading(text("Loading posts / 投稿を読み込み中 / 게시물 불러오는 중")),
        ))
    })
    .loading(text("正在加载 / 読み込み中 / 불러오는 중"))
}
```

## Suspense in `water preview`

Without coordination, a preview screenshot would capture the loading spinner.
Each `Suspense` registers an entry in the environment's `ContentLedger` on
mount and fulfills it right after swapping in the resolved view. `water preview`
waits until every owed entry completes, with a default deadline of 10 seconds.
If a future never finishes, the preview fails loudly and reports the waiting
`Suspense` type name. Pass `--content-timeout <SECONDS>` to extend the deadline
when needed:

```bash
water preview my_view --platform macos --path ./app --output preview.png --content-timeout 30
```

Prefer feeding deterministic mock data to `#[preview]` functions rather than
waiting on live network endpoints. See [the preview chapter](../07-tools/01-preview.md).

---

Next: [Error handling](04-error-handling.md), covering `waterui::Error`,
`ErrorView`, `ResultExt`, and contract violations.
