# Driving your app from an agent

> **In this chapter, you will:**
>
> - Launch `water mcp` and connect an agent via `.mcp.json` or manual client registration
> - Inspect the live accessibility tree, act on nodes by stable ID, and capture PNG screenshots or component previews
> - Wait on accessibility expectations instead of polling, and step through animations frame by frame
> - Run the edit, `restart`, and verify loop, and know when to drop back to `water` CLI commands or `#[waterui::test]`

An agent editing UI code needs more than a static screenshot: it needs to tap controls, read what changed, and verify behavior before finishing. `water mcp` exposes your running app over the Model Context Protocol (MCP) on stdio, running headlessly on Hydrolysis without a simulator or device.

Everything the agent reads and targets is the app's real accessibility tree, the same tree `#[waterui::test]` exercises in [Testing your UI](03-testing.md). Identifiers and labels you add with `.a11y_id(..)` and `.a11y_label(..)` ([Modifiers](../02-core/04-modifiers.md), [Accessibility](../06-advanced/05-accessibility.md)) are immediately usable by the agent.

## Start the server

Run `water mcp` from your project root. The CLI speaks JSON-RPC over stdio immediately while compiling the headless Hydrolysis session binary in the background:

```bash
water mcp
water mcp --path ./my-app --viewport 800x600 --scale 1
water mcp --offline
```

| Flag | Default | Meaning |
|------|---------|---------|
| `--path` | `.` | Project directory |
| `--viewport` | `390x844` | Fixed logical viewport size (`WIDTHxHEIGHT`); there is no resize tool |
| `--scale` | `2.0` | Display scale factor for headless captures (positive finite number) |
| `--offline` | off | Build offline like `cargo build --offline` (honors `CARGO_NET_OFFLINE`); missing cached fonts fail the build |

Because stdout carries the MCP protocol stream, `water mcp` rejects the global `--json` flag. App logs and panics go to stderr.

The server answers `initialize` and `tools/list` right away so cold builds never block client startup. Session tool calls wait until the build finishes. If compilation fails, the server stays alive and reports the compiler error on session tool calls until you fix the code and call `restart`.

The headless app prefers a hardware GPU and falls back to a software Vulkan adapter (such as Mesa lavapipe) when no hardware GPU is present, so a headless Linux VM needs a software Vulkan driver installed. Set `WATER_HYDROLYSIS_FORCE_FALLBACK_ADAPTER=1` to force the software adapter even when a hardware GPU exists.

## Connect a client

`water create` generates a `.mcp.json` file at the project root when none exists:

```json
{
  "mcpServers": {
    "app": {
      "command": "water",
      "args": ["mcp"]
    }
  }
}
```

`water` never overwrites an existing `.mcp.json`. Running `water skill --path path/to/app` refreshes the project's `.claude/skills/waterui/` and also restores a missing `.mcp.json` using this same registration — point it at the app directory itself, not a workspace root, since only an app gets the MCP registration. Because clients typically launch from the project root, no `--path` flag is needed; add `--viewport` or `--scale` to `args` if you want a non-default canvas.

For Codex, add the equivalent entry to `~/.codex/config.toml`:

```toml
[mcp_servers.app]
command = "water"
args = ["mcp"]
```

Cursor uses the same JSON structure in `.cursor/mcp.json`.

## The tool surface

`water mcp` exposes twelve tools. Eleven drive the live headless app, and `preview` renders a single component directly from the CLI front process:

| Tool | Purpose | Returns |
|------|---------|---------|
| `snapshot` | Read the accessibility tree | Indented text lines, or JSON (`format: "json"`) |
| `find` | Query nodes matching selector criteria | Matching node lines (error when nothing matches) |
| `act` | Dispatch a semantic accessibility action on a node | Settled accessibility tree |
| `pointer` | Dispatch tap, drag, hover, scroll, secondary click, or magnify | Settled accessibility tree |
| `key` | Press and release a character or W3C named key with modifiers | Settled accessibility tree |
| `type_text` | Enter text into the currently focused input | Settled accessibility tree |
| `drop_files` | Deliver an OS file drop at a viewport point or node | Settled accessibility tree |
| `wait` | Wait until accessibility expectations hold | Outcome (`fulfilled`, `timed out`, `incorrect_order`, `inverted_fulfillment`) plus tree |
| `screenshot` | Capture the current rendered frame (pumps one frame) | PNG image content (`image/png`) |
| `advance` | Step the virtual animation clock | `animating` or `settled` plus tree, or a PNG image |
| `restart` | Rebuild from current sources and relaunch the app | Fresh accessibility tree |
| `preview` | Render a `#[preview]` function or expression | PNG image content (`image/png`) |

Every mutating tool already returns the settled tree, so there is no need to follow an action with `snapshot`.

### Reading the tree

`snapshot` outputs a header line followed by indented node lines showing `#<id> <role> "<label>"`, value, state flags, supported actions, and bounds (omitting fields a node does not have):

```text
revision=3 viewport=200x100 focus=#2
  #2 button "Save" [focused] actions=[click,focus] bounds=8,8,64,32
```

Pass the integer after `#` as `node` in subsequent tool calls. Node IDs remain stable across turns until `restart`, after which the agent must read the new tree.

Attach `.a11y_id(..)` to key controls so agents and tests stay resilient across copy changes and translations:

```rust
use waterui::prelude::*;

fn counter() -> impl View {
    let count = Binding::i32(0);

    vstack((
        text!("Count: {count}").a11y_id("counter.value"),
        button("Increment")
            .action(|State(c): State<Binding<i32>>| *c.get_mut() += 1)
            .state(&count)
            .a11y_id("counter.increment"),
    ))
}
```

Use `find` to locate nodes without dumping the full tree. Supported selector keys are `role` (the snake_case AccessKit role printed by `snapshot`, such as `button`, `text_input`, `check_box`, `combo_box`, or `scroll_view`), `label`, `label_contains`, `identifier`, `value`, `value_contains`, and boolean state filters (`enabled`, `selected`, `checked`, `mixed`, `expanded`, `busy`, `hidden`). Hidden nodes are skipped unless `hidden: true` is passed. Scope searches to descendants with `within` or direct children with `children_of` (mutually exclusive):

```json
{"role": "check_box", "checked": false}
{"identifier": "counter.increment"}
{"label_contains": "Wi-Fi", "within": 42}
```

`wait` expectations accept the exact same selector fields.

### Acting

Prefer `act` over coordinate clicks whenever a semantic action exists, since semantic actions keep working after layout changes:

```json
{"node": 42, "action": "click"}
{"node": 7, "action": "set_value", "value": "0.8"}
{"node": 15, "action": "scroll_into_view"}
{"action": "clear_focus"}
```

Supported actions: `click`, `focus`, `set_value`, `increment`, `decrement`, `replace_text`, `expand`, `collapse`, `scroll_forward`, `scroll_backward`, `scroll_left`, `scroll_right`, `scroll_into_view`, and app-level `clear_focus` (no `node`).

Use `pointer` when testing gesture recognizers or coordinate interactions. Supported kinds are `tap`, `down`, `up`, `move`, `hover`, `secondary_click`, `drag`, `scroll`, and `magnify`:

```json
{"kind": "tap", "x": 120, "y": 340}
{"kind": "tap", "node": 42, "x": 0.5, "y": 0.5}
{"kind": "drag", "node": 3, "x": 0.5, "y": 0.5, "to_node": 8, "to_x": 0.5, "to_y": 0.5, "steps": 8}
{"kind": "scroll", "node": 12, "x": 0.5, "y": 0.5, "dy": -3, "unit": "line"}
{"kind": "magnify", "node": 5, "x": 0.5, "y": 0.5, "factor": 2.0}
```

Without `node` (or `to_node`), `x` and `y` are viewport logical pixels. With `node` or `to_node`, coordinates are normalized fractions (`0.0` to `1.0`) of that node's bounds (`0.5, 0.5` is the center; values outside `[0, 1]` extrapolate past the edge). `scroll` deltas are pixels unless you pass `unit: "line"`.

`key` sends a press and release for a single character or W3C named key (`Enter`, `Tab`, `Escape`, `Backspace`, `Delete`, `ArrowLeft`, `ArrowRight`, `ArrowUp`, `ArrowDown`, `Home`, `End`, `PageUp`, `PageDown`, `F1` through `F12`) with optional `modifiers` (`shift`, `ctrl`, `alt`, `meta`). `type_text` types into the focused input (focus it first with `act`). See [Keyboard input and focus](../06-advanced/09-keyboard-focus.md).

`drop_files` takes absolute `paths` and a point (`x`, `y`, optionally anchored to `node`), delivering the same hover-then-drop sequence a platform file drag produces in one `Files` payload ([Drag and drop](../06-advanced/10-drag-drop.md)). There is no hover-only MCP tool.

### Waiting

Avoid polling `snapshot` in a loop. Call `wait` so the server blocks until expectations match or `timeout_ms` (default `5000`) expires:

```json
{"exists": {"role": "progress_indicator", "busy": false}}
{"focus": {"identifier": "form.name"}}
{"exists": {"label": "Saved"}, "focus": {"identifier": "form.name"}, "enforce_order": true}
{"exists": {"label": "Crash", "inverted": true}, "timeout_ms": 2000}
```

Supported expectations are `exists`, `not_exists`, `value_eq` (selector plus required `value`), and `focus`, at most one of each. `wait` reports one of four outcomes (`fulfilled`, `timed out`, `incorrect_order`, or `inverted_fulfillment`) followed by the current tree.

Setting `inverted: true` forbids that condition, so the wait fails immediately with `inverted_fulfillment` if it ever becomes true. A wait containing only inverted expectations runs for the full timeout and returns `fulfilled` if none occurred. With `enforce_order: true`, non-inverted expectations must fulfill in the fixed order `exists`, `not_exists`, `value_eq`, `focus` regardless of JSON key ordering; an out-of-order match returns `incorrect_order`.

### Seeing the screen and calling `preview`

`screenshot` captures the live app's current frame as PNG image content (advancing the virtual clock by one frame). The image expands to the union of the main window and any open popup windows, so an open context menu or popup that overflows the window still appears. Use it when layout, clipping, contrast, or visual polish matters; rely on the accessibility tree for state and content assertions.

To inspect an isolated component without driving the full app, call `preview`. Because `water mcp` serves `preview` directly from the CLI process rather than the child app, it can run even before the app finishes starting (concurrent Cargo builds still serialize on Cargo's lock). `preview` renders the PNG into the project's managed build cache and returns it directly as `image/png` image content. Its arguments match `water preview` ([Previews](01-preview.md)):

| Argument | Default | Meaning |
|----------|---------|---------|
| `target` | required | A `#[preview]` function path (such as `views::home`), or an inline expression when `expr: true` |
| `expr` | `false` | Treat `target` as a Rust expression returning `impl View` |
| `frame` | declared frame or `375x667` | Logical frame size `WIDTHxHEIGHT` |
| `backend` | from `Water.toml` or platform | Any backend declared in `[package.metadata.waterui.preview-backends]` (`apple`, `hydrolysis`, `gtk4`, `winui`, `tui`) |
| `theme` | `material3` | Hydrolysis style (`material3` or `glass`) |
| `color_scheme` | host default | `light` or `dark` |
| `locale` | host locale | BCP 47 tag (`en-US`, `ar`, `ja-JP`) |
| `safe_area` | host safe area | Edge insets: `all`, `vertical,horizontal`, or `top,leading,bottom,trailing` in logical points |
| `scale` | `2.0` | Display scale factor |
| `platform` | host OS | `ios`, `macos`, `android`, `linux`, or `windows` |
| `device` | remembered or picked | Android serial or AVD name (only with `platform: "android"`) |
| `content_timeout` | `10` | Seconds to wait for pending async content |
| `hdr` | `false` | Capture 16-bit Display P3 PQ PNG output |

## Step through an animation

Because mutating tools settle the virtual clock before returning, an animation triggered normally finishes before you see it. To capture intermediate frames:

1. Call any input tool (`pointer`, `act`, `key`, `type_text`, or `drop_files`) with `settle: false`. The event is queued without pumping, and the tool returns a short `queued` confirmation instead of the tree.
2. Call `advance` with `duration_ms` (default `16`, one fixed 16 ms frame). It steps the virtual clock deterministically and returns `animating` or `settled` along with the tree. `duration_ms: 0` queries status without pumping.
3. Pass `screenshot: true` to `advance` to receive the rendered PNG at that exact instant instead of the tree. Repeat `{"duration_ms": 16, "screenshot": true}` to inspect a frame-by-frame flipbook until the animation settles.

```json
{"kind": "tap", "node": 42, "x": 0.5, "y": 0.5, "settle": false}
{"duration_ms": 16, "screenshot": true}
```

Because the clock is virtual, frame captures are deterministic and independent of host load. For authoring animations, see [Animation](../06-advanced/01-animation.md).

## The development loop

A typical agent workflow is:

1. Call `snapshot` (or `find`) to inspect the current UI tree.
2. Drive interactions with `act`, `pointer`, `key`, or `type_text` using node IDs, reading each returned tree.
3. Call `screenshot` to verify visual layout or `wait` for async transitions.
4. Edit Rust source files.
5. Call `restart` to rebuild from disk and relaunch the app, then inspect the fresh tree.

`restart` starts a clean process, resetting all state and invalidating previous node IDs. Any call waiting on a previous build when `restart` arrives returns a retry error rather than hanging.

## Where MCP stops and the CLI starts

Interactive turn-by-turn exploration belongs on `water mcp` because the stdio connection holds the live session. One-shot commands stay in the CLI so they compose in shells and CI (`water bench` in [Benchmarks](04-benchmarks.md), `water preview --all`, `water package`). `preview` exists in both places because an agent needs PNG image content inline in its tool response.

Once an agent discovers the right selectors and steps interactively, convert any repeatable behavioral check into a `#[waterui::test]` ([Testing your UI](03-testing.md)) so it runs automatically in `cargo nextest`.

Remember that the live MCP session always renders headless on Hydrolysis (with the Material 3 style). To check native AppKit or UIKit appearance on macOS or iOS, call the `preview` tool with `backend: "apple"` (or run `water preview` / `water run` from [Platforms](../01-getting-started/05-platforms.md)).

Next, [Packaging and distribution](07-packaging.md) turns your app into signed release artifacts for every target platform.
