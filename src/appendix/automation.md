# Automation and CI

> **In this chapter, you will:**
>
> - Script the `water` CLI with `--json` and `-y` so unattended steps never block on prompts
> - Run semantic tests, preview tests, and benchmarks in CI with `#[waterui::test]`, `water preview`, and `water bench`
> - Pin framework channels, understand nightly certification and `release-plz`, and cache builds with `water-rs/stow`
> - Assemble a GitHub Actions workflow using the prebuilt CLI installer and deterministic checks

A CI runner has no interactive terminal to answer prompts and no human reading colored logs. The `water` CLI is built for unattended automation: every prompt has a flag that answers it, discovery commands emit JSON, and the framework revision a project builds against is pinned in `Water.toml` and `Water.lock` rather than drifting at build time.

## Deterministic CLI runs

### JSON output

`--json` is a global flag that switches status, listing, and error output to machine-readable JSON:

```bash
water --json devices
```

Filter the result with `jq`:

```bash
# Pick the first available iOS simulator
water --json devices --platform ios \
  | jq -r 'first(.ios[] | select(.kind == "simulator" and .available)) | .udid'
```

The `devices` payload contains `type`, `platform`, and one section per scanned platform:

- `ios`: entries with `name`, `udid`, `state`, `available`, and `kind` (`"device"` for a paired physical device, `"simulator"` otherwise). Physical devices appear first.
- `android`: an object holding `emulators` (`name`, `running`) and `devices` (`id`, `abi`).
- `macos`: a single `{ "id": "local", "name": "Current Machine" }` entry.

Unscanned platform sections are omitted.

### Non-interactive mode

Commands that may prompt provide `--yes`:

| Command | What `--yes` answers |
|---------|----------------------|
| `water build`, `water run`, `water package` (`-y`) | Confirmation prompt required by experimental Tier-3 backends (`gtk4`, `winui`) |
| `water clean --recursive`, `water clean --global-cache` (`-y`) | Confirmation before deleting build caches |
| `water doctor --fix --yes` (long form only) | Windows system installs outside `~/.water` (Visual Studio Build Tools, LLVM MSI, long-paths setting) |

Without `--yes`, non-interactive invocations fail fast instead of hanging: experimental backends exit asking for `--yes`, and `water doctor --fix` skips system-wide Windows installs and reports them. If a command such as `water run` sees multiple eligible devices without `--device`, it fails listing the candidates.

## Scripting with `water` commands

### Building across platforms

`--platform` is a flag accepting `ios`, `ios-simulator`, `android`, `macos`, `linux`, `windows`, and `web`:

```bash
#!/bin/bash
set -euo pipefail

water build --platform ios-simulator
water build --platform android --arch arm64
water build --platform linux --backend hydrolysis
```

Key `water build` flags:

- `--backend <apple|gtk4|hydrolysis|winui>`: selects the backend and must agree with any `[platforms.<platform>]` declaration in `Water.toml`. Defaults are `apple` on Apple platforms and `hydrolysis` on Android, Windows, Linux, and Web. Because `gtk4` and `winui` are experimental, unattended builds using them need `-y`.
- `--arch <arm64|x86-64|armv7|x86>`: selects the target architecture. Apple targets are ARM64-only (`aarch64-apple-darwin`, `aarch64-apple-ios`, `aarch64-apple-ios-sim`); Intel Apple targets are retired and rejected. Android defaults to `arm64`.
- `--release` builds optimized output with static dispatch; `--debug` builds fully unoptimized. Development builds (`debug` and default development profile) automatically enable `waterui/erased-dispatch` for faster compile times, while release and packaging builds keep full static dispatch and never rely on dynamic linking.
- `--offline` mirrors `cargo build --offline` (as does `CARGO_NET_OFFLINE`). Declared fonts absent from the local font cache fail the build instead of downloading; run `water fetch` ahead of time to populate the cache.
- `--path <dir>` targets a project directory, and `--output-dir <dir>` copies out the built library (Apple and Android builds).

### Device discovery

```bash
DEVICE_ID=$(water --json devices --platform ios \
  | jq -r 'first(.ios[] | select(.kind == "simulator" and .available)) | .udid')
water run --platform ios --device "$DEVICE_ID"
```

`water run` stays attached to stream device logs until terminated, so always set `timeout-minutes` on any CI step that runs it.

### Release packages

`water package` builds the `release` profile by default (pass `--debug` only for an unoptimized package). See [Packaging](../07-tools/07-packaging.md) for signing and store submissions:

```bash
water package --platform ios --backend apple --unsigned
water package --platform android --backend hydrolysis --arch arm64 --unsigned
water package --platform android --backend hydrolysis --painter hwui --arch arm64 --unsigned
water package --platform linux --backend hydrolysis --format deb
```

Important packaging flags:

- `--arch` is required on Android and accepts a comma-separated list (`--arch arm64,x86-64`).
- `--painter <gpu|cpu|hwui>` selects the Android Hydrolysis painter (overriding `[hydrolysis] painter` in `Water.toml`).
- `--format <dir|deb|rpm>` chooses the Linux package format.
- `--unsigned` produces an unsigned release artifact on CI hosts without signing keys (Apple iOS device builds and Android Hydrolysis builds; combines with `--distribution` on Android for an unsigned AAB). Sign afterward with `codesign` or `apksigner`. For signed Android builds, declare the keystore and alias under `[signing.android]` in `Water.toml` and pass passwords via CI secrets `WATERUI_ANDROID_STORE_PASSWORD` and `WATERUI_ANDROID_KEY_PASSWORD`.

## Testing and benchmarking in CI

WaterUI provides three automated verification layers:

1. **Semantic and offscreen tests.** `#[waterui::test]` functions assert on the accessibility tree (and optionally rendered frames) under `cargo nextest run`. See [Testing](../07-tools/03-testing.md).
2. **Preview tests and galleries.** `water preview test` runs accessibility assertions against `#[preview]` functions, and `water preview --all` renders light/dark visual galleries.
3. **Frame benchmarks.** `#[waterui::bench]` functions enforce frame-time and deterministic counter budgets under `water bench`. See [Benchmarks](../07-tools/04-benchmarks.md).

### Semantic tests with `cargo-nextest`

```bash
cargo nextest run
cargo test --doc
```

`cargo nextest` executes each test in its own process, catching order-dependent global state bugs immediately. Because `nextest` does not run doctests, pair it with `cargo test --doc`.

Accessibility assertions test both behavior and screen-reader semantics without breaking on GPU driver or antialiasing noise. When `WATERUI_TEST_ARTIFACTS_DIR` is set, `waterui-testing` writes snapshot PNGs to `<suite>/<case>/<stage>.png`, ready to upload as CI artifacts.

### Preview tests and visual galleries

Run semantic assertions across every `#[preview]` function in a crate:

```bash
water preview test --all --path ./app
```

Supply custom automation Rust code with `--code` or `--code-file`, receiving `app: &mut waterui_testing::SemanticApp`:

```bash
water preview test my_form --code-file ci/checks/my_form.rs --path ./app
```

Useful flags include `--platform`, `--backend`, `--theme` (`material3` by default on Hydrolysis), `--frame WIDTHxHEIGHT` (`375x667` by default), `--locale <BCP47>` and `--safe-area <INSETS>` for localized and inset-adjusted renders, `--expr`, and `--offline`.

To generate a light/dark visual gallery across every `#[preview]` (writing PNGs, `report.json`, and `index.html`), run `water preview --all --output-dir ./gallery`. You can also compare against a reference backend with `--reference`, `--flip-mean-max`, and `--flip-p95-max`, or capture scripted interaction timelines with `--scenario` and `--video`.

Review rendered PNGs visually in pull requests rather than relying on byte-level diffs or pixel-count heuristics, which break across GPU drivers and antialiasing paths.

### Benchmarks

```bash
water bench --path ./app --format json --output bench.json
water bench --path ./app --build-artifact bench.zip   # package for a quiet runner
water bench --artifact bench.zip --format json --output bench.json
```

Pass a positional filter to narrow by benchmark name, `--warmups` / `--samples` / `--repetitions` to configure the run, and `--gha <path>` to emit `github-action-benchmark` JSON. CI can tighten budgets with `--max-p95-us`, `--max-mean-us`, `--max-rebuild-ratio`, `--max-scene-layers`, `--max-gpu-surface-layers`, and `--max-clip-layers`. `--build-artifact` packages every bench binary and its declared fonts into a portable zip; `--artifact` runs that archive (or an extracted copy) on a machine with no source checkout, Cargo, or `cargo-nextest` — the pattern for measuring on a dedicated quiet device.

Shared CI runners have noisy wall-clock timing. Gate pull requests on deterministic counters (`--max-rebuild-ratio`, layer counts) and treat runner wall-clock numbers as informational; real wall-clock and energy regressions are measured on dedicated hardware.

## Channels, nightly certification, and releases

Projects pin their framework channel in `Water.toml` and lock the exact resolved revision in `Water.lock`. Regular `water build` and `water run` invocations never float or upgrade dependencies behind your back.

```bash
water create my-app --channel nightly
water channel                  # inspect the active channel
water channel nightly          # switch to the latest certified nightly
water channel dev --rev <sha>  # pin dev to a specific commit
```

| Channel | Source and guarantee |
|---------|----------------------|
| `stable` | Published crates.io releases with compatible backend manifests (default) |
| `nightly` | Immutable `nightly-*` prerelease whose full certification suite passed, carrying `framework.json` and `Cargo.lock` |
| `dev` | Exact commit from `main` that passed the compilation and lint gate (`ci.yml`), not full-suite certified |

`--rev` applies only to `dev`. `water channel nightly` fails if no certified nightly exists instead of silently falling back to `dev`.

Upstream WaterUI drives releases from nightly certification:

1. Every night (or on manual dispatch), `.github/workflows/nightly.yml` runs the full integration matrix across mainline backends (Apple and Hydrolysis, Android included), CLI end-to-end flows, and JavaScript suites.
2. When every required check passes, the workflow promotes an immutable `nightly-*` prerelease (`framework.json` + `Cargo.lock`) and opens or updates a `release-plz` pull request against that certified commit.
3. Merging the `release-plz` pull request runs `release-plz release`, publishing crates to crates.io, attaching `framework.json` to facade releases, and building prebuilt `water` CLI installers with `cargo-dist`. Experimental Tier-3 backends (`gtk4`, `winui`, `tui`) run informational nightlies and never block mainline releases.

## GitHub Actions

Install the prebuilt `water` CLI via the release installer instead of compiling it from source with `cargo install`, and use `water-rs/stow@main` for Rust and C/C++ compilation caching:

```yaml
name: CI
on: [push, pull_request]

env:
  GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}

jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt, clippy
      - uses: water-rs/stow@main
      - uses: taiki-e/install-action@nextest
      - run: cargo fmt --check
      - run: cargo clippy --all-targets -- -D warnings
      - run: cargo nextest run
      - run: cargo test --doc

  build-ios:
    runs-on: macos-latest
    steps:
      - uses: actions/checkout@v4
      - uses: water-rs/stow@main
      - run: curl --proto '=https' --tlsv1.2 -LsSf https://github.com/water-rs/waterui/releases/download/cli-latest/waterui-cli-installer.sh | sh
      - run: water doctor --fix --yes
      - run: water build --platform ios-simulator

  build-android:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: water-rs/stow@main
      - run: curl --proto '=https' --tlsv1.2 -LsSf https://github.com/water-rs/waterui/releases/download/cli-latest/waterui-cli-installer.sh | sh
      - run: water doctor --fix --yes
      - run: water build --platform android --arch arm64
```

On Windows, run `waterui-cli-installer.ps1` through PowerShell.

Key details for CI workflows:

| Item | CI behavior |
|------|-------------|
| `water doctor --fix --yes` | Checks the Rust toolchain, target triples, platform SDKs, simulators, Android NDK, Linux packages, and build helpers (`stow`, `cargo-nextest`). `--fix` installs fixable items and reports manual ones; `--yes` approves system-wide Windows installs. `doctor` exits zero even if manual items remain, so inspect its output or let the subsequent build step fail. |
| Rust MSRV | WaterUI 0.6 requires Rust 1.100 (edition 2024). `water doctor` enforces the highest `rust-version` across the CLI, your project, and the selected framework revision. |
| `GITHUB_TOKEN` | The CLI queries the GitHub REST API for framework channel resolution and `water update`, reading `WATERUI_GITHUB_TOKEN` first and falling back to `GITHUB_TOKEN`. Passing the token avoids the 60-request/hour unauthenticated limit on shared runner IPs. |
| `waterui-lints` | Add a job running `cargo dylint --all` with `water-rs/lints` configured in `[workspace.metadata.dylint]` to catch silent reactivity, threading, and accessibility bugs in CI. |

### Caching with `water-rs/stow`

WaterUI uses [`water-rs/stow`](https://github.com/water-rs/stow), a signed public prebuilt cache and shared copy-on-write local compile cache for Rust and C/C++. `stow` serves signed prebuilt artifacts for common crates and shares local compilation outputs across workspaces without exhausting GitHub Actions cache quotas.

When `stow` is installed (either via `water-rs/stow@main` in CI or `water doctor --fix` locally), the `water` CLI routes its Cargo builds through `stow` automatically (reusing existing `$CARGO_HOME/config.toml` wiring or invoking `stow setup --github-env`). The CLI respects an explicit non-stow `RUSTC_WRAPPER` and bypasses `stow` completely when `WATERUI_DISABLE_STOW` is set to `1`, `true`, `yes`, or `on`.

Managed backend build artifacts live under `~/.water/build_cache`. On long-lived self-hosted runners, prune old entries periodically:

```bash
water gc build-cache --path ./app --dry-run
water gc build-cache --path ./app
water gc build-cache --shared-target   # drop the shared Cargo target directory
```

`water clean` removes WaterUI's generated artifacts for the current project without touching your project's `target/`; pass `--global-cache` or `--recursive -y` to sweep wider caches.

## Environment variables

| Variable | Purpose |
|----------|---------|
| `CARGO_NET_OFFLINE` | Same effect as `--offline` on `build`, `run`, `package`, `preview`, and `preview test` |
| `WATERUI_GITHUB_TOKEN` | GitHub token for channel resolution and `water update` (`GITHUB_TOKEN` is the fallback for resolution) |
| `WATERUI_LOG` | `tracing` log filter passed to the app (set by `--logs` on `water run`; `RUST_LOG` overrides it) |
| `WATERUI_TEST_ARTIFACTS_DIR` | Output directory for `waterui-testing` snapshot PNGs |
| `WATERUI_ANDROID_STORE_PASSWORD`, `WATERUI_ANDROID_KEY_PASSWORD` | Release keystore and key passwords for signed Android packages (`WATERUI_ANDROID_DEBUG_*` for debug keystores) |
| `WATERUI_OTA_SIGNING_KEY` | 64-hex Ed25519 signing seed `water ota publish` reads instead of the on-disk keypair (`keygen` writes keys under `~/.water/ota/` and prints the export line for CI) |
| `WATERUI_UPDATE_GOLDENS` | `1`, `true`, `yes`, or `all` records or updates `waterui-testing` golden snapshot baselines in place instead of failing on a mismatch (`0`, `false`, `no`, or unset compares normally) |
| `WATERUI_SKIP_RUST_BUILD` | Set internally by the CLI during native builds so Xcode and Gradle do not re-invoke Cargo |
| `WATERUI_ANDROID_UNSIGNED`, `WATERUI_ANDROID_ABIS` | Set internally by the CLI when invoking Gradle (`--unsigned`, `--arch`) |
| `RUSTC_WRAPPER` | Explicit compiler wrapper; when set to a non-stow wrapper (or empty), the CLI leaves it untouched |
| `WATERUI_DISABLE_STOW` | `1`, `true`, `yes`, or `on` disables `stow` compilation caching for that CLI invocation |

`water test-runner` (the internal Cargo/nextest runner for Apple destinations) also reads `WATERUI_IOS_SIM_UDID` and `WATERUI_IOS_DEVICE*` variables.

## Debugging in CI

```bash
water run --platform ios --logs debug
```

`--logs debug` streams device logs at or above that level (`os_log` on Apple, `logcat` on Android, stderr on desktop). Add `--native-logs` when investigating native host issues to include platform output alongside WaterUI's `tracing` logs.

If your project ships an mdBook, `mdbook test` compiles every non-`ignore` Rust fence in your chapters.

## What's next

When a build or runtime fails despite a green environment check, turn to [Troubleshooting](troubleshooting.md). For authoring tests and benchmarks, see [Testing](../07-tools/03-testing.md) and [Benchmarks](../07-tools/04-benchmarks.md).
