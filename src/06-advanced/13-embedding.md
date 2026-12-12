# Embedding WaterUI in an existing app

> **In this chapter, you will:**
> - Mark a WaterUI crate as embedded with `embedded = true` and build host-ready artifacts with `water build`
> - Mount an embedded view in SwiftUI, UIKit, or AppKit through `WaterUIRuntime`, `WaterUIHost`, and `WaterUIHostController`
> - Mount an embedded view in an Android activity or fragment through the generated `WaterUi` object
> - Read per-mount asset directories through `ResourceContext` without global state
> - Capture views or graphics offscreen to RGBA pixels with `CaptureHandle`, `ViewRenderer`, and `OffscreenRenderer`

Most chapters assume WaterUI owns the process: `water run` generates the native project and launches your app. When you already have a shipping iOS, macOS, or Android app and want to build one screen or feature in WaterUI, embedding flips ownership. Your host app keeps its entry point, build system, and navigation; your WaterUI crate compiles into a library that the host links and mounts like any other native view.

## Declare the crate embedded

Your crate keeps the same `pub fn app(env: Environment) -> App<impl Windows>` entry point introduced in [Your first app](../01-getting-started/03-first-app.md). The only configuration change is adding `embedded = true` under `[package]` in `Water.toml` (see [Project structure](../01-getting-started/04-project-structure.md)):

```toml
[package]
name = "Settings Panel"
bundle_identifier = "dev.waterui.settingspanel"
embedded = true
```

`embedded` defaults to `false`. Your Rust entry point stays standard:

```rust
use waterui::prelude::*;

fn root() -> impl View {
    vstack((
        text("Embedded WaterUI").title().bold(true),
        text("你好 / こんにちは / 안녕하세요"),
    ))
}

pub fn app(env: Environment) -> App<impl Windows> {
    App::new(env).window(Window::new("Settings", root))
}
```

An embedded crate must declare at least one window via `.window(...)`. On Apple, the backend mounts the first declared window into the host's view without taking over process termination; the host owns the app lifecycle. The CLI generates the native entry glue around your `app` function, so your Rust crate needs no embedding-specific boilerplate.

### What `water build` produces

Because an embedded crate has no standalone executable:
- `water run` refuses and instructs you to build the artifact and run your host app.
- `water package` refuses because `water build` already produces the consumable library artifact.
- `water build --output-dir` is rejected; outputs always land under `target/package/`.

`water build` produces one host-native artifact per platform:

| Platform | Command | Artifact |
| --- | --- | --- |
| Apple | `water build --platform macos` | Local Swift package at `target/package/<crate>-apple` |
| Android | `water build --platform android --backend hydrolysis` | AAR at `target/package/<crate>-<version>-release.aar`, also published to `mavenLocal()` |

`<crate>` is the package name from `Cargo.toml`. Pass `--release` for an optimized Rust build. On Apple, whichever Apple platform you pass, the generated Swift package carries ARM64 slices for macOS, iOS device, and iOS Simulator (Intel Apple targets are unsupported). On Android, embedding requires `--backend hydrolysis`; selecting any other backend fails before scaffolding.

## Embed on Apple platforms

`water build` generates a Swift package exposing a single library product named `WaterUI`. Inside sits a header-free `WaterUINative.xcframework` containing your Rust archive, the Swift host wrappers (`WaterUIRuntime`, `WaterUIHost`, `WaterUIHostController`, `WaterUIResourceContext`), and your staged `waterui_assets`, `fonts`, and `Notices` resources. Add `target/package/<crate>-apple` as a local package dependency in Xcode and `import WaterUI`. The generated `Package.swift` declares `swift-tools-version: 6.3` and uses local linker flags that SwiftPM accepts only for path-referenced packages.

Re-run `water build` after Rust edits. Cargo build caches live outside the package directory, and each successful build atomically replaces the generated package.

### One runtime per process

`WaterUIRuntime` owns shared services (including the GPU runtime) across every embedded mount. Create it once on the main actor and pass the same instance to each host:

```swift
let runtime = await WaterUIRuntime.create()
```

`create()` is `async` because runtime services initialize before returning. Every mounted host retains its `WaterUIRuntime` so the runtime stays alive as long as any mount exists.

### Mount in SwiftUI

`WaterUIHost` is a SwiftUI representable taking the shared runtime and a `WaterUIResourceContext`:

```swift
import SwiftUI
import WaterUI

@main
struct HostApp: App {
    @State private var runtime: WaterUIRuntime?

    var body: some Scene {
        WindowGroup {
            if let runtime {
                WaterUIHost(runtime: runtime, resources: .module)
            } else {
                ProgressView()
                    .task { runtime = await WaterUIRuntime.create() }
            }
        }
    }
}
```

`WaterUIHost` implements SwiftUI's `sizeThatFits` and measures your WaterUI tree against SwiftUI's proposed size, so it behaves normally inside stacks and `frame` modifiers. It also bridges SwiftUI environment values (color scheme, layout direction, locale, and Dynamic Type metrics for body, title, headline, subheadline, caption, and footnote) into the WaterUI `Environment`; changing SwiftUI modifiers like `.environment(\.colorScheme, .dark)` or `.environment(\.locale, ...)` updates embedded views in place.

### Mount in UIKit or AppKit

`WaterUIHostController` is a `UIViewController` on iOS and an `NSViewController` on macOS, sharing one initializer:

```swift
let controller = WaterUIHostController(runtime: runtime, resources: .module)
```

Attach it as a child view controller and add its `view` as a subview. The WaterUI tree mounts when the view loads and resizes with the controller's view. Without a SwiftUI wrapper, it inherits system appearance and system locale directly from the view hierarchy.

If the host modifies an ancestor view in a way WaterUI cannot observe directly (toggling `isHidden` or `alpha`, clipping, applying transforms, or reparenting inside the same window), call `controller.updateVisibility()` so parked GPU surfaces (see [GPU surface](../05-graphics/02-gpu-surface.md)) re-evaluate visibility and resume rendering.

### Scenes on iOS

If your WaterUI app declares additional windows beyond the first, the host owns the UIKit scenes on iOS. `controller.sceneOwner` returns a `WaterUISceneOwner` that routes scene connections to those extra windows:

```swift
// Store alongside the host's scene session.
let owner = controller.sceneOwner

// Forward scene delegate events:
let window: UIWindow? = owner.connect(windowScene)
owner.disconnect(windowScene)
```

`connect(_:)` creates a `UIWindow` in the connected scene, mounts the next declared window (or opens a new instance of the primary window once declarations are exhausted), makes it key and visible, and returns it for you to retain. Once the owning host controller is deallocated, `connect(_:)` returns `nil` rather than resurrecting a torn-down app. `WaterUISceneOwner` exists on iOS only; on macOS the backend opens secondary windows itself (see [Windows](../03-ui/08-windows.md)).

### Resources on Apple

Every Apple host initializer accepts a `WaterUIResourceContext` holding two file URLs: `assets` and `fonts`. Pass `.module` to load `waterui_assets` and `fonts` bundled inside the generated Swift package. Omitting the parameter defaults to `.application`, which looks inside the host app's main bundle. Use `WaterUIResourceContext(assets:fonts:)` when your host stores those directories elsewhere.

## Embed on Android

`water build --platform android --backend hydrolysis` builds a `com.android.library` AAR and publishes it to `mavenLocal()`. The AAR packages your Rust native library for every ABI (or the subset chosen with `--arch`), your staged `waterui_assets` and fonts, and a generated `WaterUi` entry object. The CLI prints the exact Gradle coordinates and SDK floors to add to your host project:

```kotlin
// settings.gradle.kts of the host project
dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
        mavenLocal()
    }
}

// build.gradle.kts of the host app module
dependencies {
    implementation("dev.waterui.settingspanel:settings_panel:0.1.0")
}
```

The Maven group comes from `bundle_identifier` (which must be a valid Android package name), the artifact id is your `Cargo.toml` package name, and the version matches `Cargo.toml`. The AAR's POM exports the Hydrolysis host modules as `api` dependencies, published to `mavenLocal()` under `dev.waterui.hydrolysis`. Because those artifacts live in the local Maven cache, run `water build` on each machine that builds the host rather than copying the AAR file alone.

### Mount in an activity

The generated `WaterUi` object sits in `<bundle_identifier>.waterui`. In a `ComponentActivity`, mounting takes a single call:

```kotlin
import android.os.Bundle
import androidx.activity.ComponentActivity
import dev.waterui.settingspanel.waterui.WaterUi

class SettingsActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(WaterUi.createView(this) { finish() })
    }
}
```

`createView` returns a standard Android `View`. On the first mount in a process, the Hydrolysis host unpacks the AAR's assets into app storage off the main thread and attaches the rendered content once ready. System back navigation routes into WaterUI while it can pop, the trailing lambda handles close requests (queuing any request that arrives across a configuration change until reattachment), and the session stays alive in a `ViewModel` across rotations.

### Mount in a fragment or custom owner

Outside a `ComponentActivity`, pass the Android owners explicitly:

```kotlin
import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import androidx.fragment.app.Fragment
import dev.waterui.settingspanel.waterui.WaterUi

class SettingsFragment : Fragment() {
    override fun onCreateView(
        inflater: LayoutInflater,
        container: ViewGroup?,
        savedInstanceState: Bundle?,
    ): View = WaterUi.createView(
        context = requireContext(),
        lifecycleOwner = viewLifecycleOwner,
        viewModelStoreOwner = this,
        onBackPressedDispatcher = requireActivity().onBackPressedDispatcher,
        key = "settings",
        onCloseRequested = { parentFragmentManager.popBackStack() },
    )
}
```

Each `key` identifies an independent session in the `ViewModelStore` (defaulting to the native library name). If two mounts coexist under the same owner, assign distinct keys because a given key can only be attached once at a time.

Permissions declared in `Water.toml` merge automatically through the AAR's manifest, and consumer ProGuard/R8 rules keep JNI entry points intact. If a dependency requires an app-level Gradle plugin or Firebase config file that cannot live inside an AAR, `water build` warns and names what the host app module must add.

## Who owns the resources

Because multiple embedded WaterUI instances or test harnesses can share a single process, asset lookup never relies on a process-global directory. Each mounted instance receives its own `ResourceContext` (assets directory and fonts directory) in its `Environment` before `app` runs:

- On Apple, the host supplies `WaterUIResourceContext`, which the backend translates into Rust's `ResourceContext`, registers fonts from its font directory, and installs into the environment.
- On Android, the Hydrolysis host extracts `waterui_assets` once per process and constructs `ResourceContext` from that path.
- Standalone apps follow the exact same handshake against their own bundle, so Rust code works identically in embedded and standalone modes.

`ImageAsset` and `VideoAsset` resolve against the environment's `ResourceContext` automatically. Code outside a view body can read it directly from `env`:

```rust
use waterui::prelude::*;

pub fn app(env: Environment) -> App<impl Windows> {
    let status = match ResourceContext::from_environment(&env) {
        Some(resources) => format!("Assets at {}", resources.assets().display()),
        None => {
            waterui::log::error!("the host installed no ResourceContext");
            String::from("No resource context installed")
        }
    };
    App::new(env).window(Window::new("Resources", move || text(status.clone())))
}
```

`ResourceContext::from_environment` returns `None` only if a host forgot to install one, which is a host integration bug worth logging rather than papering over with a guessed path. `ResourceContext` requires the default-on `assets` feature; see [Assets](../04-rich/05-assets.md#loading-outside-a-view-body) for fallible loading outside view bodies.

## Offscreen view capture and headless rendering

Embedded screens and native integrations often need pixels rather than a live window: generating share cards, saving thumbnails, exporting reports, or feeding rendered frames into a host pipeline. WaterUI provides two offscreen capture APIs depending on whether you are rendering a full `View` tree or direct vector/GPU graphics.

### Capturing views with `waterui-capture` (`capture` feature)

Enable the opt-in `capture` feature on `waterui` to capture any concrete `View` type to RGBA pixels through the active backend's `ViewRenderer`:

```toml
[dependencies]
waterui = { version = "0.6", features = ["capture"] }
```

Create a `CaptureHandle<V>`, wire it into the live tree with `ViewExt::capture(&handle)` (which wraps your content in a transparent `CaptureScope<V, Content>` without altering layout or erasing `V` to `AnyView`), and call `handle.render_to_rgba(view, RenderRequest::new(size, deadline))` from an async handler or task:

```rust
use std::time::Duration;

use waterui::prelude::*;
use waterui::{CaptureHandle, RenderRequest};

fn badge_card(title: Str) -> impl View {
    vstack((text(title).headline(), text("Exported snapshot")))
        .padding()
        .background(theme::color::Surface)
}

fn export_panel() -> impl View {
    let handle = CaptureHandle::new();
    let capture = handle.clone();
    let status = Binding::container(Str::from("Ready"));
    let status_out = status.clone();

    vstack((
        text!("{status}"),
        button("Render badge").action_async(move || {
            let capture = capture.clone();
            let status_out = status_out.clone();
            async move {
                let request = RenderRequest::new(Size::new(320.0, 160.0), Duration::from_secs(5));
                match capture
                    .render_to_rgba(badge_card(Str::from("WaterUI")), request)
                    .await
                {
                    Ok(result) => {
                        let (rgba, width, height) = result.into_parts();
                        status_out.set(Str::from(format!(
                            "Captured {width}x{height} ({} bytes)",
                            rgba.len()
                        )));
                    }
                    Err(error) => {
                        waterui::log::error!(%error, "offscreen capture failed");
                        status_out.set(Str::from("Capture failed"));
                    }
                }
            }
        }),
    ))
    .capture(&handle)
}
```

A few rules govern `waterui::CaptureHandle` and `waterui::ViewRenderer`:
- `CaptureHandle::render_to_rgba` renders under the `Environment` where `.capture(&handle)` was dispatched (inheriting theme, locale, and `ResourceContext`); `render_to_rgba_in` lets you supply a different `Environment` explicitly.
- Calling `render_to_rgba` before the `CaptureScope` has been dispatched returns `RenderError::Capture` wrapping `UnwiredCaptureError` (you can check `handle.is_wired()` first).
- Each capture installs a fresh `ContentLedger` so async views like `Suspense` wait until their content settles before rasterizing. If owed content does not finish before `content_deadline`, capture returns `RenderError::ContentPending`; if an async load fails, it returns `RenderError::ContentFailed`.
- `CaptureHandle<V>` implements `Plugin` and `Extractor` (over `State<Self>`), so `.state(&handle)` exposes it to descendant handlers.

### Direct offscreen graphics (`OffscreenRenderer`)

When you only need to rasterize `Canvas` drawings without mounting a full UI view tree or platform window (for example in a CLI tool, server job, or build script), `waterui::graphics::OffscreenRenderer` renders directly through the Cherenkov engine:

- `OffscreenRenderer::new()` creates a GPU-backed offscreen renderer (requires the default-on `gpu` feature).
- `OffscreenRenderer::cpu()` creates a CPU raster renderer with no GPU adapter requirement (requires the `cpu` feature).
- Both accept an `OffscreenSize::try_from_pixels(width, height)` target and return an `OffscreenImage` holding straight-alpha sRGB8 `rgba8` bytes ready for encoding or upload.

## Where to go next

- [Platforms](../01-getting-started/05-platforms.md) details what each backend supports across Apple, Android, desktop, and web.
- [Packaging](../07-tools/07-packaging.md) covers shipping standalone applications when WaterUI owns the process.
- [Backends](../08-internals/04-backends.md) explains how Apple and Hydrolysis realize view trees and offscreen captures under the hood.
