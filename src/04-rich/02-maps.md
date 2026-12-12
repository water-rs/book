# Maps and location

> **In this chapter, you will:**
> - Place a `Map` with a two-way camera `Binding<Region>` or a one-way coordinate signal
> - Drop typed `Annotation<T>` pins and bind two-way pin selection
> - Observe load state with `MapStatus` and display reactive user locations
> - Read the device location through `waterkit-location` after requesting permission
> - Enable `map-gpu` and install the `MapGpu` plugin for Hydrolysis targets

`waterui::map` gives you the semantic `Map` view and its geographic types. On Apple platforms, the native backend bridges `MKMapView` from MapKit. On Hydrolysis platforms (Android, Windows, Linux, and the web), `waterui-map-gpu` fetches MapLibre styles and vector tiles and draws them through the same GPU pipeline as the rest of your UI.

## Features and dependencies

`map` is not in `waterui`'s default feature set. Enable it explicitly, and add `map-gpu` when targeting Hydrolysis:

```toml
[dependencies]
waterui = { version = "0.6", features = ["map", "map-gpu"] }
waterui-map-gpu = "0.4"      # to configure and install the `MapGpu` plugin
waterkit-permission = "0.4"  # only when requesting location permission at runtime
```

`waterui::map` re-exports `waterkit-location` as `waterui::map::location`, along with its core types (`Latitude`, `Location`, `Longitude`, `OutOfRange`, `Timestamp`), so reading device locations needs no separate `waterkit-location` dependency:

```rust
use waterui::map::location; // the waterkit-location crate
use waterui::map::{Latitude, Location, Longitude, OutOfRange, Timestamp};
```

`Permission` and `PermissionStatus` are re-exported by `waterui::map::location`, while the `request` function that presents the system prompt lives in `waterkit-permission`.

## Coordinates and regions

Latitude and longitude are validated newtypes rather than bare `f64` values. Build a `Coordinate` from degrees and handle `OutOfRange`:

```rust
use waterui::map::{Coordinate, OutOfRange};

fn landmarks() -> Result<(Coordinate, Coordinate), OutOfRange> {
    let manhattan = Coordinate::from_degrees(40.7580, -73.9855)?;
    let tokyo = Coordinate::from_degrees(35.6762, 139.6503)?;
    Ok((manhattan, tokyo))
}
```

`Coordinate::new(latitude, longitude)` is infallible when you already hold validated `Latitude` and `Longitude` values. A `Location` from the device carries those directly, so converting one never fails:

```rust
use waterui::map::{Coordinate, Location};

fn to_coordinate(location: &Location) -> Coordinate {
    Coordinate::from_location(location)
}
// `From<Location>` and `From<&Location>` perform the same conversion.
```

A `Region` combines a `center` coordinate with `latitude_delta` and `longitude_delta` spans in degrees (all three fields are public). Smaller deltas zoom in tighter:

```rust
use waterui::map::{Coordinate, Region};

fn midtown(center: Coordinate) -> Region {
    Region::new(center, 0.030, 0.050)
}

fn close_up(center: Coordinate) -> Region {
    Region::from_coordinate(center) // 0.05 x 0.05 degrees
}
```

`Region` implements `From<Coordinate>`, and `Region::default()` centers on `(0.0, 0.0)` with a 0.1-degree span, so start from a real region.

## Displaying a map

```rust
use waterui::map::{Coordinate, Map, Region};
use waterui::prelude::*;

fn city_map() -> impl View {
    let paris = Coordinate::from_degrees(48.8566, 2.3522).expect("valid coordinate");
    let region: Binding<Region> = binding(Region::new(paris, 0.1, 0.1));
    Map::new(&region)
}
```

`Map` stretches on both axes (`StretchAxis::Both`), filling whatever bounds its parent proposes. Constrain it with `.size(width, height)`, `.width(...)`, or `.height(...)`, or pin it full-bleed inside an `absolute` layer with floating controls on top (see [Layout](../03-ui/02-layout.md)).

`Map::new` (and the `waterui::map::map` free function) accepts `impl IntoMapRegion`, which supports two camera modes:

| Input | Camera behavior |
|---|---|
| `&Binding<Region>` | Two-way camera binding: writing to the binding moves the camera, and user pan or pinch gestures write the settled region back |
| `Coordinate`, `Location`, or a signal producing either | One-way centered camera at the default 0.05-degree span (`Region::from_coordinate`) |

Because `binding(...)` takes `impl Into<T>`, annotate the binding type (`let region: Binding<Region> = binding(...)`) or use `Binding::container(...)` so Rust resolves the target type cleanly.

With a two-way `&Binding<Region>`, a zoom button scales whatever region the user actually panned or zoomed to:

```rust
use waterui::map::Region;
use waterui::prelude::*;

fn zoom(region: &Binding<Region>, scale: f64) {
    let current = region.snapshot();
    region.set(Region::new(
        current.center,
        current.latitude_delta * scale,
        current.longitude_delta * scale,
    ));
}
```

## Annotations and selection

Each `Annotation<T>` carries an application-defined identifier `T: Ord + Clone + 'static` (an integer, string slice, or enum), a `Coordinate`, a title (`impl IntoText`), and an optional `.subtitle(...)`. Pass annotations as any `impl IntoSignal<Vec<Annotation<T>>>`, and attach `.selection(&selected)` for two-way pin selection:

```rust
use waterui::map::{Annotation, Coordinate, Map, Region};
use waterui::prelude::*;

fn annotated_map() -> impl View {
    let sf = Coordinate::from_degrees(37.7749, -122.4194).expect("valid coordinate");
    let la = Coordinate::from_degrees(34.0522, -118.2437).expect("valid coordinate");
    let center = Coordinate::from_degrees(36.0, -120.0).expect("valid coordinate");

    let region: Binding<Region> = binding(Region::new(center, 5.0, 5.0));
    let selected: Binding<Option<&'static str>> = binding(None);

    Map::new(&region)
        .annotations(vec![
            Annotation::new("sf", sf, "San Francisco"),
            Annotation::new("la", la, "Los Angeles").subtitle("City of Angels"),
        ])
        .selection(&selected)
}
```

Tapping a pin writes `Some(id)` into `selected`, and tapping the map background clears it to `None`. Calling `selected.set(Some("sf"))` selects the pin programmatically. Read an annotation's fields back with `id()`, `coordinate()`, `title()`, and `get_subtitle()`. Because `.annotations(...)` takes a signal, search results or live vehicle positions update in place without rebuilding the map:

```rust
use waterui::map::{Annotation, Map, Region};
use waterui::prelude::*;

fn search_results(
    region: &Binding<Region>,
    results: Binding<Vec<Annotation<u64>>>,
    selected: &Binding<Option<u64>>,
) -> impl View {
    Map::new(region).annotations(results).selection(selected)
}
```

## Map styles

```rust
use waterui::map::{Map, MapStyle, Region};
use waterui::prelude::*;

fn satellite_view(region: &Binding<Region>) -> impl View {
    Map::new(region).style(MapStyle::Satellite)
}
```

`MapStyle::Standard` (default) draws a road map, `Satellite` draws imagery, and `Hybrid` overlays roads on imagery.

On Apple platforms, MapKit renders all three styles out of the box. The GPU vector map renders from MapLibre style URLs you provide in `MapGpu`: `Standard` uses the primary style URL, while `Satellite` and `Hybrid` require `.satellite_style_url(url)` and `.hybrid_style_url(url)`. Requesting `Satellite` or `Hybrid` without its matching URL does not fall back to `Standard`; the map reports a load failure through [`MapStatus`](#load-status).

## Load status

A map fetching remote styles or tiles transitions through loading, ready, and failed states. Pass a caller-owned `Binding<MapStatus>` to `.status(&status)` to render your own loading indicator or error banner:

```rust
use waterui::map::{Map, MapStatus, Region};
use waterui::prelude::*;

fn observed_map(region: &Binding<Region>) -> impl View {
    let status: Binding<MapStatus> = binding(MapStatus::default()); // Loading
    let message = status.map(|status| match status.failure() {
        Some(reason) => reason.clone(),
        None if status.is_loading() => Str::from_static("Loading map"),
        None => Str::from_static(""),
    });
    vstack((Map::new(region).status(&status), text!("{message}").caption()))
}
```

`MapStatus` is `#[non_exhaustive]` with `Loading`, `Ready`, and `Failed(Str)`. When a later tile or style refresh fails, the map keeps displaying its last rendered imagery rather than blanking the viewport. On Apple, MapKit bridges its own load callbacks into `MapStatus`.

## User location

Four builders control the user-location marker depending on where the coordinates come from:

| Method | Effect |
|---|---|
| `.shows_user_location(true)` | Enables the marker using the platform's own location service (Apple MapKit / CoreLocation) |
| `.user_location(signal)` | Enables the marker and renders `Location` values from your signal |
| `.optional_user_location(signal)` | Same, except `None` draws no marker (the right shape while permission is pending) |
| `.follows_location(signal)` | Enables the marker and re-centers the camera on every update at the default 0.05-degree span |

```rust
use waterui::map::{Location, Map, Region};
use waterui::prelude::*;

fn tracking_map(location: Binding<Option<Location>>, region: &Binding<Region>) -> impl View {
    Map::new(region).optional_user_location(location)
}
```

Off Apple platforms, `.shows_user_location(true)` alone has no platform location service behind it and draws nothing. Pass `.user_location(...)` or `.optional_user_location(...)` so the blue dot, horizontal-accuracy ring, and camera updates all follow one reactive `Location` source on every platform.

## Interaction and chrome

```rust
use waterui::map::{Map, Region};
use waterui::prelude::*;

fn thumbnail(region: &Binding<Region>) -> impl View {
    Map::new(region)
        .is_interactive(false) // disables pan and zoom for list cells or previews
        .shows_compass(false)
        .shows_scale(false)
}
```

All three default to enabled. With `.is_interactive(false)`, the GPU realization skips installing its drag and magnification gestures entirely. On Apple, the compass and scale bar come from MapKit; on Hydrolysis, `waterui-map-gpu` paints them in the map's corners (its camera is north-up, so the compass stays fixed north).

## Reading the device location

`Location::get()` never triggers a permission dialog on its own; without permission it returns `LocationError::PermissionDenied`. Declare the permission in `Water.toml` (see [Project structure](../01-getting-started/04-project-structure.md)) and ask at runtime via `waterkit-permission`:

```toml
[permissions.location]
enable = true
description = "Required to show user location on the map"
```

```rust,ignore
use waterkit_permission::{Permission, PermissionStatus, request};
use waterui::map::Location;
use waterui::map::location::LocationError;

async fn current_location() -> Result<Option<Location>, LocationError> {
    match request(Permission::Location).await {
        Ok(PermissionStatus::Granted) => Location::get().await.map(Some),
        Ok(status) => {
            waterui::log::warn!("location permission: {status:?}");
            Ok(None)
        }
        Err(error) => {
            waterui::log::error!("permission request failed: {error}");
            Ok(None)
        }
    }
}
```

`request` returns a `PermissionStatus` (`Granted`, `Denied`, `Restricted`, or `NotDetermined`; `#[non_exhaustive]`) or a `PermissionError` when the platform cannot prompt. Treat non-granted statuses as UI states rather than fatal errors. `Location::get()` has no built-in timeout, so race it against a timer if you need a deadline.

Read fields from `Location` through its accessors (`latitude()` and `longitude()` return validated `Latitude` / `Longitude` wrappers; call `.get()` on them to unwrap the `f64`):

| Accessor | Type |
|---|---|
| `latitude()` / `longitude()` | `Latitude` / `Longitude` |
| `altitude()` | `Option<f64>` meters above sea level |
| `horizontal_accuracy()` / `vertical_accuracy()` | `Option<f64>` meters |
| `timestamp()` | `Timestamp` |

`LocationError` (`waterui::map::location::LocationError`) is `#[non_exhaustive]` with `PermissionDenied`, `ServiceDisabled`, `NotAvailable`, `InvalidCoordinate(OutOfRange)`, and `Platform(String)`.

## How your map is realized

`Map` is a semantic view, and the active backend decides how to draw it.

On Apple platforms, the backend bridges `MKMapView` from MapKit. Once you enable `waterui`'s `map` feature, the `water` CLI compiles the MapKit bridge into the Apple backend automatically.

On Hydrolysis platforms (Android, Windows, Linux, and the web), there is no platform map to bridge; they use WaterUI's GPU vector map (`waterui-map-gpu`). Enable `map-gpu` on `waterui` (or depend on `waterui-map-gpu` directly) so the `water` CLI enables `hydrolysis/map-gpu`. Building for Hydrolysis with `waterui/map` enabled but without `map-gpu` or `waterui-map-gpu` fails before compilation with an error telling you to enable `map-gpu`.

WaterUI does not bundle a hosted tile server. Supply a MapLibre style URL by installing the `MapGpu` plugin (from `waterui-map-gpu`) on your `Environment` or on a view subtree with `.install(...)`:

```rust,ignore
use waterui::Url;
use waterui::app::{App, Windows};
use waterui::map::{Coordinate, Map};
use waterui::prelude::*;
use waterui_map_gpu::MapGpu;

fn root_view() -> impl View {
    let paris = Coordinate::from_degrees(48.8566, 2.3522).expect("valid coordinate");
    Map::new(paris)
}

pub fn app(mut env: Environment) -> App<impl Windows> {
    env.install(MapGpu::new(Url::new(
        "https://tiles.openfreemap.org/styles/positron",
    )));
    App::new(env).window(Window::new("Map", root_view))
}
```

On Apple platforms, MapKit draws the map and ignores `MapGpu`, so no `cfg` gate is needed. On Hydrolysis, realizing a `Map` without `MapGpu` installed triggers a contract violation (panics in debug builds; logs an error and renders an empty view in release builds).

Because `waterui-map-gpu` downloads styles and vector tiles over HTTPS, declare the `internet` permission in `Water.toml` (Android refuses DNS lookups without it, and `water` warns when it is missing):

```toml
[permissions.internet]
enable = true
description = "Required to download map tiles"
```

`MapGpu` is also a builder for style URLs, network limits, caching, retries, and camera animation:

| Builder | Default / purpose |
|---|---|
| `.satellite_style_url(url)` / `.hybrid_style_url(url)` | Style URLs for `MapStyle::Satellite` and `MapStyle::Hybrid` |
| `.maximum_style_bytes(...)` / `.maximum_tilejson_bytes(...)` / `.maximum_tile_bytes(...)` | Download size caps (8 MiB, 2 MiB, and 16 MiB) |
| `.tile_cache_bytes(...)` / `.maximum_in_flight_tile_requests(...)` | Tile cache budget (128 MiB) and concurrency limit (6) |
| `.request_timeout(...)` | Per-request timeout (20 s) |
| `.network_retry_policy(MapNetworkRetryPolicy::new(attempts, initial_delay, maximum_delay))` | Retry policy (4 attempts, 250 ms initial, 4 s max) |
| `.camera_animation(Animation)` | Programmatic camera transition (240 ms ease-in-out) |

```rust,ignore
use std::num::NonZeroU64;
use std::time::Duration;
use waterui::Url;
use waterui_map_gpu::MapGpu;

fn tile_provider() -> MapGpu {
    MapGpu::new(Url::new("https://tiles.openfreemap.org/styles/positron"))
        .tile_cache_bytes(NonZeroU64::new(32 * 1024 * 1024).expect("non-zero"))
        .request_timeout(Duration::from_secs(10))
}
```

For accessibility, `waterui-map-gpu` publishes `AccessibilityRole::Image` and a reactive label describing the camera center and visible pin titles unless you override them with `.a11y_label(...)` or `.a11y_role(...)`.

## Putting it together

A map centered on Manhattan with a button that requests permission and moves the camera to the user's current position:

```rust,ignore
use waterkit_permission::{Permission, PermissionStatus, request};
use waterui::map::{Coordinate, Location, Map, MapStyle, Region};
use waterui::prelude::*;

fn located_map() -> impl View {
    let region: Binding<Region> = binding(Region::new(
        Coordinate::from_degrees(40.7580, -73.9855).expect("valid coordinate"),
        0.030,
        0.050,
    ));
    let user_location: Binding<Option<Location>> = binding(None);
    let status: Binding<Str> = binding("Location not requested");

    let map = Map::new(&region)
        .style(MapStyle::Standard)
        .optional_user_location(user_location.clone())
        .shows_compass(true)
        .shows_scale(true);

    let locate = button("Use my location")
        .action_async(
            |State(location): State<Binding<Option<Location>>>,
             State(region): State<Binding<Region>>,
             State(status): State<Binding<Str>>| async move {
                match request(Permission::Location).await {
                    Ok(PermissionStatus::Granted) => match Location::get().await {
                        Ok(value) => {
                            region.set(Region::from_coordinate(Coordinate::from(&value)));
                            location.set(Some(value));
                            status.set("Following your location".into());
                        }
                        Err(error) => {
                            waterui::log::error!("location request failed: {error}");
                            status.set("Location unavailable".into());
                        }
                    },
                    Ok(other) => status.set(format!("Permission: {other:?}").into()),
                    Err(error) => {
                        waterui::log::error!("permission request failed: {error}");
                        status.set("Permission request failed".into());
                    }
                }
            },
        )
        .state(&user_location)
        .state(&region)
        .state(&status);

    vstack((map, locate, text!("{status}").caption()))
}
```

The `Map` view is constructed once. Writing to `region` animates the camera, user gestures write back into `region`, and writing to `user_location` moves the marker without rebuilding the view. See `waterui/examples/map` for a full-screen version with floating zoom controls and a status panel.

Next: [WebView](03-webview.md), where you embed web pages and bundled web frontends with typed JavaScript bridges and navigation policies. For non-geographic data views, see [Charts](06-charts.md).
