# Reactive state

> **In this chapter, you will:**
> - Hold mutable state in `Binding<T>` and derived, read-only state in `Computed<T>`, while keeping views updating by never snapshotting in a body
> - Derive signals with `map`, `zip`, `SignalTuple::zip`, `scan`, and the rest of `SignalExt`, and write back through two-way `Binding` helpers
> - Format reactive text with `s!` and `text!`, and project struct fields with `#[derive(Project)]`
> - Render changing collections with `BindingList<T>`, `ElementBindings`, `SignalCollection`, and `VStack::for_each` or `List::for_each`
> - Use `watch` and `Dynamic<V>` only when view structure changes, and update UI state from background threads through a mailbox

You change the data; the UI follows. WaterUI tracks dependencies at the granularity of individual signals: modifying one value updates only the labels, colors, and properties that read it, without rebuilding the surrounding view tree.

The reactive engine is [`nami`](https://crates.io/crates/nami) (0.14, built on `nami-core` 0.6), re-exported as `waterui::reactive`. Its core vocabulary is in `waterui::prelude::*`: `Binding`, `Computed`, `Signal`, `SignalExt`, `IntoSignal`, `IntoSignalF32`, `binding`, `BindingList`, `CollectionExt`, `ElementBindings`, `SignalCollection`, `Identifiable`, `Project`, `DynamicHandler`, `watch`, and `ForEach`.

```rust
use waterui::prelude::*;

fn counter() -> impl View {
    let count = Binding::i32(0);

    vstack((
        text!("Count: {count}"),
        button("+1")
            .action(|State(count): State<Binding<i32>>| *count.get_mut() += 1)
            .state(&count),
    ))
}
```

The button handler writes to `count`, and the label referencing `count` inside `text!` updates on its own. The rest of this chapter covers the pieces of that loop: reading and writing signals, deriving new ones, handling collections, and bridging background threads.

## The `Signal` trait

Every reactive value implements `Signal`. You interact with three methods directly:

```rust,ignore
pub trait Signal: Clone + 'static {
    type Output: 'static;
    type Guard: WatcherGuard;

    fn snapshot(&self) -> Self::Output;
    fn with_ref<R>(&self, f: impl FnOnce(&Self::Output) -> R) -> R;
    // identity() is omitted: backends use it for renderer keys
    fn watch(&self, watcher: impl Fn(Context<Self::Output>) + 'static) -> Self::Guard;
}
```

`Signal` has no `.get()` method. Instead, read operations name their cost explicitly:

- `snapshot()` returns an owned copy of the current value. It is a one-off, untracked read with no subscription attached.
- `with_ref()` lends `&Self::Output` to a closure without cloning when backed by a container `Binding`, a constant, or a `Computed` wrapping one of them. Copy-on-write storage keeps mutations inside the closure safe (the closure keeps reading the lent snapshot). Derived signals such as `Map` and `Zip` fall back to taking a snapshot.
- `watch()` registers a callback and returns a guard that unsubscribes when dropped. `Context<T>` carries the new value alongside change metadata such as an animation hint; call `ctx.into_value()` to unwrap the value.

Because every signal shares this trait, the combinators on `SignalExt` work uniformly across bindings, constants, and derived signals.

## `Binding<T>`: mutable state

`Binding<T>` is a writable signal. Cloning a binding clones a handle to the same underlying state rather than copying the value, so clones are cheap and every clone sees every write.

### Creating

```rust
use waterui::prelude::*;

// Typed constructors for primitives
let count = Binding::i32(0);
let ratio = Binding::f64(3.14);
let flag = Binding::bool(true);

// container() for any other Clone + 'static type
let name = Binding::container(String::from("Alice"));
let title = Binding::container(Str::from("Welcome"));

// Default value, and an explicit type for an empty Option
let items: Binding<Vec<String>> = Binding::default();
let selection = Binding::<Option<String>>::container(None);

// binding() converts through Into, so a literal becomes a Str
let heading: Binding<Str> = binding("Inbox");
```

There is no `Binding::new`. Typed constructors exist for `i32`, `i64`, `isize`, `u32`, `u64`, `usize`, `f32`, `f64`, and `bool`. Other types (`String`, `Str`, `Vec<T>`, `Option<T>`, custom structs) use `Binding::container(value)`. Put the turbofish on `Binding`, not on `container`: write `Binding::<Option<String>>::container(None)`.

`binding(value)` takes `impl Into<T>`, so Rust cannot infer `T` from the argument alone. Use it when downstream context pins `T` (a `let` annotation, a turbofish, a struct field, or a control such as `toggle("Dark", &flag)`).

### Writing

```rust
use waterui::prelude::*;

let count = Binding::i32(0);
count.set(42);

// Guard-based mutation: commits and notifies when the guard drops
*count.get_mut() += 1;

// Arithmetic helpers
count.add_assign(5);
count.mul_assign(3);
assert_eq!(count.snapshot(), 144);

// Conversions and extension
let name = Binding::container(String::from("Alice"));
name.set_from("Bob");
name.append(" Smith");
assert_eq!(name.snapshot(), "Bob Smith");
```

`*binding.get_mut() += 1` is convenient for scalar one-liners. Do not bind the guard to a local variable: it snapshots on creation and writes back on drop, so keeping it alive delays notification until the end of the block. A guard that is only read and never mutably dereferenced commits nothing.

For containers and multi-step edits, prefer `with_mut`: it edits container and projected bindings in place without cloning, and notifies watchers once when the closure returns:

```rust
use waterui::prelude::*;

let items = Binding::container(vec!["b".to_string(), "a".to_string()]);

items.with_mut(|list| {
    list.push("c".into());
    list.sort();
});

// with_ref lends the value without cloning it
let len = items.with_ref(|list| list.len());
assert_eq!(len, 3);

// take() moves the value out and leaves T::default() behind
let drained = items.take();
assert_eq!(drained.len(), 3);
```

When a binding must read and write outside an in-memory container, implement `CustomBinding` (`waterui::reactive::CustomBinding`) and wrap it in `Binding::custom`.

## The golden rule

> **Never snapshot in a body.**

`snapshot()` returns a plain value detached from the reactive graph. Calling it while building a view freezes that widget at the value it saw on mount; future writes never reach it, and nothing fails at compile time.

```rust
use waterui::prelude::*;

// BAD: n is a plain i32, so the label freezes at its initial value
fn frozen(count: Binding<i32>) -> impl View {
    let n = count.snapshot();
    text!("Count: {n}")
}

// GOOD: text! subscribes to the binding it names
fn live(count: Binding<i32>) -> impl View {
    text!("Count: {count}")
}

// GOOD: derive a new signal and pass it to a signal-aware modifier
fn dimmed(count: Binding<i32>) -> impl View {
    let is_high = count.gt(10);
    text!("Count: {count}").opacity(is_high.select(1.0_f32, 0.5))
}
```

Use `snapshot()` outside view construction: inside `.action()` handlers, watcher callbacks, async tasks, and tests.

## `Computed<T>`, `IntoSignal`, and `IntoSignalF32`

`Computed<T>` is a type-erased, read-only signal. Use it when storing a signal in a struct field or exposing one across an API boundary.

Component inputs accept three standard parameter shapes:

| Parameter bound | Accepts |
|-----------------|---------|
| `impl IntoSignal<T>` | A plain `T` (or anything `T: From<U>`), a `Binding`, a `Computed`, or any `Signal`. Provides `.into_signal()` and `.into_computed()`. |
| `impl IntoSignalF32` | Any primitive number (`f32`, `f64`, integers) or a signal producing one, converted to an `f32` signal. Used by `.opacity(...)`, `.width(...)`, `.scale(...)`, and filter parameters. |
| `&Binding<T>` | A writable binding specifically, used by two-way controls (`toggle`, `slider`, `stepper`, `field`, `Picker`). |

Both `IntoSignal` and `IntoSignalF32` live in `waterui::prelude::*`:

```rust
use waterui::prelude::*;

let count = Binding::i32(5);

let computed: Computed<i32> = count.computed();
let always_42 = Computed::constant(42);
let zero: Computed<i32> = Computed::default();
assert_eq!(computed.snapshot(), 5);
assert_eq!(always_42.snapshot(), 42);
assert_eq!(zero.snapshot(), 0);

struct Meter {
    level: Computed<f32>,
}

fn meter(level: impl IntoSignalF32) -> Meter {
    Meter {
        level: level.into_signal_f32().computed(),
    }
}

fn tagged(label: impl IntoSignal<Str>) -> Computed<Str> {
    label.into_computed()
}

let fixed = meter(0.5);
let live = meter(Binding::f64(0.2));
assert!((fixed.level.snapshot() - 0.5).abs() < f32::EPSILON);
assert!((live.level.snapshot() - 0.2).abs() < 1e-6);
assert_eq!(tagged("Ready").snapshot(), "Ready");
```

## Deriving signals

`SignalExt` is implemented for every signal and takes `&self`, cloning handles internally so you do not have to clone before calling a combinator.

`map` transforms one signal:

```rust
use waterui::prelude::*;

let count = Binding::i32(5);
let doubled = count.map(|n| n * 2);
assert_eq!(doubled.snapshot(), 10);

count.set(10);
assert_eq!(doubled.snapshot(), 20);
```

`zip` combines two signals and emits whenever either changes. For three to fourteen signals, import `SignalTuple` from `waterui::reactive` to zip a flat tuple without nested pairs:

```rust
use waterui::prelude::*;
use waterui::reactive::SignalTuple;

let width = Binding::f32(100.0);
let height = Binding::f32(50.0);
let depth = Binding::f32(2.0);

let area = width.zip(&height).map(|(w, h)| w * h);
assert_eq!(area.snapshot(), 5000.0);

// Flat tuple zip for 2..=14 signals via SignalTuple
let volume = (&width, &height, &depth)
    .zip()
    .map(|(w, h, d)| w * h * d);
assert_eq!(volume.snapshot(), 10000.0);
```

When a derived signal needs stateful accumulation across updates, `scan(initial_state, |state, value| ...)` runs once on the current value and once per change, and caches the latest output:

```rust
use waterui::prelude::*;

let delta = Binding::i32(10);
let running_total = delta.scan(0_i32, |total, next| {
    *total += next;
    *total
});
assert_eq!(running_total.snapshot(), 10);

delta.set(5);
assert_eq!(running_total.snapshot(), 15);
```

Call `.computed()` at the end of a chain when you need a concrete `Computed<T>` type to store.

The rest of `SignalExt` groups convenience combinators by output type:

| Group | Methods |
|-------|---------|
| Comparison | `equal_to`, `condition`, `gt`, `lt`, `ge`, `le` |
| Boolean | `not`, `and`, `or`, `then_some`, `select` |
| Numeric | `abs`, `negate`, `sign`, `is_positive`, `is_negative`, `is_zero` |
| `Option` | `is_some`, `is_none`, `unwrap_or`, `unwrap_or_else`, `unwrap_or_default`, `some_equal_to`, `flatten`, `map_some`, `and_then_some` |
| `Result` | `is_ok`, `is_err`, `ok`, `err`, `unwrap_or_result`, `unwrap_or_else_result`, `map_ok`, `map_err` |
| String-like | `str_is_empty`, `str_len`, `str_contains` |
| Plumbing | `map`, `map_into`, `scan`, `zip`, `inspect`, `distinct`, `cached`, `computed`, `with` |
| Timing | `debounce`, `throttle` |

The string helpers carry a `str_` prefix so they never shadow `Vec::is_empty` or `slice::contains` on constant signals. `with(metadata)` attaches change metadata such as an `Animation`; see [Animation](../06-advanced/01-animation.md).

```rust
use waterui::prelude::*;

let query = Binding::container(String::new());
let is_blank = query.str_is_empty();
assert!(is_blank.snapshot());

query.set_from("rust");
assert!(!is_blank.snapshot());
assert_eq!(query.str_len().snapshot(), 4);

let age = Binding::i32(25);
let can_vote = age.ge(18);
let label = can_vote.select("adult", "minor");
assert_eq!(label.snapshot(), "adult");
```

`distinct()` suppresses notifications when consecutive outputs compare equal (`PartialEq`), which keeps downstream work idle after an expensive `map`. `debounce(Duration)` waits for input to settle (for search-as-you-type fields), and `throttle(Duration)` caps update frequency (for resize or pointer streams). Both live behind `nami`'s `timer` feature:

```rust
use std::time::Duration;
use waterui::prelude::*;

// The text field writes `query` on every keystroke; search observes the debounced copy
fn settled_query(query: &Binding<String>) -> Computed<String> {
    query.debounce(Duration::from_millis(300)).computed()
}
```

### Constants

Any constant signal works wherever `impl IntoSignal<T>` is expected. `constant(value)` lifts a value into the signal graph explicitly with a no-op `watch()`:

```rust
use waterui::prelude::*;
use waterui::reactive::constant;

let tax_rate = constant(0.08);
let price = Binding::f64(100.0);
let total = price.zip(&tax_rate).map(|(p, r)| p * (1.0 + r));
assert_eq!(total.snapshot(), 108.0);
```

`nami` pre-declares numeric primitives, `NonZero*` integers, `bool`, `char`, `&'static str`, `String`, `Cow<'static, str>`, `Duration`, `Range*`, `Vec<T>`, `BTreeMap`, `BTreeSet`, arrays, and `&'static [T]` as constant signals, and `Str` is one as well. For your own `Clone` type, invoke `impl_constant!` so plain values satisfy `impl IntoSignal<T>`:

```rust
use waterui::prelude::*;
use waterui::reactive::impl_constant;

#[derive(Clone)]
enum ChartMode {
    Bar,
    Line,
}

impl_constant!(ChartMode);

fn chart_mode(mode: impl IntoSignal<ChartMode>) -> Computed<ChartMode> {
    mode.into_computed()
}

// The plain value needs impl_constant!; the binding works either way
let fixed = chart_mode(ChartMode::Bar);
let live = chart_mode(Binding::container(ChartMode::Line));
assert!(matches!(fixed.snapshot(), ChartMode::Bar));
assert!(matches!(live.snapshot(), ChartMode::Line));
```

For deferred initialization, `waterui::reactive::constant::Lazy::new(closure)` evaluates the closure on the first `snapshot()` and caches the result.

## Two-way helpers on `Binding`

`Binding` defines inherent helpers whose outputs remain writable. When an inherent method shares a name with a `SignalExt` method (`equal_to`, `then_some`, `unwrap_or`, `unwrap_or_else`, `unwrap_or_default`, `some_equal_to`, `negate`, `sign`), Rust picks the inherent `Binding` method and returns a writable `Binding`:

```rust
use waterui::prelude::*;

let dark_mode = Binding::bool(false);

dark_mode.toggle();
let light = dark_mode.reverse();       // Binding<bool>, always the opposite
let also_light = !dark_mode.clone();   // same, through the Not operator
let theme = dark_mode.bidirectional_select("dark", "light");
assert!(!light.snapshot());
assert!(!also_light.snapshot());
assert_eq!(theme.snapshot(), "dark");

// Writing through the derived binding flows back to the source
theme.set("light");
assert!(!dark_mode.snapshot());

// Some(value) while true, None while false; setting Some/None writes the bool
let signed_in = Binding::bool(false);
let username = signed_in.then_some(Str::from("alice"));
assert!(username.snapshot().is_none());
username.set(Some(Str::from("alice")));
assert!(signed_in.snapshot());
```

Validation, clamping, and equality projections behave differently on writes:

```rust
use waterui::prelude::*;

let volume = Binding::f32(0.5);

// range rejects out-of-range writes
let checked = volume.range(0.0..=1.0);
checked.set(2.0);
assert_eq!(volume.snapshot(), 0.5);

// clamp pulls out-of-range writes into bounds
let clamped = volume.clamp(0.0..=1.0);
clamped.set(2.0);
assert_eq!(volume.snapshot(), 1.0);

// filter accepts any predicate
let age = Binding::i32(25);
let valid_age = age.filter(|&a| (0..=150).contains(&a));
valid_age.set(200);
assert_eq!(age.snapshot(), 25);

// equal_to returns a Binding<bool>: setting `true` writes the target value;
// setting `false` leaves the source unchanged
let mode = Binding::container(Str::from("light"));
let is_dark = mode.equal_to(Str::from("dark"));
assert!(!is_dark.snapshot());
is_dark.set(true);
assert_eq!(mode.snapshot(), "dark");

// unwrap_or turns Binding<Option<T>> into a writable Binding<T>
let nickname = Binding::<Option<Str>>::container(None);
let shown = nickname.unwrap_or(Str::from("anonymous"));
assert_eq!(shown.snapshot().as_str(), "anonymous");
shown.set(Str::from("Kai"));
assert!(nickname.snapshot().is_some());
```

`clamp` only clamps against inclusive bounds (`a..=b`, `a..`, `..=b`); exclusive upper bounds like `a..b` are not enforced, so use `range` when you need them. For any custom two-way transform, use the associated function `Binding::mapping`: its setter receives the source binding to write back through:

```rust
use waterui::prelude::*;

let celsius = Binding::f64(0.0);

let fahrenheit = Binding::mapping(
    &celsius,
    |c| c * 9.0 / 5.0 + 32.0,
    |source, f| source.set((f - 32.0) * 5.0 / 9.0),
);

fahrenheit.set(212.0);
assert_eq!(celsius.snapshot(), 100.0);
```

## `s!`: reactive string formatting

`s!` builds a `Signal<Output = String>` that captures reactive variables from scope by name. It is not in the prelude; import it from `waterui::reactive`:

```rust
use waterui::prelude::*;
use waterui::reactive::s;

let name = Binding::container("Alice".to_string());
let age = Binding::i32(30);

// Named placeholders capture variables from scope
let greeting = s!("Hello {name}, you are {age} years old");
assert_eq!(greeting.snapshot(), "Hello Alice, you are 30 years old");

// Positional placeholders take explicit arguments
let value = s!("Value: {}", age);
assert_eq!(value.snapshot(), "Value: 30");

// Named arguments alias a slot
let hello = s!("Hello {who}", who = &name);
assert_eq!(hello.snapshot(), "Hello Alice");

// Pass a Computed<String> to text(...) when displaying non-localized strings
let view = text(greeting.computed());
```

Mixing positional and named placeholders in one string is a compile error, as is passing an unused argument. Use `s!` for non-localized reactive strings (keys, IDs, log output); use `text!` for user-visible copy so translations still work.

## `text!`: localized reactive text

`text!` builds a `Text` view and routes the format string through the translation catalog. Placeholder names act as translation slot keys, so `text!` accepts bare identifiers or explicit `name = expr` aliases rather than arbitrary inline expressions:

```rust
use waterui::prelude::*;

fn labels(name: Binding<String>, count: Binding<i32>) -> impl View {
    vstack((
        // Looked up in i18n/*.toml, shown as-is when no entry exists
        text!("Hello, World!"),
        // Reactive placeholder captured from scope
        text!("Hello, {name}"),
        // Explicit alias when the local variable name differs from the slot key
        text!("Hello, {who}", who = name.clone()),
        // Pluralization: {#count} marks the plural source
        text!("I have {#count} apple"),
        // Context disambiguation
        text!("Right" @ "direction"),
    ))
}
```

Translations live in TOML files under `i18n/`:

```toml
# i18n/en.toml
"Hello, World!" = "Hello, World!"
"I have {#count} apple" = { one = "I have {count} apple", other = "I have {count} apples" }

# i18n/zh.toml
"Hello, World!" = "你好，世界！"
"I have {#count} apple" = { other = "我有{count}个苹果" }

# i18n/ja.toml
"Hello, World!" = "こんにちは、世界！"
"I have {#count} apple" = { other = "りんごが{count}個あります" }

# i18n/ko.toml
"Hello, World!" = "안녕하세요, 세계!"
"I have {#count} apple" = { other = "사과가 {count}개 있습니다" }
```

Format specifiers like `{blur:.1}` work inside placeholders. `text("...")` with a string literal also resolves through the catalog at runtime, whereas `text(String)` and `text(Str)` render verbatim. See [Internationalization](../06-advanced/06-i18n.md) for catalog structure and locale resolution.

## `#[derive(Project)]`

Passing a whole `Binding<Struct>` down to child controls forces every child to know about the parent type. `Project` splits a struct or tuple binding into per-field lenses built on `Binding::field`:

```rust
use waterui::prelude::*;

#[derive(Clone, Project)]
struct Person {
    name: String,
    age: u32,
}

let person = Binding::container(Person {
    name: "Alice".to_string(),
    age: 30,
});

let projected = person.project(); // PersonProjected
projected.name.set_from("Bob");
projected.age.set(31);

assert_eq!(person.snapshot().name, "Bob");
assert_eq!(person.snapshot().age, 31);
```

For a struct with named fields, `#[derive(Project)]` generates `<Name>Projected` with the same visibility as the struct, and each projected field keeps the visibility of its source field so private fields remain private outside their module. A tuple struct projects to a tuple of bindings and a unit struct to `()`; enums and unions are rejected. Tuples of two to fourteen elements implement `Project` directly:

```rust
use waterui::prelude::*;

let pair = Binding::container((42_i32, "hello".to_string()));
let (num, label) = pair.project();

num.set(100);
label.set_from("world");
assert_eq!(pair.snapshot().0, 100);
assert_eq!(pair.snapshot().1, "world");
```

Because `Project` uses `Binding::field`, reading one projected field borrows from the source without cloning sibling fields, and writing to one field mutates it in place and tags the notification with its field index so watchers of sibling fields are skipped. Whole-value writes to the parent binding (`person.set(...)`) still reach every field. `#[form]` derives `Project` automatically; see [Forms](../03-ui/04-forms.md).

## Reactive collections

For a sequence whose membership changes at runtime (todos, chat messages, search results), `Binding<Vec<T>>` is the wrong tool. It reports only that the vector changed, not which rows moved, arrived, or left, so containers have to rebuild everything.

`BindingList<T>` (in `waterui::prelude::*`, defined at `waterui::reactive::collection::BindingList`) is a reactive sequence that emits identity-aware change patches. Items implement `Identifiable` (both the trait and derive macro are in the prelude): mark one field with `#[id]`, using any `Ord + Clone` key type:

```rust
use waterui::prelude::*;

#[derive(Clone, PartialEq, Identifiable)]
struct Message {
    #[id]
    id: u64,
    text: Str,
}

let message = |id: u64, text: &'static str| Message { id, text: Str::from(text) };

let mut messages = BindingList::from(vec![message(1, "first")]);
messages.insert(0, message(0, "zeroth"));
messages.extend([message(2, "second"), message(3, "third")]);
messages.move_item(0, 1);

assert_eq!(messages.position(&0), Some(1));

let removed = messages.remove(0);
let last = messages.pop();
assert_eq!(removed.id, 1);
assert_eq!(last.map(|m| m.id), Some(3));

messages.update(0, |m| m.text = Str::from("edited"));
messages.sort_by_key(|m| std::cmp::Reverse(m.id));

// Swap the whole list in one id-diffed update
let previous = messages.replace(vec![message(9, "fresh"), message(0, "edited")]);
assert_eq!(previous.len(), 2);

// CollectionExt (in the prelude) provides reactive length and emptiness signals
let count = messages.len_signal();
let empty = messages.is_empty_signal();
assert_eq!(count.snapshot(), 2);
assert!(!empty.snapshot());

let rows: Vec<Message> = messages.snapshot();
assert_eq!(rows.len(), 2);
```

`BindingList<T>` is reference-counted: clones share the same list, and mutators take `&mut self` so a handler can take `State(mut messages): State<BindingList<Message>>` and mutate its own clone. `replace` aligns old and new snapshots by id and requires `PartialEq`, reporting surviving items that changed as in-place updates rather than remove-plus-insert pairs. The underlying `Collection` trait (`waterui::reactive::collection::Collection`) also supports range-scoped watching (`messages.watch(1..4, |ctx, change| ...)`), which virtualized lists use to observe only the visible window.

### Rendering with `VStack::for_each`, `List::for_each`, and `ElementBindings`

`ForEach` implements `Views` (a collection of views), not `View`, so a container must consume it. `VStack::for_each` and `HStack::for_each` virtualize automatically when placed inside a co-axial `ScrollView` (`scroll` or `scroll_horizontal`) and materialize eagerly outside one (or when `.eager()` is called). For platform-styled scrolling lists, use `List::for_each` (covered in [Lists](../03-ui/05-lists.md)).

When rows edit their own fields, call `todos.bindings()` to get an `ElementBindings<TodoItem>` (in the prelude). Each item arrives as a two-way `Binding<TodoItem>` tracked by id: projecting its fields and mutating one row updates only that row's watchers without emitting a structural list change or rebuilding sibling rows:

```rust
use waterui::prelude::*;

#[derive(Clone, Identifiable, Project)]
struct TodoItem {
    #[id]
    id: u64,
    title: Str,
    completed: bool,
}

fn todo_list(todos: BindingList<TodoItem>) -> impl View {
    scroll(VStack::for_each(todos.bindings(), |item: Binding<TodoItem>| {
        let fields = item.project();
        hstack((
            text(fields.title),
            spacer(),
            toggle("Completed", &fields.completed),
        ))
    }))
}
```

You can also store a `Binding` directly inside a row struct and pass `todos` itself to `VStack::for_each` or `List::for_each`; `todos.bindings()` lets the data model stay plain values while still giving every row fine-grained two-way bindings.

### Derived row sets

A filtered, sorted, or joined sequence is not a `BindingList`. Wrap any `Signal<Output = Vec<T>>` of `Identifiable + PartialEq` items in `SignalCollection` (in the prelude), which diffs each new snapshot against the previous one by id:

```rust
use waterui::prelude::*;

#[derive(Clone, PartialEq, Identifiable)]
struct Mail {
    #[id]
    id: u64,
    subject: Str,
}

fn inbox(messages: Binding<Vec<Mail>>, query: Binding<Str>) -> impl View {
    let visible = SignalCollection::new(messages.zip(&query).map(|(all, q)| {
        all.into_iter()
            .filter(|m| m.subject.contains(q.as_str()))
            .collect::<Vec<_>>()
    }));

    List::for_each(visible, |mail| text(mail.subject))
}
```

### Fixed sets

A fixed, known set needs no `BindingList`. An array (`[T; N]`), `&'static [T]`, `Rc<[T]>`, or `Box<[T]>` works directly with `VStack::for_each`, `List::for_each`, and `ForEach::new`, identified by index. When plain values such as tag strings are their own identity in a `BindingList`, wrap them in `SelfId` (`BindingList<SelfId<String>>`), or derive an id from a closure with `UseId` and `.use_id(...)` (`waterui::reactive::{SelfId, UseId}`):

```rust
use waterui::prelude::*;

let names = VStack::for_each(["First", "Second"], |name| text(name));

// A fixed group of different view types is just a tuple stack
let screen = vstack((text("Header"), text("Body"), text("Footer")));
```

## Reacting to changes

A side effect outside the view tree (logging, analytics, disk persistence) registers a watcher. Subscriptions live as long as their guard, and locals in a view body drop when the body returns, so tie the guard to the view with `.retain(guard)`:

```rust
use waterui::log::debug;
use waterui::prelude::*;

fn my_view(count: Binding<i32>) -> impl View {
    let guard = count.watch(|ctx| {
        debug!("count is now {}", ctx.into_value());
    });

    text!("Count: {count}").retain(guard)
}
```

Forgetting `.retain()` unsubscribes the watcher immediately and the callback never runs. Emit diagnostics through `waterui::log` (the re-export of `tracing`), never `println!`.

When a view reacts directly to a signal changing, `.on_change(&signal, handler)` manages the guard for you and collapses consecutive equal values. The new value arrives as the first parameter by value, followed by any environment extractors:

```rust
use waterui::prelude::*;

fn mirrored(selection: Binding<i32>, last_seen: Binding<i32>) -> impl View {
    text!("{selection}")
        .on_change(
            &selection,
            |value: i32, State(last_seen): State<Binding<i32>>| {
                last_seen.set(value);
            },
        )
        .state(&last_seen)
}
```

## When the view's shape changes

Everything above updates values or row membership in place. Occasionally the semantic structure itself must change (for instance, swapping a loading indicator for a detail form). That is what `watch` (`Dynamic::watch` under an associated name) is for:

```rust
use waterui::prelude::*;

#[derive(Clone, PartialEq)]
enum Phase {
    Loading,
    Ready,
}

fn screen(phase: Binding<Phase>) -> impl View {
    watch(phase, |phase| match phase {
        Phase::Loading => OneOf2::A(loading()),
        Phase::Ready => OneOf2::B(text("Ready")),
    })
}
```

The closure receives the value by move and must return one uniform type. Use `OneOf2`..`OneOf8` when the arms are a fixed set of distinct view types so dispatch stays static, or `AnyView::new(...)` when the set of types is open.

`watch` replaces its entire child subtree and discards all state owned below it (focus, scroll position, local bindings). Reaching for `watch` to update a label, a style property, or a list is the most expensive mistake you can make in WaterUI. Check these alternatives first:

| You want to update | Use instead of `watch` |
|--------------------|------------------------|
| Text content | `text!("{status}")` |
| A view property | Pass the signal to the modifier, e.g. `.opacity(fade)` or `.blur(radius)` |
| Collection membership | `VStack::for_each`, `List::for_each`, or `SignalCollection` |
| A reactive boolean branch | `when(...)` or `.visible(...)` (see [Conditional views](../03-ui/06-conditional.md)) |

The other structural tool is a handler-driven swap via `Dynamic::<V>::new()`, which returns a `(DynamicHandler<V>, Dynamic<V>)` pair. `DynamicHandler<V>` is `#[state]`-marked, so `.state(&handler)` injects it and a handler parameter extracts `DynamicHandler<V>` bare:

```rust
use waterui::prelude::*;
use waterui::text::Text;

fn swappable() -> impl View {
    let (handler, slot) = Dynamic::<Text>::new();
    handler.set(text("Initial"));

    let swap = button("Swap")
        .action(|target: DynamicHandler<Text>| target.set(text("Swapped")))
        .state(&handler);

    vstack((swap, slot))
}
```

Keep reactive properties outside the swap (apply `.blur(blur.clone())` to `slot` rather than baking a snapshot into each replacement) so sliders and animations keep updating in place.

## Updating from another thread

`Binding<T>` is `!Send` and `!Sync`. To drive UI state from a worker thread or multi-threaded async task, create a mailbox on the UI thread. The mailbox owns a local task that applies queued jobs sequentially on the UI thread, while the `BindingMailbox<T>` handle itself is `Send`:

```rust
use waterui::prelude::*;
use waterui::task::spawn;

fn count_in_background(count: &Binding<i32>) {
    let mailbox = count.mailbox();

    spawn(async move {
        let current = mailbox.snapshot().await;
        mailbox.set(current + 1).await;

        // Enqueue a mutation without awaiting a reply
        mailbox.handle(|binding| binding.add_assign(10));
    })
    .detach();
}

fn blink_from_thread(flag: &Binding<bool>) {
    let mailbox = flag.mailbox();

    std::thread::spawn(move || {
        mailbox.handle(|binding| binding.toggle());
    });
}
```

- `handle(job)` enqueues a `Send` closure taking `&mut Binding<T>` and returns immediately.
- `snapshot()` and `set(value)` are async and await completion on the UI thread. `snapshot_as::<T2>()` converts via `From` before crossing the channel, which lets a `Binding<Str>` cross an `await` as an owned `String`.
- The receiving task holds its own clone of the binding and exits once all mailbox handles drop; calling `handle`, `snapshot`, or `set` after the executor stops panics.
- Create the mailbox on the UI thread after mounting (inside a handler, `.task(...)`, or `.on_appear(...)`) because it spawns its loop on that thread's local executor. Use `mailbox_with_executor` when supplying an explicit `LocalExecutor`.

Run CPU-bound work on background threads and send results back to the UI thread through a mailbox.

Next: [The Environment](03-environment.md), which shares themes, locales, and services across the view tree without threading parameters through every function.
