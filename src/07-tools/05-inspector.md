# The inspector

> **In this chapter, you will:**
>
> - Understand how the `inspector` and `inspector-signals` features work, why `wasm32` excludes them, and what a debug build binds
> - Attach the inspector desktop app to a running debug build with `water inspector`
> - Reach remote macOS, Linux, Windows, iOS, and Android endpoints using `--platform`, `--target`, `--device`, and `WATERUI_INSPECTOR_TOKEN`
> - Read the seven inspector sections: overview, frames, tree, audit, tasks, logs, and signals
> - Wire the inspector recorders and probes into a custom backend

`water preview` shows what a single view looks like, but it cannot explain why a live frame took 40 ms, which future stalled the main thread, or which `Binding` triggered a subtree update. The inspector handles live diagnostics. It is a standalone WaterUI desktop app built and launched by `water inspector` that connects over TCP to an endpoint compiled into your running app and streams live telemetry.

Every channel is subscription-driven. Each producer (the task probe, the rendering backend, the log layer, and the reactive-graph bridge) checks an atomic bitmask (`EventHub::wants`) before measuring or allocating anything. When no inspector is attached, an unobserved event costs one relaxed atomic load.

## Enabling the features

The endpoint lives at `waterui::inspector`, which is compiled only when the `inspector` feature is enabled and the target is not `wasm32`. Because the endpoint opens a TCP listener (`TcpListener` plus a background dispatcher thread), browser WebAssembly builds have no inspector module at all. Neither feature is in `waterui`'s `default` set; both are included in `all`.

| Feature | What it adds |
|---------|--------------|
| `inspector` | The TCP hub and endpoint: frames, accessibility tree, main-thread task occupancy, and `tracing` logs |
| `inspector-signals` | Implies `inspector` and compiles the reactive-graph bridge (`SignalBridge`) over `nami`'s graph observer |

You rarely need to add `inspector` manually to an app crate. Both `waterui-apple` and `hydrolysis` define an opt-in `inspector` feature that the `water` CLI turns on automatically for development sessions (`water run` and `water preview`), while keeping release packages lean. Crates built outside the CLI's managed launchers opt in explicitly:

```toml
[dependencies]
waterui = { version = "0.6", features = ["inspector"] }
```

Compiling the module in does not open a socket on its own; the build profile and environment variables below decide when it binds.

Opt into `inspector-signals` explicitly when you want reactive-graph observation (`waterui = { version = "0.6", features = ["inspector-signals"] }`). The CLI forwards `inspector-signals` to the Hydrolysis launcher automatically when your app enables it, and the inspector app leaves the Signals channel unsubscribed until you turn it on from Overview.

## What a debug build publishes

A backend initializes the endpoint through `waterui::inspector::maybe_init_from_env`. Startup behavior falls into four cases:

| Situation | Result |
|-----------|--------|
| `WATERUI_INSPECTOR_TOKEN` is set | The TCP endpoint binds and listens immediately with that token, in both debug and release builds. Use this when launching an app yourself and attaching from the start. |
| Debug build, no token in the environment | The runtime is prepared lazily. Nothing binds or advertises until you request inspection (for example through an "Inspect element" context-menu action calling `InspectorRuntime::inspect_node`, or a call to `InspectorRuntime::open`). |
| Release build, no token | Returns `None`. Release builds never inspect unless configured explicitly through the environment. |
| Invalid env var or socket bind failure | Logs a warning through `tracing` and returns `None`; inspection stays disabled. |

An idle app that nobody is inspecting holds no open port and writes no advertisement file.

Every bound endpoint requires token authentication. When `WATERUI_INSPECTOR_TOKEN` is unset in a debug build, the runtime generates a 128-bit random token per process from the OS random source (32 lowercase hex characters). `Debug` formatting for `InspectorEndpointInfo` and `InspectorServerConfig` prints `[redacted]` in place of the token.

Bind address defaults depend on where the app runs:

- Desktop debug builds bind loopback (`127.0.0.1`) because the inspector runs on the same machine.
- iOS and Android debug builds bind all interfaces (`0.0.0.0`) so your development computer can reach them.
- Port defaults to `0`, letting the OS pick an ephemeral port.

When configured via environment variables, the endpoint binds `WATERUI_INSPECTOR_HOST` and `WATERUI_INSPECTOR_PORT` instead (defaulting to `127.0.0.1` and `0` on every platform).

Once listening, the runtime writes a discovery advertisement file (app name, PID, backend name, socket address, and token) into a per-user `waterui-inspector` cache directory. `water inspector` scans those files for local targets. Dropping `InspectorRuntime` removes the file, and stale entries whose PID no longer exists are skipped. Set `WATERUI_INSPECTOR_DISCOVERY_DIR` to override the directory (useful for sandboxed apps that cannot write to the shared user cache).

### Environment variables

`InspectorServerConfig::from_env` reads these variables (only `WATERUI_INSPECTOR_TOKEN` is required):

| Variable | Meaning | Default |
|----------|---------|---------|
| `WATERUI_INSPECTOR_TOKEN` | Enables the endpoint and sets the required client credential | none (lazy in debug, off in release) |
| `WATERUI_INSPECTOR_HOST` | IP address to bind | `127.0.0.1` |
| `WATERUI_INSPECTOR_PORT` | TCP port to bind | `0` (ephemeral) |
| `WATERUI_INSPECTOR_TASK_WINDOW_MS` | Aggregation window for main-thread task occupancy | `100` |
| `WATERUI_INSPECTOR_STALL_RATIO` | Fraction of the frame budget above which a poll counts as a stall | `0.90` |

## Attaching with `water inspector`

Start your app in a debug build, then attach from another terminal:

```bash
water inspector
```

With no flags, `water inspector` reads local advertisement files, builds the inspector client against your project, and opens its window. During the TCP handshake, the server verifies both the token and the protocol build commit; a mismatched commit fails with an `inspector protocol mismatch` error. The CLI remains attached until you close the inspector window or press `Ctrl-C`.

If no debug build is advertising locally, the command exits with an error. If multiple builds are running, it prints each target's name, PID, and address and asks you to pick one with `--target`.

### Options

| Option | Meaning |
|--------|---------|
| `-p`, `--platform` | `local` (default), `macos`, `linux`, `windows`, `ios`, or `android`: where the inspected app runs |
| `--target ip:port` | Numeric socket address (`IP:port`, not a hostname); required for remote platforms |
| `-d`, `--device` | Android device serial or AVD name (only valid with `--platform android`) |
| `--path` | Project directory (defaults to `.`) |
| `--offline` | Build the inspector client without network access |

The inspector UI always runs on your development computer. `--platform` only tells the CLI how to reach the target's TCP endpoint.

### Reaching an app off this machine

Remote devices and other hosts cannot be discovered through local cache files, so you supply both `--target` and `WATERUI_INSPECTOR_TOKEN`. The CLI refuses a `--token` flag on purpose because command-line arguments are visible to other local processes.

```bash
# iOS simulator shares the Mac's loopback address
WATERUI_INSPECTOR_TOKEN=<token> water inspector --platform ios --target 127.0.0.1:50123

# Physical iOS device needs its routable LAN address
WATERUI_INSPECTOR_TOKEN=<token> water inspector --platform ios --target 192.168.1.42:50123

# Remote Linux host
WATERUI_INSPECTOR_TOKEN=<token> water inspector --platform linux --target 192.168.1.20:50123
```

For `local` or the host's own desktop OS, you can omit `--target` to use discovery, or pass `--target` without `WATERUI_INSPECTOR_TOKEN` so the CLI looks up the matching local advertisement by port. Every other platform requires both `--target` and `WATERUI_INSPECTOR_TOKEN`.

Because desktop debug builds default to `127.0.0.1`, inspecting a desktop app from another machine requires launching that app with `WATERUI_INSPECTOR_TOKEN` and a routable `WATERUI_INSPECTOR_HOST` (plus `WATERUI_INSPECTOR_PORT` if you want a fixed port).

### Android

On Android, the endpoint listens on the device, so `water inspector` sets up an `adb forward` tunnel to the port in `--target` and tears it down when the session ends:

```bash
WATERUI_INSPECTOR_TOKEN=<token> water inspector --platform android --target 127.0.0.1:50123 --device emulator-5554
```

Without `--device`, the CLI reuses the last selected Android target, picks a lone connected device, or opens a selector. If the chosen target is an unbooted AVD, the CLI boots it first so `adb forward` can bind.

### Opening the inspector from inside the app

Desktop debug builds can launch the inspector themselves. The Apple backend adds "Inspect Element" to right-click menus on macOS (and long-press menus on iOS), and Hydrolysis appends "Inspect element" to context menus.

Those actions call `InspectorRuntime::inspect_node` (or `InspectorRuntime::open` without selecting a node). If no inspector is connected, the runtime binds the TCP socket and spawns `water inspector --target <addr>` with the session token in its environment and `--path` from `WATERUI_PROJECT_DIR` (which `water run` exports). Set `WATERUI_CLI` to specify the `water` executable path explicitly; otherwise the runtime searches `PATH` and standard install directories (`$CARGO_HOME/bin`, `~/.local/bin`, `/opt/homebrew/bin`, `/usr/local/bin`). If an inspector is already attached, `inspect_node` jumps straight to that node; if one is still launching, the selection is delivered as soon as the client connects.

On iOS and Android, the app cannot launch a desktop inspector window on the phone, so it logs the endpoint address and writes the token to its private advertisement file (on Android, readable on debuggable builds via `adb shell run-as <package>` under the app's `waterui-inspector` cache directory).

## What the inspector shows

The inspector window has seven sidebar sections. During the handshake, the app advertises which channels its build supports so unsupported channels appear disabled rather than waiting forever.

| Section | Channel | Producer |
|---------|---------|----------|
| Overview | none | Connection status, target summary, and channel toggles |
| Frames | `frames` | Rendering backend via `FrameRecorder` |
| Tree | `tree` | Rendering backend via `TreeRecorder` |
| Audit | none — derived in the inspector from the `tree` snapshot | Accessibility audit rules over the live tree |
| Tasks | `tasks` | Main-thread `TaskProbe` on the monitored local executor |
| Logs | `logs` | `InspectorLayer` attached to `tracing_subscriber` |
| Signals | `signals` | Reactive-graph `SignalBridge` (requires `inspector-signals`) |

By default, the inspector subscribes to `frames`, `tree`, `tasks`, and `logs`. `signals` starts off and is toggled on from Overview when needed.

Channel support across the bundled backends currently looks like this:

| Backend | Channels fed | Notes |
|---------|--------------|-------|
| Hydrolysis | `frames`, `tree`, `tasks` (all native hosts); `logs` (iOS UIKit runner) | Desktop and Android Hydrolysis runners do not install `tracing_layer` yet |
| Apple (`waterui-apple`) | `tree`, `tasks`, `logs` | Does not emit `frames` |

Neither bundled backend calls `InspectorRuntime::observe_signals` automatically yet. Enabling `inspector-signals` compiles `SignalBridge` and advertises the `signals` channel so a custom runner or startup hook calling `observe_signals()` on the UI thread can stream reactive graph events.

### Frames

Each sample records the frame kind (`idle` when no work occurred, `refresh` when the retained tree patched, laid out, and encoded), phase durations (layout, encode, present, and total wall time), the frame budget derived from display refresh rate, composited layer count, and deepest clip nesting. On backends that attribute layout work, a sample also carries `view_costs` — a per-view breakdown of `measure_calls`, `layout_calls`, exclusive `self_us`, and inclusive `total_us` — which the pane ranks under "Layout cost by view". Recent frames stay selectable in a history list so you can inspect an earlier spike; a "Follow latest" button returns to the live stream. Reporting idle frames is intentional: confirming the renderer did nothing is often the answer to a battery or scrolling question.

### Tree

Displays the live accessibility tree with each node's role, label, value, window-coordinate bounds, state flags (enabled, selected, checked, expanded, hidden), and children. The first snapshot after subscribing sends the full tree; subsequent updates stream incremental deltas of changed and removed nodes, sending nothing when the tree is unchanged. This is the exact tree exercised by [`waterui-testing`](03-testing.md) and screen readers ([Accessibility](../06-advanced/05-accessibility.md)).

Selecting a row sends a `Highlight` message to the target, which outlines that node in the running app — a highlight layer on Apple, a blue border on Hydrolysis — so you can connect a tree entry to the pixel it describes. A "Clear highlight" button removes the outline, and the highlight clears on its own when the last inspector disconnects.

### Audit

Runs accessibility audit rules over the same tree snapshot — no extra channel — and lists findings with a severity: a node missing a role or missing an accessible label is an error; a hit target below the platform minimum or a label duplicated by a sibling is a warning. The minimums are 24 pt on desktop (WCAG 2.2 AA success criterion 2.5.8), 44 pt on iOS (Human Interface Guidelines), and 48 pt on Android (Material 3). Selecting a finding reveals that node in the tree.

### Tasks

Aggregates main-thread executor occupancy inside the target process over the configured window (100 ms by default). Each task type reports poll count, completed futures, total and maximum wall time, total CPU time, and polls that exceeded the frame budget. Any poll exceeding `stall_ratio` of the frame budget is also emitted as an individual stall event with a stack trace (up to 24 frames). Because capturing a backtrace takes milliseconds on the stalled thread itself, stack capture is rate-limited to at most once per second, so rapid consecutive stalls may intentionally arrive without a backtrace.

### Logs

Streams structured `tracing` events (level, target, message, source file/line, and fields) matching what `water run --logs debug` prints in the terminal whenever the backend installs `InspectorRuntime::tracing_layer`.

The filter bar accepts free text and `key=value` predicates over structured fields — `node=42`, `signal=7`, `task="FramePump"` — with quoted strings allowed; predicates and text terms combine, and an event passes when all of them match. Rows render their structured fields under the message, and an event carrying `node=<id>` shows a "node #N" button that reveals the node in the Tree pane. Events emitted inside a span inherit the span's fields, so the runtime helpers `node_span`, `signal_span`, and `task_span` (which attach the canonical `node` / `signal` / `task` fields) correlate log output with tree nodes, reactive signals, and executor tasks.

### Signals

Available when built with `inspector-signals` and hooked up via `InspectorRuntime::observe_signals`. Streams node creation (type name and source location), watcher subscribe/unsubscribe events, notifications, and drops. Creation events carry strings once; hot-path notifications reference nodes by pointer-derived IDs, which are reused after a node drops. See [Reactive state](../02-core/02-reactive.md).

## Backpressure and the TCP hub

Producers publish into a single bounded `async_channel` of 8,192 events, and one dedicated dispatcher thread owns all connected client sockets and handles fan-out. Hot-path publishing never locks a client list: it checks `wants(channel)`, increments a sequence counter, and calls `try_send`. If the channel is full, the event is dropped instead of stalling the UI thread, and a per-channel drop counter informs subscribed inspectors exactly how many events were missed.

## Wiring a custom backend

The bundled Apple and Hydrolysis backends perform this wiring for you. If you are building a custom backend, call `maybe_init_from_env` on the UI thread and connect the pieces your backend supports:

```rust,ignore
// Requires `waterui` with `inspector` (and `inspector-signals` for `observe_signals`).
use std::sync::Arc;
use waterui::Environment;
use waterui::inspector::{self, InspectorRuntime};
use waterui::task::RuntimeProbe;

fn start(mut environment: Environment) {
    let inspector = inspector::maybe_init_from_env("my-backend");

    // Add to your `tracing_subscriber` registry.
    let layer = inspector.as_ref().map(InspectorRuntime::tracing_layer);

    // Pass to `waterui::task::monitored_local_executor_with_probes`.
    let probe = inspector
        .as_ref()
        .map(|rt| rt.task_probe() as Arc<dyn RuntimeProbe>);

    // Keep alive on the UI thread for the lifetime of the event loop.
    let _signals = inspector.as_ref().map(InspectorRuntime::observe_signals);

    // Inserts `FrameRecorder`, `TreeRecorder`, and `InspectorRuntime` into `environment`.
    inspector::install(&mut environment, inspector);

    // Run your event loop while `_signals` remains in scope.
}
```

`task_probe` returns an `Arc<TaskProbe>`, which implements `waterui::task::RuntimeProbe` for `waterui::task::monitored_local_executor_with_probes`. `observe_signals` must run on the UI thread because the reactive graph is thread-confined, and observation stops as soon as the returned `ObserverScope` drops.

`inspector::install(&mut environment, inspector)` inserts `FrameRecorder`, `TreeRecorder`, and `InspectorRuntime` into the `Environment` (doing nothing when passed `None`). Inside your renderer, fetch them with `environment.get::<FrameRecorder>()` and `environment.get::<TreeRecorder>()`. Both expose `is_active()` as a single relaxed atomic load so you can skip recording work when nobody is watching. `FrameRecorder::record` accepts a `FrameSample` (populate `view_costs` with `ViewLayoutCost` entries when your layout pass can attribute work to views), and `TreeRecorder::record_snapshot(root, focus, nodes)` computes incremental tree deltas automatically. Protocol types are re-exported under `waterui::inspector::protocol`.

For the tree-selection highlight, call `inspector.on_highlight(callback)` once to receive `Option<NodeId>` updates (or poll `highlighted_node()`, which `set_highlighted_node` also writes) and draw the selection overlay yourself — `NodeId` is the same id your `TreeRecorder` snapshots emit. In `tracing` instrumentation, attach the canonical field keys with `waterui::inspector::node_span`, `signal_span`, and `task_span` so the Logs pane can filter and cross-link your events.

## Where to go next

- Render a single view to a PNG without launching the full app in [Previews](01-preview.md).
- Turn frame timings and structural counters into repeatable gates in [Benchmarks](04-benchmarks.md).
- Let an AI agent inspect and drive your app interactively in [Driving your app from an agent](06-mcp.md).
