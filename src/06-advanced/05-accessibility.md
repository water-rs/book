# Accessibility

> **In this chapter, you will:**
> - Rely on mandatory control labels and hide them visually with `.hide_label()` or `.icon_only()` without losing spoken text
> - Describe views with `a11y_label`, `a11y_value`, `a11y_hint`, `a11y_role`, `a11y_state`, and `a11y_children`
> - Announce dynamic updates with live regions (`.a11y_live`) and `AccessibilityAnnouncer`
> - Expose custom rotor actions (`.a11y_action`) and adjustable controls (`.a11y_adjustable`)
> - Honor `ReduceMotion` and verify accessibility semantics in UI tests

WaterUI builds accessibility into its constructors instead of treating it as a
post-hoc lint pass. Every interactive control requires a label in its signature,
so the default code path already produces named nodes in the accessibility tree.
The remaining work is what the type system cannot infer: describing custom
composites, grouping child labels, announcing status changes, and hiding purely
decorative visuals.

The metadata types live in `waterui::accessibility` (with `LiveRegion` and
`AccessibilityAnnouncer` re-exported in the prelude); the view modifiers live on
`ViewExt` and begin with `a11y_`.

## Labels are mandatory, visibility is not

`button`, `slider`, `stepper`, `toggle`, and `field` all take an
`impl IntoLabel` as their first argument. Screen readers, voice control, switch
control, and command palettes read that label, so a control cannot accidentally
ship as an anonymous widget.

Whether the label is drawn on screen is a separate presentation decision.
`.hide_label()` collapses the rendered label to zero size while keeping its
semantic text in the accessibility tree:

```rust
use waterui::prelude::*;

fn playback_position(progress: &Binding<f64>) -> impl View {
    // Announced as "Playback position"; nothing is drawn next to the track.
    slider("Playback position", progress).hide_label()
}
```

`.hide_label()` is shorthand for `.label_style(LabelDisplayMode::Hidden)`.
`LabelDisplayMode` has five variants: `Automatic` (default), `TitleAndIcon`,
`TitleOnly`, `IconOnly`, and `Hidden`. None of them removes the semantic text.
Install a `LabelDisplayMode` with `.install(...)` to apply one mode across an
entire subtree.

### Icon-only controls

An icon-only button is a display mode, not a label-less button:

```rust
use waterui::prelude::*;

fn search_button() -> impl View {
    // Still announced as "Search".
    button(label("Search").icon(text("?")).icon_only()).action(|| {})
}
```

`Label::icon` takes any `View + Clone`, including portable icons from
`waterui-icons-lucide` or `waterui-icons-material-icon`, or Apple-only
`SfSymbol` icons when targeting Apple platforms (see
[Icons](../03-ui/12-icons.md)).

### When visible content differs from spoken text

`Label::new(semantic_text, content)` separates what assistive technology speaks
from what the control draws, taking the spoken text and a view builder closure:

```rust
use waterui::prelude::*;

fn account_button() -> impl View {
    let verified = Label::new(
        "Account, verified",
        || hstack((text("Account"), text("✓"))),
    );

    button(verified).action(|| {})
}
```

A `Label::new` label owns its own layout, so text-label builders (`.icon()`,
`.leading()`, `.trailing()`, `.spacing()`, `.font()`) trigger a contract
violation when called on it (panicking in debug builds, logging and ignoring in
release); arrange those inside the builder closure instead.

## Describing any view

Five core modifiers attach semantic identity and content to any view without
rebuilding its subtree:

| Modifier | Argument | Meaning |
|---|---|---|
| `a11y_label` | `impl IntoText` | What the view is (name) |
| `a11y_value` | `impl IntoText` | What the view currently says, announced after the label |
| `a11y_hint` | `impl IntoText` | What happens when the user activates the view, announced last |
| `a11y_id` | `impl Into<Str>` | Constant automation key for UI tests; never spoken |
| `a11y_role` | `AccessibilityRole` | Semantic kind of element |

Because `a11y_label`, `a11y_value`, and `a11y_hint` all accept `impl IntoText`,
string literals automatically resolve through the active translation catalog in
`Environment`, and arbitrary `Str` or `Text` signals stay current reactively:

```rust
use waterui::prelude::*;

fn inbox(unread: &Binding<i32>) -> impl View {
    let label = unread.map(|count| Str::from(format!("{count} unread messages")));

    button("Inbox")
        .action(|| {})
        .a11y_label(label)
        .a11y_hint("Opens your inbox")
}
```

Keep labels concise and omit role prefixes like `"Button:"`; assistive
technology reads the role itself.

Use `a11y_value` for the node's own data channel so naming a widget does not
discard what it reports: a chart can carry `.a11y_label("Weekly revenue")`
alongside `.a11y_value("Up 12 percent on last week")`, and math views publish
spoken mathematics through the value channel.

`a11y_id` is intentionally a plain string rather than a signal: an automation
key that mutates with state breaks test queries. It feeds `waterui-testing`
selectors, `XCUITest`, and Android `UiAutomator`:

```rust
use waterui::prelude::*;

fn submit() -> impl View {
    button("Submit").action(|| {}).a11y_id("login.submit")
}
```

## Roles

`AccessibilityRole` tells assistive technology what kind of element a view is
and which navigation shortcuts apply. Built-in controls set their own roles;
assign one explicitly on custom composites. The enum is `#[non_exhaustive]`:

| Category | Roles |
|---|---|
| Interactive | `Button`, `Link`, `Checkbox`, `RadioButton`, `Switch`, `Slider` |
| Content | `Text`, `Image`, `Header`, `Heading(u8)` (`1..=6`), `Footer`, `Article`, `ProgressBar` |
| Landmarks | `Navigation`, `Main`, `Search` |
| Structure | `Section`, `Group`, `Dialog` |
| Live notifications | `Status`, `Alert` |
| Collections | `List`, `ListItem`, `Tab`, `TabList`, `TabPanel` |
| Menus | `Menu`, `MenuItem`, `MenuBar`, `MenuItemCheckbox`, `MenuItemRadio` |
| Choice | `Combobox`, `Option` |

A sidebar built from stacks and buttons does not automatically declare itself as
navigation:

```rust
use waterui::accessibility::AccessibilityRole;
use waterui::prelude::*;

fn sidebar() -> impl View {
    vstack((
        text("Menu").headline(),
        button("Home").action(|| {}),
        button("Settings").action(|| {}),
    ))
    .a11y_role(AccessibilityRole::Navigation)
    .a11y_label("Main navigation")
}
```

Use `AccessibilityRole::Status` for non-modal status indicators (save banners,
snackbars) and `AccessibilityRole::Alert` for urgent errors that need immediate
attention.

## States

`AccessibilityState` carries dynamic semantic flags. Every field is optional
internally: any field left unset inherits from enclosing scopes, so nested
state modifiers combine field by field instead of clobbering each other.

| Builder method | Meaning |
|---|---|
| `disabled(bool)` | Visible but not interactive |
| `selected(bool)` | Currently selected within its group |
| `checked(bool)` | Checked or unchecked state for checkable controls |
| `mixed()` | Indeterminate / mixed state for a tri-state checkbox |
| `expanded(bool)` | Expanded or collapsed disclosure state |
| `busy(bool)` | Loading or processing |
| `hidden(bool)` | Hidden from assistive technology |
| `invalid(Option<impl Into<Str>>)` | Validation error (`Some("msg")`) or explicitly valid (`None`) |

Attach either a static `AccessibilityState` or a reactive signal of one through
`.a11y_state(...)` (which accepts `impl IntoSignal<AccessibilityState>`):

```rust
use waterui::accessibility::AccessibilityState;
use waterui::prelude::*;

fn disclosure_region(expanded: &Binding<bool>, content: impl View) -> impl View {
    let state = expanded.map(|open| AccessibilityState::new().expanded(open));
    content.a11y_state(state)
}
```

Higher-level modifiers update accessibility state automatically alongside
visual and interaction behavior:

| Modifier | Visual and hit-testing effect | Accessibility effect |
|---|---|---|
| `.disabled(signal)` | Disables the subtree visually and blocks hit testing | Reports disabled; nested scopes OR-combine so an inner control cannot re-enable a disabled ancestor |
| `.visible(signal)` | Hides the view visually and blocks hit testing | Sets `hidden` in the accessibility tree |
| `.selected(signal)` | Sets `InteractionState::SELECTED` on the modified control | Reports selected without cascading into child controls |

## Live regions and announcements

Dynamic updates (a form validation error, a background save completing, a
filtered result count) often happen away from the user's current focus. WaterUI
provides both a declarative and an imperative path to announce them without
stealing focus.

### Declarative live regions

Attach `.a11y_live(region)` with `LiveRegion::Polite` (wait until current speech
finishes), `LiveRegion::Assertive` (interrupt immediately for urgent errors), or
`LiveRegion::Off` (default; accepts a reactive signal too):

```rust
use waterui::accessibility::AccessibilityRole;
use waterui::prelude::*;

fn status_banner(message: &Binding<Str>) -> impl View {
    text!("{message}")
        .a11y_role(AccessibilityRole::Status)
        .a11y_live(LiveRegion::Polite)
}
```

### Imperative announcements with `AccessibilityAnnouncer`

When an event has no dedicated visible status node (such as pressing an Upload
button or copying a link), extract `AccessibilityAnnouncer` directly inside a
handler. String literals and `Text` values resolve through the active
translation catalog in the handler's environment:

```rust
use waterui::prelude::*;

fn copy_button() -> impl View {
    button("Copy link").action(|announcer: AccessibilityAnnouncer| {
        announcer.announce("Link copied to clipboard");
    })
}
```

Use `announcer.announce(...)` for polite announcements,
`announcer.announce_assertive(...)` for urgent interruptions, and
`announcer.is_assistive_technology_active()` when you need to check whether a
screen reader is currently running.

## Hiding decoration and grouping children

Purely decorative dividers, backgrounds, or glyphs clutter screen-reader
navigation. Hide them with `.a11y_hidden(...)` (which accepts a `bool` or a
reactive boolean signal):

```rust
use waterui::prelude::*;

fn decoration() -> impl View {
    text("~ ~ ~").a11y_hidden(true)
}
```

For composite cards and summaries, `.a11y_children(...)` controls how
descendants appear in the tree:

- `AccessibilityChildren::Automatic` (default): lets the backend expose
  children normally.
- `AccessibilityChildren::ExcludeDescendants`: exposes only the parent node,
  useful when you wrote one explicit `.a11y_label(...)` replacing the children.
- `AccessibilityChildren::Combine`: merges descendants' labels in reading order
  and lifts their actions onto the parent element as one single focus stop.

```rust
use waterui::accessibility::AccessibilityChildren;
use waterui::prelude::*;

fn rating_summary() -> impl View {
    hstack((text("★"), text("4.8"), text("(120)")))
        .a11y_label("Rated 4.8 out of 5, 120 reviews")
        .a11y_children(AccessibilityChildren::ExcludeDescendants)
}

fn stat_tile() -> impl View {
    // Announced as a single combined element ("CPU", "42%") instead of two stops.
    vstack((text("CPU").caption(), text("42%").headline()))
        .a11y_children(AccessibilityChildren::Combine)
}
```

## Custom actions and adjustable controls

Swipe-to-archive rows, drag handles, and custom star ratings are hard or
impossible to operate with a screen reader unless their interactions are exposed
semantically.

### Custom actions

`.a11y_action(name, handler)` registers a named action in VoiceOver's actions
rotor and TalkBack's local context menu. Chaining multiple `.a11y_action(...)`
calls appends them in declaration order, and each handler uses standard
extractors:

```rust
use waterui::prelude::*;

#[state]
#[derive(Clone)]
struct RowState {
    archived: Binding<bool>,
    pinned: Binding<bool>,
}

fn message_row(title: Str, state: &RowState) -> impl View {
    text(title)
        .padding()
        .a11y_action("Archive", |row: RowState| {
            row.archived.set(true);
        })
        .a11y_action("Pin", |row: RowState| {
            row.pinned.set(true);
        })
        .state(state)
}
```

### Adjustable controls

`.a11y_adjustable(increment, decrement)` wires up VoiceOver swipe-up/swipe-down
and TalkBack scroll-forward/scroll-backward gestures for custom value controls.

## Geometry

Every accessibility element reports a rectangle for screen-reader focus outlines
and touch exploration. By default that rectangle is the response rectangle of
the element's geometry owner, so modifier order matters:
`button("OK").padding_with(8.0).a11y_label("Confirm")` uses the padded bounds,
while `button("OK").a11y_label("Confirm").padding_with(8.0)` uses the button's
inner bounds.

Use `.a11y_geometry(...)` when the accessibility bounds should differ from the
default response rectangle:

| `AccessibilityGeometry` | Reports |
|---|---|
| `Response` (default) | The view's response rectangle |
| `Allocation` | The full frame assigned by the parent (useful for canvases) |
| `Region(Rect)` | An explicit rectangle in the owner's local coordinates |

```rust
use waterui::accessibility::AccessibilityGeometry;
use waterui::prelude::*;

fn plot_surface(drawing: impl View) -> impl View {
    drawing
        .a11y_label("Temperature over time")
        .a11y_geometry(AccessibilityGeometry::Allocation)
}
```

This changes only accessibility bounds; hit testing, focus, and drawing are
unaffected.

## A custom control, end to end

Here is a star rating combining a group role, reactive value channel,
adjustable increment/decrement actions on the container, and per-star selected
states:

```rust
use waterui::accessibility::{AccessibilityRole, AccessibilityState};
use waterui::prelude::*;

fn star_rating(rating: &Binding<i32>, max: i32) -> impl View {
    let value = rating.map(move |r| Str::from(format!("{r} of {max}")));

    let stars = (0..max)
        .map(|i| {
            let selected = rating.map(move |r| AccessibilityState::new().selected(r > i));
            let opacity = rating.map(move |r| if r > i { 1.0_f32 } else { 0.3_f32 });

            text("★")
                .opacity(opacity)
                .a11y_label(Str::from(format!("Rate {} of {max}", i + 1)))
                .a11y_role(AccessibilityRole::Button)
                .a11y_state(selected)
                .on_tap(move |State(rating): State<Binding<i32>>| rating.set(i + 1))
                .state(rating)
        })
        .collect::<Vec<_>>();

    hstack(stars)
        .a11y_role(AccessibilityRole::Group)
        .a11y_label("Rating")
        .a11y_value(value)
        .a11y_adjustable(
            move |State(rating): State<Binding<i32>>| {
                rating.set((rating.snapshot() + 1).min(max));
            },
            |State(rating): State<Binding<i32>>| {
                rating.set((rating.snapshot() - 1).max(0));
            },
        )
        .state(rating)
}
```

For a continuous numeric range, use `slider`; it already handles adjustable
gestures and value reporting.

## Reduced motion

Platform hosts install `ReduceMotion` (in the prelude) from the operating
system's accessibility setting at startup and update its underlying signal live
when the user toggles reduced motion. Structural transitions check it
automatically and fall back to their `Transition::reduced` form.

For custom signal animations, inspect `ReduceMotion::is_reduced(env)` (or
subscribe to `env.get::<ReduceMotion>().map(ReduceMotion::signal)`):

```rust
use waterui::animation::NoAnimation;
use waterui::env::UseEnv;
use waterui::prelude::*;

fn entrance(opacity: &Binding<f32>) -> impl View {
    let opacity = opacity.clone();

    UseEnv::new(move |env: &Environment| {
        if ReduceMotion::is_reduced(env) {
            AnyView::new(text("Welcome").opacity(opacity.with(NoAnimation)))
        } else {
            AnyView::new(text("Welcome").opacity(opacity.animated()))
        }
    })
}
```

Override the preference for a subtree or test with
`.with(ReduceMotion::new(true))`. See [Animation](01-animation.md) for how
transitions and `NoAnimation` behave.

## Focus

The `.focused(&binding, value)` modifier drives keyboard focus; see
[Keyboard input and focus](09-keyboard-focus.md). On Hydrolysis, writing to the
focus binding also moves accessibility focus, whereas a screen reader exploring
a non-text element leaves the text caret untouched.

## Testing the tree

`waterui-testing` drives views through the Hydrolysis accessibility tree, so
every interaction test doubles as an accessibility check: query elements by
role and label, then assert or act on them. This test verifies that the icon-only
search button keeps its spoken name even though `"Search"` is not drawn:

```rust
use waterui::prelude::*;
use waterui_testing::{Role, SemanticApp};

fn search_button() -> impl View {
    button(label("Search").icon(text("?")).icon_only()).action(|| {})
}

#[waterui::test(search_button)]
fn icon_only_button_keeps_its_name(app: &mut SemanticApp) {
    app.query().role(Role::BUTTON).label("Search").assert_exists();
}
# fn main() {}
```

If a control cannot be found by role and label, treat that as a bug in the
control rather than weakening the test. The inspector's Audit pane checks the
live tree the same way — run `water inspector` against a debug build and it
flags nodes missing a role or label, hit targets below the platform minimum,
and duplicate sibling labels ([Inspector](../07-tools/05-inspector.md#audit)).
Before shipping, also walk through your
app with VoiceOver or TalkBack enabled: automated queries verify tree
structure, while real screen-reader testing catches focus order and verbosity
issues.

## What's next

In the [next chapter](06-i18n.md), you will localize these labels, values, and
hints across languages with translation catalogs and locale-aware formatters.
