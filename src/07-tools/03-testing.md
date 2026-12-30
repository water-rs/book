# Testing your UI

> **In this chapter, you will:**
>
> - Write a `#[waterui::test]` that mounts a view and drives it through the accessibility tree
> - Query elements, run semantic actions, and wait on conditions with frame or wall-clock budgets
> - Mount a rendered, styled session (`OffscreenApp`) for pointer gestures, animation sampling, FLIP perceptual diffs, golden baselines, and HTML gallery reports
> - Catch silent reactivity, i18n, layout, and accessibility bugs at compile time with `waterui-lints`
> - Run the suite with `cargo nextest`

A preview shows whether a view looks right. A test verifies that it behaves right on every commit without a simulator or device. `waterui-testing` mounts your view on Hydrolysis's headless runtime and exposes the accessibility tree as the test surface: you locate controls the same way a screen reader does, by role and label, and trigger the same semantic actions assistive technology invokes.

That design makes every behavioral test an accessibility check at the same time. A control you cannot find or operate through this tree is unreachable for VoiceOver and TalkBack users as well, so an untestable component points to a defect in the component rather than a limitation of the harness. See [Accessibility](../06-advanced/05-accessibility.md) for how labels reach the tree.

## Set up dev-dependencies

Add `waterui-testing` to the crate that owns the views:

```toml
[dev-dependencies]
waterui-testing = "0.7"   # the release line paired with `waterui` 0.6
hydrolysis-m3 = "0.5"     # only for styled or offscreen-rendered tests (or `hydrolysis-glass`)
```

A style-free semantic test needs no style package. The `#[waterui::test]` macro resolves `waterui-testing` from your `Cargo.toml` (including renamed keys) and produces a compile error naming the crate if it is missing.

## Your first test

The mounting form names a no-argument function that returns a view. The macro mounts it and passes the session into your test:

```rust
use waterui::prelude::*;
use waterui_testing::{Role, SemanticApp};

fn greeting() -> impl View {
    vstack((
        text!("Hello, WaterUI"),
        button("Continue").action(|| {}),
    ))
}

#[waterui::test(greeting, viewport = (360, 320))]
fn greeting_shows_text_and_button(app: &mut SemanticApp) {
    app.query().label("Hello, WaterUI").assert_exists();
    app.query().role(Role::BUTTON).label("Continue").assert_exists();
}
# fn main() {}
```

The macro expands to a standard `#[test]`, so do not stack `#[test]` on top of it. The test function takes one parameter and returns `()` or any `std::process::Termination` type (such as `Result<(), E>`). The attribute accepts an optional view path first, then `viewport = (width, height)` in logical points (default `390x844`), `theme = <style>`, and the bare `offscreen` flag. The macro also installs your crate's `ApplicationResources` and `i18n/` translation catalog so localized strings resolve just as they do in the app.

In `waterui::prelude`, this macro is named `ui_test` so a glob import never shadows Rust's built-in `#[test]`. Write it qualified as `#[waterui::test(..)]`.

The default mount runs on the semantic runtime (`SemanticApp`, an alias for `SessionApp<SemanticRuntime>`): a GPU-free pipeline whose accessibility tree comes from the view tree and widget semantics alone. It carries no style package and computes no layout geometry. The type system enforces this boundary: elements from a `SemanticApp` have no `bounds()` method and their queries have no pointer gestures.

## Own the state with the manual-mount form

When a test needs to read or mutate a `Binding` that the view closes over, omit the view path. The function receives a configured `UiBuilder` by value and calls `mount` itself:

```rust
use waterui::prelude::*;
use waterui_testing::UiBuilder;

#[waterui::test(viewport = (360, 200))]
fn stepper_updates_binding(ui: UiBuilder) {
    let quantity = Binding::i32(2);
    let for_view = quantity.clone();
    let mut app = ui.mount(move || stepper("Quantity", &for_view));

    app.query().label("Quantity").increment();
    assert_eq!(quantity.snapshot(), 3);

    app.query().label("Quantity").decrement();
    assert_eq!(quantity.snapshot(), 2);
}
# fn main() {}
```

`UiBuilder::mount` takes an `Fn` closure because the runtime can rebuild the view tree. Clone bindings into the closure and inspect the originals with `.snapshot()` in test code (never inside a view body).

You can also construct the builder directly outside the macro with `waterui_testing::ui()`, configuring `.viewport(w, h)`, `.scale_factor(f)`, `.hdr(bool)`, `.theme(style)`, `.with(service)`, and `.install(plugin)`. `.with` and `.install` layer services and plugins additively onto the session environment without discarding earlier entries. Direct `ui()` calls do not automatically install your crate's `catalog!()` unless you add `.install(waterui::catalog!())`. Test functions may be `async fn`; the macro runs them to completion via `waterui_testing::block_on`.

## Find elements

`app.query()` returns a `Query`. Chain narrowing filters, then finish with a terminal method:

| Narrowing | Matches |
|---|---|
| `.role(Role::BUTTON)` | Accessibility role (`BUTTON`, `LABEL`, `TEXT_INPUT`, `SWITCH`, `SLIDER`, `LIST_ITEM`, `DIALOG`, and more) |
| `.label("Wi-Fi")` / `.label_contains("Wi-")` | Accessible label, exact or substring |
| `.identifier("settings.wifi")` | Identifier attached with `.a11y_id(..)` |
| `.value("42")` / `.value_contains("4")` | Node value, exact or substring |
| `.placeholder(..)` / `.placeholder_contains(..)` | Text field placeholder |
| `.enabled(bool)`, `.selected(bool)`, `.checked(bool)`, `.mixed()`, `.expanded(bool)`, `.busy(bool)` | Interaction state |
| `.hidden(true)` | Hidden nodes (excluded by default) |
| `.content_type(ContentType)` | Text field content type (`waterui_testing::ContentType`) |
| `.within(&element)` / `.children_of(&element)` | Descendants or direct children of a resolved element |

| Terminal | Result |
|---|---|
| `.assert_exists()`, `.assert_not_exists()`, `.assert_ui_focus()` | Panics at your call site (`#[track_caller]`) with selector details and nearest candidates |
| `.exists()` | `bool` |
| `.single()` | The single matching `ElementRef`; panics on zero or multiple matches |
| `.optional()` | `Option<ElementRef>`; panics on multiple matches |
| `.all()` | An `ElementSet` with `len()`, `is_empty()`, `iter()`, and indexing by position or `NodeId` |

Every terminal, interaction, and wait method on `Query` carries `#[track_caller]`. When an assertion fails, the panic points directly to the line in your test file and prints the selector, the nearest candidate nodes in the accessibility tree, and (for waits) how many frames and how much time elapsed.

Most controls are reachable by role and label because WaterUI requires labels on controls. Even a control whose label is visually hidden with `.hide_label()` still matches by label text. When a view has no natural label, tag it with `.a11y_id(..)`; the same identifier is exposed to `XCUITest` and Android automation:

```rust
use waterui::prelude::*;

fn settings_row(enabled: &Binding<bool>) -> impl View {
    toggle("Wi-Fi", enabled).a11y_id("settings.wifi")
}
```

A resolved `ElementRef` holds a snapshot of its node. `element.node()` returns a `NodeSnapshot` with `role()`, text accessors (`label()`, `identifier()`, `value()`, `placeholder()`), state accessors (`enabled()`, `checked()`, `expanded()`), scroll probes (`supports_scroll_down()`, `supports_scroll_up()`, `supports_scroll_left()`, `supports_scroll_right()`, `supports_scroll_into_view()`), and `children()`:

```rust
use waterui::prelude::*;
use waterui_testing::{Role, SemanticApp};

fn submit() -> impl View {
    button("Submit").action(|| {}).disabled(true)
}

#[waterui::test(submit)]
fn submit_reports_disabled(app: &mut SemanticApp) {
    let element = app.query().role(Role::BUTTON).label("Submit").single();
    assert!(!element.node().enabled());
}
# fn main() {}
```

Each `ElementRef` is pinned to the tree revision that produced it. If a subsequent interaction rebuilds the tree, driving a stale handle panics and tells you to re-query. Chaining from `app.query()` resolves against the latest tree every time.

## Interact

Semantic interactions return `()` and panic immediately if the runtime reports the accessibility action unhandled, so calling `.tap()` on a disabled or missing control fails the test on the spot:

```rust
use waterui::prelude::*;
use waterui_testing::{Role, SemanticApp};

fn name_form() -> impl View {
    let name: Binding<Str> = binding(Str::from(""));
    vstack((
        field("Name", &name),
        text!("Saved: {name}"),
    ))
}

#[waterui::test(name_form)]
fn typing_updates_the_summary(app: &mut SemanticApp) {
    for name in ["你好,世界", "こんにちは世界", "안녕하세요 세계"] {
        app.query().role(Role::TEXT_INPUT).label("Name").set_text(name);
        app.query().label(format!("Saved: {name}")).assert_exists();
    }
}
# fn main() {}
```

| Call | Accessibility action |
|---|---|
| `.tap()` | Click |
| `.focus()` | Focus |
| `.set_text("..")` | Replace text field contents |
| `.increment()` / `.decrement()` | Step a stepper or slider |
| `.scroll_down()` / `.scroll_up()` / `.scroll_left()` / `.scroll_right()` | Scroll a scrollable container along one axis |
| `.scroll_into_view()` | Scroll enclosing containers until the element is visible |
| `.expand()` / `.collapse()` | Expand or collapse (fails as unhandled until a widget advertises these actions) |

For session-level keyboard and text input without a specific element target, call `app.text_input("..")`, `app.press_named_key("Tab")`, or `app.press_character_key("a")` (plus `press_named_key_with` and `press_character_key_with` when passing `Modifiers`). Each `press_*` call dispatches a full press-and-release keystroke so behavior matches across semantic and rendered runtimes. To hold a key across calls, use `key_down(KeyCode, Modifiers)` and `key_up(KeyCode, Modifiers)`. Both `KeyCode` and `Modifiers` are re-exported from `waterui_testing`.

After every interaction, the session automatically settles: it pumps until no input is queued, no spawned work is pending, and no animation or tree patch is scheduled (up to one second of virtual time). You never sleep after a tap. If a tap starts a transition and you want to observe frames in the middle of that transition rather than after it completes, see [Sample animation phases with `pump_for`](#sample-animation-phases-with-pump_for).

### Pointer gestures

Accessibility actions bypass pointer gesture recognizers. To test drags, hover states, secondary clicks, file drops, or pinch-to-magnify, mount a rendered `OffscreenApp` (next section). On `OffscreenApp`, `Query` adds `hover()`, `hover_at(nx, ny)`, `tap_at(nx, ny)`, `secondary_click()`, `secondary_click_at(nx, ny)`, `drag_between(fx, fy, tx, ty)`, `drag_by(dx, dy)`, `drag_by_with(dx, dy, options)`, `scroll_by(axis, delta)`, and `magnify(factor)`. Normalized coordinates run from `0.0` to `1.0` inside the element's bounds; `drag_by` takes a delta in logical points from the element's center. `secondary_click` performs a right-button click, the gesture that opens `.context_menu` on desktop pointers; `scroll_by` takes `waterui_testing::Axis::{Horizontal, Vertical}` and a delta in logical points (positive scrolls forward, `Axis::All` panics). `long_press(duration)` and `long_press_at(nx, ny, duration)` hold a press for the given `Duration` and release — `waterui_testing::DEFAULT_LONG_PRESS_DURATION` gives the framework's 500 ms hold — so long-press context menus can be tested the same way:

```rust,ignore
use waterui::prelude::*;
use waterui_testing::{DragOptions, Role, UiBuilder};

#[waterui::test(theme = hydrolysis_m3::Material3::defaults(), viewport = (360, 200))]
fn slider_follows_a_drag(ui: UiBuilder) {
    let volume = Binding::f64(0.5);
    let for_view = volume.clone();
    let mut app = ui.mount_offscreen(move || slider("Volume", &for_view));

    let options = DragOptions::default()
        .with_steps(12)
        .with_frame_per_step(true);
    app.query()
        .role(Role::SLIDER)
        .label("Volume")
        .drag_by_with(80.0, 0.0, options);
    assert!(volume.snapshot() > 0.5);
}
```

`with_frame_per_step(true)` pumps one frame between samples so gesture recognizers observe motion velocity instead of receiving every point in a single tick. The default is six steps with a mouse pointer and no intermediate frame pumps; `.with_pointer(PointerKind::Touch)` dispatches touch events instead. Scroll views claim touch drags only after `app.set_touch_scroll_config(..)` provides platform scroll parameters (such as Hydrolysis's `TouchScrollConfig::android_default()`).

On `OffscreenApp` itself, you can also send viewport-coordinate input directly: `tap_at`, `scroll_at`, `hover_at`, `secondary_click_at`, `long_press_at`, `pointer_down_at`, `pointer_up_at`, `magnify_at`, `hover_files_at`, `drop_files_at`, and `cancel_files_hover`, along with `queue_*` twins that enqueue events without settling.

## Wait on conditions, never on the clock

Asynchronous updates from spawned tasks, reactive changes made outside an interaction, or multi-frame rebuilds are checked with condition waits on `Query`.

`Query` exposes two wait styles, each available with a wall-clock `Duration` timeout or a deterministic frame budget:

| Family | Wall-clock timeout | Frame budget | Behavior |
|---|---|---|---|
| Asserting (`#[track_caller]`) | `assert_exists_within`, `assert_not_exists_within`, `assert_value_eq_within`, `assert_ui_focus_within` | `assert_*_within_frames(n)` | Panics at the call site with selector and candidate details on timeout |
| Boolean | `wait_for_existence`, `wait_for_nonexistence`, `wait_for_value_eq`, `wait_for_ui_focus` | `wait_for_*_within_frames(n)` | Returns `bool`; always wrap the result in `assert!` |

```rust
use core::time::Duration;
use waterui::prelude::*;
use waterui_testing::UiBuilder;

#[waterui::test]
fn status_reaches_ready(ui: UiBuilder) {
    let status: Binding<Str> = binding(Str::from("Loading"));
    let for_view = status.clone();
    let mut app = ui.mount(move || text!("{for_view}"));

    // Mutating a binding directly does not auto-settle the session.
    status.set(Str::from("Ready"));
    app.query()
        .label("Ready")
        .assert_exists_within_frames(4);

    assert!(
        app.query()
            .label("Ready")
            .wait_for_existence(Duration::from_secs(2)),
        "status label should read Ready within two seconds"
    );
}
# fn main() {}
```

To wait on multiple conditions together, turn queries into `Expectation` values with `Query::expect_exists`, `expect_not_exists`, `expect_value_eq`, or `expect_ui_focus` (or build them from a detached `Selector` via `Expectation::exists(selector)`), then pass them to `app.wait_for`. It returns a `WaitResult` (`Completed`, `TimedOut`, `IncorrectOrder`, or `InvertedFulfillment`):

```rust
use core::time::Duration;
use waterui_testing::{SemanticApp, WaitOptions, WaitResult};

fn saved_then_idle(app: &mut SemanticApp) {
    let saved = app.query().label("Saved").expect_exists();
    let spinner_gone = app.query().label("Saving").expect_not_exists();
    let result = app.wait_for(
        &[saved, spinner_gone],
        WaitOptions::new(Duration::from_secs(2)).enforce_order(true),
    );
    assert_eq!(result, WaitResult::Completed);
}
```

`enforce_order(true)` requires non-inverted expectations to become true in slice order. `Expectation::inverted()` forbids a condition, failing with `WaitResult::InvertedFulfillment` if it ever holds. `WaitOptions::default()` uses a two-second timeout without order enforcement.

Waits pump immediately while the runtime has scheduled work and only touch wall-clock time while waiting on external work such as an image decoder thread or network I/O.

> **Never call `std::thread::sleep` in a test.** The animation clock advances when frames are pumped, not when wall-clock time elapses. Sleeping freezes the clock, causes every deferred animation step to jump to completion on the next frame, and makes mid-transition captures silently show the final frame.

## Rendered sessions, `OffscreenSession`, and style packages

The semantic runtime produces no pixels. To read element `bounds()`, dispatch pointer gestures, advance the virtual animation clock, or capture images, attach a style with `theme =` (any `hydrolysis::Style`, re-exported as `waterui_testing::Style`, such as `hydrolysis_m3::Material3::defaults()` or `hydrolysis_glass::Glass::defaults()`) and pass the `offscreen` flag so the test receives `&mut OffscreenApp`:

| Session | Mounted by | Capabilities |
|---|---|---|
| `SemanticApp` | default; `ui().mount(..)` | Queries, accessibility actions, waits, keyboard and text input |
| `SemanticApp` with style tokens | `ui().theme(style).mount(..)` | Same semantic runtime, with the style's tokens installed in the environment |
| `OffscreenApp` | `offscreen` flag; `ui().theme(style).mount_offscreen(..)` | Everything above, plus `bounds()`, pointer gestures, `pump_for`, `pump_until`, `snapshot()`, `capture_snapshot()` |

`offscreen` requires both `theme =` and a view path. In manual-mount form, keep the plain `ui: UiBuilder` parameter type (no generic wrapper is needed) and call `ui.mount_offscreen(..)` directly, as in the slider drag example above. To mount an entire `App` factory (`impl FnOnce(Environment) -> App`), call `waterui_testing::mount_app(app, style)` (which sizes the viewport from the first window's frame) or `ui().theme(style).viewport(w, h).scale_factor(s).mount_app(app)`.

Under the hood, `SessionApp<R>` (aliased as `SemanticApp<R>`) wraps any runtime implementing `waterui_testing::OffscreenSession` (re-exported from `waterui_backend_core::offscreen`). That trait defines how an offscreen backend pumps virtual frames, delivers input, dispatches accessibility actions, and reports tree updates, which is the same contract `water preview test` uses across both Hydrolysis and Apple preview hosts.

Styled sessions resolve font families strictly against fonts installed on the host plus `local_path` font files declared under `[[package.metadata.waterui.assets.font]]` in your dependency graph. Missing font families fail the test by name. Fonts declared only by registry name or `remote_path` are staged by the `water` CLI, so install them on the machine running `cargo nextest` if your theme depends on them.

### Sample animation phases with `pump_for`

Each pumped frame advances the virtual clock by one fixed 16 ms step (`VIRTUAL_FRAME`). On an `OffscreenApp`, `pump_for(duration)` advances the clock deterministically without reading pixels back. Because normal interactions settle animations to completion, trigger the transition either by mutating a binding you own or by using a `queue_*` input method (`queue_pointer_down_at`, `queue_pointer_up_at`, `queue_key_press`, `queue_key_release`, `queue_text_input`), then step through the transition:

```rust,ignore
use core::time::Duration;
use waterui::animation::Animation;
use waterui::prelude::*;
use waterui_testing::UiBuilder;

#[waterui::test(theme = hydrolysis_m3::Material3::defaults(), viewport = (390, 844))]
fn fade_in_phases(ui: UiBuilder) {
    let opacity = Binding::f32(0.0);
    let for_view = opacity.clone();
    let mut app = ui.mount_offscreen(move || {
        text("Hello").opacity(for_view.with(Animation::linear(Duration::from_millis(400))))
    });

    opacity.set(1.0);
    app.pump_for(Duration::from_millis(200));
    app.capture_snapshot("gallery", "fade-in", "halfway");
    app.pump_for(Duration::from_millis(400));
    app.capture_snapshot("gallery", "fade-in", "settled");
}
```

`snapshot()` pumps one frame and returns a `Snapshot` with `width()`, `height()`, and `rgba8()`. `snapshot_with_popups()` does the same but expands the image bounds to the union of the main window and any open popup windows — context menus and other popup presentations that overflow the window — leaving the extra area transparent. For work backed by real external I/O, `pump_until(timeout, || ready)` pumps frames, yields to the local executor while idle, and returns whether the predicate became true before `timeout`.

### Snapshots, FLIP visual diffs, and HTML gallery reports

`app.capture_snapshot(suite, case, stage)` saves a PNG to `<suite>/<case>/<stage>.png` under `WATERUI_TEST_ARTIFACTS_DIR` (or `waterui-testing-artifacts` inside the system temp directory when unset) and returns a `CapturedSnapshot`. To write a PNG to a specific location, call `shot.save_png(path)`, which creates parent directories automatically.

`waterui-testing` also includes built-in blank-frame detection and pure-Rust NVIDIA LDR-FLIP perceptual image comparison (under the default `flip` feature):

```rust
use waterui_testing::{FlipThresholds, Snapshot};

fn check_visual_diff(reference: &Snapshot, candidate: &Snapshot) {
    assert!(
        !candidate.analyze_blank().is_blank(),
        "rendered frame must not be blank"
    );

    let diff = reference
        .compare_flip(candidate)
        .expect("reference and candidate dimensions must match");
    let failures = FlipThresholds::cross_backend_parity().evaluate(&diff.metrics());
    assert!(failures.is_empty(), "FLIP diff exceeded limits: {failures:?}");
}
```

`FlipThresholds::strict()` checks tight equivalence (such as GPU vs CPU painters), while `FlipThresholds::cross_backend_parity()` allows small font-rasterization and anti-aliasing differences across backends (for example Apple vs Hydrolysis). You can render a perceptual error heatmap with `magma_heatmap`. When the optional `gallery` feature is enabled on `waterui-testing`, build a `GalleryReport` from `SuiteReport`, `CaseReport`, and `StageReport` entries and call `write_gallery_artifacts` to emit `report.json` alongside a self-contained static `index.html` viewer. `water preview --all --reference <backend>` uses this same pipeline.

Use blank-frame checks and FLIP diffs for what they are good at: catching blank surfaces and spotting regressions against a known reference render. For judging whether a new view actually looks right, open the PNG and inspect it by eye. Avoid ad-hoc pixel-count heuristics or dominant-color checks, and verify layout geometry through `bounds()` rather than tagging decorative fills with accessibility identifiers.

### Golden baselines

When a checked-in PNG should be the reference, `GoldenStore` compares a `Snapshot` against a baseline committed beside your tests. Baselines live at `<root>/<case>/<stage>.png`, and the threshold picks the comparison: `GoldenThreshold::exact()` requires every pixel identical, `tolerant(max_channel_delta, max_differing_fraction)` allows small per-channel drift, and `perceptual()` / `perceptual_display_p3()` run the FLIP perceptual metric (the `perceptual_*` variants need the default `flip` feature).

```rust
use waterui_testing::{GoldenStore, GoldenThreshold, Snapshot};

fn check_golden(shot: &Snapshot) {
    let goldens = GoldenStore::new("tests/golden")
        .with_threshold(GoldenThreshold::perceptual_display_p3());
    goldens.assert_match("card", "light", shot);
}
# fn main() {}
```

`assert_match(case, stage, &snapshot)` returns the `GoldenReport` on success and panics on mismatch; `check(...)` returns `Result<GoldenReport, VisualDiffError>` when you need the report instead of a panic. On a mismatch the baseline is left untouched and `<stage>.actual.png` plus a `<stage>.diff.png` visualization are written under `golden-diffs/<case>/` inside `WATERUI_TEST_ARTIFACTS_DIR`. Run the suite once with `WATERUI_UPDATE_GOLDENS=1` to record or refresh baselines in place (`1`, `true`, `yes`, `all` enable; `0`, `false`, `no` or unset compare only; any other value is an error). `Snapshot::compare_golden(baseline_path, threshold)` and `Snapshot::assert_golden(baseline_path, threshold)` give the same check for a single baseline file without a `GoldenStore`; `Snapshot::compare_exact` and `pixel_diff_snapshot` are the underlying exact-diff and magenta-overlay tools.

## Catch silent bugs with `waterui-lints`

Standard `rustc` and `clippy` catch syntax and type errors, but some WaterUI bugs compile cleanly and fail only at runtime: freezing a view with `.snapshot()` inside its body, dropping a `wait_for_*` boolean, sleeping on the UI thread, or hiding a control visually with `.opacity(0.0)` while leaving it exposed to screen readers.

[`water-rs/lints`](https://github.com/water-rs/lints) is a [dylint](https://github.com/trailofbits/dylint) library that checks WaterUI code on type-resolved HIR inside the compiler. The lint library runs on a pinned nightly toolchain — check the `rust-toolchain.toml` of the revision you pin for the exact nightly (it does not replace your project's default toolchain):

```bash
cargo install --locked cargo-dylint dylint-link
rustup toolchain install nightly-2026-10-30 --component rustc-dev --component llvm-tools-preview
```

Add the library to your workspace `Cargo.toml` (pin a commit revision while releases are untagged):

```toml
[workspace.metadata.dylint]
libraries = [{ git = "https://github.com/water-rs/lints", rev = "<commit-sha>" }]
```

Then run from the workspace root (`--fail-on-no-libraries` catches an empty configuration rather than silently passing):

```bash
cargo dylint --all --fail-on-no-libraries -- --all-targets
```

Lints are organized into five groups that behave like ordinary `rustc` lints (`#[allow(...)]` and `-W <group>` work directly):

| Group | Default | Examples of what it catches |
|---|---|---|
| `waterui_correctness` | deny | `signal_get_in_view`, `discarded_wait_result`, `thread_sleep_in_test`, `thread_sleep_in_ui`, `task_handle_dropped`, `spawn_local_in_app` |
| `waterui_suspicious` | warn | `state_created_in_rebuilt_scope`, `non_reactive_ui_state`, `blocking_in_ui_context`, `watch_for_reactive_value`, `watch_over_collection`, `format_in_text`, `plural_bypass`, `list_in_scroll`, `spacer_in_zstack`, `opacity_as_visibility`, `on_tap_on_control` |
| `waterui_style` | warn | `binding_parameter_by_value`, `computed_parameter`, `handler_captures_binding`, `if_else_view`, `manual_binding_mutation`, `manual_signal_combinator`, `needless_anyview` |
| `waterui_pedantic` | allow | `missing_translation`, `orphan_translation`, `long_text_key`, `hardcoded_theme_value`, `on_change_derives_binding` |
| `waterui_a11y` | allow | `empty_label_literal`, `image_without_label`, `tappable_without_role` |

`--all` loads every configured library but does not enable the opt-in (`allow`) groups; prefix the check with `DYLINT_RUSTFLAGS='-W waterui_pedantic -W waterui_a11y'` to include them, or use `#[warn(...)]` on the items you want. Many style and correctness lints provide automatic fixes (`cargo dylint --all --fix -- --all-targets`).

## Run the suite

Run UI tests with `cargo nextest run`, which isolates each test in its own process:

```bash
cargo nextest run -p my-app
cargo nextest run -p my-app -E 'test(greeting_shows_text_and_button)'
cargo nextest run -p my-app -E 'test(typing_updates_the_summary)' --no-capture
cargo test --doc
```

`--no-capture` prints diagnostics and runs tests serially, so pair it with `-E` to narrow the selection. Process isolation means tests cannot accidentally rely on another test's global setup; fix any order dependency instead of falling back to `cargo test`. Nextest does not execute doctests, so run `cargo test --doc` separately. Log test diagnostics through `waterui::log` (`tracing`), not `println!`.

From a project directory, `water preview test` runs assertions against `#[preview]` targets directly; see [Previews](01-preview.md). To drive a live app interactively from an agent, see [Driving your app from an agent](06-mcp.md).

## What's next

Once behavior is verified, measure frame cost and structural rebuilds in [Benchmarks](04-benchmarks.md).
