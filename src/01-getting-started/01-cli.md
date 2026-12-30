# The water CLI

> **In this chapter, you will:**
> - Install the prebuilt `water` binary and keep it current with `water update`
> - Create, run, build, and package a project with platform, backend, theme, and painter flags
> - Choose and update a project's framework channel (`stable`, `nightly`, `dev`)
> - Find the subcommands for previews, testing, benchmarks, the inspector, MCP, and device control

WaterUI owns the program entry point, and `water` generates and manages the
Xcode, Gradle, and desktop host projects for you. You never edit generated host
files by hand, and you never run `xcodebuild`, `gradle`, or `adb` directly for
an app. The CLI handles scaffolding, running, previews, tests, benchmarks, and
release packaging.

## Install

Install the prebuilt binary. Nothing is compiled on your machine.

```bash
# macOS and Linux
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/water-rs/waterui/releases/download/cli-latest/waterui-cli-installer.sh | sh
```

```powershell
# Windows
powershell -ExecutionPolicy Bypass -c "irm https://github.com/water-rs/waterui/releases/download/cli-latest/waterui-cli-installer.ps1 | iex"
```

Then check your toolchains:

```bash
water doctor          # report what is missing
water doctor --fix    # install what it can
```

`water doctor --fix` asks for confirmation before any install that modifies the
system outside `~/.water`, such as Visual Studio Build Tools or the Xcode Metal
Toolchain. Pass `--yes` to accept those prompts in non-interactive shells or CI.

`water update` upgrades a release-installer binary in place, while
`water update --check` only checks whether a newer version is available. If you
installed `water` through Homebrew or `cargo install`, update it through that
tool instead.

Framework contributors working from a local checkout can build from source:

```bash
cargo install --path cli --locked
```

Everyone else should use the release installer, since a source install compiles
the CLI and its full dependency graph.

## Create a project

```bash
water create "My App"
cd my-app
water run
```

The display name becomes a kebab-case folder (`my-app`). There are no project
modes or package types to pick; `create` always produces the same layout,
covered in [Project structure and Water.toml](04-project-structure.md).

| Flag | Meaning |
| --- | --- |
| `--bundle-id <ID>` | Bundle identifier. Defaults to `dev.waterui.<name>`. |
| `--template app\|web` | `app` (default) creates the standard Rust shell. `web` adds a `web/` Vite frontend mounted through `include_web!`. |
| `--channel dev\|nightly\|stable` | Framework channel (see below). Defaults to `stable`. |
| `--waterui-path <PATH>` | Use a local WaterUI checkout. Conflicts with `--channel` and `--framework-manifest`. |
| `--framework-manifest <FILE>` | Pin to a certified `framework.json` on disk. Conflicts with `--channel` and `--waterui-path`. |
| `--package-manager bun\|pnpm\|npm\|yarn`, `--vite-template <NAME>` | Frontend options for `--template web`. Package manager defaults to `bun`. |

`water init` turns the current directory into a WaterUI project and accepts the
same `--bundle-id`, `--channel`, `--waterui-path`, and `--framework-manifest`
flags. With `--web new` it scaffolds a Vite frontend into `web/`; with
`--web <path>` it adopts an existing web project, either copied into `web/` or
referenced in place (`--web-mode copy|reference`). The package manager is
inferred from that project's lockfile (`bun.lock`, `pnpm-lock.yaml`,
`yarn.lock`, or `package-lock.json`), defaulting to `bun`; pass
`--package-manager` to override it.

## Framework channels

A framework channel chooses which WaterUI revision a project builds against. It
is separate from both the Rust toolchain channel and the installed `water` CLI
version.

| Channel | What you get |
| --- | --- |
| `stable` | Formal crates.io releases with compatible native backends. The default. |
| `nightly` | An immutable revision whose full integration suite passed, with the tested backend combination. If no certified nightly exists, selection fails instead of falling back to `dev`. |
| `dev` | The integration branch (`main`), resolved to an exact commit that passed compilation CI. Not full-suite certified. |

`water create` persists the channel and its resolved versions in `Water.toml`
and `Water.lock`. Normal builds never silently upgrade them. Each framework
revision also declares a `minimum-cli-version`; if your `water` binary is too
old, the CLI refuses to build and prints the update command.

Inspect or switch channels with `water channel`:

```bash
water channel                 # show the current selection
water channel nightly         # select or update a channel
water channel dev --rev <SHA> # pin dev to an exact commit
```

`--rev` is only valid with `dev`.

## Run, build, package

```bash
water run                                   # host platform
water run --platform ios                    # iPhone or iOS Simulator
water run --platform android --device <ID>
water run --platform linux --backend gtk4 -y # experimental GTK4 backend
water run --backend hydrolysis --theme glass
water build --platform macos --release
water package --platform android --arch arm64 --distribution
water package --platform linux --format deb
```

`--platform` accepts `ios`, `android`, `macos`, `linux`, `windows`, and `web`,
with two subcommand differences: `run` handles both physical devices and
simulators under `--platform ios` (no `ios-simulator`), whereas `build` accepts
`ios-simulator` and omits `web`. `package` accepts all seven. For `run`, desktop
platforms (`macos`, `linux`, `windows`) always mean the current host OS, so
running `--platform linux` on macOS is an error.

Without `--backend` or a `[platforms.<platform>]` entry in `Water.toml`, Apple
platforms use `apple` and Android, Windows, Linux, and the web use
`hydrolysis`. The experimental `gtk4` backend is opt-in on Linux, which is why
the example above confirms the prompt with `-y`. See
[Platforms and backends](05-platforms.md) for the full matrix.

Flags shared across `run`, `build`, and `package`:

| Flag | Meaning |
| --- | --- |
| `-p, --platform` | Target platform. `run` defaults to the host; `build` and `package` require it. |
| `-b, --backend apple\|hydrolysis\|gtk4\|winui` | Must agree with any `[platforms.<platform>]` declaration in `Water.toml`. Experimental backends (`gtk4`, `winui`) ask for confirmation (`-y` skips it). |
| `--features <FEATURES>` | Cargo features to enable on your app crate (comma- or space-separated, repeatable). |
| `--path <DIR>` | Project directory. Defaults to `.`. |
| `--release` / `--debug` | Build profile. `run` and `build` apply light optimization by default for Hydrolysis so frame times stay responsive; `--debug` turns that off. `package` builds `release` unless you pass `--debug`. |
| `--offline` | Equivalent to `cargo build --offline` (`CARGO_NET_OFFLINE` works the same way). A declared font missing from the cache fails instead of downloading. |
| `-y, --yes` | Skip confirmation prompts for experimental backends (required in non-interactive shells). |

`run` adds:

| Flag | Meaning |
| --- | --- |
| `-d, --device <ID>` | iOS device name, identifier, or UDID; Android serial or AVD name. When omitted, the last-used device wins, then a single unambiguous candidate, then a picker. |
| `--theme material3\|glass` | Hydrolysis widget theme for this run. Valid only with `--backend hydrolysis`; overrides `[hydrolysis] theme` in `Water.toml`. |
| `--painter gpu\|cpu\|hwui` | Android Hydrolysis painter (`--platform android --backend hydrolysis` only). Overrides `[hydrolysis] painter` in `Water.toml`. |
| `--logs error\|warn\|info\|debug\|verbose` | Streams device logs at or above that level and sets the app's own log level, so `--logs debug` shows `waterui::log::debug!` output. |
| `--native-logs` | Include raw platform logs such as `NSLog` alongside WaterUI's logs. |
| `--env <NAME>` | Forward a named variable from your shell environment into the app. Repeatable; takes a variable name, never `NAME=VALUE`. |
| `--profiling` | Release optimization with debug symbols kept for a profiler. |
| `--no-dev-server` | Skip the Vite dev server for `include_web!` mounts and render the staged bundle instead. |
| `--artifact <PATH>` | Launch a prebuilt artifact instead of building: a macOS or iOS `.app` bundle, an Android `.apk` (an `.aab` cannot be installed directly), or a standalone executable. Nothing compiles, so `--path` and the build flags (`--backend`, `--features`, `--release`, `--painter`, `--yes`, and friends) are rejected; `--platform` disambiguates, and `--device` applies to iOS and Android only. Apple bundle artifacts run on macOS only. |
| `--tui` | Run in the current terminal with the experimental TUI backend. |
| `-- <ARGS>` | Anything after a literal `--` is passed to the app as launch arguments (rejected on Android). |

`water run` stays attached while the app runs and streams its logs. If
`water run` exits on its own, the app crashed; check the tail of the log output.

`build` adds `-a, --arch` (`arm64`, `x86-64`, `armv7`, `x86`; Apple targets
accept only `arm64`, Android defaults to `arm64`) and `--output-dir` (Apple and
Android backends only) to copy the built library.

`package` adds:

- `--distribution` for store builds (App Store, Play Store AAB)
- `--unsigned` for hosts with no signing identity (iOS Apple builds and Android
  Hydrolysis release builds; combines with `--distribution` on Android)
- `--device <UDID>` to provision an iOS package for a single device
- `--painter gpu|cpu|hwui` for Android Hydrolysis packages
- `--arch <ARCHS>` (long form only, comma-separated) required for Android
  packages
- `--format dir|deb|rpm` for Linux packages (default `dir`)

Intel Apple targets are retired. Asking for `--arch x86-64` on an Apple
platform fails with an error stating that Apple targets support only `arm64`.
Signing, store artifacts, and desktop packages are covered in
[Packaging and distribution](../07-tools/07-packaging.md).

## Preview and test a view

```bash
water preview my_view --platform macos --output preview.png
water preview my_view --backend hydrolysis --theme glass --output glass.png
water preview --expr 'text("Hello")' --frame 390x844
water preview --all --output-dir gallery/
water preview test --all --code-file checks.rs
```

`water preview` renders a `#[preview]` function (or an inline `impl View`
expression via `--expr`) to a PNG without launching the full app. By default it
writes `preview.png` at `375x667` (`-f, --frame`) and `2.0` scale (`--scale`),
and accepts `--color-scheme light|dark`, `--theme material3|glass` (Hydrolysis
only), `--locale <BCP47>` and `--safe-area <INSETS>` to render under a
different locale or window inset, plus `--hdr`, `--content-timeout`,
`--scenario`, and `--video` / `--fps`.
Passing `--all` discovers every `#[preview]` in the crate and renders both light
and dark appearances into `--output-dir`, optionally comparing against a
`--reference` backend with FLIP tolerances. `water preview test` runs semantic
assertions against the rendered view. See [Previews](../07-tools/01-preview.md)
and [Testing your UI](../07-tools/03-testing.md).

## Benchmarks, inspector, MCP

```bash
water bench [FILTER]       # run #[waterui::bench] functions
water inspector            # attach the inspector to a debug build
water mcp                  # serve the app to an agent over MCP
```

- `water bench` runs `#[waterui::bench]` benchmarks via `cargo nextest`. It
  takes `--samples`, `--warmups`, `--repetitions`, `--format human|json|html`,
  `--output`, `--gha`, and `--max-*` caps (`--max-p95-us`, `--max-mean-us`,
  `--max-rebuild-ratio`, `--max-scene-layers`, `--max-gpu-surface-layers`,
  `--max-clip-layers`) that tighten a benchmark's budgets. With
  `--build-artifact <PATH>` it packages the benchmarks into a portable zip
  archive instead of running them, and `--artifact <PATH>` runs that archive
  (or an extracted copy) on a machine without Cargo, nextest, or your sources.
  See [Frame benchmarks](../07-tools/04-benchmarks.md).
- `water inspector` attaches to a debug build running on this machine, or to a
  remote target with `--platform` and `--target host:port`. See
  [The inspector](../07-tools/05-inspector.md).
- `water mcp` speaks MCP on stdio, with `--viewport` (default `390x844`),
  `--scale` (default `2.0`), and `--offline`. It cannot be combined with
  `--json` because stdout carries the MCP protocol. See
  [Driving your app from an agent](../07-tools/06-mcp.md).

## TypeScript views and agent skills

- `water ota keygen` writes an Ed25519 `[ota]` signing configuration into
  `Water.toml`, and `water ota publish` verifies and signs a TypeScript view
  bundle for over-the-air updates. See
  [TypeScript views](../06-advanced/11-typescript.md).
- `water components` prints the component and modifier catalog your app
  exports to TypeScript views (`--json` for a machine-readable dump). See
  [TypeScript views](../06-advanced/11-typescript.md).
- `water skill` installs or refreshes `.claude/skills/waterui/` from your
  project's resolved framework revision and restores a missing `.mcp.json`.
  Refreshing replaces the directory's contents, so keep customizations out of
  it; `water create` installs the initial copy. See
  [Project structure](04-project-structure.md).

## Devices

```bash
water devices                        # all platforms
water devices --platform android
water device capture --id <ID> -o shot.png
water device tap --id <ID> --x 100 --y 200 --diff
water device swipe --id <ID> --from 100,600 --to 100,200
water device text --id <ID> --input "你好 こんにちは 안녕하세요"
water device describe --id <ID>
```

`water devices` lists iOS, Android, and macOS targets. `water device` drives
one target: `capture` takes a screenshot (on macOS you can also pass `--pid`
with `--window` or `--all-windows`), `tap` and `swipe` inject gestures, `text`
types text, and `describe` prints the on-screen accessibility tree. Adding
`--diff` (and optionally `--diff-output <PATH>`) to a gesture captures before
and after screenshots and reports the diff. Identifiers are UDIDs on iOS,
serials on Android, and `local` on macOS; `describe` accepts iOS and Android
identifiers. See [Automation and CI](../appendix/automation.md).

## Maintenance and build caching

| Command | Purpose |
| --- | --- |
| `water clean` | Remove build artifacts. `-b` picks a backend, `-r` walks every project under `--path`, `--global-cache` wipes `~/.water/build_cache`, `-y` skips prompts. |
| `water gc build-cache` | Remove stale managed caches under `~/.water/build_cache`. `--dry-run` reports usage only; `--shared-target` removes `~/.water/build_cache/target` immediately. |
| `water fetch` | Pre-download the project's declared fonts into the local font cache (`-b` scopes the scan to one backend). |
| `water completions <SHELL>` | Print shell completions for `bash`, `zsh`, `fish`, `elvish`, or `powershell`, such as `water completions zsh > ~/.zfunc/_water`. |
| `water update [--check]` | Update the CLI binary in place, or report the newest available release. |

When [`stow`](https://github.com/water-rs/stow) is installed (checked and set
up by `water doctor --fix`), `water` routes Cargo builds through it
automatically for prebuilt and copy-on-write local compilation caching. Set
`WATERUI_DISABLE_STOW=1` to bypass `stow` for a single command.

## Machine-readable output

`--json` is a global flag accepted before or after any subcommand (except
`water mcp`). Status, warning, and error lines become newline-delimited JSON
objects on stdout, and `devices`, `device`, `doctor`, `components`, and `ota`
emit structured JSON records:

```bash
water --json devices
```

## When something fails

Start with `water doctor` when a build fails; it catches missing SDKs, wrong
Rust versions, and unwired helpers. When the app builds and launches but
misbehaves, run `water run --logs debug` to see `waterui::log::debug!` output.
Common failure modes are listed in
[Troubleshooting](../appendix/troubleshooting.md).

Continue to [Installation and setup](02-setup.md) to install the platform
toolchains `doctor` checks, or jump straight to
[Your first app](03-first-app.md) if your environment is already green.
