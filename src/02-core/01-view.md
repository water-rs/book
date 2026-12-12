# The view system

> **In this chapter, you will:**
> - Read the `View` trait and see why `body` consumes `self`
> - Build views as plain functions and as structs
> - Pass text into views with `&'static str`, `Str`, and `impl IntoText`
> - Unify heterogeneous branches statically with `OneOf2`..`OneOf8` or `#[waterui::view_builder]`, and know when `AnyView::new` is worth its cost
> - Tell raw (leaf) views apart from composite views, and know what `raw_view!`, `configurable!`, and `Hook` are for

Every piece of UI in WaterUI (a label, a button, a card, a whole page) is a `View`. A view is a description, not a widget: you construct a value stating what the screen should contain, and the backend turns it into native platform views or self-drawn widgets.

## The View trait

```rust,ignore
pub trait View: 'static {
    fn body(self, env: &Environment) -> impl View;

    fn dispatch<B: Backend>(self, backend: &mut B, env: &Environment, cx: B::Ctx) -> B::Output
    where
        Self: Sized,
    {
        self.body(env).dispatch(backend, env, cx)
    }
}
```

`body` consumes the view and returns another view. The default `dispatch` method expands `body` recursively in place so composite view trees monomorphize down to native leaves and metadata without intermediate boxing. Only native and metadata wrappers override `dispatch`; application views only implement `body`.

Because `body` takes `self` by value, views are short-lived descriptors created and consumed once rather than persistent objects you mutate in place. Every view receives `&Environment`, which holds theme tokens, locale, and injected services (covered in [the Environment chapter](03-environment.md)). The `'static` bound means a view owns its data and cannot hold borrowed references; share mutable state through a `Binding` instead.

## Function views

The simplest component is a function returning `impl View`. A `'static` closure `FnOnce() -> V` with `V: View` is also a view, so the framework can call it and render its return value directly.

```rust
use waterui::prelude::*;

fn greeting() -> impl View {
    "Hello, World!" // &'static str is a View
}
```

Function views compose with zero boilerplate:

```rust
use waterui::prelude::*;

fn counter(count: Binding<i32>) -> impl View {
    vstack((
        text!("Count: {count}"),
        button("Increment")
            .action(|State(count): State<Binding<i32>>| *count.get_mut() += 1)
            .state(&count),
    ))
}
```

Here `text!("Count: {count}")` captures the `count` binding by name and updates only that label when the count changes, without `watch` or manual subscriptions. Calling `.state(&count)` injects the binding into the button's environment so the handler extracts it with `State<Binding<i32>>`; `*count.get_mut() += 1` mutates through a guard that commits and notifies on drop.

Start with function views. Most components need nothing else.

## Text parameters: `&'static str`, `Str`, `impl IntoText`

Because views are `'static`, a component cannot accept a borrowed `&str` and store it. Pick one of three parameter types instead:

| Parameter type | Use it when |
|----------------|-------------|
| `&'static str` | The caller always passes a string literal. |
| `Str` | The component stores text. Backed by `suiteki` (0.2), `Str` is two words wide: short strings (up to 15 bytes on 64-bit targets, 7 on 32-bit) live inline, `&'static str` borrows with no allocation, and longer owned strings are reference-counted. It dereferences to `str` and lives in the prelude. |
| `impl IntoText` | The text may be a literal, a `String`, a `Str`, or a reactive `Binding` or `Computed` of one. Built-in constructors such as `text(...)` take this bound, and `IntoText` is in `waterui::prelude::*`. |

```rust
use waterui::prelude::*;

fn card(title: impl IntoText, body: &'static str) -> impl View {
    vstack((text(title).bold(true), body))
}

fn page(name: Binding<Str>) -> impl View {
    vstack((
        card("Static title", "A literal"),
        card(name, "A reactive title"),
    ))
}
```

The conversion depends on the input type. A `&'static str` passed to `text(...)` or `impl IntoText` becomes localized text: it looks up the string in the active translation catalog and falls back to the literal when no entry exists. A `String` or `Str` stays verbatim and bypasses the catalog. See [Internationalization](../06-advanced/06-i18n.md).

`&'static str`, `String`, `Cow<'static, str>`, and `Str` implement `View` themselves, rendering as a verbatim text leaf. Bare strings skip styling, reactivity, and the translation catalog, so reach for `text(...)` or `text!(...)` whenever a label needs any of those.

## Borrowed helpers: `impl View + use<>`

A helper that only reads a reference while constructing its view does not need to take ownership. Because the returned view must be `'static`, declare a precise-capturing bound so the return type does not capture the input lifetime:

```rust
use waterui::prelude::*;

struct Item {
    title: Str,
}

fn item_row(item: &Item) -> impl View + use<> {
    text(item.title.clone()).padding()
}

fn items(list: &[Item]) -> impl View + use<> {
    vstack(list.iter().map(item_row).collect::<Vec<_>>())
}
```

In Rust 2024, `impl View` captures every in-scope lifetime by default, which breaks the `'static` bound on `View`. Adding `+ use<>` tells the compiler the returned view owns clones of what it needs (`Str` clones are cheap) and drops the borrow before returning.

## Struct views

Reach for a struct when a component has several named fields, needs builder methods, or reads from `&Environment`:

```rust
use waterui::prelude::*;

struct ProfileCard {
    name: Binding<Str>,
    bio: Binding<Str>,
    show_bio: bool,
}

impl View for ProfileCard {
    fn body(self, _env: &Environment) -> impl View {
        let Self { name, bio, show_bio } = self;
        vstack((
            text!("{name}").bold(true),
            when(show_bio, move || text!("{bio}")),
        ))
    }
}
```

Destructuring `self` on the first line moves every field out cleanly. `when` is in `waterui::prelude::*` (defined in `waterui::widget::condition`), and its branch closure must be `'static` and `Fn`, so moving `bio` in keeps the closure self-contained.

## Types that are already views

Several standard types implement `View` directly:

| Type | Behavior |
|------|----------|
| `()` | Renders nothing. A raw view, useful as an empty placeholder. |
| `&'static str`, `String`, `Cow<'static, str>` | Convert to `Str` and render as verbatim text. |
| `Str` | A raw view: the text leaf itself. |
| `Option<V: View>` | Renders the inner view, or nothing for `None`. |
| `Result<V: View, E: View>` | Renders whichever variant is present. |
| `(V,)` | A one-element tuple renders its inner view. |
| `FnOnce() -> V` (`'static`) | Calls the closure and renders its return value. |

`Option<V>` handles a static conditional decided once when `body` runs. When the condition is reactive (a `Binding<bool>` or `Computed<bool>`), use `when(...)` chained with `.or(...)` and `.otherwise(...)`: it switches branches whenever the signal changes.

A signal itself is not a view: neither `Binding<T>` nor `Computed<T>` implements `View`. Pass reactive values to signal-aware APIs (`text!`, `.opacity(...)`, `.visible(...)`, `when(...)`) instead of trying to return a signal directly.

## Passing several children

Layout containers accept a `ViewSequence`, not a single `View`:

```rust,ignore
pub trait ViewSequence: 'static {
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool { self.len() == 0 }
    fn push_slots<S: ChildSlot>(self, slots: &mut Vec<S>);
    fn into_slots<S: ChildSlot>(self) -> Vec<S> where Self: Sized;
}
```

A container keeps its children's concrete types until it reaches a backend, which receives each child through its `Backend::Slot`. Typed children stay statically dispatched; only an erased backend sees `AnyView`.

`ViewSequence` is implemented for tuples of 0 to 15 elements (where every element may have a different type), as well as `Vec<V>` and `[V; N]`:

```rust
use waterui::prelude::*;

fn rows() -> impl View {
    vstack((
        // Heterogeneous: every element may have a different type
        text!("Title"),
        button("Click me").action(|| {}),
        // Homogeneous: every element shares one type
        vstack((0..5).map(|i| text!("Row {i}")).collect::<Vec<_>>()),
    ))
}
```

For a collection whose membership changes at runtime, use `VStack::for_each`, `HStack::for_each`, or `List::for_each` over a `BindingList` or `SignalCollection` so the framework diffs by identity. See [Reactive state](02-reactive.md) and [Lists](../03-ui/05-lists.md).

## Static branching and `AnyView`

Rust requires all arms of an `if` or `match` to produce one type. When a view picks among a fixed set of concrete view types, keep dispatch static with `OneOf2`..`OneOf8` (all in the prelude) or let `#[waterui::view_builder]` (and the `view! { ... }` block macro) wrap the tail branches for you:

```rust
use waterui::prelude::*;

fn detail_one_of(show_detail: bool) -> impl View {
    if show_detail {
        OneOf2::A(vstack((text("Details").bold(true), text("Full report"))))
    } else {
        OneOf2::B(text("Summary"))
    }
}

#[waterui::view_builder]
fn detail_builder(show_detail: bool) -> impl View {
    if show_detail {
        vstack((text("Details").bold(true), text("Full report")))
    } else {
        text("Summary")
    }
}
```

`#[waterui::view_builder]` rewrites tail-position `if`, `if let`, and `match` expressions (and `return` values) in a non-async function returning `-> impl View`, wrapping arms in `OneOfN` or `Option` with zero heap allocation. It only handles static control flow over plain values; for reactive conditions, use `when(...)`, `.visible(...)`, or `watch(...)`.

When the set of view types is genuinely open at runtime (for instance, a plugin registry or heterogeneous `Vec<AnyView>`), box views with `AnyView::new`:

```rust
use core::any::TypeId;
use waterui::prelude::*;
use waterui::text::Text;

fn open_set(show_detail: bool) -> AnyView {
    if show_detail {
        AnyView::new(vstack((text("Details").bold(true), text("Full report"))))
    } else {
        AnyView::new(text("Summary"))
    }
}

fn inspect() {
    let view = AnyView::new(text("hello"));

    assert!(view.is::<Text>());
    assert_eq!(view.type_id(), TypeId::of::<Text>());

    if let Some(text_view) = view.downcast_ref::<Text>() {
        let _ = text_view;
    }
}
```

`AnyView::new` checks `TypeId` and unwraps an already-erased `AnyView`, so wrapping twice never double-boxes. Each `AnyView` allocates on the heap and dispatches dynamically across `Backend::erased`, so reach for `OneOfN` or `#[waterui::view_builder]` first whenever the set of branches is known at compile time.

## Raw views and composite views

Raw views are leaves. Their `body()` returns `Native<T>`, which overrides `View::dispatch` to hand `T` directly to `backend.native(self.native, env, cx)`. Every backend realizes each native component by its Rust type: the Apple backend builds AppKit and UIKit views, while Hydrolysis draws the leaf itself through Cherenkov (GPU or CPU) or Android HWUI. `()`, `Str`, `Color`, `Spacer`, and control payloads such as `ButtonConfig` are raw views. `Native<T>::body` is unreachable and panics if called directly, because a native leaf never expands further.

The `raw_view!` macro (`waterui::raw_view!`) implements `NativeView` and `View` for a type, optionally declaring its `StretchAxis`:

```rust,ignore
raw_view!(MyCustomLeaf);                  // content-sized (StretchAxis::None)
raw_view!(Color, StretchAxis::Both);      // fills available space
raw_view!(Spacer, StretchAxis::MainAxis); // fills along the stack axis
```

A raw view renders only where a backend knows how to realize that Rust type. Defining a new one in application code produces a leaf no backend handles; `raw_view!` is for the framework, backends, and component libraries. See [Backends](../08-internals/04-backends.md) and [Library authoring](../08-internals/05-library-authoring.md).

Component libraries that wrap a configuration struct in a view type use `waterui_core::configurable!`:

```rust,ignore
// Content-sized
configurable!(RawText, TextConfig);

// Stretch axis derived from the configuration
configurable!(Progress, ProgressConfig, |config| match config.style {
    ProgressStyle::Linear => StretchAxis::Horizontal,
    ProgressStyle::Circular | ProgressStyle::Loading => StretchAxis::None,
});

// Explicit stretch axis with an environment resolver
configurable!(Slider, SliderConfig, StretchAxis::Horizontal, resolve |config, env| config.resolve(env));
```

`configurable!` generates the view wrapper struct, implements `NativeView` for the configuration struct with the chosen stretch axis, and implements `View::body` returning `Native::new(...)` (running the optional `resolve` closure first to fold environment state into the native payload). It lives in `waterui-core` rather than the `waterui` facade because application code rarely defines new native payloads.

Composite views are everything else: their `body()` returns other views until only raw views and metadata remain. Every function view and hand-written `impl View` is composite.

## Hooks and `HookableView`

Some native payloads can be intercepted and realized differently for a subtree without modifying call sites. The hook traits live in `waterui::view::hook`:

```rust,ignore
pub trait Hook: Clone + 'static {
    type Target: NativeView + 'static;

    fn apply(&self, target: Self::Target, env: &Environment) -> Result<impl View, Self::Target>;
}

pub trait HookableView: NativeView + Sized + 'static {
    fn compose(self, env: &Environment) -> impl View;
}
```

A `Hook` targets one `NativeView` payload type. Returning `Ok(view)` replaces how that payload renders; returning `Err(target)` declines it so the next outer hook or the backend itself handles it. Because `Hook::apply` runs on the decorated backend outside the hook's own scope, payloads produced by the hook's returned view never recurse back into the same hook.

Attach one hook or a tuple of up to eight hooks with `.hooks(...)`. For example, a Markdown fenced code block emits a `CodeConfig` (a `HookableView` whose default `compose` renders a highlighted code block), so a hook can claim a specific fence language and leave every other fence alone:

```rust
use waterui::prelude::*;
use waterui::view::hook::Hook;
use waterui::widget::RichText;
use waterui::widget::code::CodeConfig;

#[derive(Clone)]
struct CalloutFences;

impl Hook for CalloutFences {
    type Target = CodeConfig;

    fn apply(&self, config: CodeConfig, _env: &Environment) -> Result<impl View, CodeConfig> {
        match config.info().map(core::ops::Deref::deref) {
            Some("callout") => Ok(text("Notice").bold(true).padding()),
            _ => Err(config),
        }
    }
}

fn article(markdown: &str) -> impl View + use<> {
    RichText::from_markdown(markdown).hooks(CalloutFences)
}
```

Inner `.hooks(...)` scopes are offered each payload before outer scopes. Built-in subtree style modifiers such as `.button_style(...)` and `.toggle_style(...)` are built on this same hook mechanism. See [Hooks](03-environment.md#hooks-intercepting-native-payloads) for scoping and composition details.

## Putting it together

```rust
use waterui::prelude::*;

fn header(title: &'static str) -> impl View {
    text(title)
        .padding()
        .background(Color::blue())
        .foreground(Color::srgb(255, 255, 255))
}

struct ItemRow {
    label: Str,
    count: Binding<i32>,
    highlighted: bool,
}

impl View for ItemRow {
    fn body(self, _env: &Environment) -> impl View {
        let Self { label, count, highlighted } = self;
        hstack((
            text(label),
            spacer(),
            text!("{count}"),
        ))
        .padding()
        .background(when(highlighted, || Color::yellow().with_opacity(0.3)))
    }
}

fn shopping_list() -> impl View {
    vstack((
        header("Shopping List"),
        ItemRow { label: "Apples".into(),  count: Binding::i32(3), highlighted: true  },
        ItemRow { label: "Bananas".into(), count: Binding::i32(7), highlighted: false },
    ))
}
```

`vstack` and `hstack` keep `header` and each `ItemRow` at their concrete types without boxing, while only the reactive `text!("{count}")` leaves subscribe to updates.

Next: [Reactive state](02-reactive.md), where `Binding` and `Computed` make those counts change on screen.
