# Lists and collections

> **In this chapter, you will:**
> - Render identity-keyed collections lazily with `List::for_each`, `BindingList`, and `#[derive(Identifiable)]`
> - Compose sectioned, collapsible, and heterogeneous lists with `List::content`, `Section`, `row`, and `detail_row`
> - Handle typed row selection, identity-based delete and reorder, list presentation styles, and programmatic scrolling
> - Build virtualized stacks without list chrome using `scroll(VStack::for_each(...))`
> - Present multi-column data with `Table` and expandable panels with `Disclosure`

Runtime collections grow, shrink, and reorder dynamically, so they cannot be expressed as fixed tuples of views. WaterUI provides two list builders: `List::for_each` renders an identity-keyed collection lazily, and `List::content` composes structured sections mixing static rows and dynamic `ForEach` parts. Both produce a `List` view realized natively on each platform, with appearance controlled by `ListStyle`.

![WaterUI list preview with section headers rows detail rows and footer](../assets/visuals/03-ui/lists-sections-sample.png)

*A Hydrolysis preview of sectioned WaterUI lists. [Example source](https://github.com/water-rs/book/tree/main/examples/book-visuals).*

## A first dynamic list

`List::for_each` takes a collection and a closure returning any `View` per element. `List`, `BindingList`, and `Identifiable` are all in `waterui::prelude`:

```rust
use waterui::prelude::*;

#[derive(Clone, PartialEq, Identifiable)]
struct Todo {
    #[id]
    id: u64,
    title: Str,
    done: bool,
}

fn todo_list() -> impl View {
    let todos = BindingList::from(vec![
        Todo { id: 1, title: "Buy milk".into(), done: false },
        Todo { id: 2, title: "Write docs".into(), done: true },
    ]);

    List::for_each(todos, |todo| {
        hstack((
            text(todo.title),
            spacer(),
            text(if todo.done { "Done" } else { "Pending" }),
        ))
    })
}
```

`List` is lazy: backends realize only rows near the visible viewport, even after jumping halfway through a hundred-thousand-row collection. Because the row closure runs again whenever a row scrolls back into view, keep it fast and move heavy computation into a `Computed` or an async task.

A fixed set of items needs no reactive collection. An array or `&'static` slice works directly and identifies each row by index:

```rust
use waterui::prelude::*;

fn fruit() -> impl View {
    List::for_each(["Apple", "Banana", "Cherry"], |name| text(name))
}
```

> **Prefer arrays for fixed collections.** Reach for `Vec<T>` only when length is determined at runtime or an API requires it, and keep in mind that `Vec<T>` identifies rows by `Identifiable::Id` rather than index.

## Identity

Reactive collections diff membership by item id so insertions, removals, and moves leave sibling rows untouched. Derive `Identifiable` on any struct (named or tuple) and mark exactly one `Ord + Clone` field with `#[id]`:

```rust
use waterui::prelude::*;

#[derive(Clone, Identifiable)]
struct Contact {
    #[id]
    id: u64,
    name: String,
}

#[derive(Clone, Copy, Identifiable)]
struct ContactId(#[id] u64);
```

For an enum row type, implement `Identifiable` by hand (`type Id; fn id(&self) -> Self::Id`) keeping variant id ranges disjoint.

> **Warning:** Item identity must remain stable. Changing an item's id causes the framework to treat it as a removal plus an insertion, discarding row view state instead of updating it in place.

## Reactive collections

Use `BindingList<T>` (in the prelude) for mutable collections. Every mutation emits fine-grained membership patches keyed by id:

```rust
use waterui::prelude::*;

#[derive(Clone, PartialEq, Identifiable)]
struct Todo {
    #[id]
    id: u64,
    title: String,
}

fn seed() {
    // Bulk-seed in one move rather than a push loop.
    let mut items = BindingList::from(vec![Todo { id: 1, title: "Buy milk".into() }]);

    items.push(Todo { id: 2, title: "Write docs".into() });
    items.insert(0, Todo { id: 3, title: "Urgent".into() });
    let _removed = items.remove(0);

    // One diffed update instead of N mutations; returns the previous items.
    let _old = items.replace(vec![Todo { id: 4, title: "Ship it".into() }]);
}
```

Mutators take `&mut self` and clones share the same backing store, so a handler mutates its own clone. `.snapshot()` reads a `Vec<T>` without subscribing, `.position(&id)` finds an item's current index by id, `.move_item(from, to)` reorders in place, and `.replace(vec)` diffs by id (using `PartialEq` to detect in-place updates).

When rows edit individual fields in place, pass `todos.bindings()` to `List::for_each`. It yields a `Binding<T>` per element so mutating a projected field updates only that row without rebuilding it:

```rust
use waterui::prelude::*;

#[derive(Clone, Project, Identifiable)]
struct TaskItem {
    #[id]
    id: u64,
    title: Str,
    done: bool,
}

fn editable_tasks(tasks: &BindingList<TaskItem>) -> impl View {
    List::for_each(tasks.bindings(), |task: Binding<TaskItem>| {
        let fields = task.project();
        toggle(text!("{title}", title = fields.title), &fields.done)
    })
}
```

Never wrap a `Vec` signal in `watch` to rebuild a list or stack: `watch` discards the whole subtree on every change. For filtered or sorted derived row sets, wrap the derived signal in `SignalCollection` (in the prelude) and hand it to `List::for_each`; see [Reactive state](../02-core/02-reactive.md).

## Sectioned and heterogeneous lists

When a list needs section headers, footers, collapsible groups, or mixed row shapes, use `List::content` with `Section`. `waterui::component::list::row` (not in the prelude) and `detail_row` (in the prelude) build standard two-part rows and sit directly inside `List::content`:

```rust
use waterui::component::list::row;
use waterui::prelude::*;

fn settings(status: &Binding<Str>, endpoint: &Binding<Str>) -> impl View {
    List::content((
        Section::new("Connection").content((
            row("Status", status.clone()),
            row("Endpoint", endpoint.clone()),
        )),
        Section::new("Activity")
            .footer("Updated every poll")
            .content((
                row("Polls", "128"),
                detail_row("Last error", "connection reset by peer"),
            )),
    ))
}
```

`ListContent` is a closed trait implemented for `Row`, static view builders (`|| view`), either of those tagged with `.tag(value)`, `ForEach`, `Section<C>`, tuples up to 15 elements, arrays, `Vec<T>`, `Option<T>`, and `()`.

Keep two rules in mind:

- Static custom rows are builders, not pre-built views: write `|| text("...")` so the list can re-realize the row whenever it scrolls back into view.
- Sections cannot nest. A `Section` is valid inside `List::content`, not inside another `Section`.

A section can mix static rows with a dynamic `ForEach`, and chaining `.expanded(&Binding<bool>)` makes the section collapsible with a native disclosure control on its header:

```rust
use waterui::prelude::*;

#[derive(Clone, PartialEq, Identifiable)]
struct Entry {
    #[id]
    id: u64,
    title: Str,
}

fn journal(today: BindingList<Entry>, show_today: &Binding<bool>) -> impl View {
    List::content((
        Section::new("Today")
            .expanded(show_today)
            .content(ForEach::new(today, |entry: Entry| text(entry.title))),
        Section::unlabeled().content(|| text("End of journal")),
    ))
}
```

Collapsing a section hides its rows and footer while keeping row tags and list selection intact. External writes to the `Binding<bool>` expand or collapse the section directly. When a section's dynamic `ForEach` becomes empty, the list omits its header and footer automatically until rows return.

### Rows, insets, and list styles

`row(label, value)` places label and value on one line; `detail_row(label, value)` stacks the value below the label at full width. Both return a `Row` with `.detail()`, `.inline()`, `.value_color(color)`, `.deletable(bool)`, `.on_delete(handler)`, and `.tag(value)`. Labels take `IntoLabel` and values take `IntoText`, so string literals localize and bindings update in place.

Customize individual rows with `ViewExt::list_row_insets(EdgeInsets)` and `ViewExt::list_row_deletable(impl IntoSignal<bool>)`, and set a minimum row-height floor for descendant lists with `ViewExt::list_min_row_height(points)` (`0.0` sizes rows strictly to their content plus insets):

```rust
use waterui::prelude::*;

fn log() -> impl View {
    List::content((
        || text("Alice joined the group").list_row_insets(EdgeInsets::all(4.0)),
        || text("Hello"),
    ))
    .list_min_row_height(0.0)
}
```

Select a list's presentation with `.style(ListStyle::...)` on `List`, or scope a default across a subtree with `ViewExt::list_style(ListStyle::...)`:

| `ListStyle` | Presentation |
|---|---|
| `Automatic` | Platform default; resolves to `Sidebar` inside a `NavigationSplitView` sidebar |
| `Plain` | Edge-to-edge rows without grouped cards |
| `Inset` | Horizontally inset rows without carded section containers |
| `InsetGrouped` | Rounded, horizontally inset section cards |
| `Grouped` | Full-width grouped section bands |
| `Sidebar` | Compact navigation sidebar chrome with pill selection |

### Swipe actions

`.swipe_actions(edge, actions)` attaches actions a swipe reveals on the `SwipeEdge::Leading` or `SwipeEdge::Trailing` (default) edge of a row — on Apple and Hydrolysis. Build each with `swipe_action(label, handler)` and refine it with `.icon(view)`, `.tint(color)`, `.destructive()`, `.enabled(signal)`, or `.disabled(signal)`; pass a single action, an array or `Vec`, a reactive `Computed<Vec<SwipeAction>>`, or `SwipeActions::new(actions).allows_full_swipe(signal)` to control whether a full swipe fires the first enabled action:

```rust
use waterui::prelude::*;

#[derive(Clone, PartialEq, Identifiable)]
struct Email {
    #[id]
    id: u64,
    subject: Str,
}

fn inbox(emails: BindingList<Email>) -> impl View {
    List::for_each(emails, |email| {
        text(email.subject)
            .swipe_actions(
                SwipeEdge::Leading,
                swipe_action("Pin", || {}).tint(Srgb::from_hex("#F59E0B")),
            )
            .swipe_actions(
                SwipeEdge::Trailing,
                SwipeActions::new([
                    swipe_action("Archive", || {}),
                    swipe_action("Delete", || {}).destructive(),
                ]),
            )
    })
}
```

Chaining leading and trailing `.swipe_actions(...)` combines both edges on the same row; `Row::swipe_actions` does the same for a static `row(...)` inside `List::content`. Custom trailing actions replace the built-in swipe-to-delete on that row, while leading actions leave it intact. Enabled actions also surface as accessibility custom actions on the row.

## Selection

Selection lives on the list and stores your own value type (`T: Ord + Clone`), never raw row indices. Call `.selection(&Binding<Option<T>>)` for single selection or `.multi_selection(&Binding<BTreeSet<T>>)` for multi-selection (at most one mode per list; a later call replaces an earlier one).

- A `ForEach` row (in `List::for_each` or inside `List::content`) is selected by its collection id (or index for arrays and static slices).
- A static row inside `List::content` is selected by its `.tag(value)`; untagged static rows are not selectable.

```rust
use waterui::component::list::row;
use waterui::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Mailbox {
    Inbox,
    Archive,
}

fn mailboxes() -> impl View {
    let selection = binding(Some(Mailbox::Inbox));

    List::content(Section::new("Mailboxes").content((
        (|| text("Inbox")).tag(Mailbox::Inbox),
        row("Archive", "12").tag(Mailbox::Archive),
        row("Storage", "3 GB"),
    )))
    .style(ListStyle::Sidebar)
    .selection(&selection)
}
```

Every selectable row in a list must share the same selection type; mismatches fail at compile time, as does attaching `.selection(...)` to a `List::content` with zero tagged rows. A row whose content has `.disabled(true)` is inert to selection across pointer, keyboard, and accessibility input.

## Editing: delete and reorder

`.editing(signal)`, `.on_delete(handler)`, and `.on_move(handler)` enable row deletion and drag reordering. Handlers extract `ListDelete<Id>` and `ListMove<Id>` (imported from `waterui::component::list`), keyed by your item's own identity rather than flat list indices:

```rust
use waterui::component::list::{ListDelete, ListMove};
use waterui::prelude::*;

#[derive(Clone, PartialEq, Identifiable)]
struct Contact {
    #[id]
    id: u64,
}

fn editable(contacts: BindingList<Contact>, editing: &Binding<bool>) -> impl View {
    List::for_each(contacts.clone(), |contact| text(contact.id.to_string()))
        .editing(editing.clone())
        .on_delete(
            |State(mut contacts): State<BindingList<Contact>>, ListDelete(id): ListDelete<u64>| {
                if let Some(index) = contacts.position(&id) {
                    let _ = contacts.remove(index);
                }
            },
        )
        .on_move(
            |State(mut contacts): State<BindingList<Contact>>,
             ListMove(movement): ListMove<u64>| {
                contacts.move_item(movement.from(), movement.to());
            },
        )
        .state(&contacts)
}
```

`ListDelete<Id>(id)` carries the deleted item's id. `ListMove<Id>(movement)` exposes `.id()`, `.target()` (the item occupying the destination slot before the move), and part-local `.from()` and post-removal `.to()` indices that feed directly into `BindingList::move_item`.

Inside `List::content`, attach `.on_delete` and `.on_move` directly to each `ForEach` (via `ForEachExt`, in the prelude) or `.on_delete` to an individual `Row`; moves always stay inside their owning part. Opt a single row out of deletion with `.list_row_deletable(false)` (or `Row::deletable(false)`).

## Programmatic scrolling

`List` pairs with `ScrollController<Id>` targeting row identities (the `Identifiable::Id` of a `ForEach` item or the `.tag(id)` of a static row). `ScrollView` accepts either `ScrollController<Point>` for coordinates or `ScrollController<Id>` to jump to a row inside a descendant `VStack::for_each` or `HStack::for_each`:

```rust
use waterui::prelude::*;

#[derive(Clone, PartialEq, Identifiable)]
struct Entry {
    #[id]
    id: u64,
}

fn jump_list() -> impl View {
    let entries = BindingList::from((0..100_000_u64).map(|id| Entry { id }).collect::<Vec<_>>());
    let scroll_to = ScrollController::<u64>::new(0);

    vstack((
        hstack((
            button("Jump to 50,000").action({
                let scroll_to = scroll_to.clone();
                move || scroll_to.scroll_to(50_000)
            }),
            button("Glide to top").action({
                let scroll_to = scroll_to.clone();
                move || scroll_to.animate_to(0, Animation::default())
            }),
        )),
        List::for_each(entries, |entry| text(entry.id.to_string())).scroll_controller(&scroll_to),
    ))
}
```

`scroll_to` jumps directly without materializing skipped rows. `animate_to` glides along the supplied animation; on lists and virtualized stacks, requests more than 100 items away jump to within 100 items first and animate only the final stretch.

For coordinate scrolling on a `ScrollView`, pass a `ScrollController<Point>`:

```rust
use waterui::prelude::*;

fn scrolled_content(body: impl View) -> impl View {
    let viewport = ScrollController::new(Point::zero());

    vstack((
        button("Back to top").action({
            let viewport = viewport.clone();
            move || viewport.scroll_to(Point::zero())
        }),
        scroll(body).scroll_controller(&viewport),
    ))
}
```

## Virtualized stacks without list chrome

When you want lazy scrolling without list selection, editing, or section chrome, put `VStack::for_each` or `HStack::for_each` inside a matching `ScrollView` (`scroll` or `scroll_horizontal`). The stack virtualizes along the scroll axis and keeps standard stack modifiers like `.spacing(...)` and `.leading()`. `Grid::for_each` virtualizes by row inside a vertical `scroll(..)` or `scroll_both(..)` the same way (see [the layout chapter](02-layout.md#grid)). Chain `.eager()` if you want every child materialized up front:

```rust
use waterui::prelude::*;

fn gallery() -> impl View {
    scroll_horizontal(
        HStack::for_each(["First", "Second", "Third"], |caption| {
            text(caption).padding()
        })
        .spacing(12.0),
    )
}
```

A small static group of views needs no virtualization; a plain `vstack` or `hstack` is simpler.

## Tables

`Table` displays multi-column, row-major data over any identifiable `Collection`, with arbitrary views in every cell. `Table`, `TableColumn`, `TableSort`, `SortDirection`, `table`, and `col` are all in the prelude. Chain `.selection(...)` or `.multi_selection(...)` to bind row selection by `C::Id`, and `.sort_order(&Binding<Option<TableSort<K>>>)` when at least one column is marked `.sortable(key)`:

```rust
use waterui::prelude::*;

#[derive(Clone, Identifiable)]
struct Person {
    #[id]
    id: u64,
    name: &'static str,
    role: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RosterSort {
    Name,
}

fn roster(
    people: BindingList<Person>,
    selected: &Binding<Option<u64>>,
    sort_order: &Binding<Option<TableSort<RosterSort>>>,
) -> impl View {
    Table::new(
        people,
        (
            col("Name", |p: &Person| text(p.name)).sortable(RosterSort::Name),
            col("Role", |p: &Person| text(p.role)),
        ),
    )
    .selection(selected)
    .sort_order(sort_order)
}
```

Columns can be passed as a tuple (allowing different cell view types per column), an array, or a `Vec`.

## Disclosure

`disclosure(header, || content)` (or `Disclosure::new`, both in the prelude) renders a focusable header with a platform disclosure indicator that expands to show content. The content closure runs lazily when expanded, so state that must survive collapsing should live in a `Binding` owned outside. Chain `.expanded(&Binding<bool>)` to control or observe expansion externally:

```rust
use waterui::prelude::*;

fn advanced(open: &Binding<bool>) -> impl View {
    disclosure("Advanced options", || text("Only built once expanded")).expanded(open)
}
```

## Choosing between the surfaces

| You have | Use |
|---|---|
| An identity-keyed collection that changes at runtime | `List::for_each` over a `BindingList` |
| Mixed rows, headers, footers, collapsible groups, or tagged selection | `List::content` with `Section` and `row` |
| A long scrollable sequence with no list chrome | `scroll(VStack::for_each(...))` or `scroll_horizontal(HStack::for_each(...))` |
| Multi-column structured records with sorting or selection | `Table` |
| One expandable block outside a list | `disclosure` |
| A small fixed set of views | `vstack` or `hstack` |

Next, [Conditional rendering](06-conditional.md) covers swapping between views based on reactive state, such as replacing a loading spinner with loaded content.
