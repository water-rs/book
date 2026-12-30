# Frame benchmarks with `water bench`

> **In this chapter, you will:**
>
> - Write a `#[waterui::bench]` function that mounts a view and measures named interaction scenarios
> - Queue per-frame work with `redraw`, `scroll_at`, `pointer_*`, and `query()` without accidentally settling
> - Set frame-time, rebuild-ratio, and layer budgets in the attribute and tighten them via `water bench`
> - Export human, JSON, HTML, and `github-action-benchmark` reports
> - Decide which budgets belong in CI and which belong on a quiet dedicated device

A view can pass every behavioral test and still burn through its frame budget: a scroll handler that rebuilds the entire view tree on every wheel tick, a clip stack that grows linearly with row count, or a redundant GPU surface layer per item. `#[waterui::bench]` mounts a view in the offscreen Hydrolysis runtime, executes a scenario across warmup and sampled frames, and records phase timings alongside renderer counters. `water bench` runs every benchmark in a crate, aggregates the results, and fails when any budget is exceeded.

Benchmarks live beside your tests and share the same dev-dependencies (`waterui-testing` plus a Hydrolysis style package such as `hydrolysis-m3` or `hydrolysis-glass`). Read [Testing your UI](03-testing.md) first if you have not set up `waterui-testing` yet.

## A first bench

The mounting form names a no-argument view function, specifies a `theme`, and receives `&mut PerfApp`:

```rust,ignore
use waterui::prelude::*;
use waterui_testing::PerfApp;

fn feed() -> impl View {
    text("Feed")
}

#[waterui::bench(feed, theme = hydrolysis_m3::Material3::defaults(), viewport = (390, 844), max_rebuild_ratio = 0.1)]
fn feed_frames(perf: &mut PerfApp) {
    perf.measure("steady-redraw", |run| run.redraw());
    perf.measure("wheel-scroll", |run| {
        run.scroll_at(195.0, 600.0, 0.0, -24.0, false);
    });
}
```

Any `hydrolysis::Style` works for `theme =`. The argument is required because benchmarks render real GPU frames through a style package; omitting it is a compile error.

Attribute arguments accepted by `#[waterui::bench(...)]`:

| Argument | Meaning |
| --- | --- |
| leading path (no `=`) | Optional no-argument view function to mount |
| `theme = <style>` | Hydrolysis style to render with (required) |
| `viewport = (width, height)` | Logical window size as `u32`s (default `390x844`) |
| `max_p95_us`, `max_mean_us` | Frame-time ceilings in microseconds |
| `max_rebuild_ratio` | Maximum fraction of sampled frames that rebuilt (`0.0..=1.0`) |
| `max_scene_layers` | Maximum compositor layers submitted in a single frame |
| `max_gpu_surface_layers` | Maximum embedded GPU surface mounts in a single frame |
| `max_clip_layers` | Maximum clip layers pushed in a single frame |

All budget arguments are optional, apply to every scenario recorded inside the bench, and cannot be repeated. The macro expands to a plain `#[test]` named `waterui_bench_<function_name>`, which is how `water bench` discovers benchmarks through `cargo nextest`.

Bench functions are synchronous. In the mounting form, the function returns `()` and fails at runtime if it never calls `perf.measure`.

## What a measurement does

`PerfApp::measure(name, automation)` takes a scenario name and a closure `FnMut(&mut PerfRun<'_>)`. For each repetition, it mounts a fresh offscreen app, runs the configured warmup frames, then runs the sampled frames. Before every frame it calls your closure once, then advances exactly one frame on a synthetic 120 Hz clock. Whatever your closure queued is processed by that single frame, and only sampled frames count toward the statistics.

`PerfRun` exposes:

| Method | Behavior |
| --- | --- |
| `redraw()` | Requests a redraw for the next frame without changing state |
| `scroll_at(x, y, dx, dy, is_line_delta)` | Queues a wheel or trackpad scroll event |
| `pointer_move(x, y)` | Queues a mouse move |
| `pointer_down(x, y)` / `pointer_up(x, y)` | Queues a primary pointer press or release |
| `query()` | Starts a queued semantic query (`Query<'_, HeadlessRuntime, Queued>`) whose actions queue for the next measured frame without settling |
| `app()` | Returns read-only `&OffscreenApp` access to inspect state mid-run |
| `frame()` | Advances one extra untimed frame immediately and returns its `FrameTiming` |

Because `app()` returns an immutable `&OffscreenApp`, the compiler prevents you from accidentally calling settling interactions inside a measurement loop. Use `run.query()` (for example `run.query().label("Count").increment()`), `pointer_*`, `scroll_at`, `redraw()`, or direct `Binding` mutations so the UI work lands inside the frame being timed.

A steady scroll scenario nudges content on every frame:

```rust,ignore
perf.measure("steady-scroll", |run| {
    run.scroll_at(195.0, 600.0, 0.0, -24.0, false);
});
```

A drag consists of a press, repeated moves, and a release. Because the closure persists across warmups and repetitions while each repetition mounts a fresh app, express a drag as a repeating cycle using a local frame counter:

```rust,ignore
let mut frame = 0_u32;
perf.measure("drag", move |run| {
    let phase = frame % 30;
    let x = 100.0 + phase as f32 * 4.0;
    match phase {
        0 => run.pointer_down(x, 400.0),
        29 => run.pointer_up(x, 400.0),
        _ => run.pointer_move(x, 400.0),
    }
    frame += 1;
});
```

You can call `perf.measure` as many times as needed; each call becomes its own named scenario in the output report.

## Benches that own state

When the view closes over a `Binding` that the benchmark mutates directly, omit the view path. The bench receives the configured `UiBuilder` by value, calls `ui.perf_with`, and returns the resulting `PerfReport`:

```rust,ignore
use waterui::prelude::*;
use waterui_testing::{PerfReport, UiBuilder};

#[waterui::bench(theme = hydrolysis_m3::Material3::defaults(), max_rebuild_ratio = 0.2)]
fn counter_updates(ui: UiBuilder) -> PerfReport {
    let count = Binding::i32(0);
    let count_for_view = count.clone();
    ui.perf_with(
        move || {
            let count = count_for_view.clone();
            text!("Count: {count}")
        },
        |perf| {
            perf.measure("increment", |_run| {
                *count.get_mut() += 1;
            });
        },
    )
}
```

The view factory passed to `perf_with` must be `Fn() -> V + 'static` so each repetition can mount a clean view tree, while the measurement closure borrows local state directly without needing `'static`.

## Why the rebuild ratio matters

WaterUI updates are fine-grained: changing a `Binding` updates only the nodes that read it ([Reactive state](../02-core/02-reactive.md)). Hydrolysis retains its render tree and refreshes only the changed regions. A frame counts as rebuilt when Hydrolysis had to reconstruct the tree from scratch or drain queued local async work that triggered a rebuild. During steady scrolling or binding updates, the rebuild ratio (`rebuilt frames / sampled frames`) should stay near zero.

A regression that discards the retained tree on every input can still look fast on a developer workstation, but the rebuild ratio exposes it immediately regardless of CPU or GPU speed. The same holds for `max_scene_layers`, `max_gpu_surface_layers`, and `max_clip_layers`: they are deterministic maxima over sampled frames, independent of host load.

## Smoke mode under `nextest`

Running `cargo nextest run` executes every `#[waterui::bench]` test as part of the normal test suite. When none of `WATERUI_BENCH_SAMPLES`, `WATERUI_BENCH_WARMUPS`, or `WATERUI_BENCH_REPETITIONS` is set, benchmarks automatically drop into smoke mode: 0 warmups, 2 samples, 1 repetition, and no budget enforcement. Every benchmark stays compiled and tested on every commit without slowing down unit test runs or flaking on busy machines.

Setting any of those variables activates a full run with in-process budget enforcement (defaulting unset variables to 10 warmups, 120 samples, and 7 repetitions). A violated budget panics with the bench name, scenario name, metric, actual value, and limit. `water bench` sets these variables for you.

## Running `water bench`

```bash
water bench                             # run every bench in the current crate
water bench scroll                      # run benches whose test name contains "scroll"
water bench --path examples/stress      # run benches in another crate
water bench --samples 240 --warmups 20 --repetitions 5
water bench --format html -o report.html
water bench --format json               # write JSON to stdout, or to a file with -o
water bench --gha bench.json            # export github-action-benchmark JSON
water bench --max-p95-us 8000           # tighten p95 budget from the command line
water bench --build-artifact bench.zip  # package benches into a portable archive
water bench --artifact bench.zip        # run a prebuilt archive (no Cargo needed)
```

`water bench` requires `cargo-nextest` (and prints installation instructions if missing). Inside `--path`, it executes `cargo nextest run --no-fail-fast` with filter `test(waterui_bench_)` (or `test(waterui_bench_) & test(<FILTER>)`), passing the run configuration and any `--max-*` caps via environment variables.

| Flag | Default | Meaning |
| --- | --- | --- |
| `[FILTER]` | none | Substring matched against the full test name (including module path) |
| `--path` | `.` | Project or crate directory containing the benches |
| `--samples` | `120` | Recorded frames per measurement (must be greater than `0`) |
| `--warmups` | `10` | Unrecorded warmup frames before sampling |
| `--repetitions` | `7` | Independent repetitions, each mounting a fresh app (must be greater than `0`) |
| `--report-dir` | temp dir | Directory for per-bench JSON files (existing `.json` files in it are cleared first) |
| `--build-artifact` | none | Build a self-contained bench archive at `PATH` instead of running; rejects `--report-dir`, `--output`, and `--gha` |
| `--artifact` | none | Run benches from a prebuilt archive or extracted directory instead of building with Cargo; conflicts with `--path` |
| `--format` | `human` | `human`, `json`, or `html` |
| `-o`, `--output` | stdout (`json`), `waterui-bench-report.html` (`html`) | Output path for `json` or `html` |
| `--gha` | none | Write `customSmallerIsBetter` JSON for `github-action-benchmark` |
| `--max-p95-us`, `--max-mean-us` | none | Tighten frame-time budgets |
| `--max-rebuild-ratio` | none | Tighten the rebuild ratio ceiling (`0.0..=1.0`) |
| `--max-scene-layers`, `--max-gpu-surface-layers`, `--max-clip-layers` | none | Tighten renderer layer budgets |

CLI `--max-*` flags can only tighten budgets: the stricter of the attribute budget and the CLI flag wins, and a CLI flag can also add a budget to a bench that declared none. If any bench panics or breaches a budget, `water bench` exits with an error.

### Portable bench artifacts

Wall-clock numbers are only meaningful on quiet hardware, so `water bench` can carry the suite to the machine that runs it. `--build-artifact bench.zip` compiles every `#[waterui::bench]` test binary for the host triple and packs it with the crate's declared fonts into one self-contained zip (optionally narrowed by the positional filter); `--report-dir`, `--output`, and `--gha` are rejected in this mode because nothing is measured. Copy the archive to the benchmark machine and run `water bench --artifact bench.zip` — it needs no sources, Cargo, `cargo-nextest`, or network, and every run flag (`--samples`, `--max-*`, `--format`, `--gha`) applies exactly as in a local run. `--artifact` also accepts the extracted archive directory and conflicts with `--path`.

Every output format reports the same underlying data:

- `human` prints one summary block per scenario: sample, rendered, and idle frame counts; mean, median, p95, min, and max frame times; rebuilt frames and missed 120 fps / 60 fps counts; per-phase timings (`rebuild`, `build`, `dispatch`, `finish`, `render`, `animation`, `input`); layer counts, max clip depth, measurement-cache hit rates, and headroom for every configured budget.
- `json` writes the structured schema for scripts and pipelines.
- `html` generates a standalone page with interactive frame timelines, phase breakdowns, and resource charts.
- `--gha` exports p95 and mean frame times in microseconds named `<crate>/<bench>/<measurement> <metric>`.

## What should gate CI

Wall-clock frame times reflect a real GPU pipeline. Shared CI runners have enough thermal and noisy-neighbor variance to drown out real regressions, so do not gate merges on `max_p95_us` or `max_mean_us` on shared runners. Measure wall-clock timings on a quiet dedicated device and compare against baselines from that same machine.

Structural counters are deterministic for a given view and scenario, which makes them reliable CI gates:

- Put `max_rebuild_ratio` and the layer ceilings (`max_scene_layers`, `max_gpu_surface_layers`, `max_clip_layers`) in `#[waterui::bench(...)]` so every full `water bench` run enforces them everywhere.
- Leave `max_p95_us` and `max_mean_us` out of shared CI gates; pass them on the command line (`--max-p95-us`) on dedicated hardware, or track trends over time with `--gha`.

`water bench` measures the offscreen Hydrolysis pipeline. It tells you the per-frame cost under the self-drawn renderer, not under the native Apple backend.

## Next steps

- Inspect live frame timings, accessibility trees, and main-thread stalls in [The inspector](05-inspector.md).
- Cover functional behavior and accessibility in [Testing your UI](03-testing.md).
- Read how Hydrolysis retains and updates scenes in [How WaterUI renders](../08-internals/01-rendering.md).
