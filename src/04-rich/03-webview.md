# WebView

> **In this chapter, you will:**
> - Embed web content with the deferred, reactive `WebView::open` builder and drive navigation from a URL signal
> - Build toolbars and imperative controls around a live page with `proxy_scope` and `WebViewProxy`
> - Inject scripts on page load and run JavaScript from Rust with `run_javascript`, `eval!`, and `exec!`
> - Expose Rust handlers and mirrored reactive state with `#[js_api]`, `TsType`, and `bridge_origins`
> - Restrict page-initiated navigation and bundle a web frontend with `include_web!`
> - Select a browser engine (`waterui-browser-cef` or `waterui-browser-wpe`) and know when to use `waterui-chromium`

Documentation pages, OAuth flows, and existing web applications already live in HTML and JavaScript. `waterui::webview` embeds them inside your native view tree with reactive navigation, cookies, script injection, and a typed Rust-to-JavaScript bridge.

> **Feature flag:** `webview` is not in the default feature set. Enable it explicitly:
>
> ```toml
> waterui = { version = "0.6", features = ["webview"] }
> ```
>
> `include_web!`, covered near the end of this chapter, also requires `assets` (on by default). An app that loads remote pages must declare `[permissions.internet]` with `enable = true` in `Water.toml`.

## Opening a web view

```rust
use waterui::prelude::*;
use waterui::webview::WebView;

fn docs_page() -> impl View {
    WebView::open("https://waterui.dev/docs")
}
```

`WebView::open` does not construct a browser immediately. It returns a `WebViewOpen`, a deferred view description that the backend realizes when the view mounts through its `WebViewController`. Everything you chain on the builder (`user_agent`, `redirects_enabled`, `inject`, `handler`, `expose`, `serve`, `on_event`, `navigation_policy`, `bridge_origins`) is applied to the opened handle before its first navigation.

A `WebViewOpen` stretches on both axes (`StretchAxis::Both`), so constrain it with the surrounding layout.

### The URL is a signal

`WebView::open` accepts `impl IntoSignal<Url>`: a `&'static str` literal, a `Url`, a `Binding<Url>`, or a `Computed<Url>`. Writing a new URL navigates the existing web view in place without tearing it down or discarding page state:

```rust
use waterui::prelude::*;
use waterui::webview::{Url, WebView};

fn browser() -> impl View {
    let url: Binding<Url> = binding(Url::new("https://waterui.dev"));
    WebView::open(url)
}
```

Do not wrap `WebView::open` in `watch` to change addresses; pass a URL signal directly. Text typed by a user is not a `Url`: parse it with `Url::parse_user_input`, which tolerates a missing scheme and returns `Option<Url>`, and handle invalid input in your UI.

## Imperative controls and live page state with `WebViewProxy`

History buttons, reload, stop, and a free-form address bar need imperative commands and live page metadata. `WebViewOpen::proxy_scope` consumes the builder and passes both the page view and its `WebViewProxy` into your layout closure. It also injects `WebViewProxy` into the returned view's environment, so any action handler inside can extract it alongside `State<T>`:

```rust
use waterui::prelude::*;
use waterui::webview::{Url, WebView, WebViewProxy};

fn mini_browser() -> impl View {
    let address: Binding<Str> = binding("https://waterui.dev");

    WebView::open("https://waterui.dev").proxy_scope(move |page, web| {
        vstack((
            hstack((
                button("Back")
                    .action(|proxy: WebViewProxy| proxy.go_back())
                    .disabled(web.can_go_back().map(|can| !can)),
                button("Forward")
                    .action(|proxy: WebViewProxy| proxy.go_forward())
                    .disabled(web.can_go_forward().map(|can| !can)),
                button("Refresh").action(|proxy: WebViewProxy| proxy.refresh()),
                button("Stop").action(|proxy: WebViewProxy| proxy.stop()),
                TextField::new("Address", &address).hide_label(),
                button("Go")
                    .action(|proxy: WebViewProxy, State(entered): State<Binding<Str>>| {
                        if let Some(url) = Url::parse_user_input(entered.snapshot().as_str()) {
                            proxy.go_to(url);
                        }
                    })
                    .state(&address),
            ))
            .spacing(8.0),
            hstack((text(web.title()).caption(), progress(web.progress()))).spacing(8.0),
            page,
        ))
    })
}
```

Because `proxy_scope` hands `page` to your closure, you control the layout (`vstack`, `hstack`, `zstack`, or split panes).

`WebViewProxy` exposes reactive page-state signals (`can_go_back()`, `can_go_forward()`, `url()`, `title()`, `progress()`) and imperative methods (`go_to`, `go_back`, `go_forward`, `refresh`, `stop`, `run_javascript`, `inject_script`, `set_user_agent`, `set_redirects_enabled`, `set_cookie`, `get_cookies`). Extracting a `WebViewProxy` outside a `proxy_scope` fails with an error telling you to wrap the view in `proxy_scope`.

### The opened `WebView` handle

Application views always render `WebViewOpen`. Inside a backend realization or test, implementing `WebViewController` and calling `open.open_with(&controller, &env)` (or `open_webview(&controller)`) returns an opened `WebView` handle. That `WebView` is not itself a `View`. It exposes the same reactive state and imperative methods as `WebViewProxy`, plus `webview.proxy_scope(|web| controls)` (which attaches the proxy to controls without placing the web surface), typed `eval!` / `exec!`, `events()`, and `handle()`.

## Events

`WebViewOpen::on_event` observes navigation lifecycle events for the lifetime of the view without requiring a manual watcher guard:

```rust
use waterui::prelude::*;
use waterui::webview::{WebView, WebViewEvent};

fn watched_page() -> impl View {
    let status: Binding<Str> = binding("Idle");
    let writer = status.clone();

    vstack((
        text!("{status}"),
        WebView::open("https://waterui.dev").on_event(move |event| match event {
            WebViewEvent::WillNavigate { url } => {
                writer.set(Str::from(format!("Navigating to {url}")));
            }
            WebViewEvent::Loading { progress } => {
                writer.set(Str::from(format!("Loading {:.0}%", progress * 100.0)));
            }
            WebViewEvent::Loaded => writer.set(Str::from_static("Loaded")),
            WebViewEvent::Redirect { from, to } => {
                writer.set(Str::from(format!("Redirect: {from} -> {to}")));
            }
            WebViewEvent::Error(error) => writer.set(Str::from(format!("{error}"))),
            _ => {}
        }),
    ))
}
```

| Event | Fields | Meaning |
|---|---|---|
| `WillNavigate` | `url: Url` | Navigation is about to start |
| `Loading` | `progress: f32` | Load progress from `0.0` to `1.0` |
| `Loaded` | none | The document finished loading |
| `Redirect` | `from: Url, to: Url` | A redirect occurred |
| `Error` | `WebViewError` | Navigation or load failed |

`WebViewEvent` is `#[non_exhaustive]`, so include a wildcard arm. History availability never arrives as a `WebViewEvent`; read `can_go_back()` and `can_go_forward()` on `WebViewProxy` or `WebView`. `WebViewError` has three variants: `Network(Str)`, `Ssl { url, message }`, and `LoadFailed(Str)`.

`redirects_enabled(signal)` and `user_agent(signal)` on `WebViewOpen` also accept reactive signals, so a `Toggle` bound to a `Binding<bool>` updates redirect handling live.

## Running JavaScript

### From application actions with `WebViewProxy`

Inside a `proxy_scope`, `proxy.run_javascript(expr)` evaluates one JavaScript expression and resolves to `Result<Str, Str>` containing the engine's `JSON.stringify` of the result:

```rust
use waterui::prelude::*;
use waterui::webview::{WebView, WebViewProxy};

fn title_probe() -> impl View {
    let raw_title: Binding<Str> = binding("");

    WebView::open("https://waterui.dev").proxy_scope(move |page, _web| {
        vstack((
            button("Read title")
                .action_async(
                    |proxy: WebViewProxy, State(output): State<Binding<Str>>| async move {
                        match proxy.run_javascript("document.title").await {
                            Ok(json) => output.set(json),
                            Err(error) => output.set(Str::from(format!("JS error: {error}"))),
                        }
                    },
                )
                .state(&raw_title),
            text!("{raw_title}"),
            page,
        ))
    })
}
```

Because `run_javascript` returns JSON text, a string arrives quoted (for example `"WaterUI"`), `undefined` arrives as `"null"`, and a Promise is not awaited (it encodes as `"{}"`). The future is main-thread affine, so await it inside `action_async`.

### Typed evaluation: `eval!`, `exec!`, and `exec_file!`

When you hold an opened `&WebView` handle (for example in a backend integration or test), `eval!` evaluates an expression, awaits any returned Promise, and decodes the result into a Rust type; `exec!` runs a program for its side effects:

```rust
use waterui::webview::{JsError, WebView};
use waterui::{Str, eval, exec};

async fn title_of(webview: &WebView) -> Result<String, JsError> {
    let title: String = eval!(webview, "document.title").await?;
    Ok(title)
}

async fn apply_theme(webview: &WebView, theme: Str) -> Result<(), JsError> {
    exec!(webview, "document.documentElement.dataset.theme = @{theme}").await
}
```

`@{expr}` holes are serialized and passed as bound arguments rather than spliced into source text, which prevents script injection. The sigil is `@{}` so JavaScript's `${}` template literals stay untouched; write `@@{` for a literal `@{`. Failures return structured `JsError` variants (`Exception`, `Unserializable`, `Decode`, `Navigated`, `Closed`).

### Injecting scripts

Scripts that must run on every admitted page load go through `WebViewOpen::inject`. Each script has a key, and calling `.inject` again with the same key replaces it. Scripts registered on the builder arrive before the first document executes:

```rust
use waterui::prelude::*;
use waterui::webview::{ScriptInjectionTime, WebView};

fn marked_page() -> impl View {
    WebView::open("https://waterui.dev").inject(
        "host-marker",
        "document.documentElement.dataset.host = 'waterui';",
        ScriptInjectionTime::DocumentStart,
    )
}
```

`ScriptInjectionTime` is `DocumentStart` (before DOM construction, for globals and interception) or `DocumentEnd` (after document load, for DOM changes). Scripts added after opening via `proxy.inject_script(key, script, time)` or `webview.inject_script(...)` run on subsequent page loads; replacing a key that was registered at open time triggers a contract violation.

Keep multi-line JavaScript in separate files. `js_file!("scripts/setup.js")` embeds a file relative to the calling Rust source file as a `JsProgram` accepted by `.inject(...)` and `webview.exec(&...)`; `exec_file!(webview, "scripts/setup.js")` fuses the load and execution.

## Calling Rust from JavaScript

Every document admitted by the bridge origin policy receives a `waterui` object on `window`. Calling `waterui.invoke(name, payload)` calls a Rust handler and returns a Promise. Keeping the bridge under one `waterui` namespace stops handler names like `open` or `print` from colliding with browser globals.

### `#[js_api]`

Declare your bridge surface once on an `impl` block. Each method's signature determines how it is exposed:

| Method shape | Exposed as | Writable from JS? |
|---|---|---|
| `async fn(&self, ..) -> R` | invokable handler (`waterui.invoke`) | n/a |
| `fn(&self) -> Binding<T>` | mirrored state (`waterui.state.<key>`) | yes |
| `fn(&self) -> Computed<T>` | mirrored state (`waterui.state.<key>`) | no (assigning throws) |
| `#[js(skip)]` anything | omitted from the bridge | n/a |

```rust
use waterui::js_api;
use waterui::prelude::*;
use waterui::webview::WebView;

#[derive(Debug)]
enum ApiError {
    EmptyName,
}

impl core::fmt::Display for ApiError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::EmptyName => f.write_str("a greeting needs a name"),
        }
    }
}

struct PageApi {
    theme: Binding<Str>,
    greetings: Binding<u32>,
}

#[js_api]
impl PageApi {
    /// Writable mirrored state: JS assignments write back into the binding.
    fn theme(&self) -> Binding<Str> {
        self.theme.clone()
    }

    /// Read-only mirrored state: assigning to it in JS throws.
    fn greetings(&self) -> Computed<u32> {
        self.greetings.computed()
    }

    /// `await waterui.invoke("greet", { name: "Lexo" })` resolves to `"Hi Lexo"`.
    /// Returning `Err` rejects the page's promise.
    async fn greet(&self, name: String) -> Result<String, ApiError> {
        if name.is_empty() {
            return Err(ApiError::EmptyName);
        }
        self.greetings.with_mut(|count| *count += 1);
        Ok(format!("Hi {name}"))
    }
}

fn page() -> impl View {
    WebView::open("https://app.waterui.dev").serve(PageApi {
        theme: binding("light"),
        greetings: Binding::u32(0),
    })
}
```

To return or accept structured JSON payloads (`Json<T>`), add `serde = { version = "1", features = ["derive"] }` to your app's `Cargo.toml` and derive both `serde` traits and `TsType` (exported at `waterui::webview::TsType`, `waterui::TsType`, and in the prelude):

```rust,ignore
use waterui::js_api;
use waterui::webview::{Json, TsType};

#[derive(serde::Serialize, serde::Deserialize, TsType)]
struct Greeting {
    text: String,
}

struct GreetApi;

#[js_api]
impl GreetApi {
    async fn greet(&self, name: String) -> Json<Greeting> {
        Json(Greeting {
            text: format!("Hi {name}"),
        })
    }
}
```

Every parameter, mirrored state value, and `Json<T>` reply in `#[js_api]` must implement `TsType`; omitting it fails at compile time rather than falling back to `unknown`. Calling `waterui::webview::typescript_declarations::<PageApi>()` generates a complete `.d.ts` file containing `interface` and `type` declarations for every referenced `#[derive(TsType)]` struct and enum alongside `WaterUiApi`. Check that generated file into your web frontend and assert it in a unit test so drift fails CI.

`#[js_api(namespace = "app")]` prefixes every exposed name with `app.` (still on the single `waterui` object: `await waterui.invoke("app.greet", { name })` and `waterui.state["app.theme"]`). `#[js(rename = "...")]` renames a single member. Associated functions without `self` are skipped, and a synchronous `&self` method with arguments is a compile error (make it `async fn` or mark it `#[js(skip)]`).

On the page, mirrored state is never baked into the injected script; the document requests the initial values on startup, and `waterui.ready` resolves once they arrive:

```javascript
await waterui.ready;
const theme = waterui.state.theme;
waterui.state.theme = "dark"; // writable: flows back into the Binding
const stop = waterui.watch("greetings", (count) => console.log(count));
const reply = await waterui.invoke("greet", { name: "Lexo" });
```

Reading or writing a key before `waterui.ready` resolves throws, as does writing a read-only key or naming an unknown key. 64-bit integers outside JavaScript's exact integer range cross dynamically as `BigInt` (`number | bigint` in TypeScript).

### Handlers by hand

`#[js_api]` expands to `.handler(name, closure)` and `.expose(name, signal)`, which you can also call directly. A `.handler` closure uses the same extractor machinery as `Button::action` (`Json<T>`, `Bytes`, `HandlerName`, `State<T>`, `WebViewProxy`) and returns any `IntoJsReply` (`Json<T>`, `String`, `Str`, `()`, `Bytes`, `Vec<u8>`, or `Result<_, E>`). `Bytes` and `Vec<u8>` resolve to a `Uint8Array`.

### Which documents may call the bridge

Handlers are capabilities. By default, `BridgeOrigins::Initial` permits only the opening origin's main frame to reach the bridge. Widen access explicitly when needed:

```rust
use waterui::prelude::*;
use waterui::webview::{Json, WebView};

fn two_origins() -> impl View {
    WebView::open("https://app.waterui.dev")
        .handler("greet", |Json(name): Json<String>| async move { format!("Hi {name}") })
        .bridge_origins(["https://app.waterui.dev", "https://docs.waterui.dev"])
}
```

Passing an array or slice of origins (`scheme://host[:port]`) is the standard pattern. `BridgeOrigins` also provides `Initial` (default), `LocalFiles`, and `Any` (allows every page the view ever loads; use only when you control all reachable content).

## Controlling navigation

`WebViewOpen::navigation_policy` intercepts navigations started by the page itself (link clicks, `window.location` writes, form submissions, `window.open`, and subframe loads). Navigations directed by your Rust code (the initial URL or writes to the URL signal) are not consulted, and server redirects are governed by `.redirects_enabled(...)`.

A policy is a `Fn(&NavigationRequest) -> NavigationDecision`. The request exposes `url()`, `from()`, `is_main_frame()`, and `user_initiated()`, and returns `Allow`, `Cancel`, or `OpenExternally` (cancels inside the web view and opens in the system browser):

```rust
use waterui::webview::{NavigationDecision, NavigationRequest};

fn docs_only(request: &NavigationRequest) -> NavigationDecision {
    if !request.is_main_frame() {
        return NavigationDecision::Allow;
    }
    if request.url().as_str().starts_with("https://waterui.dev/") {
        NavigationDecision::Allow
    } else {
        NavigationDecision::OpenExternally
    }
}
```

`waterui::webview::stay_on_origin` is the built-in policy: main-frame navigations that leave the current origin open externally while same-origin and subframe loads are allowed. Install a policy with `.navigation_policy(docs_only)`; a subsequent call replaces the previous one.

```rust,ignore
WebView::open("https://waterui.dev")
    .navigation_policy(docs_only)
```

On Apple platforms, `.navigation_policy(...)` compiles only when deployment targets are OS 27 or newer (`WKNavigationAction.mainFrameNavigation` became public in OS 27). Set the platforms you ship under `[apple.deployment-targets]` in `Water.toml` to `27.0`; non-Apple targets are unaffected. On Android, `shouldOverrideUrlLoading` does not report `POST` form submissions or `http(s)` subframe loads.

## Cookies

```rust
use waterui::webview::{Cookie, WebView, cookie_expiry};

fn set_session_cookie(webview: &WebView, token: String) -> Result<(), waterui::Error> {
    let cookie = Cookie::build(("session", token))
        .domain("waterui.dev")
        .path("/")
        .secure(true)
        .expires(cookie_expiry("session", 1_900_000_000.0)?)
        .build();
    webview.set_cookie(cookie);
    Ok(())
}

async fn log_cookies(webview: &WebView) -> Result<(), waterui::Error> {
    for cookie in webview.get_cookies().await? {
        waterui::log::info!(name = cookie.name(), "cookie present");
    }
    Ok(())
}
```

`Cookie` is re-exported from the `cookie` crate as `waterui::webview::Cookie`. `WebViewProxy` exposes matching `set_cookie` and `get_cookies().await` methods. `cookie_expiry` converts Unix seconds into a cookie expiration date and returns an error naming the cookie when the timestamp is out of range. Cookie APIs are not compiled on `wasm32`, where the web view is a cross-origin `<iframe>`.

## Bundling a web frontend

When you ship your own HTML/JS/CSS frontend inside the app, use `include_web!` (requires both `webview` and `assets`). Pass the web project root relative to `CARGO_MANIFEST_DIR`; the macro expands to a `WebViewOpen` that resolves the staged directory from the rendering environment's `ResourceContext` automatically:

```rust,ignore
use waterui::app::{App, Windows};
use waterui::prelude::*;
use waterui::{include_web, js_api};

struct Api;

#[js_api]
impl Api {
    /// `await waterui.invoke("greet", { name })` resolves to the string.
    async fn greet(&self, name: String) -> String {
        format!("Hello, {name} from Rust")
    }
}

fn main_view() -> impl View {
    include_web!("web").serve(Api)
}

pub fn app(env: Environment) -> App<impl Windows> {
    App::new(env).window(Window::new("My App", main_view))
}
```

The first argument must point at a directory containing `package.json` (the project root, not its build output). Four optional named arguments configure it:

| Argument | Default | Effect |
|---|---|---|
| `out_dir = "build"` | `dist` | Build output subdirectory inside the project root |
| `entry = "app.html"` | `index.html` | Entry document |
| `spa = true` | `false` | Extensionless misses fall back to `index.html` |
| `csp = "..."` | `DEFAULT_CSP` | Overrides the `Content-Security-Policy` header on HTML responses |

`include_web!` embeds no frontend bytes and never runs a bundler. Instead, it emits a metadata record (`waterui_meta_bundle_web`) that `water run` and `water package` read from your compiled library. During development builds (with the `dev` feature enabled by the CLI), `waterui::webview::dev_url()` reads `WATERUI_DEV_URL` or `--waterui-dev-url=` and points the view at your live dev server; packaged builds always serve the staged bundle.

Bundled pages are served over the engine's local asset origin (`waterui://localhost` on `WKWebView`, WebKitGTK, WPE, and CEF; `https://waterui.localhost` on Android's `WebView` and Chromium). Both are secure contexts, so ES modules, `fetch`, WebAssembly, and `isSecureContext` work without `file://`. Non-GET/HEAD requests receive `405`, path traversal receives `404`, and `waterui::webview::DEFAULT_CSP` permits same-origin scripts and Wasm, same-origin and inline styles, `data:`/`blob:` images, no plugins, and no framing.

`include_web!` installs `stay_on_origin` automatically (which you can replace with `.navigation_policy(...)`), so it carries the Apple OS 27 deployment-target requirement. One application may declare at most one `include_web!`.

For custom in-memory or dynamically generated asset responses without `include_web!`, use `WebView::open_assets(server, entry)` with any `Fn(&AssetRequest) -> AssetResponse + Send + Sync + 'static` closure, or `DirectoryServer::new(dir).spa(true).into_server_fn()`.

### Scaffolding a web frontend

Two `water` CLI commands set up the workspace and `Water.toml` (see [the CLI chapter](../01-getting-started/01-cli.md)):

```bash
# New project with include_web! and a Vite frontend in web/
water create "My App" --template web
# Optional: --package-manager bun|pnpm|npm|yarn, --vite-template vanilla-ts

# Add a frontend to an existing project
water init --web new                               # scaffold a Vite project into web/
water init --web ../my-site --web-mode copy        # copy an existing project into web/
water init --web ../my-site --web-mode reference   # reference an existing project in place
```

`water create --template web` writes `[web]` in `Water.toml`, creates `web/`, and sets `[apple.deployment-targets]` to `27.0`.

## Choosing a browser engine

Browser engine selection happens at compile time through your Cargo dependencies rather than a runtime hook or `Water.toml` toggle:

| Dependency setup | Engine used |
|---|---|
| No engine crate linked | Platform system engine: `WKWebView` (Apple), Android `WebView`, `WebKitGTK` (GTK), or a cross-origin `<iframe>` on the web |
| `waterui-browser-cef` (`features = ["webview"]`, linked with `use waterui_browser_cef as _;`) | Bundled CEF (`water-rs/browsers`); the `water` CLI detects the crate and enables the backend's `webview-cef` feature |
| `waterui-browser-wpe` (`features = ["webview"]`, linked with `use waterui_browser_wpe as _;`) | Bundled WPE WebKit on Linux (`water-rs/browsers`); enables `webview-wpe` |

Because a browser `<iframe>` supports only URL navigation, history, redirects, scripts, bridges, and cookies are omitted on `wasm32`; gate code using those APIs with `#[cfg(not(target_arch = "wasm32"))]`. Hydrolysis on Linux and Windows bridges no system web engine, so apps rendering a `WebView` there link either `waterui-browser-wpe` (Linux) or `waterui-browser-cef`.

```rust,ignore
use waterui::app::{App, Windows};
use waterui::prelude::*;
use waterui::webview::WebView;
use waterui_browser_cef as _;

fn page() -> impl View {
    WebView::open("https://waterui.dev")
}

pub fn app(env: Environment) -> App<impl Windows> {
    App::new(env).window(Window::new("Browser", page))
}
```

Your `WebView` view code does not change when you switch engines; `waterui/examples/webview-cef` reuses `waterui/examples/webview`'s view tree verbatim.

## When you want Chromium itself

`waterui-chromium` is a separate crate (not re-exported by the `waterui` facade) for applications that need a full GPU-composited Chromium surface, headless pages, PNG/JPEG screenshots, or direct Chrome DevTools Protocol (CDP) access. Pair it with `waterui-browser-cef` (`features = ["chromium"]`). Start `CefRuntime::packaged()` in `app`, keep the runtime alive in `env`, and attach its `ChromiumController` as state:

```rust,ignore
use waterui::app::{App, Windows};
use waterui::prelude::*;
use waterui_browser_cef::CefRuntime;
use waterui_chromium::{ChromiumConfiguration, ChromiumController, ScreenshotFormat};

fn scene(controller: &ChromiumController) -> impl View + use<> {
    let chromium = controller.open(ChromiumConfiguration::new("https://waterui.dev"));
    let page = chromium.page().clone(); // clone before moving the view into a layout
    // page.cdp() executes raw or typed CDP commands;
    // page.screenshot(ScreenshotFormat::Png).await captures the page.
    chromium
}

pub fn app(mut env: Environment) -> App<impl Windows> {
    let runtime = CefRuntime::packaged();
    let controller = runtime.chromium_controller();
    env.insert(runtime);
    App::new(env)
        .state(&controller)
        .window(Window::new("Chromium", move || scene(&controller)))
}
```

`controller.headless(config).await` opens an off-screen page that you close explicitly with `page.close().await`, and `page.watch(|event: ChromiumEvent| ...)` observes lifecycle events. Typed CDP commands and payloads live in `waterui_chromium::cdp` and `waterui_chromium::cdp_types`. See `waterui/examples/chromium` for a complete example.

## Downcasting the handle

Backend authors holding an opened `WebView` can recover the concrete engine handle with `webview.handle().downcast_ref::<T>()`. Application code should not need to downcast; missing cross-platform capabilities belong on `WebViewHandle`.

Next: [Barcodes and QR codes](04-barcode.md), where the content is encoded and drawn locally on a retained canvas.
