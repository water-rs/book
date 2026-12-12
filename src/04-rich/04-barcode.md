# Barcodes and QR codes

> **In this chapter, you will:**
> - Render QR codes and Code 128 barcodes from static strings or live signals with `Barcode::new`
> - Tint modules with solid colors, gradients, and reactive colors
> - Fill a code with an `Ink` through `fill_scene`
> - Validate untrusted input with `BarcodeSource::new` and observe encoding errors with `Barcode::error`

A barcode has to stay readable when photographed off-angle in poor light. `waterui-barcode` encodes the module matrix once on the CPU, turns the dark modules into vector geometry on a [`Canvas`](../05-graphics/01-canvas.md), and lets the active renderer rasterize and anti-alias it at the display's native resolution so symbols remain crisp at any size.

Barcode lives in its own split crate, [`water-rs/barcode`](https://github.com/water-rs/barcode), re-exported through the facade at `waterui::barcode` behind the `barcode` feature (`waterui = { version = "0.6", features = ["barcode"] }`).

![QR code rendered by WaterUI for https://book.waterui.dev](../assets/visuals/04-rich/barcode-qr-book-waterui-dev.png)

*A QR code rendered by the WaterUI barcode component. [Example source](https://github.com/water-rs/book/tree/main/examples/book-visuals).*

## Quick start

```rust
use waterui::barcode::{Barcode, BarcodeSymbology};
use waterui::prelude::*;

fn share_link() -> impl View {
    Barcode::new(BarcodeSymbology::Qr, "https://book.waterui.dev").size(280.0, 280.0)
}

fn product_label() -> impl View {
    Barcode::new(BarcodeSymbology::Code128, "WATERUI-BOOK").size(250.0, 92.0)
}
```

`Barcode::new(symbology, content)` (and the free function `waterui::barcode::barcode(symbology, content)`) returns a `Barcode` view. `content` is any `impl IntoSignal<Str>`: a `&'static str` literal, a `String`, a `Str`, or a signal producing any of them. A non-`'static` borrowed `&str` does not convert; pass an owned `String` or `Str` instead.

### Give the code a size

A barcode reports a natural intrinsic size computed from the encoded symbol: 256 points per side by default, enlarged whenever needed so every module (including the quiet zone) is at least one point wide. A Code 128 symbol is 256 points tall and at least as wide as its bars plus quiet zones.

When a container proposes neither axis, the barcode takes its natural size. When it proposes one axis, the other preserves the natural aspect ratio; when it proposes both, the barcode fills that box. A barcode never expands into leftover stack space, so pin an exact box with `.size(width, height)` from [the modifiers chapter](../02-core/04-modifiers.md).

QR codes keep square modules and center inside the largest square that fits a non-square box. Code 128 bars stretch to fill whatever box you give them.

## Supported symbologies

| Symbology | Variant | Shape | Typical use |
|---|---|---|---|
| QR Code | `BarcodeSymbology::Qr` | 2D matrix | URLs, pairing tokens, arbitrary text |
| Code 128 | `BarcodeSymbology::Code128` | 1D bars | Alphanumeric product and asset labels |

`BarcodeSymbology` is `#[non_exhaustive]`, so a `match` against it needs a wildcard arm.

Code 128 payloads default to character set B unless the string starts with a character-set marker: `À` (set A), `Ɓ` (set B), or `Ć` (set C). The same markers switch sets mid-payload.

### Content can be a signal

Because `content` is a signal, a rotating token or live pairing URL re-encodes the matrix in place. The view is not rebuilt and the canvas closure does not run again: the updated module path flows into the retained drawing as a live operand. If a longer payload increases the minimum module width, the canvas's intrinsic-size signal updates and triggers re-layout.

```rust
use waterui::barcode::{Barcode, BarcodeSymbology};
use waterui::prelude::*;

fn live_pairing_code() -> impl View {
    let session = Binding::container(1_u32);
    let url = session.map(|session| Str::from(format!("https://book.waterui.dev/pair/{session}")));

    vstack((
        Barcode::new(BarcodeSymbology::Qr, url).size(260.0, 260.0),
        button("New code").action(move || session.with_mut(|session| *session += 1)),
    ))
    .spacing(12.0)
}
```

When your own code constructs every payload, you know it fits. User-supplied text needs validation first.

### Encoding failures

When a reactive payload cannot be encoded (for example, exceeding QR capacity or containing characters outside Code 128's character set), a debug build panics with a contract violation. A release build logs the error, keeps drawing the last valid matrix, and publishes `Some(error)` through `barcode.error()` (`Computed<Option<BarcodeError>>`). It resets to `None` once a valid payload arrives.

Validate untrusted user input up front with `BarcodeSource::new`, which returns `Result<BarcodeSource, BarcodeError>`:

```rust
use waterui::barcode::{Barcode, BarcodeSource, BarcodeSymbology};
use waterui::log::warn;
use waterui::prelude::*;

fn checked_qr(input: Str) -> AnyView {
    match BarcodeSource::new(BarcodeSymbology::Qr, input.clone()) {
        Ok(_) => AnyView::new(Barcode::new(BarcodeSymbology::Qr, input).size(220.0, 220.0)),
        Err(error) => {
            warn!(%error, "content does not fit a QR code");
            AnyView::new(text("This text is too long for a QR code"))
        }
    }
}
```

`BarcodeSource::new` takes `(BarcodeSymbology, impl Into<Str>)`. `BarcodeError` has two variants (`Qr` and `Code128`) and implements `Clone`, `PartialEq`, `Eq`, `Display`, and `std::error::Error`. The `Code128` variant also covers payloads that are too short to encode.

## Coloring modules

![WaterUI barcode preview with a gradient QR code and green Code 128 barcode](../assets/visuals/04-rich/barcode-custom-colors.png)

*A Hydrolysis preview of custom colors and a gradient fill. [Example source](https://github.com/water-rs/book/tree/main/examples/book-visuals).*

Dark modules default to black; light modules and the quiet zone default to white. `.dark_color(...)` and `.light_color(...)` override them:

```rust
use waterui::barcode::{Barcode, BarcodeSymbology};
use waterui::prelude::*;

fn branded_qr() -> impl View {
    Barcode::new(BarcodeSymbology::Qr, "https://book.waterui.dev")
        .dark_color(Color::srgb(12, 26, 45))
        .light_color(Color::srgb(246, 250, 255))
        .size(280.0, 280.0)
}
```

Keep contrast high so camera scanners threshold cleanly. Colors are the unresolved `Color` type, so semantic theme tokens resolve against the live `Environment` just like any other view.

### Gradient fill

`.linear_gradient(...)` replaces the solid dark fill with a two-stop gradient:

```rust
use waterui::barcode::{Barcode, BarcodeSymbology};
use waterui::prelude::*;

fn gradient_qr() -> impl View {
    Barcode::new(BarcodeSymbology::Qr, "https://book.waterui.dev")
        .linear_gradient(
            Color::srgb(0, 108, 255),
            Color::srgb(255, 62, 122),
            UnitPoint::TOP_LEADING,
            UnitPoint::BOTTOM_TRAILING,
        )
        .size(280.0, 280.0)
}
```

Endpoints are `UnitPoint`s normalized to the symbol's area including its quiet zone, not the entire view box. For a QR code inside a wider container, `TOP_LEADING` sits at the centered square's top-left corner; for Code 128, the symbol fills the box. Anything implementing `Into<UnitPoint>` is accepted (`[0.0, 0.0]` equals `UnitPoint::TOP_LEADING`).

### Reactive colors

Every color argument is `impl IntoSignal<Color>`, so passing a `Binding` or `Computed` updates the retained canvas in place without rebuilding the view or re-encoding the matrix:

```rust
use waterui::barcode::{Barcode, BarcodeSymbology};
use waterui::prelude::*;

fn invertible_qr() -> impl View {
    let inverted = binding(false);
    let ink = Color::srgb(12, 26, 45);
    let paper = Color::srgb(255, 255, 255);

    vstack((
        Barcode::new(BarcodeSymbology::Qr, "https://book.waterui.dev")
            .dark_color(inverted.map({
                let (ink, paper) = (ink.clone(), paper.clone());
                move |inverted| if inverted { paper.clone() } else { ink.clone() }
            }))
            .light_color(inverted.map(move |inverted| {
                if inverted { ink.clone() } else { paper.clone() }
            }))
            .size(280.0, 280.0),
        toggle("Invert", &inverted),
    ))
    .spacing(16.0)
}
```

`SignalExt::map` borrows the binding, so `inverted` still drives the `toggle`. See [Reactive state](../02-core/02-reactive.md).

## Filling a code with an ink

`.fill_scene(ink)` draws any `Ink` across the barcode box clipped to the dark modules, over the light background. A custom gradient, pattern, image, or animated canvas drawing can fill the modules without either side knowing about the other.

`waterui::barcode::Ink` is implemented for `FnOnce(&mut Cx) + 'static` closures (using the `Cx` API from [Canvas](../05-graphics/01-canvas.md)) and for pre-recorded `Drawing` values (scaled to cover the barcode box):

```rust
use waterui::barcode::{Barcode, BarcodeSymbology};
use waterui::canvas::{Cx, LinearGradient, Paint};
use waterui::color::Srgb;
use waterui::layout::{Point, Rect, Size};
use waterui::prelude::*;

fn diagonal_ink(cx: &mut Cx) {
    let size = cx.size();
    let paint = size.map(|size: Size| -> Paint {
        LinearGradient::new(Point::new(0.0, 0.0), Point::new(size.width, size.height))
            .stop(0.0, Srgb::new(0.0, 0.42, 1.0))
            .stop(1.0, Srgb::new(1.0, 0.24, 0.48))
            .into()
    });
    cx.fill(size.map(Rect::from_size), paint);
}

fn artistic_qr() -> impl View {
    Barcode::new(BarcodeSymbology::Qr, "https://book.waterui.dev")
        .fill_scene(diagonal_ink)
        .light_color(Color::srgb(255, 255, 255))
        .size(280.0, 280.0)
}
```

Write helpers over arbitrary inks by taking `impl Ink`:

```rust
use waterui::barcode::{Barcode, BarcodeSymbology, Ink};
use waterui::prelude::*;

fn inked_qr(ink: impl Ink) -> impl View {
    Barcode::new(BarcodeSymbology::Qr, "https://book.waterui.dev")
        .fill_scene(ink)
        .size(280.0, 280.0)
}
```

`fill_scene` returns `BarcodeSceneFill<I>`, which exposes `.light_color(color)` and `.error()`, plus standard `ViewExt` modifiers. The barcode keeps its own intrinsic size regardless of what the ink draws.

## How it works

`waterui-barcode` encodes once per payload, turns the matrix into vector geometry, and records commands onto a `Canvas`.

First, `fast_qr` (for QR) or `barcoders` (for Code 128) encodes the payload into a bit-packed `BarcodeMatrix` where `1` means dark; a Code 128 matrix has a single row because bar height is purely a layout concern. Next, horizontally adjacent dark modules merge into one rectangle per run so the vertex count tracks runs rather than individual modules, and all runs combine into a single filled path. `Barcode` then records a `Canvas` that paints the light background followed by the dark path (or clips the `Ink` to the dark path for `fill_scene`), with the path, colors, and gradient endpoints bound as live operands. Finally, whichever renderer draws the surrounding UI rasterizes the canvas, so `waterui-barcode` needs no graphics engine of its own.

### Quiet zones

| Symbology | Quiet zone |
|---|---|
| QR Code | 4 modules on all four sides |
| Code 128 | 10 modules left and right, none above or below |

Quiet zones are painted automatically in the light color; you do not need extra padding around the view.

### Accessibility

A barcode publishes `AccessibilityRole::Image` and a reactive label (`QR code: <content>` or `Code 128 barcode: <content>`) unless the surrounding environment already supplies an `AccessibilityRole` or `AccessibilityLabel` (see [Accessibility](../06-advanced/05-accessibility.md)).

## API reference

### `Barcode`

| Method | Description |
|---|---|
| `Barcode::new(symbology, content)` | Barcode view from `BarcodeSymbology` and `impl IntoSignal<Str>` |
| `.dark_color(color)` | Reactive solid dark-module fill |
| `.light_color(color)` | Reactive light-module and quiet-zone color |
| `.linear_gradient(start, end, from, to)` | Reactive two-stop gradient over dark modules |
| `.fill_scene(ink)` | Fill dark modules with an `Ink`; returns `BarcodeSceneFill<I>` |
| `.error()` | `Computed<Option<BarcodeError>>` carrying the latest encoding error |

`waterui::barcode::barcode(symbology, content)` mirrors `Barcode::new`.

### `Ink` and `BarcodeSceneFill<I>`

`Ink` has a single method, `draw(self, cx: &mut Cx)`, and is implemented for `FnOnce(&mut Cx) + 'static` closures and `Drawing`. `BarcodeSceneFill<I>` implements `View` and exposes `.light_color(color)` and `.error()`.

### `BarcodeFill`

`BarcodeFill::solid(color)` and `BarcodeFill::linear_gradient(start, end, from, to)` construct the `Solid` and `LinearGradient` variants directly; `BarcodeFill::default()` is solid black.

### `BarcodeSource`, `BarcodeMatrix`, `BarcodeSymbology`, `BarcodeError`

| Item | Description |
|---|---|
| `BarcodeSource::new(symbology, content)` | Encode eagerly; returns `Result<BarcodeSource, BarcodeError>` |
| `.symbology()` | The `BarcodeSymbology` of this source |
| `.quiet_zone()` | Quiet-zone width in modules |
| `.set_size(extent)` / `.size()` | Intrinsic extent when unconstrained (default 256) |
| `.output_size()` | `(width, height)` after applying the one-point-per-module floor |
| `BarcodeMatrix` | `width`, `height`, `packed_data`, and `is_dark(x, y)` |

Rendering a barcode directly to an offscreen pixel buffer (`BarcodeSource::generate`) lives behind the non-default `gpu` feature on `waterui-barcode` and is not enabled by the `waterui` facade.

## Complete example

```rust
use waterui::barcode::{Barcode, BarcodeSymbology};
use waterui::prelude::*;

fn share_page() -> impl View {
    let url = "https://book.waterui.dev";

    vstack((
        text("Scan to join"),
        Barcode::new(BarcodeSymbology::Qr, url)
            .dark_color(Color::srgb(38, 38, 38))
            .light_color(Color::srgb(255, 255, 255))
            .size(280.0, 280.0),
        text(url),
        spacer(),
    ))
    .spacing(12.0)
}
```

## Scanning is not included

`waterui-barcode` generates symbols; it does not decode them. To build a live scanner, attach your preferred decoder crate to `CameraSession::on_frame` from [Media](01-media.md).

## What's next

[Charts](06-charts.md) covers WaterUI's drawn data-visualization views. After this part, Part V begins with [Canvas](../05-graphics/01-canvas.md), the retained vector drawing view that powers both barcodes and charts.
