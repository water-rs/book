# Packaging and distribution

> **In this chapter, you will:**
>
> - Build signed release packages for Apple, Android, Linux, Windows, and Web with `water package`
> - Configure Android architectures, painters (`gpu`, `cpu`, `hwui`), Gradle 9.7.1, and symmetric debug/release signing in `Water.toml`
> - Produce store-distribution packages (`--distribution`), unsigned CI builds (`--unsigned`), Linux `.deb`/`.rpm` packages, and Windows MSIX bundles
> - Declare permissions, network security rules, Apple deployment targets, icons, launch screens, app values, and background services
> - Understand what a release package strips compared with `water run`

`water run` and `water preview` optimize for fast iteration. When you need an artifact to hand to testers, users, or an app store, run `water package`. It compiles the release profile, assembles the native bundle using the CLI-managed host project, signs it, and copies the finished artifact into `target/package/`. As with every other workflow, you never edit the generated Xcode or Gradle projects by hand (see [Project structure](../01-getting-started/04-project-structure.md)).

## The smallest package

```bash
water package --platform macos
```

`--platform` is required and accepts `ios`, `ios-simulator`, `android`, `macos`, `linux`, `windows`, or `web`. Packaging defaults to the `release` profile and places the final artifact in `target/package/` inside your project, replacing any previous build and printing the output path.

| Platform | Artifact in `target/package/` |
|----------|-------------------------------|
| `macos`, `ios`, `ios-simulator` | `.app` bundle |
| `android` | `.apk` (or `.aab` with `--distribution`) |
| `linux` | Staged directory (`--format dir`), `.deb`, or `.rpm` |
| `windows` | Unsigned development `.msix` |
| `web` | Staged WebAssembly + static bundle directory |

Pass `--path <dir>` to package a project outside the current directory, and standard Cargo feature flags (`--features`, `--no-default-features`, `--all-features`) to customize crate features. Embedded projects (`embedded = true` in `Water.toml`; see [Embedding](../06-advanced/13-embedding.md)) are rejected because `water build` already produces the library or AAR that your host application links.

Platform support follows the framework tiers: macOS, iOS, and Android are verified on real hardware; Windows and Linux are built and tested in CI; GTK4, WinUI, and TUI are experimental. See [Platforms](../01-getting-started/05-platforms.md).

## Choosing a backend

Each platform defaults to one backend: `apple` on macOS and iOS, `hydrolysis` on Android, Windows, Linux, and Web. Override a platform's default in `Water.toml` under `[platforms.<name>]`; an explicit `--backend` flag must match that declaration if present:

```toml
[platforms.linux]
backend = "gtk4"
```

```bash
water package --platform linux --backend gtk4 -y
```

Valid backend names are `apple`, `gtk4`, `hydrolysis`, and `winui`. Incompatible host/platform/backend combinations fail before compilation starts: desktop packages build on their matching OS, the Apple backend requires macOS, and Android and Web cross-compile from any host. Experimental backends (`gtk4`, `winui`) prompt for confirmation unless you pass `-y` (required in non-interactive CI).

## Android

Android builds use Hydrolysis and require `--arch` as a comma-separated list of ABIs (`arm64`, `x86-64`, `armv7`, `x86`):

```bash
water package --platform android --arch arm64
water package --platform android --arch arm64,x86-64
```

The generated Gradle project runs on Gradle 9.7.1 and sets `minSdk` 33 (`android-min-api-level = 33`), the framework's Android floor.

`--painter` selects how Hydrolysis draws on Android (overriding `[hydrolysis] painter` in `Water.toml`):

- `gpu` (default): `SurfaceView`-backed Cherenkov GPU band; respects the API 33 floor.
- `cpu`: `SurfaceView`-backed Cherenkov CPU band presenting software frames through `ANativeWindow`; respects the API 33 floor.
- `hwui`: `RenderNode` painter drawing through Android's view hierarchy (`Canvas.drawMesh`); raises the app's `minSdk` to API 34.

`--painter` is valid only with `--platform android --backend hydrolysis`.

## iOS and device provisioning

Physical iOS device packages require provisioning for the target hardware. Pass the device UDID with `--device` so the CLI selects (or asks Xcode to create) a matching development profile:

```bash
water package --platform ios --device 00008110-001234567890401E
```

`--device` is accepted only with `--platform ios` and conflicts with `--unsigned`. For simulator bundles, pass `--platform ios-simulator`, which requires no per-device provisioning.

## Linux, Windows, and background services

On Linux, `--format` controls the output package:

```bash
water package --platform linux --format deb
water package --platform linux --format rpm
```

`dir` (the default) writes a staged directory. `deb` and `rpm` install the app under `/opt/<bundle id>`, symlink `/usr/bin/<binary>`, and place desktop entries and icons under `/usr/share`. Both read `Maintainer`, `license`, and `description` from the app crate's `Cargo.toml` (`[package] authors`, `license`, `description`) and fail if any field is missing.

On Windows, `water package --platform windows` writes `<bundle id>_<version>_<architecture>.msix` into `target/package/`. This is an unsigned Windows 11 development MSIX (install from an elevated PowerShell with `Add-AppxPackage -AllowUnsigned <path>`, or sign it externally). MSIX requires numeric `major.minor.patch.0` versions, so Cargo pre-release suffixes and build metadata are rejected at package time. `--distribution` does not yet produce a store-signed MSIX.

If your app or a dependency crate declares a background service under `[[package.metadata.waterui.service]]`, Linux `deb`/`rpm` packages install and enable the corresponding systemd unit (`<bundle id>.<name>.service`, plus optional capabilities and polkit actions) and Windows MSIX packages register the packaged Windows service automatically.

## Store distribution and unsigned CI builds

Pass `--distribution` to package for external distribution. On Android, it produces a Play Store Android App Bundle (`.aab`) instead of an `.apk`. On macOS, it signs with your team's Developer ID Application certificate, hardened runtime, and secure timestamp, then notarizes and staples the `.app` using `[signing.macos]`.

```bash
water package --platform android --arch arm64,x86-64 --distribution
water package --platform macos --distribution
```

`--distribution` conflicts with `--debug`. iOS packaging currently supports development provisioning profiles only, so `--distribution` does not produce an App Store iOS archive.

For CI runners or VMs without signing credentials, pass `--unsigned` to build the exact same release linkage and profile without signing, ready for external `codesign` or `apksigner` steps:

```bash
water package --platform ios --unsigned
water package --platform android --arch arm64 --unsigned
water package --platform android --arch arm64 --distribution --unsigned
```

`--unsigned` applies to iOS device builds (`apple`) and Android builds (`hydrolysis`). Two combinations are rejected: `--unsigned --distribution` on iOS, and `--unsigned --debug` on Android (debug Android packages always sign with a debug keystore).

## Profiles, offline builds, and build caching

```bash
water package --platform macos --release   # default
water package --platform macos --debug     # unoptimized dev profile
water package --platform macos --offline
```

`--release` and `--debug` are mutually exclusive. `--offline` behaves like `cargo build --offline` (honoring `CARGO_NET_OFFLINE`): any declared font missing from the local font cache fails packaging rather than being fetched over the network ([Assets](../04-rich/05-assets.md)).

To speed up repeated Rust and C/C++ compiles locally and in CI, the CLI integrates with [`water-rs/stow`](https://github.com/water-rs/stow), a signed prebuilt cache and shared copy-on-write local compilation cache. Run `water doctor --fix` to install and configure `stow`, or set `WATERUI_DISABLE_STOW=1` to bypass it.

## What a release build leaves out

Compared with `water run` and `water preview`, a release package strips development overhead:

| Area | Development (`water run` / `water preview`) | Release (`water package`) |
|------|----------------------------------------------|---------------------------|
| Runtime linkage | Generated non-Windows launchers link the shared `waterui-dylib` runtime | Always links `waterui` statically |
| Previews and debug `.wmeta` | Compiled in (`cfg(debug_assertions)`) | Omitted from the binary |
| Inspector | CLI enables the backend `inspector` feature automatically | Omitted unless you opt in explicitly |

Records needed by packaging itself (mounted asset bundles and home-screen widget definitions) are emitted in all profiles, read by the CLI before final assembly, and stripped from the shipped binary.

## Signing

Signing metadata lives under `[signing]` in `Water.toml` and never contains passwords or secrets.

### macOS distribution signing

`[signing.macos]` is used only by `water package --platform macos --distribution` (which never falls back to an ad hoc signature). Non-distribution macOS packages use an ad hoc signature, or your installed development identity when the app requests macOS-prompted permissions so grants persist across rebuilds.

```toml
[signing.macos]
team_id = "ABCDE12345"
notary_profile = "my-notary-profile"
```

`team_id` selects the Developer ID Application certificate, and `notary_profile` references a keychain profile stored once via `xcrun notarytool store-credentials`.

### Android debug and release signing

`[signing.android]` has two symmetric optional subtables: `[signing.android.debug]` and `[signing.android.release]`. Each declares `keystore` (a path relative to the project root) and `key_alias`:

```toml
[signing.android.debug]
keystore = "debug.keystore"
key_alias = "androiddebugkey"

[signing.android.release]
keystore = "release.keystore"
key_alias = "upload"
```

Passwords are always read from environment variables and never stored in `Water.toml`:

```bash
# Release signing
export WATERUI_ANDROID_STORE_PASSWORD=<release keystore password>
export WATERUI_ANDROID_KEY_PASSWORD=<release key password>

# Debug signing (only needed when [signing.android.debug] is declared)
export WATERUI_ANDROID_DEBUG_STORE_PASSWORD=<debug keystore password>
export WATERUI_ANDROID_DEBUG_KEY_PASSWORD=<debug key password>
```

When `[signing.android.debug]` is omitted, debug Android builds use Gradle's built-in default debug keystore. Release Android packages require `[signing.android.release]` unless `--unsigned` is passed. Unknown keys under `[signing.android]` (including legacy flat `keystore` or `key_alias` keys directly under `[signing.android]` or any committed password field) are rejected at parse time, and missing keystores or unset password variables fail before Rust compilation begins.

## Permissions and network security

Declare platform permissions in `Water.toml`. The CLI generates `AndroidManifest.xml` entries and Apple `Info.plist` usage descriptions from them:

```toml
[permissions.internet]
enable = true
description = "Required to download map tiles"

[permissions.camera]
enable = true
description = "Scan a code to sign in"
```

Supported keys are `internet`, `camera`, `microphone`, `location`, `coarse_location`, `storage`, `write_storage`, `photo_library`, `contacts`, `calendars`, `bluetooth`, `bluetooth_admin`, `vibrate`, `wake_lock`, `activity_recognition`, and `nearby_wifi_devices`. Both `enable` and `description` are required; users read `description` directly in OS prompts.

Omitting `internet` is a common release-only surprise on Android: debug builds include `INTERNET` for the inspector, while release builds emit only declared permissions, causing DNS resolution failures without a permission error. Android builds warn when a dependency requests an undeclared permission or when an HTTP client is linked without `internet`.

Permissions such as camera, microphone, and location must also be requested at runtime via `waterkit-permission` inside an async handler (never a view body):

```rust,ignore
use waterkit_permission::{Permission, PermissionStatus, check, request};
use waterui::prelude::*;

button("Enable microphone")
    .action_async(|State(granted): State<Binding<bool>>| async move {
        let status = check(Permission::Microphone).await;
        let status = if matches!(status, PermissionStatus::Granted) {
            status
        } else {
            match request(Permission::Microphone).await {
                Ok(status) => status,
                Err(_) => return,
            }
        };
        granted.set(matches!(status, PermissionStatus::Granted));
    })
    .state(&granted)
```

Match `PermissionStatus` with a wildcard arm and handle denial cleanly without faking access.

For apps that connect to local servers or cleartext HTTP endpoints (for example inside a `WebView`), configure transport security under `[network]` in `Water.toml`:

```toml
[network]
allow_local_networking = true
# allow_arbitrary_loads = false
# allow_arbitrary_loads_in_web_content = false
# cleartext_domains = ["internal.acme.local"]
```

The CLI translates these fields to Apple App Transport Security keys (`NSAllowsLocalNetworking`, `NSAllowsArbitraryLoads`, `NSAllowsArbitraryLoadsInWebContent`, `NSExceptionDomains`) and an Android `network_security_config.xml`.

## Apple deployment targets

Apple builds target the framework's deployment floor by default: 26.0 for `macos`, `ios`, `tvos`, and `watchos`, and 2.5 for `visionos`. Raise a target under `[apple.deployment-targets]` when your code requires newer OS APIs:

```toml
[apple.deployment-targets]
ios = "27.0"
macos = "27.0"
```

Setting a version below the framework floor is a manifest error. Projects created with `--template web` set `27.0` automatically because `include_web!`'s navigation policy requires OS 27.

Apple builds are ARM64-only: `aarch64-apple-darwin`, `aarch64-apple-ios`, and `aarch64-apple-ios-sim`.

## App icon and launch screen

Place a single square `Icon.svg` or `Icon.png` at the root of `assets/` (or your custom `assets_path`). The CLI generates every platform's icon assets from it: full-bleed iOS icons, rounded macOS icons, Android adaptive layers, Windows `.ico` and MSIX logos, and Linux `.desktop` icons.

The launch screen renders before any Rust code starts, so configure it statically in `Water.toml` with optional `#RRGGBB` colors and an optional root-level `assets/Launch.svg` (or `Launch.png`):

```toml
[launch]
background = "#0B0B0F"
background_dark = "#000000"
```

`background` defaults to `[theme] background`, and `background_dark` defaults to the resolved `background`. iOS, Android, and Web display the launch screen; desktop platforms ignore `[launch]` because their window stays hidden until the first frame is ready.

## App values

When a capability crate requires app-specific configuration, packaging fails naming the missing key until you declare it under `[app_values]`:

```toml
[app_values]
firebase_config = "google-services.json"
apple_pay_merchant_ids = ["merchant.io.acme.pay"]
cast_receiver_app_id = "CC1AD845"
```

Those three keys are the complete table (unknown keys fail parsing):

- `firebase_config`: path relative to the project root, copied into the Android app module as `google-services.json`.
- `apple_pay_merchant_ids`: written to the Apple `com.apple.developer.in-app-payments` entitlement (`merchant.` followed by a reverse-DNS identifier).
- `cast_receiver_app_id`: written to the Android string resource `@string/waterui_cast_receiver_app_id`.

## Next steps

Test release packages on physical devices before shipping: `water run --artifact <PATH>` installs and launches a packaged `.app`, `.apk`, or standalone executable without rebuilding it. See the `--artifact` flag in [The water CLI](../01-getting-started/01-cli.md). Iterate with [Previews](01-preview.md) and [The inspector](05-inspector.md) on debug builds. For toolchain or build environment issues, see [Troubleshooting](../appendix/troubleshooting.md).
