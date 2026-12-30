# Media: photos, video, camera, and audio

> **In this chapter, you will:**
> - Enable the `image`, `video`, `video-gpu`, `camera`, and `remote` features and understand what each one links
> - Display images with `Photo` and `Image`, including caching, placeholders, failure views, load events, accessibility, and reactive filters
> - Play video with `video()` and `video_player()`, and manage playback state through `PlaybackSession` and `PlayerController`
> - Render Live Photos, unified `Media` values, single- and multi-select `MediaPicker` controls, and zero-copy `CameraPreview` streams
> - Choose the right audio crates (`waterkit-audio` and `waterui-visualizer`) and understand how each platform realizes media views

The media stack separates rendering from state ownership. For images, it fetches, decodes progressively, caches decoded frames in the environment, and uploads pixels to the renderer. For video, it separates playback state into an owned `PlaybackSession` that holds the playlist, playhead, volume, and track selections independently of the view that presents frames. For live capture, `CameraPreview` hands frames from `waterkit-camera` straight to the host GPU without a CPU round-trip.

## Features and imports

None of the media features are on by default. An application that shows no pictures should not link an image decoder, one that never fetches over the network should not link an HTTP client, and one without live capture should not link camera bindings. Each capability is gated on its own feature of `waterui`:

| Feature | Turns on |
|---|---|
| `image` | `waterui::media`: `Photo`, `photo`, `PhotoCache`, `PhotoStatus`, `PhotoEvent`, `Image`, `Media`, `MediaPicker`, `PickerStatus`, and `ImageAsset` |
| `video` | `waterui::video`: `Video`, `VideoPlayer`, `video()`, `video_player()`, `PlaybackSession`, `PlayerController`, `Playlist`, `MediaItem`, `VideoEvent`, and `VideoAsset`; combined with `image`, also enables `LivePhoto`, `LivePhotoEvent`, and the video variants of `Media` and `MediaPicker` |
| `video-gpu` | WaterUI's own GPU video player (`waterui-video-gpu`); implies `video` and `gpu` |
| `camera` | `CameraPreview`, `camera_preview`, `CameraSession`, `CameraFacing`, `CameraOrientation`, and `CameraSessionState`; implies `gpu` |
| `remote` | the `zenwave` HTTP client used by remote `Photo` URLs, `Url::fetch`, `Data::from_remote`, and `LargeFile::from_remote` |

```toml
[dependencies]
waterui = { version = "0.6", features = ["image", "video", "remote"] }
```

Add `video-gpu` on targets that have no native video player to bridge (see [Platform notes](#platform-notes)). It is not implied by `video` because Apple platforms bridge AVPlayer and the web uses `<video>`. Enabling `video-gpu` everywhere is safe, and `wasm32` skips linking it, though an Apple build still compiles it if enabled unconditionally.

Without `remote`, a `Photo` pointed at an `https://` URL reports `PhotoEvent::Error` (and `PhotoStatus::Failed`) naming the missing feature. Local files and bundled assets need nothing extra. Video does not go through `remote`, because each video realization fetches streams through its own player.

| Crate | Facade path | Contents |
|---|---|---|
| `waterui-media` | `waterui::media` | `Photo`, `PhotoCache`, `LivePhoto`, `Media`, `MediaPicker`, `CameraPreview`, `Image`, `Url`, `Filter`, plus common video re-exports |
| `waterui-video` | `waterui::video` | `Video`, `VideoPlayer`, `PlaybackSession`, `PlayerController`, `Playlist`, `MediaItem`, policies, projections, and `VideoEvent` |
| `waterui-image` | `waterui::media::Image` | `Image` view and pixel decoding (`water-rs/image`) |

With `image` enabled, `waterui::prelude::*` exports `Photo`, `photo`, `PhotoEvent`, `Image`, `MediaPicker`, `PickerStatus`, and the `media` module. With `video`, the prelude exports `Video`, `VideoPlayer`, `VideoEvent`, `video_player`, and the `video` module (plus `LivePhoto` and `LivePhotoEvent` when `image` is also on). With `camera`, the prelude exports `CameraPreview`, `camera_preview`, `CameraSession`, `CameraFacing`, `CameraOrientation`, and `CameraSessionState`. The examples below also import items explicitly so you can see where each type lives, and log through `waterui::log` (the facade's `tracing` re-export).

## Displaying images with `Photo`

```rust
use waterui::media::photo;
use waterui::prelude::*;

fn avatar() -> impl View {
    photo("https://static.rust-lang.org/logos/rust-logo-512x512.png")
}
```

`photo(...)` (and `Photo::new(...)`) takes `impl IntoPhotoSource`. That covers a `&'static str` URL literal, a `Url`, a reactive signal of `Url`, an `ImageAsset` from `asset!`, or even a signal of `ImageAsset`. Passing a signal swaps the image in place when the source changes without rebuilding the view:

```rust
use waterui::media::{Photo, Url};
use waterui::prelude::*;

fn hero(selected: Computed<Url>) -> impl View {
    Photo::new(selected).resizable()
}
```

A runtime `String` is not a `Url`. Parse it with `Url::parse`, which accepts only web URLs and returns `Option<Url>`, and report the failure instead of letting a malformed address fall through to the local file loader. For a file already on disk, use `Photo::from_path("/path/to/image.png")`. For a file packaged with your app, pass `asset!("logo.png")` straight to `photo(...)` (see [Assets and fonts](05-assets.md)).

### Sizing and aspect ratio

By default, a `Photo` keeps its natural pixel size and only shrinks to fit a smaller parent while keeping its aspect ratio. Calling `.resizable()` lets it expand into its parent's proposed bounds and stretches each axis independently unless you also set `.content_mode(...)`: `ContentMode::Fit` letterboxes, while `ContentMode::Fill` covers the bounds and crops the overflow.

```rust
use waterui::media::photo;
use waterui::prelude::*;

fn cover(url: &'static str) -> impl View {
    photo(url)
        .resizable()
        .content_mode(ContentMode::Fill)
}
```

### Placeholders, failure views, status, and load events

A network image takes time to arrive and may fail. `Photo` gives you four hooks for loading and failure:

- `.placeholder(|| view)` renders a static generic slot while loading (skipped when the decoded image is already in `PhotoCache`).
- `.on_failure(|reason: &str| view)` renders a static generic slot when fetching, decoding, or renderer registration fails.
- `.status(&binding)` writes `PhotoStatus::{Loading, Ready, Failed(Str)}` into a caller-owned `Binding<PhotoStatus>` and resets to `Loading` whenever the source changes.
- `.on_event(|event: PhotoEvent| ...)` invokes an event handler on `PhotoEvent::Loaded` or `PhotoEvent::Error(message)`.

```rust
use waterui::media::{PhotoEvent, PhotoStatus, photo};
use waterui::prelude::*;

fn profile_photo() -> impl View {
    let status: Binding<PhotoStatus> = Binding::default();

    photo("https://static.rust-lang.org/logos/rust-logo-512x512.png")
        .resizable()
        .content_mode(ContentMode::Fill)
        .placeholder(|| text("Loading...").caption())
        .on_failure(|reason: &str| text!("Failed: {reason}").caption())
        .status(&status)
        .on_event(|event: PhotoEvent| match event {
            PhotoEvent::Loaded => waterui::log::info!("image loaded"),
            PhotoEvent::Error(message) => waterui::log::error!("image failed: {message}"),
            _ => {}
        })
        .a11y_label("Rust logo")
}
```

`PhotoEvent::Loaded` fires only once the final decoded frame is registered with the render target. If the renderer refuses the frame (for example, exceeding texture limits), `Photo` reports `PhotoEvent::Error` and `PhotoStatus::Failed` instead. The `.on_event` handler follows the same extractor pattern as `Button::action`: after the event argument it may take `State<T>` and other environment values.

Attach `.on_event`, `.placeholder`, `.on_failure`, `.status`, and `.decorative` before any filter modifier. Those methods live on `Photo`, and a filter wraps the view in a `Filtered<..>` type.

### Accessibility and caching

`Photo` (and `LivePhoto`) publishes `AccessibilityRole::Image` by default. Give meaningful images a spoken description with `.a11y_label(...)`. For purely visual dividers, backgrounds, or ornaments, call `.decorative()` to omit the photo from the accessibility tree entirely.

Decoded images are shared through a bounded LRU `PhotoCache` stored in `Environment` (64 MiB of decoded RGBA8 pixels by default), so remounting a row in a lazy list does not re-fetch or re-decode. Override the budget in your app environment with `env.insert(PhotoCache::new(max_bytes))`, or adjust it at runtime with `cache.set_max_bytes(max_bytes)`.

### Progressive decoding

For a web URL, `Photo` streams HTTP response chunks into `Image::stream_decoder`. The first preview decode runs at 24 KB, then every additional 96 KB for up to ten attempts when the format supports partial decoding. A low-resolution preview appears before the transfer completes, and the final frame replaces it. Preview attempts stop past 8 MB, while the final decode still reads the full response. Local files decode in one pass.

### Filters take signals

Filter modifiers come from `FilterViewExt` (in the prelude with the `effects` feature, implied by the default `gpu` feature) and accept anything convertible to an `f32` signal:

```rust
use waterui::media::photo;
use waterui::prelude::*;

fn tunable_photo() -> impl View {
    let blur = Binding::f64(0.0);
    let saturation = Binding::f64(1.0);

    vstack((
        photo("https://static.rust-lang.org/logos/rust-logo-512x512.png")
            .blur(blur.clone())
            .saturation(saturation.clone()),
        slider("Blur radius", &blur).range(0.0..=20.0),
        slider("Saturation", &saturation).range(0.0..=2.0),
    ))
}
```

See [Filters and visual effects](../05-graphics/04-filters.md) for the full filter catalog and how stacked filters collapse into one GPU pass.

### Pixels you already have

`Image` is the underlying pixel view used by `Photo`. Construct it directly when you already have pixel data or encoded bytes in memory:

```rust
use waterui::media::Image;
use waterui::prelude::*;

fn red_dot() -> impl View {
    // One RGBA8 pixel: `Image::new` asserts `len == width * height * 4`.
    Image::new(vec![255, 0, 0, 255], 1, 1)
        .resizable()
        .content_mode(ContentMode::Fit)
}
```

`Image::from_encoded(&bytes)` decodes PNG, JPEG, GIF, WebP, BMP, ICO, and TIFF everywhere (plus HEIF, HEIC, and AVIF where the platform decoder supports them) and returns `Result<Image, String>`. `Image::new_rgba16f` accepts linear half-float RGBA pixels and Reinhard tone-maps HDR values into sRGB8 on the way in. `image.status()` returns a signal that reads `ImageStatus::Pending` until a render target first draws the image, then settles to `Ready` or `Refused(error)` if the pixels exceed target limits or image budgets.

Nearest-neighbor sampling for pixel art or sharp icons is `Image::interpolation(Interpolation::Nearest)`. `Interpolation` lives in `waterui-image` and is not re-exported through the `waterui` facade, so depend on `waterui-image` directly when you need it.

## Playing video

| Component | Controls | Use for |
|---|---|---|
| `Video` | none (raw surface) | custom player UI, ambient background clips |
| `VideoPlayer` | platform-appropriate controls | ordinary playback |

Each has a free-function constructor for the single-item case. Both accept `impl IntoVideoSource`: a `&'static str` URL literal, a `Url`, a `MediaItem`, a `VideoSource`, or a bundled `VideoAsset` from `asset!`.

```rust
use waterui::prelude::*;
use waterui::video::{video, video_player};

fn trailer() -> impl View {
    // Paused, with controls. The user starts playback.
    video_player("https://commondatastorage.googleapis.com/gtv-videos-bucket/sample/BigBuckBunny.mp4")
}

fn ambient_background() -> impl View {
    // Autoplays, loops (`RepeatMode::One`), no controls.
    video("https://commondatastorage.googleapis.com/gtv-videos-bucket/sample/ForBiggerJoyrides.mp4")
}
```

`video(...)` builds an autoplaying session with `RepeatMode::One`, while `video_player(...)` starts paused with `RepeatMode::Off` and controls visible. Both views share the same layout modifiers as `Photo`:

- By default, a video preserves its aspect ratio (`ContentMode::Fit`), taking the offered width and computing height from the source's aspect ratio (16:9 until dimensions are known).
- `.content_mode(ContentMode::Fill)` fills the entire offered box and crops overflow.
- `.resizable()` stretches per axis to fill the offered box unless paired with `.content_mode(...)`.
- `.projection(...)` switches to equirectangular 360-degree playback.
- `VideoPlayer::show_controls(false)` hides the platform control chrome.

```rust
use waterui::prelude::*;
use waterui::video::video_player;

fn cropped_player() -> impl View {
    video_player("https://commondatastorage.googleapis.com/gtv-videos-bucket/sample/BigBuckBunny.mp4")
        .content_mode(ContentMode::Fill)
        .show_controls(false)
}
```

`ContentMode` here is the same `waterui::layout::ContentMode` from the prelude (`waterui::video::ContentMode` re-exports it). Backends that compose a `Fit` video leaf from WaterUI views use `fit_video` and `FitVideoLayout` from `waterui::video`; see [Backends](../08-internals/04-backends.md).

## Playback sessions

`Video::new` and `VideoPlayer::new` take a `PlaybackSession` rather than a URL. The session owns the playlist, playhead, volume, track selections, repeat mode, and transport state:

```rust
use waterui::prelude::*;
use waterui::video::{PlaybackSession, Playlist, Video};

fn session_view() -> impl View {
    let session = PlaybackSession::new(Playlist::single(
        "https://commondatastorage.googleapis.com/gtv-videos-bucket/sample/BigBuckBunny.mp4",
    ));
    Video::new(session)
}
```

The view is a projection of the session, not its owner, so playback state lives at whichever level of your app owns the lifecycle. WaterUI keeps no hidden per-view state slots to lose across tree updates; if state must outlive a subview, hold it the same way you hold a `Binding` (see [Reactive state](../02-core/02-reactive.md)).

A session mounts once, so call `session.controller()` before moving the session into `Video::new` or `VideoPlayer::new`. `PlayerController` is cheap to clone and safe to pass to every control that needs it.

### Driving your own transport controls

```rust
use waterui::prelude::*;
use waterui::video::{PlaybackSession, Playlist, RepeatMode, Video};

fn custom_player() -> impl View {
    let session = PlaybackSession::new(Playlist::single(
        "https://commondatastorage.googleapis.com/gtv-videos-bucket/sample/BigBuckBunny.mp4",
    ));
    let controller = session.controller();
    controller.set_repeat(RepeatMode::Off);

    let muted = controller.muted();
    let elapsed = controller.position().map(|position| position.as_secs()).computed();

    let play = controller.clone();
    let pause = controller.clone();
    let rewind = controller;

    vstack((
        Video::new(session).content_mode(ContentMode::Fit),
        hstack((
            button("Play").action(move || play.play()),
            button("Pause").action(move || pause.pause()),
            button("Back 10s").action(move || {
                if let Err(error) = rewind.seek_relative(-10.0) {
                    waterui::log::warn!("seek rejected: {error}");
                }
            }),
            toggle("Mute", &muted),
            text!("{elapsed}s"),
        ))
        .spacing(12.0),
    ))
}
```

`muted()` returns the session's own `Binding<bool>`, so the toggle and player share state directly. `position()` returns a `Computed<Duration>`, which transforms cleanly into text or a scrub bar.

### The controller surface

Commands that can fail return `Result<_, PlaybackError>`; the rest return `()`.

| Command | Notes |
|---|---|
| `play` / `pause` / `stop` | `stop` pauses and returns to the start of the item |
| `step_forward` / `step_backward` | pause and step by one frame |
| `seek(Duration)` | errors before duration is known or outside the duration / live window |
| `seek_relative(f64)` | signed seconds clamped to the item or live window; errors before duration is known; panics on non-finite input |
| `seek_to_live_edge()` | errors on finite media or before the live window is known |
| `next()` / `previous()` / `seek_to_item(id)` | playlist navigation |
| `set_repeat(RepeatMode)` / `set_shuffle(bool)` | traversal policy (`RepeatMode::{Off, One, All}`) |
| `replace_playlist` / `add_item` / `remove_item(id)` / `move_item(id, index)` | live playlist editing |

Reactive state is exposed as signals you can hand directly to views:

| Getter | Type |
|---|---|
| `phase()` | `Computed<PlaybackPhase>`: `Idle`, `Preparing`, `Ready`, `Playing`, `Paused`, `Buffering`, `Ended`, `Failed` |
| `position()` / `duration()` | `Computed<Duration>` (duration is zero until known) |
| `current_item_id()` / `current_item_index()` | `Computed<MediaItemId>` / `Computed<usize>` |
| `track_catalog()` / `live_window()` | `Computed<TrackCatalog>` / `Computed<Option<LiveWindow>>` |
| `volume()` / `muted()` / `playback_rate()` / `preserve_pitch()` | shared `Binding`s |
| `subtitle_selection()` / `audio_track_selection()` / `video_track_selection()` | shared `Binding`s of `Auto`, `Off`, or `Track(index)` (no `Off` for audio and video) |
| `repeat_mode()` / `shuffle_enabled()` | shared `Binding`s |

### Volume and mute are separate

`Volume` is a validated linear level in `0.0..=1.0`. An out-of-range or non-finite value triggers a contract violation (panicking in debug builds and clamping in release builds). Muting is a separate `Binding<bool>`, so muting never overwrites the user's volume level:

```rust
use waterui::video::{PlayerController, Volume};

fn quiet(controller: &PlayerController) {
    controller.volume().set(Volume::new(0.35));
    controller.muted().set(true); // volume stays 0.35 when unmuted
}
```

`Volume::SILENT` and `Volume::FULL` are constants; the default is `0.5`.

### Playlists and 360-degree video

`Playlist` is always non-empty, so there is no empty-queue state to handle:

```rust
use waterui::prelude::*;
use waterui::video::{Delivery, MediaItem, MediaMetadata, PlaybackSession, Playlist, VideoPlayer};

fn episode_queue() -> impl View {
    let first = MediaItem::new(
        "https://devstreaming-cdn.apple.com/videos/streaming/examples/bipbop_4x3/bipbop_4x3_variant.m3u8",
        Delivery::Hls,
    )
    .metadata(MediaMetadata::new().with_title("Episode 1").with_artist("WaterUI"));

    let playlist = Playlist::new(
        first,
        [MediaItem::from(
            "https://commondatastorage.googleapis.com/gtv-videos-bucket/sample/ElephantsDream.mp4",
        )],
    );

    VideoPlayer::new(PlaybackSession::new(playlist).autoplay())
}
```

`Playlist::new(first, remaining)` keeps the non-empty invariant in the type system, and `Playlist::single(item)` is the single-item shorthand. `remove_item` refuses to remove the final item with `PlaybackError::CannotRemoveFinalItem`.

`MediaItem::from` constructs a progressive item from `&'static str` or `Url`. Use `MediaItem::new(url, Delivery::Hls)` or `Delivery::Dash` for adaptive streams. Each item has a stable `MediaItemId` (`item.get_id()`) that survives playlist edits; collect ids before items move into the playlist if you plan to call `controller.seek_to_item(id)`. Items also accept `.subtitle_track(SubtitleTrack::new(url).label("English").language("en"))`, `.metadata(...)` (populating system media controls and now-playing UI), and `.drm(DrmConfiguration::new().license_url(...))`.

For equirectangular 360-degree sources, pass `.projection(VideoProjection::Equirectangular(EquirectangularProjection::new(SphericalViewport::new(yaw, pitch, fov))))` to `Video` or `VideoPlayer` (pitch within ±90 degrees, vertical field of view within 30 to 120 degrees).

### Buffering policy

`PlaybackSession::new` uses `PlaybackPolicy::vod_default()`. For live streams, choose the realtime policy explicitly:

```rust
use waterui::video::{Delivery, MediaItem, PlaybackPolicy, PlaybackSession, Playlist, Url};

fn live_session(stream: Url) -> PlaybackSession {
    PlaybackSession::with_policy(
        Playlist::single(MediaItem::new(stream, Delivery::Hls)),
        PlaybackPolicy::live_default(),
    )
}
```

Each policy carries a `NetworkPlaybackPolicy` (accessible via `policy.network()`) that caps manifest bytes (4 MB), segment bytes (64 MB), initial bandwidth estimate (5 Mbit/s), buffer thresholds, and live catch-up rates. An untrusted manifest cannot trigger unbounded allocations.

`.power(PlaybackPowerPolicy::RequireAudioOffload)` or `.power(PlaybackPowerPolicy::RequireAudioVideoTunneling)` requires a hardware audio-offload or A/V tunnel path. If the host cannot satisfy that path, preparation fails rather than falling back silently. The default, `PlatformManaged`, lets the backend decide.

## Playback events

`Video` and `VideoPlayer` share `VideoEvent`, exported at `waterui::video::VideoEvent`, `waterui::media::VideoEvent`, and in the prelude:

```rust
use waterui::prelude::*;
use waterui::video::{VideoEvent, video_player};

fn player_with_events() -> impl View {
    video_player("https://commondatastorage.googleapis.com/gtv-videos-bucket/sample/Sintel.mp4")
        .on_event(|event: VideoEvent| match event {
            VideoEvent::ReadyToPlay => waterui::log::info!("ready"),
            VideoEvent::Buffering => waterui::log::info!("buffering"),
            VideoEvent::BufferingEnded => waterui::log::info!("resumed"),
            VideoEvent::Ended => waterui::log::info!("ended"),
            VideoEvent::Error { message } => waterui::log::error!("playback error: {message}"),
            _ => {}
        })
}
```

| Event | Meaning |
|---|---|
| `ReadyToPlay` | the current item can start |
| `PlaybackStateChanged { playing }` | media time started or stopped advancing |
| `Buffering` / `BufferingEnded` | playback stalled waiting for data, then resumed |
| `BufferLevel { buffered_ms }` | buffered duration ahead of the playhead |
| `PlaybackMetrics { metrics }` | periodic diagnostics: A/V drift, dropped frames, rebuffer counts |
| `PlaybackOutputPathChanged { path }` | chosen media path (`PlatformManaged`, `DecodedPcmGpu`, `AudioOffload`, `AudioVideoTunneling`) |
| `PictureInPictureChanged { active }` / `ExternalPlaybackChanged { active }` | presentation route changed |
| `TimedMetadata { metadata }` | container metadata event reached its timestamp |
| `OfflineDrmKeySetChanged { key_set }` | a persistent license renewed and its stored key set must be updated |
| `NextRequested` / `PreviousRequested` | system or player UI requested an item change |
| `Ended` | the current item reached its end |
| `Error { message }` | load or playback failure |

`VideoEvent` is `#[non_exhaustive]`, so keep a wildcard arm. For UI state you render on screen, prefer `controller.phase()` over tracking events by hand.

## Live Photos

`LivePhoto` is composed in Rust from a `Photo`, a muted autoplaying `Video`, and a long-press gesture. Because no platform-specific live-photo FFI primitive is involved, it behaves consistently anywhere both `image` and `video` are enabled.

```rust
use core::time::Duration;

use waterui::media::live::LivePhotoSource;
use waterui::media::{LivePhoto, LivePhotoEvent};
use waterui::prelude::*;

fn memory(source: LivePhotoSource) -> impl View {
    LivePhoto::new(source)
        .resizable()
        .content_mode(ContentMode::Fill)
        .activation_duration(Duration::from_millis(400))
        .on_event(|event: LivePhotoEvent| match event {
            LivePhotoEvent::MotionStarted => waterui::log::info!("motion started"),
            LivePhotoEvent::MotionEnded => waterui::log::info!("motion ended"),
            LivePhotoEvent::MotionFailed(message) => waterui::log::warn!("motion failed: {message}"),
            _ => {}
        })
}
```

Holding for `activation_duration` (250 ms by default) plays the motion clip once over the still frame, then restores the still. `MotionFailed` carries the playback error and restores the still as well, so observers can tell a finished clip from a failed load. `LivePhoto::new` takes `impl IntoSignal<LivePhotoSource>`, accepts `.resizable()`, `.content_mode(...)`, and `.decorative()`, and publishes `AccessibilityRole::Image` by default. For bundled assets, construct `LivePhotoSource::new(image_url, video_url)` from the URLs resolved by `ImageAsset::url` and `VideoAsset::url` (see [Assets and fonts](05-assets.md)).

## The unified `Media` enum

When a data model can hold a photo, a video, or a Live Photo, `Media` implements `View` and chooses the matching component:

```rust
use waterui::media::live::LivePhotoSource;
use waterui::media::{Media, Url};
use waterui::prelude::*;

fn feed(memory: LivePhotoSource) -> impl View {
    vstack((
        Media::Image(Url::from(
            "https://static.rust-lang.org/logos/rust-logo-512x512.png",
        )),
        Media::Video(Url::from(
            "https://commondatastorage.googleapis.com/gtv-videos-bucket/sample/TearsOfSteel.mp4",
        )),
        Media::LivePhoto(memory),
    ))
}
```

| Variant | Renders as | Needs |
|---|---|---|
| `Media::Image(url)` | `Photo` | `image` |
| `Media::Video(url)` | `video_player(url)` (paused, with controls) | `image` + `video` |
| `Media::LivePhoto(source)` | `LivePhoto` | `image` + `video` |

`Media` is `#[non_exhaustive]`, so a `match` over it needs a wildcard arm. For a feed whose items change over time, render it from a reactive collection so rows diff by identity; see [Lists](../03-ui/05-lists.md).

## Media picker

`MediaPicker` renders as a tappable button that opens the platform's media selection sheet, writes `Media` values directly into your binding, and reports progress or errors through `PickerStatus`. It supports both single-item and multi-item selection:

```rust
use waterui::media::Media;
use waterui::media::media_picker::{MediaFilter, MediaPicker, PickerStatus};
use waterui::prelude::*;

fn picker_demo() -> impl View {
    let avatar: Binding<Option<Media>> = Binding::default();
    let gallery: Binding<Vec<Media>> = Binding::default();
    let status: Binding<PickerStatus> = Binding::default();

    vstack((
        MediaPicker::new("Choose avatar", &avatar)
            .filter(MediaFilter::Image)
            .status(&status),
        MediaPicker::multiple("Add photos", &gallery)
            .filter(MediaFilter::Image)
            .limit(10)
            .status(&status),
        Dynamic::watch(avatar, |media| match media {
            Some(media) => AnyView::new(media),
            None => AnyView::new(text("No avatar chosen yet")),
        }),
    ))
    .spacing(12.0)
}
```

Pre-populating `avatar` or `gallery` seeds an initial selection before the user taps; cancelling the dialog or hitting an error leaves the existing binding unchanged. `status` transitions through `PickerStatus::Idle`, `PickerStatus::Loading`, and `PickerStatus::Failed(Str)`.

`.filter(...)` takes a signal of `MediaFilter`, so the allowed media kind can update while the view is live. The default filter is `MediaFilter::Image`:

| Filter | Selects | Needs |
|---|---|---|
| `MediaFilter::Image` | still image | `image` |
| `MediaFilter::Video` | video clip | `image` + `video` |
| `MediaFilter::LivePhoto` | paired still and motion clip | `image` + `video` |

Each selected `Media` carries local file URLs ready to pass to `Photo`, `video_player`, `LivePhoto`, or your own upload pipeline:

```rust
use waterui::media::Media;

fn describe(media: &Media) {
    match media {
        Media::Image(url) => waterui::log::info!("selected image: {url}"),
        Media::Video(url) => waterui::log::info!("selected video: {url}"),
        Media::LivePhoto(source) => waterui::log::info!(?source, "selected live photo"),
        _ => waterui::log::info!("selected media of another kind"),
    }
}
```

Whether the system picker can return a Live Photo depends on the platform dialog.

## Camera preview

Enable the opt-in `camera` feature (`features = ["camera"]`) to render a live camera feed with `camera_preview` / `CameraPreview`. Frames stream from `waterkit-camera` straight into the host GPU through `ExternalFrameView` with no CPU round-trip.

```rust
use waterui::media::{CameraFacing, CameraOrientation, CameraSession, CameraSessionState, camera_preview};
use waterui::prelude::*;

fn selfie_camera() -> impl View {
    let camera = CameraSession::front();
    let toggle_camera = camera.clone();
    let status = camera.state().map(|state| match state {
        CameraSessionState::Idle => Str::from_static("Idle"),
        CameraSessionState::Starting => Str::from_static("Starting camera..."),
        CameraSessionState::Running { width, height } => Str::from(format!("{width}x{height}")),
        CameraSessionState::Error(message) => message,
        _ => Str::from_static("Unknown"),
    });

    vstack((
        camera_preview(&camera)
            .content_mode(ContentMode::Fill)
            .mirrored(true)
            .orientation(CameraOrientation::Automatic)
            .height(320.0),
        hstack((
            text(status).caption(),
            button("Flip").action(move || {
                let next = match toggle_camera.facing().map(|b| b.snapshot()) {
                    Some(CameraFacing::Front) => CameraFacing::Back,
                    _ => CameraFacing::Front,
                };
                toggle_camera.set_facing(next);
            }),
        ))
        .spacing(12.0),
    ))
}
```

`CameraSession` has constructors for the platform default (`CameraSession::new()`), front camera (`CameraSession::front()`), rear camera (`CameraSession::back()`), a specific device identifier (`CameraSession::device(id)`), or an already-opened `Arc<waterkit_camera::Camera>` (`CameraSession::from_camera`).

- `.content_mode(...)` takes a `ContentMode` or signal of one (`Fit` letterboxes, `Fill` crops and is the default).
- `.mirrored(...)` takes `impl IntoSignal<bool>` to flip horizontally (standard for front-facing selfie previews).
- `.orientation(...)` takes `impl IntoSignal<CameraOrientation>` (`Automatic`, `Portrait`, `LandscapeRight`, `PortraitUpsideDown`, `LandscapeLeft`).
- `camera.state()` exposes `Computed<CameraSessionState>` and `camera.resolution()` exposes `Computed<Option<(u32, u32)>>`.
- `camera.on_frame(|frame| ...)` registers a zero-copy GPU observer called on each captured frame before presentation. Live analyzers such as barcode scanners inspect frames there instead of opening a second capture pipeline.

Camera access requires declaring `[permissions.camera]` in `Water.toml` and requesting `Permission::Camera` at runtime through `waterkit-permission` (see [Project structure](../01-getting-started/04-project-structure.md)).

## Audio

The `waterui` facade has no dedicated audio-only player view yet. For bundled files, `AudioAsset` (behind the default `assets` feature on non-wasm targets) resolves a packaged clip through `audio.url(&resources)` or `audio.path(&resources)`; see [Assets and fonts](05-assets.md).

For standalone playback, recording, or system media controls, depend on `waterkit-audio` (`0.4`) directly. It provides `AudioPlayer`, spatial audio via `SpatialScene`, streaming PCM output via `StreamingAudioPlayer`, microphone recording via `AudioRecorder`, and lock-screen / Now Playing integration via `MediaSession`. Recording requires the `microphone` permission in `Water.toml` and runtime approval via `waterkit-permission`.

For real-time audio visualization, the `waterui-visualizer` satellite crate draws `Waveform`, `SpectrumBars`, and `RadialSpectrum` on WaterUI's retained `Canvas` from either a live `AudioCapture` microphone source or a reactive `Computed<Samples>` signal.

If you already mount a `Video` or `VideoPlayer`, a `MediaItem` can also carry an audio URL with `MediaMetadata`, though whether a given video backend plays audio-only items without a video track depends on the backend; test on your target platforms or reach for `waterkit-audio` directly.

## Platform notes

Native backends bridge platform media frameworks; self-drawn backends draw frames themselves.

| Target | Video realization | Notes |
|---|---|---|
| Apple (macOS, iOS) | AVPlayer and AVKit | Does not need `video-gpu`. Picture in picture and external playback arrive as `VideoEvent` variants. |
| Web (`wasm32`) | Browser `<video>` | `video-gpu` links nothing. Progressive sources work everywhere and HLS works where the browser supports it; DASH reports an error. DRM-protected sources play through W3C Encrypted Media Extensions (EME): the player selects a browser key system (Widevine, FairPlay, PlayReady, or ClearKey) from the media's initialization data and exchanges license and provisioning messages over Fetch as the item's `MediaItem::drm(DrmConfiguration)` configures, including persistent offline licenses restored from an `OfflineDrmKeySet`; it fails fast when EME is unavailable or the required key system is unsupported. Browser controls buffering (policy buffering parameters have no effect), frame stepping and embedded track selection are unavailable, GPU filters do not apply to `<video>`, and side-loaded subtitles attach as `<track>` children. |
| Hydrolysis (Android, Windows, Linux) | `waterui-video-gpu` | Enable the `video-gpu` feature on `waterui` so the `water` CLI turns on Hydrolysis's GPU video realization. Decodes video directly for GPU presentation and audio to PCM, honoring hardware audio offload or A/V tunneling when the policy requires it. |

To customize Hydrolysis's audio route, silence skipping, or DRM license transport, depend on `waterui-video-gpu` directly and insert `VideoGpuOptions` into the app `Environment`. You can also enumerate outputs with `waterui_video_gpu::audio_output_devices()`.

The active output path arrives as `VideoEvent::PlaybackOutputPathChanged`. Required power policies fail preparation if the platform cannot satisfy them rather than falling back silently. To detect HDR video streams, check `VideoTrackInfo::is_hdr()` on `controller.track_catalog()`.

For still images, Apple platforms and Android route HEIF, HEIC, AVIF, and color-profiled PNG/JPEG files through the platform decoder; everything else uses the software decoder, and platform decode failures fall back to software. `Image::from_encoded_with_path` reports the `DecodePath` taken. Because `LivePhoto` is composed in Rust over `Photo` and `Video`, it works anywhere both work, though whether `MediaPicker` returns a Live Photo depends on the system picker.

Platform support tiers are listed in [Platforms](../01-getting-started/05-platforms.md).

Next: [Maps and location](02-maps.md), where you embed interactive maps, manage two-way camera and pin selection bindings, and configure the GPU vector map renderer.
