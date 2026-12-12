# Charts

> **In this chapter, you will:**
> - Choose from the thirteen chart views `waterui::chart` provides across cartesian, polar, grid, financial, and geographic families
> - Style charts with theme-aware semantic colors, hex colors, or reactive color signals
> - Attach reactive axes, legends, tooltips, and custom overlays around any chart
> - Read focus and selection state with `chart_focus` and `chart_selection`, and add x/y-domain scrolling
> - Discover sibling rich-content crates (`waterui-math`, `waterui-mermaid`, `waterui-model3d`, `waterui-visualizer`)

Charts are drawn views, like [barcodes](04-barcode.md): WaterUI does not bridge a platform charting library. Every chart records once onto a retained [`Canvas`](../05-graphics/01-canvas.md) over live operands, so changing the data signal, viewport, theme, or bounds updates the drawing in place on every backend.

> **Feature flag:** Charts live in `water-rs/chart`, re-exported through the facade as `waterui::chart` behind the `chart` feature (`waterui = { version = "0.6", features = ["chart"] }`). Depending on `waterui-chart` directly exposes the same API.

## Quick start

```rust
use waterui::chart::{AxisConfig, ChartExt, DataBounds, DataPoint, LineChart};
use waterui::prelude::*;
use waterui::theme::color::Accent;

fn revenue() -> impl View {
    let points = vec![
        DataPoint::new(0.0, 10.0),
        DataPoint::new(1.0, 45.0),
        DataPoint::new(2.0, 30.0),
        DataPoint::new(3.0, 70.0),
        DataPoint::new(4.0, 55.0),
    ];
    let bounds = DataBounds::from_points(&points);
    let data: Binding<Vec<DataPoint>> = binding(points);

    LineChart::new(data)
        .color(Accent)
        .line_width(3.0)
        .axes(bounds)
        .y_axis(AxisConfig::new().tick_count(5).show_grid().label("Revenue"))
        .x_axis(AxisConfig::new().label("Quarter"))
        .size(350.0, 280.0)
}
```

Every chart shares a few conventions:

- Constructors take a `Signal` of their data, not `impl IntoSignal`. `Vec<T>` of the point types (`DataPoint`, `BubblePoint`, `Candle`) already implements `Signal` as a constant (`BarChart::new(vec![...])` compiles), while composite structs (`AreaData`, `RadarData`, `GaugeData`, `HeatmapData`, `ContourData`, `DepthData`, `ChoroplethData`) do not; wrap them in `binding(data)`.
- Color setters on charts, series, regions, tooltips, and legends take `impl IntoSignal<Color>` and default to semantic theme tokens (`Accent`, `Tertiary`, `Error`, `SurfaceVariant`, `Foreground`, `MutedForeground`, `Border`) so charts re-theme live between light and dark modes. Pass theme tokens, `Srgb` / `Color` values, or reactive `Binding<Color>` / `Computed<Color>` signals.
- `.axes(bounds)` wraps the chart in `ChartAxes`. Chain all chart-specific modifiers (`color`, `line_width`, `chart_selection`, `focused_tooltip`) before `.axes(...)`, because `ChartAxes` is a wrapper view without the inner chart's methods.

Each chart also has a lowercase free-function constructor (`line_chart(data)`, `bar_chart(data)`, and so on) equivalent to `Type::new(data)`.

## The chart kinds

| View | Constructor | Signal output | Family |
|---|---|---|---|
| `LineChart` | `line_chart` | `Vec<DataPoint>` | cartesian |
| `BarChart` | `bar_chart` | `Vec<DataPoint>` | cartesian |
| `ScatterChart` | `scatter_chart` | `Vec<DataPoint>` | cartesian |
| `BubbleChart` | `bubble_chart` | `Vec<BubblePoint>` | cartesian |
| `AreaChart` | `area_chart` | `AreaData` | cartesian |
| `PieChart` | `pie_chart` | `Vec<DataPoint>` | polar |
| `RadarChart` | `radar_chart` | `RadarData` | polar |
| `GaugeChart` | `gauge_chart` | `GaugeData` | polar |
| `HeatmapChart` | `heatmap_chart` | `HeatmapData` | grid |
| `ContourChart` | `contour_chart` | `ContourData` | grid |
| `CandlestickChart` | `candlestick_chart` | `Vec<Candle>` | financial |
| `DepthChart` | `depth_chart` | `DepthData` | financial |
| `ChoroplethChart` | `choropleth_chart` | `ChoroplethData` | geographic |

Every data struct is plain data with public fields. Update a chart by calling `.set(...)` or `.with_mut(...)` on its `Binding`.

Charts have no intrinsic size; give each one explicit dimensions with `.size(width, height)` or place it inside a layout container that proposes concrete bounds (see [Layout](../03-ui/02-layout.md)).

### Cartesian charts: line, bar, scatter, bubble, area

Cartesian charts plot against x and y axes and support `.axes(...)`, x/y-domain selection, and viewport scrolling.

```rust
use waterui::chart::{
    AxisConfig, BarChart, BubbleChart, BubblePoint, ChartExt, DataBounds, DataPoint, ScatterChart,
};
use waterui::color::Srgb;
use waterui::prelude::*;

fn sales_bars() -> impl View {
    let points = vec![
        DataPoint::new(0.0, 65.0),
        DataPoint::new(1.0, 85.0),
        DataPoint::new(2.0, 45.0),
        DataPoint::new(3.0, 95.0),
    ];
    let bounds = DataBounds::from_points(&points);
    let data: Binding<Vec<DataPoint>> = binding(points);

    BarChart::new(data)
        .color(Srgb::from_hex("#3B82F6"))
        .axes(bounds)
        .y_axis(AxisConfig::new().show_grid())
        .size(350.0, 280.0)
}

fn measurements() -> impl View {
    let points = vec![
        DataPoint::new(1.0, 2.5),
        DataPoint::new(2.5, 3.0),
        DataPoint::new(4.0, 4.5),
        DataPoint::new(6.0, 7.0),
    ];
    let bounds = DataBounds::from_points(&points);
    let data: Binding<Vec<DataPoint>> = binding(points);

    ScatterChart::new(data)
        .color(Srgb::from_hex("#EF4444"))
        .radius(6.0)
        .axes(bounds)
        .size(350.0, 280.0)
}

fn markets() -> impl View {
    let bubbles: Binding<Vec<BubblePoint>> = binding(vec![
        BubblePoint::new(14.0, 1.4, 100.0).color(Srgb::from_hex("#EF4444")),
        BubblePoint::new(21.0, 0.33, 80.0).color(Srgb::from_hex("#3B82F6")),
        BubblePoint::new(3.0, 1.38, 50.0),
    ]);

    BubbleChart::new(bubbles)
        .min_radius(10.0)
        .max_radius(50.0)
        .fill_opacity(0.7)
        .size(400.0, 350.0)
}
```

Additional styling builders on top of `.color(...)`:

- `LineChart`: `.line_width(w)` and `.fill(opacity)` to shade beneath the line.
- `ScatterChart`: `.radius(r)`.
- `BubbleChart`: `BubblePoint::new(x, y, size)` uses the chart's default color unless overridden with `.color(color)`. `.min_radius(...)`, `.max_radius(...)`, and `.fill_opacity(...)` control bubble sizing and translucency (named `fill_opacity` rather than `opacity` so it never shadows `ViewExt::opacity`).
- `BarChart`: `.color(...)`.

`AreaChart` reads an `AreaData` with one shared list of x coordinates and one `AreaSeries` per band (stacked by default):

```rust
use waterui::chart::{AreaChart, AreaData, AreaSeries};
use waterui::color::Srgb;
use waterui::prelude::*;

fn revenue_streams() -> impl View {
    let data = AreaData::new(vec![1.0, 2.0, 3.0, 4.0])
        .series(
            AreaSeries::new("Products", vec![30.0, 45.0, 35.0, 50.0])
                .color(Color::from(Srgb::from_hex("#3B82F6")).with_opacity(0.7)),
        )
        .series(
            AreaSeries::new("Services", vec![20.0, 25.0, 30.0, 35.0])
                .color(Color::from(Srgb::from_hex("#22C55E")).with_opacity(0.7)),
        );
    let areas: Binding<AreaData> = binding(data);

    AreaChart::new(areas).size(400.0, 350.0)
}
```

Give each `AreaSeries` one value per x coordinate. Call `.stacked(false)` on `AreaData` to overlay series instead of stacking them. `AreaData::bounds()` computes the matching `DataBounds` for `.axes(...)`, accounting for stacking automatically.

### Polar charts: pie, radar, gauge

Polar charts do not use cartesian axes, so size them directly.

```rust
use waterui::chart::{
    ArcAngles, DataPoint, GaugeChart, GaugeData, GaugeRadii, GaugeRegion, PieChart, RadarChart,
    RadarData, RadarSeries,
};
use waterui::color::Srgb;
use waterui::prelude::*;

fn share() -> impl View {
    let slices: Binding<Vec<DataPoint>> = binding(vec![
        DataPoint::new(0.0, 35.0),
        DataPoint::new(1.0, 25.0),
        DataPoint::new(2.0, 20.0),
        DataPoint::new(3.0, 15.0),
    ]);

    // `donut` sets the inner radius as a fraction of the outer radius (0.0..=0.95).
    PieChart::new(slices).donut(0.5).size(300.0, 300.0)
}

fn skills() -> impl View {
    let data = RadarData::new(5)
        .labels(vec!["Speed", "Power", "Range", "Defense", "Luck"])
        .series(
            RadarSeries::new("Warrior", vec![70.0, 95.0, 40.0, 90.0, 50.0])
                .color(Srgb::from_hex("#3B82F6")),
        )
        .series(
            RadarSeries::new("Mage", vec![50.0, 30.0, 80.0, 40.0, 60.0])
                .color(Srgb::from_hex("#9333EA")),
        )
        .max_value(100.0);
    let radar: Binding<RadarData> = binding(data);

    RadarChart::new(radar)
        .ring_count(5)
        .fill_opacity(0.3)
        .size(350.0, 350.0)
}

fn load() -> impl View {
    let data = GaugeData::new(72.0, 0.0, 100.0)
        .region(GaugeRegion::new(30.0, Srgb::from_hex("#22C55E")))
        .region(GaugeRegion::new(70.0, Srgb::from_hex("#EAB308")))
        .region(GaugeRegion::new(100.0, Srgb::from_hex("#EF4444")));
    let gauge: Binding<GaugeData> = binding(data);

    GaugeChart::new(gauge)
        .arc(ArcAngles::from_degrees(-120.0, 120.0))
        .radii(GaugeRadii::new(0.35, 0.45))
        .needle_color(Srgb::WHITE)
        .size(300.0, 300.0)
}
```

- `PieChart`: slice angles come from each point's `y` (negative values count as zero). `.colors(iter)` sets the palette from any iterator of `impl IntoSignal<Color>`. `.donut(...)` accepts `0.0..=0.95`, and `.full_pie()` restores a solid pie.
- `RadarChart`: `RadarData::new(axis_count)` requires at least three axes (panics otherwise). Each `RadarSeries` and optional `labels` vec must match `axis_count`. Adding a series raises `max_value` to its peak, so call `.max_value(...)` afterward to pin an explicit scale. Style the grid with `.ring_count(...)`, `.line_width(...)`, and `.fill_opacity(...)`.
- `GaugeChart`: each `GaugeRegion::new(threshold, color)` colors the arc up to `threshold`, and `GaugeData::region` keeps regions sorted regardless of insertion order. `GaugeData::new(value, min, max)` requires finite inputs with `max > min`. `GaugeRadii::new(inner, outer)` takes fractions of the shorter side satisfying `0.0 <= inner < outer <= 0.5`. The default arc spans `-135°` to `135°`. `.background_color(...)`, `.value_color(...)`, and `.needle_color(...)` override the default theme tokens.

### Grid charts: heatmap and contour

Both read a row-major `Vec<f32>` grid.

```rust
use waterui::chart::{ContourChart, ContourData, HeatmapChart, HeatmapData};
use waterui::prelude::*;

fn correlation() -> impl View {
    let size = 8_u32;
    let mut values = Vec::new();
    for row in 0..size {
        for col in 0..size {
            let distance = row.abs_diff(col) as f32 / size as f32;
            values.push(1.0 - distance);
        }
    }
    let heat: Binding<HeatmapData> = binding(HeatmapData::new(size, size, values));

    HeatmapChart::new(heat).size(300.0, 300.0)
}

fn terrain() -> impl View {
    let size = 40_u32;
    let mut values = Vec::new();
    for row in 0..size {
        for col in 0..size {
            let x = col as f32 / size as f32 * 4.0 - 2.0;
            let y = row as f32 / size as f32 * 4.0 - 2.0;
            values.push((-(x * x + y * y)).exp());
        }
    }
    // Eight evenly spaced contour levels between the grid's min and max.
    let contour: Binding<ContourData> = binding(ContourData::new(size, size, values, 8));

    ContourChart::new(contour).line_width(2.0).size(350.0, 350.0)
}
```

`ContourData::with_levels(rows, cols, values, levels)` uses explicit contour thresholds, and `HeatmapData::from_matrix(&[&[f32]])` constructs a grid from nested slices.

### Financial charts: candlestick and depth

```rust
use waterui::chart::{Candle, CandlestickChart, DepthChart, DepthData, DepthLevel};
use waterui::color::Srgb;
use waterui::prelude::*;

fn price_history() -> impl View {
    let candles: Binding<Vec<Candle>> = binding(vec![
        // Candle::new(timestamp, open, high, low, close, volume)
        Candle::new(0.0, 100.0, 110.0, 95.0, 105.0, 1000.0),
        Candle::new(1.0, 105.0, 115.0, 100.0, 98.0, 1200.0),
        Candle::new(2.0, 98.0, 108.0, 92.0, 106.0, 800.0),
    ]);

    CandlestickChart::new(candles)
        .bullish_color(Srgb::from_hex("#22C55E"))
        .bearish_color(Srgb::from_hex("#EF4444"))
        .size(350.0, 280.0)
}

fn order_book() -> impl View {
    let book = DepthData::new(
        vec![DepthLevel::new(100.0, 500.0), DepthLevel::new(99.0, 2000.0)],
        vec![DepthLevel::new(100.5, 400.0), DepthLevel::new(101.5, 1800.0)],
    );
    let depth: Binding<DepthData> = binding(book);

    DepthChart::new(depth)
        .colors(Srgb::from_hex("#22C55E"), Srgb::from_hex("#EF4444"))
        .size(350.0, 280.0)
}
```

`Candle::timestamp` is an `f64` so Unix timestamps keep full precision. Before narrowing to `f32`, the chart rebases timestamps relative to the first candle (`candle_epoch`). When wrapping a candlestick chart in `.axes(...)`, build bounds with `DataBounds::from_candles(&candles)` so tick labels share that same epoch, and format ticks as dates with `TickFormat::Custom`.

`DepthLevel::new(price, cumulative_volume)` takes cumulative volume at each price level (bids sorted highest price down, asks sorted lowest price up). `DepthData::bounds()` and `DepthData::mid_price()` compute bounds and midpoint directly.

### Geographic charts: choropleth

`ChoroplethChart` shades 2D polygons by numeric value in plain x/y coordinates; it does not load map tiles. For interactive geographic maps, see [Maps and location](02-maps.md).

```rust
use waterui::chart::{ChoroplethChart, ChoroplethData, ColorScale, GeoPolygon};
use waterui::color::Srgb;
use waterui::prelude::*;

fn regions() -> impl View {
    let data = ChoroplethData::new(vec![
        GeoPolygon::new(1, 12.0, vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]),
        GeoPolygon::new(2, 48.0, vec![[1.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 1.0]]),
    ])
    .color_scale(ColorScale::sequential(
        Srgb::from_hex("#DBEAFE"),
        Srgb::from_hex("#1E3A8A"),
    ));
    let map: Binding<ChoroplethData> = binding(data);

    ChoroplethChart::new(map)
        .stroke_width(1.5)
        .stroke_color(Srgb::WHITE)
        .size(300.0, 200.0)
}
```

`GeoPolygon::new` fan-triangulates from the first vertex (suitable for convex shapes). For concave polygons, tessellate beforehand and use `GeoPolygon::with_indices(id, value, vertices, indices)`. `ColorScale` also has `diverging(low, mid, high)`, `viridis()` (default), and `heat()`. `ChoroplethData::range(min, max)` pins the mapped value domain.

## The data model

| Type | Construction |
|---|---|
| `DataPoint` | `DataPoint::new(x, y)` (line, bar, scatter, pie) |
| `BubblePoint` | `BubblePoint::new(x, y, size).color(...)` |
| `Candle` | `Candle::new(timestamp, open, high, low, close, volume)` |
| `DepthLevel` / `DepthData` | `DepthLevel::new(price, cumulative_volume)`, `DepthData::new(bids, asks)` |
| `HeatmapData` | `new(rows, cols, values)`, `from_matrix(..)`, `get(row, col)` |
| `ContourData` | `new(rows, cols, values, num_levels)`, `with_levels(..)` |
| `AreaData` / `AreaSeries` | `AreaData::new(x_values).series(..).stacked(bool)` |
| `RadarData` / `RadarSeries` | `RadarData::new(axes).labels(..).series(..).max_value(..)` |
| `GaugeData` / `GaugeRegion` | `GaugeData::new(value, min, max).region(GaugeRegion::new(threshold, color))` |
| `ChoroplethData` / `GeoPolygon` | `ChoroplethData::new(polygons).color_scale(..).range(min, max)` |
| `DataBounds` | `new(min_x, max_x, min_y, max_y)`, `from_points`, `from_candles`, `with_padding(ratio)` |

### Fallible constructors for runtime data

Grid and dimension constructors validate their inputs and panic on malformed hardcoded data. When parsing external data from files or APIs, use the `try_*` constructors and handle `ChartDataError`:

```rust
use waterui::chart::data::ChartDataError;
use waterui::chart::{HeatmapChart, HeatmapData};
use waterui::prelude::*;

fn loaded_grid(rows: u32, cols: u32, values: Vec<f32>) -> Result<impl View, ChartDataError> {
    let data = HeatmapData::try_new(rows, cols, values)?;
    let heat: Binding<HeatmapData> = binding(data);
    Ok(HeatmapChart::new(heat).size(300.0, 300.0))
}
```

`HeatmapData::try_new`, `HeatmapData::try_from_matrix`, `ContourData::try_new`, `ContourData::try_with_levels`, and `RadarData::try_new` return `Result<_, ChartDataError>` (`ZeroDimension`, `RaggedMatrix`, `ValueCountMismatch`, `AxisCountTooSmall`, `DimensionTooLarge`), imported from `waterui::chart::data`.

Style parameters follow the same convention with validated newtypes so you can reject bad raw `f32` values instead of panicking. `PositiveF32` validates stroke widths and radii (`line_width`, `radius`, `min_radius`, `max_radius`, `stroke_width`), `UnitInterval` validates `fill` and `fill_opacity`, and `DonutInnerRadius` validates `donut`. Pair those with `ArcAngles::try_degrees`, `ArcAngles::try_radians`, `GaugeRadii::try_new`, and `RadarChart::try_ring_count`, all of which return `waterui::chart::ChartParamError` on invalid input.

### Reactive data and live updates

Because every chart reads a signal and records onto a retained `Canvas`, mutating the `Binding` updates geometry operands directly without rebuilding the view hierarchy:

```rust
use waterui::chart::{AxisConfig, ChartExt, DataBounds, DataPoint, LineChart};
use waterui::prelude::*;

fn live_series() -> impl View {
    let data: Binding<Vec<DataPoint>> = binding(vec![DataPoint::new(0.0, 4.0)]);
    // Pass a signal for bounds so axis ticks track incoming samples.
    let bounds = data.map(|points| DataBounds::from_points(&points));
    let writer = data.clone();

    vstack((
        LineChart::new(data)
            .axes(bounds)
            .y_axis(AxisConfig::new().show_grid())
            .size(350.0, 240.0),
        button("Add sample").action(move || {
            writer.with_mut(|points| {
                let x = points.len() as f32;
                points.push(DataPoint::new(x, (x * 1.7).sin() * 20.0 + 30.0));
            });
        }),
    ))
}
```

Pass a reactive `bounds` signal whenever data can grow or shift; a constant `DataBounds` freezes the axes at the initial range.

## Axes

`ChartExt::axes(bounds)` wraps any view in `ChartAxes` and adds tick labels, optional grid lines, and titles. Both axes are enabled by default:

```rust
use std::sync::Arc;

use waterui::chart::{AxisConfig, BarChart, ChartExt, DataBounds, DataPoint, TickFormat};
use waterui::prelude::*;

fn percentages() -> impl View {
    let points = vec![
        DataPoint::new(0.0, 0.2),
        DataPoint::new(1.0, 0.65),
        DataPoint::new(2.0, 0.4),
    ];
    let bounds = DataBounds::from_points(&points);
    let data: Binding<Vec<DataPoint>> = binding(points);

    BarChart::new(data)
        .axes(bounds)
        .y_axis(
            AxisConfig::new()
                .tick_count(5)
                .format(TickFormat::Percent)
                .show_grid()
                .label("Completion"),
        )
        .x_axis(
            AxisConfig::new().format(TickFormat::Custom(Arc::new(|value: f32| {
                Str::from(format!("W{}", value as i32 + 1))
            }))),
        )
        .size(350.0, 280.0)
}
```

| `AxisConfig` method | Effect |
|---|---|
| `tick_count(n)` | Approximate tick count (adjusted to clean step sizes) |
| `format(TickFormat)` | `Auto` (default), `Fixed(decimals)`, `SI` (`1K`, `1M`), `Percent` (`value * 100`), or `Custom(Arc<dyn Fn(f32) -> Str + Send + Sync>)` |
| `show_grid()` | Draws grid lines aligned to ticks |
| `label(text)` | Axis title (`impl IntoText`, localized like any text view) |

`ChartAxes` also supports `.no_x_axis()`, `.no_y_axis()`, `.axis_insets(EdgeInsets)` (reserving space for tick labels without shadowing `ViewExt::padding`; defaults are leading 50, bottom 30, top 10, trailing 10), and `.plot_padding(fraction)` (default `0.1`, matching the inner plot inset of cartesian, grid, and financial charts).

## Legend

`Legend` pins itself 8 points inside any corner or edge of its box. Layer it over a chart inside a `zstack`:

```rust
use waterui::chart::{
    AreaChart, AreaData, AreaSeries, Legend, LegendItem, LegendOrientation, LegendPosition,
};
use waterui::color::Srgb;
use waterui::prelude::*;

fn sales_by_city() -> impl View {
    let data = AreaData::new(vec![1.0, 2.0, 3.0])
        .series(AreaSeries::new("Beijing", vec![30.0, 45.0, 35.0]).color(Srgb::from_hex("#3B82F6")))
        .series(AreaSeries::new("Tokyo", vec![20.0, 25.0, 30.0]).color(Srgb::from_hex("#22C55E")))
        .series(AreaSeries::new("Seoul", vec![15.0, 20.0, 18.0]).color(Srgb::from_hex("#9333EA")));
    let areas: Binding<AreaData> = binding(data);

    zstack((
        AreaChart::new(areas),
        Legend::new(vec![
            LegendItem::new("Beijing", Srgb::from_hex("#3B82F6")),
            LegendItem::new("Tokyo", Srgb::from_hex("#22C55E")),
            LegendItem::new("Seoul", Srgb::from_hex("#9333EA")),
        ])
        .position(LegendPosition::TopLeft)
        .orientation(LegendOrientation::Horizontal),
    ))
    .size(400.0, 300.0)
}
```

`LegendItem::new(label, color)` accepts any `IntoText` and `impl IntoSignal<Color>`. `LegendPosition` has `TopRight` (default), `TopLeft`, `BottomRight`, `BottomLeft`, `Top`, and `Bottom`; `LegendOrientation` is `Vertical` (default) or `Horizontal`; `.marker_size(...)` and `.spacing(...)` tune geometry.

## Tooltips and interaction

Every chart tracks two interaction states: focused (hover, drag, or tap) and selected (tap, click, or drag end). Both produce a `HitResult<T>`:

```rust,ignore
pub struct HitResult<T> {
    pub series: usize,       // series index for multi-series charts
    pub index: usize,        // datum index within the series
    pub value: T,            // chart-specific datum payload
    pub anchor: ChartAnchor, // local position for anchored readouts
}
```

`T` matches the chart kind: `DataPoint` (line, bar, scatter), `BubblePoint`, `Candle`, `AreaDatum`, `SliceDatum` (pie and gauge), `RadarDatum`, `GridDatum` (heatmap and contour), `DepthDatum` (with `DepthSide`), and `RegionDatum` (choropleth).

### Built-in tooltips

`.focused_tooltip(|hit| ...)` and `.selected_tooltip(|hit| ...)` anchor any returned view above the datum and clamp it inside the chart's frame:

```rust
use waterui::chart::{
    ChartExt, DataBounds, DataPoint, HitResult, LineChart, Tooltip, TooltipContent,
};
use waterui::prelude::*;

fn hover_readout() -> impl View {
    let points = vec![
        DataPoint::new(0.0, 12.0),
        DataPoint::new(1.0, 48.0),
        DataPoint::new(2.0, 31.0),
    ];
    let bounds = DataBounds::from_points(&points);
    let data: Binding<Vec<DataPoint>> = binding(points);

    LineChart::new(data)
        .focused_tooltip(|hit: HitResult<DataPoint>| {
            Tooltip::new(
                TooltipContent::new()
                    .title(format!("Sample {}", hit.index))
                    .value("x", format!("{:.1}", hit.value.x))
                    .value("y", format!("{:.1}", hit.value.y)),
            )
        })
        .axes(bounds)
        .size(350.0, 280.0)
}
```

`TooltipContent` supports `.title(...)`, `.value(label, text)`, and `.colored_value(label, text, color)`. Customize `Tooltip` with `.background_color(...)`, `.text_color(...)`, `.corner_radius(...)`, and `.content_padding(...)` (names chosen to avoid shadowing `ViewExt::background` and `ViewExt::padding`), or return any custom WaterUI view from the closure.

### Reading focus and selection state

Pass caller-owned bindings to `.chart_focus(&binding)` or `.chart_selection(&binding)` (prefixed with `chart_` so they do not shadow `ViewExt::selected`):

```rust
use waterui::chart::{DataPoint, HitResult, LineChart};
use waterui::prelude::*;

fn selection_label() -> impl View {
    let data: Binding<Vec<DataPoint>> = binding(vec![
        DataPoint::new(0.0, 12.0),
        DataPoint::new(1.0, 48.0),
        DataPoint::new(2.0, 31.0),
    ]);
    let selected: Binding<Option<HitResult<DataPoint>>> = binding(None);
    let readout: Computed<String> = selected
        .map(|hit| match hit {
            Some(hit) => format!("y = {:.1}", hit.value.y),
            None => String::from("Nothing selected"),
        })
        .computed();

    vstack((
        LineChart::new(data)
            .chart_selection(&selected)
            .size(350.0, 240.0),
        text!("{readout}"),
    ))
}
```

For custom crosshairs or callout layers, `.chart_overlay(|proxy| ...)` and `.chart_background(|proxy| ...)` hand you a `ChartProxy<T>` exposing `focused()`, `selected()`, `focused_anchor()`, `selected_anchor()`, `chart_frame()`, and `plot_area_frame()` as signals. `ChartViewport` converts between view and data coordinates with `data_to_screen` and `screen_to_data`.

### X selection and scrolling (cartesian and financial charts)

Line, bar, scatter, bubble, area, candlestick, and depth charts add domain-level selection and scrolling:

- `.chart_x_selection(&Binding<Option<f32>>)` and `.chart_x_selection_range(&Binding<Option<RangeInclusive<f32>>>)` (plus their `y` counterparts) track a single value or dragged range. You cannot combine point and range selection on the same axis.
- For horizontal or vertical scrolling, pair a visible domain length with a scroll-position binding and scrollable axes:

```rust
use waterui::chart::{
    AxisConfig, ChartExt, ChartScrollableAxes, DataBounds, DataPoint, LineChart,
};
use waterui::prelude::*;

const WINDOW: f32 = 40.0;

fn scrolling_series() -> impl View {
    let points: Vec<DataPoint> = (0..200)
        .map(|i| DataPoint::new(i as f32, (i as f32 / 8.0).sin() * 40.0 + 50.0))
        .collect();
    let full = DataBounds::from_points(&points);
    let data: Binding<Vec<DataPoint>> = binding(points);
    let position: Binding<f32> = Binding::f32(0.0);
    // Keep the x axis aligned with the visible window rather than the entire series.
    let bounds = position.map(move |start| {
        DataBounds::new(start, start + WINDOW, full.min_y, full.max_y)
    });

    LineChart::new(data)
        .chart_x_visible_domain(WINDOW)
        .chart_x_scroll_position(&position)
        .chart_scrollable_axes(ChartScrollableAxes::horizontal())
        .axes(bounds)
        .y_axis(AxisConfig::new().show_grid())
        .size(350.0, 240.0)
}
```

`position` stores the leading edge of the visible window; dragging clamps it to the data domain and writes it back. `.chart_x_visible_domain(...)` and `.chart_x_scroll_position(...)` must always be paired, and `.chart_scrollable_axes(...)` requires the corresponding axis's scroll position (missing partners panic when the chart mounts).

### Accessibility

Charts expose both a chart-level summary and per-datum child accessibility elements on the underlying canvas. Use `.a11y_label(...)` to name the overall chart (axis ticks and tooltip overlays do not duplicate it) and `.chart_accessibility_label(|hit| ...)` to customize the spoken description of individual data points (see [Accessibility](../06-advanced/05-accessibility.md)).

## Other rich-content crates in the ecosystem

Four satellite crates use the same retained-canvas and GPU architecture for specialized content:

| Crate | What it renders |
|---|---|
| `waterui-math` | Typesets LaTeX formulas using OpenType `MATH` tables (STIX Two Math) and emits MathML plus MathCAT spoken labels for screen readers (also available via `waterui`'s `math` and `markdown-math` features) |
| `waterui-mermaid` | Parses and lays out Mermaid flowcharts and sequence diagrams using WaterUI's `parley` text engine and live theme tokens, with a `MermaidFences` hook for fenced blocks inside Markdown |
| `waterui-model3d` | Renders interactive glTF 2.0 / GLB 3D assets (`Model`, `Model3D`, `OrbitCamera`, `Lighting`, `Playback`) through `GpuContent` on `wgpu` |
| `waterui-visualizer` | Draws real-time audio `Waveform`, `SpectrumBars`, and `RadialSpectrum` views from a microphone `AudioCapture` or reactive sample signal |

## Where to go next

- [Maps and location](02-maps.md) for real tile-backed geographic maps.
- [Barcodes and QR codes](04-barcode.md) for canvas-drawn QR and Code 128 views.
- [Animation](../06-advanced/01-animation.md) for animating signals that drive your chart data or overlays.
- Part V starts with [Canvas](../05-graphics/01-canvas.md), the retained vector drawing surface behind charts, barcodes, math, diagrams, and audio visualizers.
