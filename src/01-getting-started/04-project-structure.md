# Project structure and Water.toml

> **In this chapter, you will:**
> - Read the project layout `water create` produces and know which files belong to you
> - Write the `app` entry point with windows, menu bars, and shared application state
> - Configure `Water.toml`, section by section
> - Choose facade features in `Cargo.toml` and understand how development dynamic linking works
> - Know where generated native projects live and why you never edit them

Every WaterUI project shares the same layout. Because `water` generates every
native host project (Xcode, Gradle, and desktop launchers) outside your
repository, there are no native project files to check into git and no project
modes to migrate between later. Your repository holds a Rust library crate,
your assets, and `Water.toml`.

## The layout

```text
my-app/
  Water.toml          # WaterUI project manifest
  Water.lock          # CLI-managed channel lock (for channel-pinned projects)
  Cargo.toml          # Rust crate manifest
  Cargo.lock          # Rust dependency lock
  .cargo/config.toml  # Apple deployment-target variables kept in sync by the CLI
  .gitignore
  .mcp.json           # lets MCP clients find `water mcp` (see the MCP chapter)
  .claude/
    skills/waterui/   # agent skill matching the project's framework revision
  assets/
    README.md         # keeps the directory tracked until you add assets
    Icon.svg          # single root-level Icon.* for every platform icon
    Launch.svg        # optional launch artwork: one root-level Launch.*
  i18n/               # optional translation catalogs, one TOML per locale
  web/                # optional Vite frontend (--template web / include_web!)
  src/
    lib.rs            # your application
```

`water create "My App"` generates the core structure above (omitting optional
`Launch.svg`, `i18n/`, and `web/` unless you pass `--template web`). Projects
on a release channel also get `Cargo.lock` and `Water.lock` pinned to that
channel. The CLI creates `.mcp.json` only if none exists, so you own it
afterward. It also installs `.claude/skills/waterui/`, the WaterUI agent skill
matching the framework revision the project resolves to, so coding agents get
documentation for exactly your version. `water skill` re-installs or refreshes
that directory (replacing its contents — keep your own edits out of it) and
restores a missing `.mcp.json`. In `.cargo/config.toml`, the CLI manages only
the Apple `*_DEPLOYMENT_TARGET` entries and leaves the rest of your Cargo
configuration intact.

Generated native host projects live under `~/.water/build_cache`, not in your
project tree. The CLI renders them from templates when a command needs them and
builds only the backend that command targets. Editing a permission, theme
color, signing section, or backend in `Water.toml` takes effect on the next
`water run` with no manual regeneration step. `water clean` clears generated
backends for the current project, and `water gc build-cache` prunes stale
caches from older projects; see [The water CLI](01-cli.md).

If you open an older manifest that still has `type = "app"`,
`type = "playground"`, a `[backends]` table, or `[app.crates] ffi`, the CLI
rejects it and names the keys to remove or rename (`ffi` became `apple`). Web
view engines are not manifest keys either: they follow your Cargo dependencies
(linking `waterui-browser-cef` or `waterui-browser-wpe` selects that bundled
engine; linking neither uses the platform's own web view).

## The entry point

`src/lib.rs` exports one public function, `app`, which takes the root
`Environment` and returns an `App`:

```rust
use waterui::app::{App, Windows};
use waterui::prelude::*;

fn root() -> impl View {
    text("Hello, WaterUI")
}

pub fn app(env: Environment) -> App<impl Windows> {
    App::new(env).window(Window::new("My App", root))
}
```

`App::new(env)` creates an application with no windows yet, and
`.window(Window::new("My App", root))` adds a window whose content is built by
`root` (any `impl ViewBuilder`). Take `mut env` when you install app-wide
values such as a custom `Theme` or service client. For multiple windows and
window lifecycle policies, see
[Windows and the app lifecycle](../03-ui/08-windows.md).

State shared across the entire application, such as a counter that both a
window view and a menu-bar command mutate, is created in `app`. Clone it into
the window builder and install it with `App::state` so handlers anywhere in the
app (views, menu bar, or lifecycle hooks) can extract it as `State<T>`. Adding
a menu bar changes the second type parameter of `App`, so the return type
becomes `App<impl Windows, impl AppMenuBar>`:

```rust
use waterui::app::{App, AppMenuBar, Windows};
use waterui::prelude::*;

fn counter(count: Binding<i32>) -> impl View {
    vstack((
        text!("Count: {count}"),
        button("Increment").action(|State(count): State<Binding<i32>>| count.add_assign(1)),
    ))
}

pub fn app(env: Environment) -> App<impl Windows, impl AppMenuBar> {
    let count = Binding::i32(0);
    App::new(env)
        .window(Window::new("Counter", {
            let count = count.clone();
            move || counter(count.clone())
        }))
        .state(&count)
        .menu_bar(Menu::new(
            "Counter",
            "Reset".action(|State(count): State<Binding<i32>>| count.set(0)),
        ))
}
```

A window's view builder is an `Fn`, which may run more than once, so the
closure clones `count` rather than moving it out. Every window renders under
the application's environment, so the button inside `counter` extracts the
`Binding<i32>` installed by `App::state(&count)`. See
[Reactive state](../02-core/02-reactive.md),
[The environment](../02-core/03-environment.md), and
[Menus, commands, and shortcuts](../03-ui/09-menus.md).

## Cargo.toml

`water create` generates a standard Rust library crate depending on `waterui`
with `default-features = false` and only the control features the starter demo
uses (`slider`, `stepper`, `text-field`, `toggle`; `--template web` instead
enables `assets` and `webview` on non-wasm targets). It also declares an opt-in
`video` feature:

```toml
[features]
video = ["waterui/video"]
```

Video playback is off by default so apps that do not play video pay none of its
dependencies. Enable it with `--features video` or add `"video"` to your
crate's `default` features (and add `"waterui/video-gpu"` if you play video on
Hydrolysis desktop or Android).

You do not declare a `dev` or `dynamic_linking` feature in your application's
`Cargo.toml`. On macOS and Linux, the host launcher crates that `water run` and
`water preview` generate link `waterui-dylib` automatically with your app's
resolved feature set for fast incremental rebuilds. Release packaging always
links statically, and Windows always links statically because Windows does not
support WaterUI's dynamic runtime linkage.

### Facade features

If a crate depends on `waterui` with default features enabled (without
`default-features = false`), it gets the standard set:

| Default feature group | What it brings |
| --- | --- |
| `avatar`, `link`, `list`, `table`, `navigation`, `menu` | Standard content, collection, and navigation components |
| `calendar`, `color-picker`, `date-picker`, `file-picker`, `multi-date-picker`, `picker`, `secure-field`, `slider`, `stepper`, `text-field`, `toggle`, `validation` | Form and input controls |
| `canvas`, `gpu`, `assets` | 2D canvas drawing, Cherenkov GPU rendering stack (implies `effects`), and the asset pipeline |
| `dialog`, `snackbar`, `highlight` | Dialogs, snackbars, and the syntax-highlighted `Code` widget |
| `cpu-time`, `locale-datetime`, `locale-list`, `locale-relative-time` | CPU timing helper and `waterui::locale` formatters |

Heavier or specialized capabilities are opt-in:

| Optional feature | What it brings |
| --- | --- |
| `cpu`, `effects` | Cherenkov CPU rasterizer (no `wgpu`), and view filters without the GPU stack |
| `image`, `video`, `video-gpu`, `camera` | `Photo`/`Image`, video playback, Hydrolysis GPU video player, live camera preview |
| `map`, `map-gpu`, `webview` | `Map` (MapKit on Apple), Hydrolysis GPU vector maps, and `WebView` |
| `flow-markdown`, `math`, `markdown-math` | Markdown rendering, standalone math layout (`waterui::math`), and math inside Markdown |
| `chart`, `barcode`, `particle`, `transition` | Self-drawn charts, barcodes/QR codes, particles, and GPU pixel view transitions |
| `haptics`, `hotkey`, `capture` | Sensory/haptic feedback, global keyboard shortcuts, and offscreen view capture |
| `navigation-restoration`, `remote`, `tokio` | Navigation state persistence, HTTP fetching (`Url::fetch`), and built-in Tokio runtime integration |
| `widgets`, `ts`, `ts-ota` | Home-screen widgets (`#[waterui::widget]`), TypeScript views (`tsx!`), and TypeScript OTA updates |
| `inspector`, `inspector-signals` | Devtools inspector hub and reactive-graph instrumentation |

`all` turns on the broad capability set CI builds with, leaving out `ts`,
`ts-ota`, `math`, `markdown-math`, `widgets`, `camera`, `cpu`, `tokio`, and
`erased-dispatch`. Each feature is named in the chapter that documents its API.

If you develop inside a Cargo workspace and run debug builds directly, keep
dependencies optimized so layout, text shaping, and `wgpu` stay smooth while
your app crate remains fast to recompile:

```toml
[profile.dev.package."*"]
debug = false
opt-level = 2
```

Generated launcher crates apply this optimization override for dependencies
automatically while keeping your own packages unoptimized with line tables.

## Water.toml

Only the CLI reads `Water.toml`; your Rust code never parses it. Only
`[package]` is required. Every other table is optional, and `water create`
writes only what the template needs.

### `[package]`

```toml
[package]
name = "My App"
bundle_identifier = "dev.waterui.myapp"
# assets_path = "assets"    # default
# accessory = false         # macOS: build as a headless accessory app
# embedded = false          # true: crate is embedded inside an existing host app
```

`name` is the human-readable application name and `bundle_identifier` is the
reverse-DNS identifier. `assets_path` moves the assets directory. Setting
`embedded = true` turns the crate into a library for an existing host app:
`water build` emits the artifact the host consumes (such as an XCFramework or
Android AAR), while `water run` and `water package` refuse to run. See
[Embedding WaterUI in an existing app](../06-advanced/13-embedding.md).

### `[platforms.<platform>]` and `[hydrolysis]`

Pin a backend for a platform with `[platforms.<platform>]`:

```toml
[platforms.linux]
backend = "hydrolysis"
```

Valid platform keys are `ios`, `ios-simulator`, `macos`, `android`, `linux`,
`windows`, and `web`. Valid backend names are `apple`, `gtk4`, `hydrolysis`,
and `winui`. Declaring a backend that does not support that platform fails at
manifest parse time. `build`, `run`, `package`, and `preview` all honor the
declaration: `--backend` may repeat it, but passing a conflicting value is an
error before compilation starts. Without a declaration, each platform uses its
default:

| Platform | Default backend | Also possible |
| --- | --- | --- |
| macOS | `apple` | `hydrolysis` |
| iOS, iOS simulator | `apple` | `hydrolysis` (UIKit host; no preview) |
| Android | `hydrolysis` | none |
| Linux | `hydrolysis` | `gtk4` (experimental) |
| Windows | `hydrolysis` | `winui` (experimental) |
| Web | `hydrolysis` | none |

`[hydrolysis]` configures the Hydrolysis backend:

```toml
[hydrolysis]
theme = "material3"   # "material3" (default) or "glass"
painter = "gpu"       # Android painter: "gpu" (default), "cpu", or "hwui"
render = "both"       # Desktop/offscreen Cherenkov engines: "gpu", "cpu", or "both"
```

- `theme` picks the widget style package: `material3` (`hydrolysis-m3`,
  default) or `glass` (`hydrolysis-glass`). `water run --theme` and
  `water preview --theme` override it for one command.
- `painter` selects the Android painter: `gpu` (Cherenkov GPU into a
  `SurfaceView`), `cpu` (Cherenkov CPU RGBA8 frames through `ANativeWindow`),
  or `hwui` (Android `RenderNode` display lists, raising minimum SDK from API
  33 to API 34). `water run --painter` and `water package --painter` override
  it for one Android invocation.
- `render` picks which Cherenkov engines desktop and offscreen builds compile:
  `gpu` (GPU only, fails without a supported hardware adapter), `cpu` (CPU
  only, no `wgpu`, presents via `softbuffer`), or `both` (GPU when a hardware
  adapter is available, CPU otherwise). When omitted, Linux, Windows, and
  offscreen previews default to `both`, while Apple targets default to `gpu`.

### `waterui_path` and `[framework]`

```toml
waterui_path = "../.."
```

`waterui_path` points every backend at a local WaterUI checkout instead of a
published release channel. It is a top-level key and must sit before the first
`[table]` header. The CLI copies the checkout's `[patch]` entries into your
`Cargo.toml` and tracks what it wrote in `waterui_patches` (leave that key
alone; your own `[patch]` entries are preserved).

`[framework]` records the exact framework and backend coordinates resolved for
a channel. `water create`, `water init`, and `water channel` write and update
it alongside `Water.lock`; treat both as generated. Switching to a channel with
`water channel` removes `waterui_path`.

### `[permissions]`

```toml
[permissions.internet]
enable = true
description = "Required to download map tiles"

[permissions.location]
enable = true
description = "Required to show your position on the map"
```

Supported keys are `internet`, `camera`, `microphone`, `location`,
`coarse_location`, `storage`, `write_storage`, `photo_library`, `contacts`,
`calendars`, `bluetooth`, `bluetooth_admin`, `vibrate`, `wake_lock`,
`activity_recognition`, and `nearby_wifi_devices`. The CLI lowers each key into
the platform's declaration (`AndroidManifest.xml` entries, `Info.plist` usage
descriptions); write `description` for the user who reads the OS prompt.

Permissions granted at runtime (such as camera, microphone, or location) also
need to be requested in code using `waterkit-permission` inside an async
handler. See [Maps and location](../04-rich/02-maps.md).

### `[theme]` and `[launch]`

Some colors are needed before any Rust code executes. `[theme]` supplies them
as `#RRGGBB` strings so the CLI can write them into generated native resources:

```toml
[theme]
background = "#0B0B0F"
surface = "#15151C"
surface_variant = "#1E1E28"
border = "#2A2A36"
foreground = "#F5F5F7"
muted_foreground = "#A0A0AE"
accent = "#4A84F6"
accent_foreground = "#FFFFFF"

[launch]
background = "#0B0B0F"      # defaults to theme.background
background_dark = "#000000" # defaults to background
```

`accent` populates the Apple `AccentColor` asset, `background`/`accent`/
`foreground` feed the generated Android theme, and `background` seeds the
launch screen. Runtime theme tokens live in `Theme` installed in code (see
[Colors, themes, and styles](../03-ui/11-styling.md)); keep both in sync.

`[launch]` styles the splash screen shown between tapping the app icon and the
first rendered frame, paired with an optional root-level `assets/Launch.svg`
(or `Launch.png`). Malformed hex colors fail when `Water.toml` is parsed.

### `[apple]`

```toml
[apple.deployment-targets]
ios = "27.0"
macos = "27.0"
```

Apple builds use the framework's deployment floor (`macos = "26.0"`,
`ios = "26.0"`, `tvos = "26.0"`, `watchos = "26.0"`, `visionos = "2.5"`) unless
you raise it under `[apple.deployment-targets]`. Setting a version below the
floor is an error, and calling an API that requires a newer OS fails to compile
with an error pointing to this table. `water create --template web` writes
`27.0` for all Apple platforms because `include_web!` uses a navigation policy
API introduced in OS 27.

App-level Apple entitlements can also be declared under `[apple.entitlements]`.

### `[network]`

By default every platform enforces strict HTTPS-only transport security. Opt
into cleartext HTTP explicitly when embedding a `WebView` or talking to local
development servers:

```toml
[network]
allow_local_networking = true
cleartext_domains = ["local-api.internal"]
# allow_arbitrary_loads = false
# allow_arbitrary_loads_in_web_content = false
```

The CLI lowers these keys to `NSAppTransportSecurity` in Apple's `Info.plist`
and to `network_security_config.xml` / `usesCleartextTraffic` on Android.

### `[links]`

Declare custom URL schemes, Universal Links (Apple) / App Links (Android), and
Passkey / Web Credentials associated domains under `[links]`:

```toml
[links]
schemes = ["myapp"]
webcredentials = ["auth.waterui.dev"]
# developer_mode = false
```

The CLI lowers these to `CFBundleURLTypes` and
`com.apple.developer.associated-domains` on Apple, and to `<intent-filter>` and
Digital Asset Links resources on Android.

### `[web]`

```toml
[web]
package_manager = "bun"    # bun (default), pnpm, npm, or yarn
```

Names the JavaScript package manager the CLI runs for a bundled `include_web!`
frontend. `water create --template web` writes this table, scaffolds `web/`,
and enables `assets` and `webview`. See [WebView](../04-rich/03-webview.md).

### `[app.crates]`

```toml
[app.crates]
apple = "my-app-companion"
```

Overrides the generated crate name for a managed backend: `apple`, `gtk`,
`hydrolysis`, or `winui`.

### `[[assets.font]]`

```toml
[[assets.font]]
name = "Inter"
```

Bundles a font family beyond what dependency crates already declare. `name`
alone resolves through the CLI's built-in font registry. You may add at most
one source: `local_path` (relative to the project root) or `remote_path` (a URL
that `water fetch` pre-seeds into the local font cache so offline builds
succeed). An optional `platforms` list restricts which targets bundle the font.
See [Assets and fonts](../04-rich/05-assets.md).

### `[signing]`

```toml
[signing.apple]
team_id = "4AZ53N9R83"

[signing.macos]
# team_id = "4AZ53N9R83"      # optional: inherits [signing.apple].team_id
notary_profile = "my-notary-profile"

[signing.android.debug]
keystore = "keys/debug.keystore"
key_alias = "androiddebugkey"

[signing.android.release]
keystore = "keys/release.keystore"
key_alias = "upload"
```

- `[signing.apple]` sets the Apple Developer Team ID used for development
  signing and provisioning, and inherited by `[signing.macos]` when omitted
  there.
- `[signing.macos]` configures Developer ID distribution signing and
  notarization (`notary_profile` from `xcrun notarytool store-credentials`).
- `[signing.android]` uses symmetric `[signing.android.debug]` and
  `[signing.android.release]` subtables. Flat `keystore` or `key_alias` keys
  directly under `[signing.android]` are rejected at parse time. When
  `[signing.android.debug]` is omitted, debug builds use Gradle's built-in
  debug keystore. Release Android builds require `[signing.android.release]`
  unless you pass `--unsigned` to `water package`.

`Water.toml` never stores passwords (any password key is a parse error). Set
passwords in your environment instead: `WATERUI_ANDROID_STORE_PASSWORD` and
`WATERUI_ANDROID_KEY_PASSWORD` for release, and
`WATERUI_ANDROID_DEBUG_STORE_PASSWORD` and `WATERUI_ANDROID_DEBUG_KEY_PASSWORD`
for custom debug signing. See
[Packaging and distribution](../07-tools/07-packaging.md).

### `[app_values]`

Capability crates that need app-specific external configuration request keys
under `[app_values]`, and packaging fails naming the missing key and requesting
crate until you supply it:

```toml
[app_values]
firebase_config = "google-services.json"
apple_pay_merchant_ids = ["merchant.dev.waterui.app"]
cast_receiver_app_id = "CC1AD845"
```

The CLI places each value where the platform expects it: `google-services.json`
in the Android module, merchant IDs in the Apple Pay entitlement, and the Cast
receiver ID as an Android string resource.

### `[ota]`

```toml
[ota]
public_key = "<64 hex chars>"
manifest_url = "<URL of the signed manifest.json>"
```

`[ota]` configures over-the-air updates for TypeScript views (`ts`/`ts-ota`
features). `public_key` is the hex-encoded Ed25519 verifying key embedded into
builds so the runtime accepts only bundles signed with the matching private
key; `manifest_url` is the endpoint the runtime client polls for signed
manifests. `water ota keygen` generates the keypair, writes this table for you
(`--manifest-url` sets the URL), and stores the private key under `~/.water/`
rather than in `Water.toml`. See
[TypeScript views](../06-advanced/11-typescript.md).

## Where to go next

Read [Platforms and backends](05-platforms.md) to compare backends and platform
targets, configure images and fonts in
[Assets and fonts](../04-rich/05-assets.md), or add translations in
[Internationalization](../06-advanced/06-i18n.md).
