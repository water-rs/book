# Navigation

> **In this chapter, you will:**
> - Push screens with `NavigationStack`, `NavigationView`, and `NavigationLink`
> - Model routes as data with `NavigationPath`, `.destination(...)`, `Navigator`, and `Dismiss`
> - Declare bar chrome (titles, toolbars, search) and destination lifecycle hooks
> - Configure page transitions, including matched zooms and custom transition pairs
> - Structure top-level sections with `Tabs`, `NavigationSplitView`, and `NavigationRouter`

WaterUI keeps navigation state in Rust and projects it into the platform's own container. The Apple backend drives UIKit and AppKit navigation, tab, and split controllers; Hydrolysis draws retained pages itself across Android, Linux, Windows, macOS, and web. Your route list is the source of truth. Every change reaches the backend as a single atomic transaction describing a retained prefix, a removal count, and the pages to insert, so the platform stack stays synchronized with your state.

Bars, tab strips, sidebars, and search fields are never views you assemble out of stacks. You declare what they mean, and each backend renders them with its native chrome. If a bar looks wrong on one platform, that is a backend defect, not something to imitate with an `hstack`.

![WaterUI navigation preview with a titled stack and navigation links](../assets/visuals/03-ui/navigation-stack-sample.png)

*A Hydrolysis preview of WaterUI navigation chrome and links. [Example source](https://github.com/water-rs/book/tree/main/examples/book-visuals).*

## The smallest stack

```rust
use waterui::prelude::*;

fn app() -> impl View {
    NavigationStack::new(NavigationView::new(
        "Library",
        NavigationLink::new("Open settings", || {
            NavigationView::new("Settings", text("Preferences"))
        }),
    ))
}
```

`NavigationStack::new` requires a `NavigationView`, not an arbitrary view, because the root is a destination with its own bar. `NavigationLink::new` pairs a label (anything implementing `IntoLabel`) with a builder closure that returns the destination. The closure runs only when the link activates, so unopened screens cost nothing.

`NavigationLink` expects a surrounding navigation context. Placing one outside a `NavigationStack` triggers a debug assertion.

## Navigation views and titles

Any view becomes a `NavigationView` through `.navigation_title(...)`, which is `NavigationView::new(title, content)` with the content first. The modifier is named `.navigation_title` rather than `.title` so it never collides with `Text::title()` from [the text chapter](01-text.md).

`NavigationView<C, T = ()>` keeps the concrete types of both its content `C` and its toolbar `T` instead of erasing them through `AnyView`. A helper that builds a screen returns `NavigationView<impl View>` (or `NavigationView<impl View, impl NavigationToolbarItems>` when it attaches a toolbar):

```rust
use waterui::prelude::*;

fn detail(name: &'static str) -> NavigationView<impl View> {
    vstack((text(name), text("Some detail content")))
        .navigation_title("Detail")
        .navigation_subtitle("Updated just now")
        .inline_title()
}
```

The title display mode controls how the bar renders the title:

| Method / mode                                     | Behavior                                                  |
|---------------------------------------------------|-----------------------------------------------------------|
| `NavigationTitleDisplayMode::Automatic` (default) | The platform decides: large on a root, inline when pushed |
| `.inline_title()`                                 | Small inline title                                        |
| `NavigationTitleDisplayMode::Medium`              | Between inline and large (Material's medium app bar)      |
| `.large_title()`                                  | Large title that collapses on scroll                      |

Pass a dynamic value with `.navigation_title_display_mode(mode)`. Leave it at `Automatic` unless your screen deliberately departs from platform convention.

## Routes as data

Builder-closure links work well for one-off drill-downs. Anything that needs deep links, "back to root", or state restoration should model destinations as values in a `NavigationPath<Route>`:

```rust
use waterui::prelude::*;

#[derive(Clone, PartialEq, Eq)]
enum Route {
    Article(u64),
    Settings,
}

fn app() -> impl View {
    let path = NavigationPath::<Route>::new();

    NavigationStack::with_path(
        path,
        NavigationView::new(
            "Library",
            vstack((
                NavigationLink::value("Read article 42", Route::Article(42)),
                NavigationLink::value("Open settings", Route::Settings),
            )),
        ),
    )
    .destination(|route| match route {
        Route::Article(id) => NavigationView::new("Article", text!("Article {id}")),
        Route::Settings => NavigationView::new("Settings", text("Preferences")),
    })
}
```

Because `NavigationView<C, T>` preserves concrete types, all branches of `.destination(...)` must return the same `NavigationView` type. In the snippet above, both branches return `NavigationView<Text>`. When branches return different content or toolbar types, unify them with `OneOf2` through `OneOf8` using `.map_content(...)` (and `.map_toolbar(...)` if their toolbars differ):

```rust
use waterui::prelude::*;

#[derive(Clone, PartialEq, Eq)]
enum Route {
    Article(u64),
    Settings,
}

fn article_page(id: u64) -> NavigationView<impl View> {
    vstack((text!("Article {id}"), text("Body"))).navigation_title("Article")
}

fn settings_page() -> NavigationView<impl View> {
    text("Preferences").navigation_title("Settings")
}

fn app() -> impl View {
    let path = NavigationPath::<Route>::new();

    NavigationStack::with_path(path, NavigationView::new("Library", text("Home"))).destination(
        |route| match route {
            Route::Article(id) => article_page(id).map_content(OneOf2::A),
            Route::Settings => settings_page().map_content(OneOf2::B),
        },
    )
}
```

A route type must be `Clone + PartialEq + 'static`. `PartialEq` lets the stack compute the longest retained prefix between old and new paths, so pushing a route builds one new screen instead of rebuilding the stack. When a stack needs routes of unrelated concrete types, `NavigationPath::heterogeneous()` lets you chain multiple `.destination::<R>(...)` registrations on the same stack.

`NavigationLink::value` looks up the stack's `Navigator` in the environment and pushes the value on activation. Rendering one outside a compatible path-backed stack is a contract violation (a debug panic, or a no-op button in release).

`NavigationPath` is a shared reactive value, so clone it directly instead of wrapping it in a `Binding`. It implements `Signal<Output = Vec<Route>>` and exposes `.len_signal()` and `.is_empty_signal()` to read stack depth without cloning the route vector. To start deeper than the root, build it from a `Vec`:

```rust
use waterui::prelude::*;

#[derive(Clone, PartialEq, Eq)]
enum Route {
    Article(u64),
    Settings,
}

fn depth_controls() -> impl View {
    let path = NavigationPath::from(vec![Route::Settings, Route::Article(7)]);
    let clear_path = path.clone();
    let depth = path.len_signal();

    vstack((
        text!("Depth: {depth}"),
        button("Back to root")
            .action(move || clear_path.clear())
            .visible(path.is_empty_signal().map(|empty| !empty)),
    ))
    .on_change(&path, |routes: Vec<Route>| {
        waterui::log::debug!("route count: {}", routes.len());
    })
}
```

Builder links (`NavigationLink::new`) and path-driven routes can share a stack. A screen pushed by a builder link lives in the stack's controller alone; it pops without touching your route path and is discarded if the path beneath it changes.

## Driving the path and dismissing

Mutate a `NavigationPath` directly, or extract `Navigator<Route>` inside any handler:

```rust
use waterui::prelude::*;

#[derive(Clone, PartialEq, Eq)]
enum Route {
    Article(u64),
    Settings,
}

fn controls() -> impl View {
    vstack((
        button("Settings").action(|navigator: Navigator<Route>| {
            navigator.push(Route::Settings);
        }),
        button("Back").action(|navigator: Navigator<Route>| {
            navigator.pop();
        }),
        button("Home").action(|navigator: Navigator<Route>| navigator.pop_to_root()),
        button("Jump").action(|navigator: Navigator<Route>| {
            navigator.replace([Route::Settings, Route::Article(7)]);
        }),
    ))
}
```

`pop` returns `Option<Route>`, the removed route or `None` at the root. `replace` diffs against the current path and emits a single transaction, so you get one transition instead of chained pops and pushes. The same operations live on `NavigationPath` itself (`push`, `pop`, `pop_n`, `truncate`, `clear`, `replace`, `len`, `is_empty`, `snapshot`, `iter`) for code outside view handlers.

When a pushed screen simply wants to close itself without knowing its route type, extract `Dismiss`:

```rust
use waterui::prelude::*;

fn done_button() -> impl View {
    button("Done").action(|dismiss: Dismiss| dismiss.dismiss())
}
```

`Dismiss` is the unified dismissal extractor across WaterUI. Every pushed page inside a `NavigationStack` publishes a `Dismiss` that pops that page, while the stack's root page inherits `Dismiss` from any enclosing `Sheet` or `AnchoredOverlay`. If you need to pop whatever sits on top of the stack (including a page pushed by `NavigationLink::new`), extract `NavigationController` and call `controller.pop()`.

## Native back gestures

The back swipe, the navigation bar back button, and the system back action originate in the platform, not in your Rust handlers. Each backend routes them through the navigation controller, which writes the pop back into your `NavigationPath`. After any native back gesture, your path still reflects what is on screen.

A destination can refuse a user or system pop reactively and observe every attempt, whether allowed or denied:

```rust
use waterui::prelude::*;

fn checkout(has_unsaved_changes: Computed<bool>) -> NavigationView<impl View> {
    let can_leave = has_unsaved_changes.map(|dirty| !dirty);

    NavigationView::new("Checkout", text("Review your order"))
        .navigation_pop_enabled(can_leave)
        .on_navigation_pop_attempted(|| waterui::log::debug!("user tried to leave checkout"))
}
```

## Destination lifecycle

Four navigation hooks attach to a `NavigationView`. Each accepts a full extractor handler, just like `.action`:

| Hook                              | Fires when                                                               |
|-----------------------------------|--------------------------------------------------------------------------|
| `.on_navigation_appear(h)`        | The transition making this destination active has completed              |
| `.on_navigation_disappear(h)`     | The transition away has completed, including when a page is pushed above |
| `.on_navigation_pop_attempted(h)` | A user or system pop is requested, even if denied                        |
| `.on_navigation_pop(h)`           | A completed pop has removed this destination                             |

Pause work like playback or polling in `on_navigation_disappear`, and run teardown that should not happen when a page is merely covered in `on_navigation_pop`:

```rust
use waterui::prelude::*;

fn editor() -> NavigationView<impl View> {
    NavigationView::new("Editor", text("Draft"))
        .on_navigation_appear(|| waterui::log::debug!("editor active"))
        .on_navigation_disappear(|| waterui::log::debug!("editor covered or left"))
        .on_navigation_pop(|| waterui::log::debug!("editor closed for good"))
}
```

These fire on navigation transition boundaries rather than generic view mount and unmount. Use them for page-level actions such as marking a message read once the user arrives.

## Toolbars, bar chrome, and search

Toolbar items declare a semantic placement rather than coordinates. You state the item's meaning; the backend places it where platform conventions expect it. Confirmation and cancellation items move to each platform's standard slots, and `BottomBar` and `Status` move to a bottom bar where supported.

```rust
use waterui::prelude::*;

fn compose(draft_empty: Computed<bool>, can_save: Computed<bool>) -> NavigationView<impl View, impl NavigationToolbarItems> {
    NavigationView::new("New message", text("Message body")).navigation_toolbar(
        NavigationToolbar::default()
            .item(NavigationToolbarItem::action(
                NavigationToolbarPlacement::Cancellation,
                "Cancel",
                |dismiss: Dismiss| dismiss.dismiss(),
            ))
            .item(
                NavigationToolbarItem::action(
                    NavigationToolbarPlacement::Confirmation,
                    "Save",
                    || waterui::log::debug!("saved"),
                )
                .disabled(draft_empty)
                .visible(can_save),
            ),
    )
}
```

The placements are `Principal`, `PrimaryAction`, `SecondaryAction`, `Confirmation`, `Cancellation`, `BottomBar`, `Status`, `TopBarLeading`, and `TopBarTrailing`. Pick by role: put a secondary detail action in `SecondaryAction` rather than hardcoding `TopBarTrailing`.

`NavigationToolbarItem::action(placement, label, handler)` takes an `IntoLabel` and keeps the title and icon separate so each backend can render native chrome (macOS toolbars typically show the icon alone while using the title for tooltips and assistive technology). Pass `label("Compose").icon(...)` to attach an icon; see [the icons chapter](12-icons.md).

Chain `.disabled(signal)` and `.visible(signal)` directly on any `NavigationToolbarItem` to toggle availability or visibility reactively without losing its semantic label or icon. Use `NavigationToolbarItem::new(placement, view)` to embed an arbitrary view (prefer `.borderless()` on custom buttons so platforms do not draw a double border), and `NavigationToolbar::new(vec![...])` to build a toolbar from a homogeneous `Vec` or array.

Bar search, visibility, and color also take reactive bindings and signals:

```rust
use waterui::prelude::*;
use waterui::theme::color::SurfaceVariant;

fn browser(immersive: Computed<bool>) -> NavigationView<impl View> {
    let query: Binding<Str> = binding("");
    let searching: Binding<bool> = binding(false);

    NavigationView::new("Browse", text("Results"))
        .searchable(&query)
        .search_prompt("Search the library")
        .search_active(&searching)
        .on_search_submit(|| waterui::log::debug!("search submitted"))
        .navigation_bar_visibility(immersive.map(|hidden| !hidden))
        .navigation_bar_color(SurfaceVariant)
}
```

`.searchable(&query)` places a search field in the navigation bar and writes typed text into your `Binding<Str>`, so filtering is an ordinary derived signal over `query`. Chain `.search_prompt(...)`, `.search_active(&binding)`, `.on_search_submit(handler)`, and `.search_suggestions(|| ...)` after `.searchable(&query)` (calling them without `.searchable` first is a contract violation).

`.navigation_bar_visibility` takes a `visible` signal, not `hidden`. Leave `.navigation_bar_color` unset unless you deliberately want to override the platform surface; by default each backend uses the `Surface` token and its native material treatment.

Window-level toolbars live on `Window::toolbar` rather than on a navigation destination; see [the windows chapter](08-windows.md).

## Transitions

Set a stack-wide default with `.page_transition(...)` on `NavigationStack` (named separately so it never shadows `ViewExt::transition`):

```rust
use waterui::prelude::*;

#[derive(Clone, PartialEq, Eq)]
enum Route {
    Settings,
}

fn faded<V: View>(path: NavigationPath<Route>, root: NavigationView<V>) -> impl View {
    NavigationStack::with_path(path, root)
        .destination(|_| NavigationView::new("Settings", text("Preferences")))
        .page_transition(navigation_transition::fade())
}
```

`navigation_transition` provides `automatic()` (the platform default), `fade()`, `none()`, `zoom(key)`, and `pair(incoming, outgoing)`. `.page_transition(...)` also accepts any core `Transition` (such as `PropertyTransition::opacity()`), a `TransitionSpec`, or a `NavigationTransitionPair`.

A destination can override its stack with `NavigationView::page_transition(...)`. If a destination leaves `.page_transition(...)` unset, a `.transition(...)` on its content root takes effect; otherwise it inherits the stack's transition.

Backends realize transitions according to platform capability. Hydrolysis plays all of them, including matched zooms and custom transition pairs. On iOS, the Apple backend uses UIKit's native push and pop for transitions other than `none()`, plus native zoom where supported; on macOS, it cross-fades for `fade()` and switches directly otherwise.

A matched zoom links a source view on the outgoing screen with a destination view on the incoming screen. Because each item has its own pair (photo 3 matches its detail page, not photo 4), put `.page_transition(navigation_transition::zoom(key))` on the destination and tag both ends with the same hashable key (`K: Hash + Eq + 'static`, such as your route value):

```rust
use waterui::prelude::*;

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
struct Photo(u32);

fn tile(photo: Photo) -> impl View {
    NavigationLink::value("Open photo", photo).navigation_transition_source(photo)
}

fn photo_page(photo: Photo) -> NavigationView<impl View> {
    NavigationView::new(
        "Photo",
        text("Full size").navigation_transition_destination(photo),
    )
    .page_transition(navigation_transition::zoom(photo))
}
```

Each `NavigationStack` and `NavigationSplitView` resolves matching `(TypeId, key)` pairs into internal identifiers automatically, so your code never manufactures raw `Id` values. If either half is absent when the transition runs (for instance, when opening a detail page from a deep link), the stack falls back to the platform default motion.

For custom directional motion on retained renderers, implement `NavigationTransition::transitions` to return a `NavigationTransitionPair` of core transitions for `Push` and `Pop`:

```rust
use waterui::prelude::*;

#[derive(Debug)]
struct Rise;

impl NavigationTransition for Rise {
    fn transitions(&self, direction: NavigationTransitionDirection) -> NavigationTransitionPair {
        match direction {
            NavigationTransitionDirection::Push => NavigationTransitionPair::new(
                PropertyTransition::move_in(Edge::Bottom),
                PropertyTransition::opacity(),
            ),
            NavigationTransitionDirection::Pop => NavigationTransitionPair::new(
                PropertyTransition::opacity(),
                PropertyTransition::move_in(Edge::Bottom),
            ),
        }
    }
}
```

`NavigationTransitionPair::new(incoming, outgoing)` runs the insertion half of `incoming` on the arriving page and the removal half of `outgoing` on the departing page.

## Tabs

`Tabs::new(&selection, tabs)` takes a caller-owned selection binding and a tab set: a tuple of tabs whose roots keep distinct concrete types, a `Vec<Tab>` or array sharing one root type, or a `ForEach` for a dynamic list of tabs.

Without `.tag(...)`, tabs are keyed by position (`Binding<usize>`) or by their `ForEach` item identity. Chaining `.tag(value)` keys any tuple, `Vec`, array, or `ForEach` by your own `T: Ord + Clone + 'static`, such as an enum:

```rust
use waterui::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Pane {
    Inbox,
    Settings,
    Search,
}

fn root(unread: Computed<u32>) -> impl View {
    let pane = binding(Pane::Inbox);

    Tabs::new(
        &pane,
        (
            Tab::new("Inbox", || {
                NavigationStack::new(NavigationView::new("Inbox", text("No messages")))
            })
            .tag(Pane::Inbox)
            .badge(unread),
            Tab::new("Settings", || {
                NavigationStack::new(NavigationView::new("Settings", text("Preferences")))
            })
            .tag(Pane::Settings),
            Tab::new("Search", || {
                NavigationStack::new(NavigationView::new("Search", text("Type to search")))
            })
            .tag(Pane::Search)
            .role(TabRole::Search),
        ),
    )
    .style(TabStyle::Automatic)
    .minimize_behavior(TabBarMinimizeBehavior::OnScrollDown)
}
```

Give each tab that pushes screens its own `NavigationStack` or `NavigationSplitView`. Because each tab owns its navigation container, pushing twice in Inbox, switching to Settings, and returning to Inbox preserves both pushed pages. A single-screen tab can return a `NavigationView` or any plain `impl View` directly from `Tab::new(label, content)`.

Write to the selection binding from anywhere to switch tabs. `.badge(signal)` accepts a `u32`, a `BadgeValue` (`Hidden`, `Dot`, `Count`, `Text`), or a reactive signal (`0` hides the badge), and `.enabled(signal)` enables or disables selection in place.

Presentation is an attribute rather than a separate container type. `TabStyle::Automatic` chooses a tab bar on phones and a sidebar or navigation rail on wide windows; `TabStyle::TabBar` and `TabStyle::Sidebar` request one presentation explicitly.

Where a platform supports them, `TabRole::Search` places a tab in iOS's trailing search slot (rendering as a regular tab elsewhere), `TabBarMinimizeBehavior` (`Automatic`, `Never`, `OnScrollDown`, `OnScrollUp`) lets iOS 26 collapse the tab bar on scroll, and `.bottom_accessory(view)` mounts a floating bar such as a mini-player above the iOS 26 tab bar (ignored on platforms without that slot).

### Standalone tab strip

`Tabs` owns and switches a whole content tree per tab. When the strip is decoupled from the content area — an editor document strip, browser tab bar, or terminal session bar whose active pane you render elsewhere — use `TabStrip::new(&selection, items)` with `TabStripItem::new(label)`. The items take the same collection shapes as `Tabs` (tuples, arrays, `Vec`, or a `ForEach` over a reactive `BindingList`), the strip stays compact, scrolls horizontally on overflow, and supports per-tab close affordances, drag-to-reorder, and pinned leading/trailing action slots — on Apple and Hydrolysis:

```rust
use waterui::navigation::{TabMove, TabStrip, TabStripItem};
use waterui::prelude::*;

#[derive(Clone, PartialEq, Identifiable)]
struct DocTab {
    #[id]
    id: u64,
    title: Str,
    pinned: bool,
}

fn document_strip(active: Binding<u64>, docs: BindingList<DocTab>) -> impl View {
    let close_docs = docs.clone();
    let move_docs = docs.clone();

    TabStrip::new(
        &active,
        ForEach::new(docs, |doc: DocTab| {
            TabStripItem::new(doc.title).closable(!doc.pinned)
        }),
    )
    .on_close(move |id: u64| {
        if let Some(pos) = close_docs.position(&id) {
            let _ = close_docs.clone().remove(pos);
        }
    })
    .on_move(move |mv: TabMove<u64>| {
        move_docs.clone().move_item(mv.from(), mv.to());
    })
    .trailing(button("+").borderless().action(|| {}))
}
```

`TabStrip::on_close(id)` gives every tab a close affordance unless an item opts out with `.closable(false)` (a reactive signal works too, as above for pinned tabs); a per-item `.on_close(..)` replaces the strip handler for that tab. `TabMove<T>` exposes `mv.id()`, `mv.target()`, `mv.from()`, and `mv.to()` — the post-removal insertion index, matching `ListMove` semantics — so `BindingList::move_item` applies it directly. `.leading(view)` and `.trailing(view)` pin action chrome (a `"+"` new-tab button, a profile chip) outside the horizontally scrolling tab track.

## Split view

`NavigationSplitView` builds two- and three-column layouts for mail clients, browsers, and settings windows. You own a `Binding<Option<T>>` (`T: Clone + Ord + 'static`), and the detail closure receives the unwrapped `T` and returns a `NavigationView`:

```rust
use waterui::prelude::*;

fn mailbox(
    selection: Binding<Option<u64>>,
    visibility: Binding<NavigationSplitColumnVisibility>,
) -> impl View {
    let sidebar_selection = selection.clone();

    NavigationSplitView::new(
        &selection,
        move || {
            let selection = sidebar_selection.clone();
            button("Select message 7").action(move || selection.set(Some(7)))
        },
        |id| NavigationView::new("Message", text!("Message {id}")),
    )
    .placeholder(text("Select a message"))
    .sidebar_width(ColumnWidth::new(240.0, 320.0, 480.0))
    .column_visibility(visibility)
    .style(NavigationSplitStyle::ProminentDetail)
}
```

At compact widths, a two-column split displays one column at a time: the detail when the selection is `Some`, and the sidebar when it is `None`. The platform back control (including a back swipe) writes `None` into the selection binding. Start with `None` if you want compact screens to open on the sidebar; you never branch on viewport width.

`ColumnWidth::new(min, ideal, max)` sets real resize constraints (the default is `240.0`, `320.0`, `480.0`) and reports a contract violation unless all three values are finite and `0.0 < min <= ideal <= max`. `.column_visibility` accepts either a plain `NavigationSplitColumnVisibility` (`Automatic`, `All`, `DoubleColumn`, `DetailOnly`) or a signal of one. Styles are `NavigationSplitStyle::Automatic`, `Balanced`, and `ProminentDetail`. For three columns with independent sidebar and middle-column selections, use `NavigationSplitView::three_column(&sidebar_selection, &content_selection, sidebar, content, detail)`.

The sidebar is commonly a selectable list; see [the lists chapter](05-lists.md).

## Deep links

`NavigationRouter` turns an incoming `Url` into a complete route sequence in one atomic replacement:

```rust
use waterui::Url;
use waterui::prelude::*;

#[derive(Clone, PartialEq, Eq)]
enum Route {
    Article(u64),
    Settings,
}

fn open_deep_link(path: &NavigationPath<Route>, url: &Url) -> bool {
    let router = NavigationRouter::new(path.clone())
        .route(|url| (url.path() == "/settings").then_some(vec![Route::Settings]));

    router.open(url)
}
```

Each resolver returns `None` if it does not claim the URL, or `Some(routes)` with the full stack above the root. `open` returns `false` when no resolver claims the URL, and reports a contract violation if more than one resolver matches (panicking in debug builds, taking the first match in release). URL structure belongs to your application and stays decoupled from serialization.

## Restoration

Enable the `navigation-restoration` feature on `waterui` to serialize and restore `NavigationPath` with `serde`. For a typed `NavigationPath<Route>`, derive `serde::Serialize` and `serde::Deserialize` on `Route` and add `serde` and your format crate (such as `serde_json`) to your app's dependencies:

```rust,ignore
let encoded = serde_json::to_string(&path)?;
let restored: NavigationPath<Route> = serde_json::from_str(&encoded)?;
```

For a heterogeneous path, register each concrete route type with a stable string key via `.restorable_destination::<R>("key", ...)` (or `path.register_restoration::<R>("key")`) and deserialize back into the path using `path.restoration()` as a `DeserializeSeed`.

Pass the restored path to `NavigationStack::with_path` at launch. The stack projects every route into the platform container in one transaction, and your Rust path stays the source of truth from then on.

## Where to go next

Next, [the windows chapter](08-windows.md) covers declaring windows, configuring chrome and toolbars, and handling the app lifecycle.
