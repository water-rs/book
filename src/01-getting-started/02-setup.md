# Installation and setup

> **In this chapter, you will:**
> - Install the prebuilt `water` CLI with a single command
> - Let `water doctor --fix` install and repair the rest of the toolchain
> - Know which pieces stay manual on each operating system
> - Confirm that your simulators, emulators, and devices are visible to `water`

A WaterUI build needs a recent Rust toolchain, cross-compilation targets, and a
platform SDK: Xcode for Apple targets, the Android SDK, NDK, and JDK for
Android, system libraries on Linux, or the MSVC linker on Windows. Matching
those versions by hand is where most first builds break, so the CLI owns that
work. You install one binary; `water doctor` checks the rest and installs what
it can.

## Step 1: install the CLI

The release installer downloads a prebuilt `water` binary and checks its
SHA-256 digest before unpacking it. Nothing is compiled locally.

```bash
# macOS and Linux
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/water-rs/waterui/releases/download/cli-latest/waterui-cli-installer.sh | sh
```

```powershell
# Windows
powershell -ExecutionPolicy Bypass -c "irm https://github.com/water-rs/waterui/releases/download/cli-latest/waterui-cli-installer.ps1 | iex"
```

Prebuilt releases target Apple Silicon macOS, Linux on `x86_64` and `aarch64`
(glibc 2.28 or newer, plus a musl `x86_64` build), and Windows on `x86_64` and
`arm64`. Intel Macs are unsupported. Confirm the install:

```bash
water --version
```

`water update` upgrades the CLI in place, and `water update --check` checks for
a newer release without modifying the binary. See
[The water CLI](01-cli.md) for the full command reference.

## Step 2: install Rust

`water doctor` manages Rust toolchains through `rustup`, so `rustup` is the one
Rust prerequisite you install yourself from [rustup.rs](https://rustup.rs/):

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Without `rustup` on `PATH`, the doctor cannot install toolchains, update them,
or add cross-compilation targets, so those checks report `[manual]` and point
you back here. Once `rustup` is present, you do not need to pick a Rust version
or install targets by hand. The doctor enforces the highest `rust-version`
across the CLI, your `Cargo.toml`, and the framework itself (currently `1.100`,
on Rust edition 2024). If your project carries a `rust-toolchain.toml`, the
doctor honors that pin and installs its channel, `components`, and `targets`.

## Step 3: run the doctor

```bash
water doctor
```

The report groups checks under eight headings:

| Group | What it covers |
| --- | --- |
| Rust toolchain | `rustup`, the active toolchain, and its minimum version floor |
| Host tools | `git`, a C toolchain on Linux, long-path support on Windows |
| Apple (iOS, macOS) | Xcode, SDKs, simulators, Apple Rust targets, and the Metal Toolchain |
| Hydrolysis (desktop, web) | Linux system packages, MSVC, DXC and ARM64 LLVM on Windows, `spirv-opt`, the `wasm32` target, `wasm-pack`, and the web package manager declared in `Water.toml` |
| WinUI | Prerequisites for the experimental WinUI backend on Windows |
| GTK4 | Development libraries for the experimental GTK4 backend on Linux |
| Android | SDK, platform-tools, platforms, build-tools, NDK, Rust targets, run targets, CMake, JDK, and Kotlin |
| Build helpers | `stow` and `cargo-nextest` |

Each item reports as passing, `[fixable]`, `[manual]`, or skipped. A
`[fixable]` item has an automated installer behind it; a `[manual]` item prints
the step you must take yourself. Skipped items do not apply to the current
host, such as the Apple group on Linux.

### Run it inside a project

Scope changes depending on your working directory. Inside a project directory
(one with a `Water.toml`), every backend and platform is in scope, because the
CLI can build that project for any of them; host-inapplicable items still show
as skipped. Outside a project, only the backends your current machine builds
for are required: Hydrolysis (including web) on every host, Apple on macOS,
WinUI on Windows, and GTK4 on Linux. Because Android is cross-compiled, outside
a project its group is labeled `(optional)` and missing items print as hints
that do not fail the check.

On a first setup, scaffold a project first (see
[Your first app](03-first-app.md)), then run `water doctor` inside it to check
everything that project needs.

### Fix what is fixable

```bash
water doctor --fix
```

The doctor installs each fixable item, re-runs diagnostics, and repeats for up
to three passes because one fix often unblocks another. If one install fails,
it is recorded and removed from the retry set while the remaining installs
continue. Interactive runs prompt before each install; `--yes` accepts every
prompt. In CI or other non-interactive shells, installs inside `~/.water` run
automatically, while installs that modify the system outside `~/.water` are
skipped unless you pass `--yes`:

```bash
water doctor --fix --yes
```

Pass the global `--json` flag (`water --json doctor`) to emit one JSON record
per check item.

## What the doctor installs

### On every host

For Rust, the doctor runs `rustup default`, `rustup toolchain install`, or
`rustup update` to satisfy the version floor or `rust-toolchain.toml` pin, and
adds required targets and components. On macOS that includes the ARM64 Apple
targets (`aarch64-apple-ios`, `aarch64-apple-ios-sim`, and
`aarch64-apple-ios-macabi`); Intel macOS and Intel iOS simulator targets are
retired and are neither installed nor accepted.

For build speed and testing, the doctor installs
[`stow`](https://github.com/water-rs/stow) and `cargo-nextest`:

- `stow` is the signed public prebuilt cache and shared copy-on-write local
  compilation cache for Rust and C/C++. When missing, the doctor runs the
  official `stow-cli` release installer (`curl`/`wget` on Unix, PowerShell on
  Windows) and wires Cargo via `stow setup --yes --no-install-skill`. If `stow`
  is already installed but not wired into `$CARGO_HOME/config.toml`, the doctor
  runs `stow setup` alone. Disable `stow` for one command with
  `WATERUI_DISABLE_STOW=1`.
- `cargo-nextest` runs `water bench` and UI test suites. It installs via
  `cargo binstall` when available, or `cargo install --locked` otherwise.

For web builds, the doctor adds the `wasm32-unknown-unknown` target and installs
`wasm-pack` (`cargo install --locked wasm-pack`). When `Water.toml` has a
`[web]` section, it also checks the declared JavaScript package manager,
installing `bun` or `pnpm` via their official installers or enabling `yarn`
through `corepack`. Because `npm` ships with Node.js, a missing `npm` stays
`[manual]`.

### macOS

Install Xcode yourself from the Mac App Store or Apple Developer site, then
select it with `xcode-select`. The Apple backend targets macOS 26.0 and iOS
26.0 (or 27.0 for apps bundling a web frontend with `include_web!`), so you
need Xcode 26 or newer. Until Xcode is installed, the Xcode, iOS SDK, iOS
Simulator SDK, macOS SDK, and iOS Simulators checks stay `[manual]`. Download
iOS simulator runtimes inside Xcode under Settings > Platforms.

The doctor does install the Metal Toolchain (the separate Xcode component
needed to compile Cherenkov shaders) via
`xcodebuild -downloadComponent MetalToolchain`. Because it writes inside the
Xcode application bundle, non-interactive runs require `--yes`.

Homebrew is the doctor's package manager on macOS. Android Studio, a JDK,
CMake, and `spirv-opt` install through it, so without Homebrew those items
become `[manual]`.

### Android

The doctor installs Android pieces in dependency order:

1. The Android SDK root: Android Studio via Homebrew on macOS or winget on
   Windows, or command-line tools on Linux into `ANDROID_SDK_ROOT`,
   `ANDROID_HOME`, or `~/Android/Sdk`.
2. Platform-tools (`adb`), SDK platforms, build-tools, and the NDK through
   `sdkmanager`. The CLI pins the NDK (`29.0.14206865` at this revision),
   requires Android API 33 or newer (API 34 with the `hwui` painter), and builds
   with Gradle 9.7.1 (whose wrapper jar is downloaded lazily and SHA-256
   verified on the first run). Until the SDK passes, downstream Android checks
   show as blocked; later `--fix` passes resolve them once the SDK is in place.
3. Android Rust targets through `rustup`.
4. JDK 21: Homebrew on macOS, winget or a pinned Temurin archive under
   `~/.water/tools` on Windows, or your distribution's package manager on Linux.
5. CMake and Kotlin for the Android build.

The doctor never creates an emulator for you. The "Android Run Targets" check
passes when a physical device is attached with USB debugging enabled or at
least one AVD exists. Create an AVD in Android Studio's Device Manager or with
`avdmanager`.

### Linux

The doctor detects your package manager (`apt`, `dnf`, `pacman`, `zypper`, or
`apk`), checks which desktop development libraries are missing, and installs
them with `sudo` when available. It also verifies that `cc` and `ld` are on
`PATH` so `rustc` can link. Run `water doctor` first to inspect the exact
package list and command, then `water doctor --fix` to apply it.

That package list includes the GTK4 development libraries because the doctor
checks the experimental GTK4 backend (Tier 3) on Linux even though Hydrolysis
is the mainline Linux renderer. See [Platforms and backends](05-platforms.md).

### Windows

| Piece | How `water doctor --fix` handles it |
| --- | --- |
| MSVC C++ build tools (`link.exe`) | Installs the Visual Studio Build Tools C++ workload (~2 GB download, ~6 GB installed, administrator rights required; needs `--yes` when non-interactive). The check identifies the real Microsoft linker by its version banner, so a GNU coreutils `link.exe` ahead of it on `PATH` is reported as missing rather than used; the matching `*-pc-windows-msvc` Rust target is required alongside it. |
| DirectX Shader Compiler (`dxc`) | Unpacks a pinned release into `~/.water/tools`. |
| Long-path support | Enables Windows long paths via an elevated registry write (triggers a UAC prompt; needs `--yes` when non-interactive) so deep build-cache paths succeed. |
| Windows ARM64 LLVM tools | Required on Windows ARM64 hosts by native assembly dependencies; installs via winget or the LLVM MSI (needs `--yes` when non-interactive). |

Windows builds link statically because Windows does not support dynamic
linking.

## What stays manual

| Piece | Why |
| --- | --- |
| `rustup` | The doctor repairs toolchains through `rustup` but never installs it or edits shell profiles |
| Xcode | Supplied only through the Mac App Store or Apple Developer site |
| iOS simulator runtimes | Downloaded inside Xcode under Settings > Platforms |
| Android emulator (AVD) or phone | Hardware or device-profile choice |
| Homebrew, winget | Used by the doctor when present, never bootstrapped by it |
| `spirv-opt` on Windows | Not packaged in winget; the doctor prints MSYS2 instructions instead |

When only manual items remain, `water doctor --fix` reports that nothing is
automatically fixable and prints the manual steps for each item.

## Step 4: list your devices

```bash
water devices
```

`water devices` prints a section per platform: paired iOS devices and
simulators, Android AVDs and connected phones, and the local macOS machine. A
filled circle marks a booted simulator/emulator or reachable device; an open
circle marks a shut-down simulator or AVD (which `water run` boots for you) or
an unreachable paired iPhone.

```bash
water devices --platform ios      # iOS devices and simulators
water devices --platform android  # AVDs and connected phones
water devices --platform macos    # the current machine
water --json devices              # machine-readable output
```

Without `--platform` (`-p`), `water devices` queries both `adb` and Xcode's
`simctl`. On a Mac without the Android SDK, or on Linux or Windows, pass
`--platform` for the target you have installed. Pass any printed name or ID to
`water run --device <id>`.

## Step 5: editor setup and lints

Any Rust-aware editor works. For VS Code, install
[rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer)
and
[Even Better TOML](https://marketplace.visualstudio.com/items?itemName=tamasfe.even-better-toml)
for `Cargo.toml` and `Water.toml`. RustRover, Zed, and Helix work out of the
box.

For catching WaterUI-specific mistakes that `rustc` and `clippy` cannot see
(such as calling `.snapshot()` inside a view body, using `watch` over a
collection, or bypassing localization with `format!`), you can add
[`water-rs/lints`](https://github.com/water-rs/lints) via `cargo-dylint`.

## Troubleshooting

| Symptom | Fix |
| --- | --- |
| `water: command not found` | The installer puts `water` in your Cargo bin directory. Add `$HOME/.cargo/bin` to `PATH` and open a new shell. |
| Rust stays `[manual]` | `rustup` is missing or its `cargo` and `rustc` proxies are not on `PATH`. Return to Step 2. |
| An Android item shows "Blocked" | The Android SDK or platform-tools (`adb`) has not passed yet. Re-run `water doctor --fix` if it hit the three-pass limit before reaching it. |
| No iOS simulators | Download a simulator runtime in Xcode under Settings > Platforms. |

Continue to [Your first app](03-first-app.md) to create a project and run it,
then run `water doctor` inside the project directory to confirm every check
passes.
