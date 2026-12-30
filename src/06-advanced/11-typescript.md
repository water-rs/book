# TypeScript views

> **In this chapter, you will:**
> - Author a view in TSX over the same component catalog the Rust API uses, and mount it with `tsx!`
> - Declare a props contract with `#[derive(TsProps)]` and `#[derive(TsType)]`, and map Rust types into TypeScript
> - Use signals, `<Show>`, `<For>`, `<Suspense>`, `<Box>`, contexts, theme, locale, and catalog localization
> - Apply modifier attributes in semantic left-to-right order matching Rust modifier chains
> - Know which JavaScript engine runs on each platform, how tests load bundles, and how `ts-ota` verifies updates

Some views change faster than the shipping binary that hosts them, or belong to teammates who work in TypeScript. WaterUI lets you write those views in TSX and mount them from Rust. Nothing runs inside a web view: the module executes in an embedded JavaScript engine and constructs real native WaterUI views, so a `<Text>` in TSX is the exact same `Text` view you write in Rust.

There is no virtual DOM and no diffing pass. Each element evaluates once into a native view handle, while reactivity stays fine-grained across the bridge: a signal write in TypeScript updates only the view reading it, and a Rust `Binding` crosses into TypeScript as a writable signal. If you have read [Reactive state](../02-core/02-reactive.md), the model is identical.

## Enabling the feature

TypeScript views are opt-in and deliberately excluded from `waterui`'s `default` and `all` features so apps that do not mount TSX link no JavaScript engine. Enable `ts` on the `waterui` facade:

```toml
[dependencies]
waterui = { version = "0.6", features = ["ts"] }
```

Enabling `ts-ota` implies `ts` and adds the over-the-air bundle client covered at the end of this chapter.

## A first module

A module is a `.tsx` file whose default export is a function from props to a JSX element. Components and reactive primitives import from `"waterui"`:

```tsx
import { Button, Text, VStack } from "waterui";
import type { Signal } from "waterui";

export interface PromoProps {
  headline: string;
  unread: Signal<number>;
  onDismiss: () => void;
}

export default function Promo({ headline, unread, onDismiss }: PromoProps) {
  return (
    <VStack spacing={8}>
      <Text>{headline}</Text>
      <Text>{() => `${unread()} unread`}</Text>
      <Button onTap={onDismiss}>Dismiss</Button>
    </VStack>
  );
}
```

`{headline}` is read once as a verbatim string (runtime JS strings never hit the translation catalog; see [Localization](#localization)). `{() => ...}` is an accessor, so that `<Text>` updates in place whenever `unread` changes while the rest of the tree stays untouched.

The component vocabulary matches the catalog published in `waterui::ts::catalog::CATALOG`: `VStack`, `HStack`, `ZStack`, `ScrollView`, `Spacer`, `Divider`, `Text`, `Label`, `Button`, `Toggle`, `Slider`, `Stepper`, `TextField`, `Picker`, `List`, `Progress`, `Link`, `Card`, `Badge`, `Table`, `Column`, `Disclosure`, `Avatar`, `NavigationStack`, `NavigationLink`, `Tabs`, `Tab`, `Section`, and `SecureField`, plus `Image` when the facade's `image` feature is enabled. Naming an unknown tag returns a typed error at mount rather than silently falling back. Any component whose content is a builder (such as a navigation destination or tab page) takes a render function typed `() => JSX.Element`.

Beyond the children slot, several components carry notable configuration attributes. `<Text>` accepts `font` (`"body"`, `"title"`, `"headline"`, `"subheadline"`, `"caption"`, or `"footnote"`), `weight` (`"thin"` through `"black"`), and `lineLimit` (`number | null`, where `null` removes the limit). `<Label>` accepts `icon`, a `() => JSX.Element` builder rendered beside its text. `<Slider>` and `<Stepper>` accept `range={[min, max]}` and `step={n}`. `<SecureField>` is the masked counterpart of `<TextField>` for passwords and other secrets: it binds the same writable `Signal<string>` as `value` and takes the same `prompt` placeholder, while the host wraps the value in `Secure`, which masks the text in `Debug` output and zeroes it on drop.

```tsx
<SecureField value={secret} prompt="Password">
  Password
</SecureField>
```

`<List>` takes only `<For>` and `<Section>` children: a row written directly into a list is rejected at mount, because the backend may need to realize it again after recycling. Group rows inside `<Section title={…} footer={…} expanded={signal}>` — each `<Section>` still takes `<For>` children — and note that a sectioned list cannot also take list-level `onDelete` or `onMove`.

## Mounting from Rust

Mount a module at its call site with `tsx!` (available in `waterui::prelude::*` and at `waterui::tsx`). Its props argument is a struct literal whose type derives `TsProps`:

```rust,ignore
use waterui::prelude::*;

#[derive(TsProps)]
struct PromoProps {
    headline: String,
    unread: Binding<u32>,
    on_dismiss: Box<dyn Fn()>,
}

fn promo(unread: Binding<u32>, dismissed: Binding<bool>) -> impl View {
    tsx!(
        "./promo.tsx",
        PromoProps {
            headline: String::from("Welcome back"),
            unread,
            on_dismiss: Box::new(move || dismissed.set(true)),
        }
    )
}
```

The block above is marked `ignore` only because `tsx!` stats `./promo.tsx` at compile time relative to the Rust source file. Notice `on_dismiss` needs no rename attribute: `#[derive(TsProps)]` projects Rust `snake_case` field names to TypeScript `camelCase` (`onDismiss`) automatically.

`tsx!` expands to a `waterui::ts::Mount` view, so you can place it inside a `vstack`, attach modifiers to it, or use it as a navigation destination.

### The path and the module id

The path passed to `tsx!` resolves relative to the Rust file containing the macro call, matching `include_str!`. The macro checks that the file exists at compile time without parsing it, and rejects absolute paths or paths escaping the crate root.

The module id is that file's path relative to `CARGO_MANIFEST_DIR`, using forward slashes and keeping the extension. Writing `tsx!("./promo.tsx", ...)` inside `src/lib.rs` mounts `"src/promo.tsx"`. Bundles key modules by these ids, and mount errors name the failing id.

A module taking no props mounts with `tsx!("./about.tsx")` and checks against `waterui::ts::NoProps`, the empty contract.

### Failure at mount

`Mount` implements `View`, and `View::body` cannot return a `Result`. If mounting fails (no runtime installed, module missing from the bundle, contract hash mismatch, or an exception thrown while building the tree), `body` panics with the module id and cause. All of these indicate that the bundle and binary are out of sync. When you want to handle failure explicitly, call `Mount::try_mount(self, &Environment)`, which returns `Result<AnyView, TsError>` (`Mount` and `TsError` live in `waterui::ts`).

## The props contract

`#[derive(TsProps)]` computes a contract hash from your struct's schema, and the bundle records the hash each module was built against. At mount time, the runtime compares both hashes and fails immediately with both values if they differ, so a module never receives an object with the wrong shape.

Rust field types project to TypeScript as follows:

| Rust field type | TypeScript prop |
| --- | --- |
| `String`, `&'static str`, `Str` | `string` |
| `bool` | `boolean` |
| `f32`, `f64`, `i8`..`i32`, `u8`..`u32` | `number` |
| `i64`, `u64`, `isize`, `usize` | `bigint` |
| `Option<T>` | `T \| null` |
| `Vec<T>`, `&'static [T]` | `T[]` |
| `[T; N]` | fixed-length tuple `[T, T, ...]` |
| `BTreeMap<K, V>`, `HashMap<K, V>` (string keys) | `Record<string, V>` |
| `Binding<T>` | `Signal<T>`, readable and writable |
| `Computed<T>` | `Accessor<T>`, read-only |
| `AsyncCallback<A, T>` | `(arg0: A) => Promise<T>` |
| `Box<dyn Fn(A, B)>`, `Arc<dyn Fn(A, B)>`, `Rc<dyn Fn(A, B)>`, `fn(A, B)` (up to 8 args) | `(arg0: A, arg1: B) => void` |
| `AnyView` | `View` |

64-bit and pointer-sized integers exceed IEEE 754 exact integer precision, so they project to `bigint`. Callback arguments must be readable back from JavaScript (`FromJs`) because TypeScript invokes them.

Struct fields and unit-only enum variants project to `camelCase` by default (`on_dismiss` becomes `onDismiss`, `BottomTrailing` becomes `"bottomTrailing"`). Data-carrying enum variants keep their Rust spelling unless overridden. You can change the convention per type with `#[ts(rename_all = "...")]` (`"camelCase"`, `"PascalCase"`, `"snake_case"`, `"SCREAMING_SNAKE_CASE"`, `"kebab-case"`, or `"verbatim"`) and override individual fields or variants with `#[ts(rename = "...")]`.

Nested structs and enums inside props derive `TsType` rather than `TsProps`: a struct becomes an object type, a unit-only enum becomes a union of string literals, and a data-carrying enum becomes a tagged object. Only the root props struct derives `TsProps`, which emits the contract record for build tooling. If a nested type contains a value that only flows Rust-to-JS (such as a callback or `AnyView`), mark it `#[ts(one_way)]`.

```rust
use waterui::prelude::*;

#[derive(TsType)]
enum BannerTone {
    Info,
    HighPriority,
}

#[derive(TsType)]
#[ts(one_way)]
struct BannerAction {
    label: String,
    on_press: Box<dyn Fn()>,
}

#[derive(TsProps)]
struct BannerProps {
    tone: BannerTone,
    unread_count: Binding<u32>,
    #[ts(rename = "cta")]
    primary_action: BannerAction,
}
```

Keep root `TsProps` type names unique within a binary because each contract record is keyed by type name. Because the contract is verified by hash, modifying a `TsProps` struct without rebuilding the bundle surfaces immediately at load or mount time.

## Attribute order is semantic

Modifier attributes apply left to right in written order, exactly like a Rust modifier chain. These two elements carry the same attributes and produce two different layouts:

```tsx
// text("Attribute order").padding_with(16.0).background(accent)
<Text padding={16} background={accent}>Attribute order</Text>

// text("Attribute order").background(accent).padding_with(16.0)
<Text background={accent} padding={16}>Attribute order</Text>
```

The first insets the text and paints `accent` behind the padded area. The second paints `accent` tightly around the text and leaves the surrounding padding transparent. See [Modifiers](../02-core/04-modifiers.md) for the same rule in Rust.

The catalog accepts 24 modifier attributes: `padding`, `background`, `foreground`, `opacity`, `shadow`, `border`, `clip`, `width`, `height`, `minWidth`, `maxWidth`, `minHeight`, `maxHeight`, `disabled`, `onTapGesture`, `a11yLabel`, `a11yValue`, `a11yId`, `a11yHidden`, `a11yChildren`, `a11yRole`, `a11yState`, `pickerStyle`, and `dialog`.

`a11yRole` takes a static role: any unit `AccessibilityRole` variant as a string (`"button"`, `"link"`, `"switch"`, `"tabList"`, and the rest, spelled in camelCase), or `{ heading: n }` for a heading with outline level `n` in `1..=6` — other levels are rejected. `a11yState` takes an object of flags (`{ disabled, selected, checked, expanded, busy, hidden, invalid }`, where `checked` is `boolean | "mixed"` and `invalid` is `boolean | string`), a `Signal` of that object, or an accessor returning one, and omitted fields inherit the surrounding state. `dialog` presents a window-modal alert or confirmation while its binding is true:

```tsx
<Button
  onTap={() => confirmDelete.set(true)}
  dialog={{
    presented: confirmDelete,
    title: "Delete this stamp?",
    message: "This cannot be undone.",
    actions: [
      { label: "Cancel", role: "cancel", onTap: () => {} },
      { label: "Delete", role: "destructive", onTap: () => remove() },
    ],
  }}
>
  Delete
</Button>
```

`dialog` maps to Rust's `Dialog`: `presented` is a writable `Signal<boolean>`, `message` is optional, and each action's `role` may be `"cancel"` or `"destructive"` for platform placement and styling ([Overlays](../03-ui/10-overlays.md)).

Because attribute order is observable behavior, object spreads (`{...rest}`) may not contain modifier attributes: hiding `padding` inside a spread would obscure its position relative to `background`. The TSX transform rejects modifier spreads statically, and the runtime throws if one slips through. Component configuration attributes such as `spacing={8}` or `onTap={...}` are unordered and may arrive through a spread.

## Signals

TypeScript reactivity mirrors Rust: `Signal<T>` matches `Binding<T>` and `Accessor<T>` matches `Computed<T>`:

```tsx
import { createMemo, createSignal } from "waterui";

const count = createSignal(0);
count();                         // read, tracked
count.set(1);                    // write
count.update((v) => v + 1);

const doubled = createMemo(() => count() * 2);   // derived, read-only
const [read, write] = createSignal(10);          // tuple destructuring works too
```

Props are getter-backed. Writing `padding={count()}` in JSX compiles to a getter on the props object, so the host reads the live signal rather than a setup-time snapshot. Anywhere a prop or modifier accepts a dynamic value, you can pass a constant `T`, a `Signal<T>`, or an accessor `() => T`.

Two-way controls (such as toggles, sliders, and text fields) accept a writable `Signal`:

```tsx
const done = createSignal(false);

<Toggle value={done}>Mark complete</Toggle>
```

Across the bridge, that prop maps to a Rust `Binding<bool>`, so writes from either side update the same cell. Standard fine-grained primitives (`createEffect`, `createRoot`, `batch`, `untrack`, `onCleanup`, `createStore`, `isSignal`, `isAccessor`) are exported from `"waterui"`. Ownership follows the active reactive scope rather than call order, so there are no positional hook rules.

## Control flow

Four control-flow components ship with `"waterui"`: `<Show>`, `<For>`, `<Suspense>`, and `<Box>` (the last two are covered below). Each branch callback runs in its own reactive scope, disposing its signals and `onCleanup` handlers when the branch unmounts.

`<Show>` renders its children while `when` is truthy and `fallback` otherwise. A function child receives an accessor to the current truthy value:

```tsx
<Show when={loggedIn} fallback={<Text>Sign in</Text>}>
  <Text>Welcome back</Text>
</Show>

<Show when={selected}>{(item) => <Text>{() => item().name}</Text>}</Show>
```

`<For>` performs keyed reconciliation over a list. `each` provides the collection, `by` extracts a stable unique key (required unless the items are strings, numbers, bigints, or booleans), and the render child receives `(item, indexAccessor)`:

```tsx
<For each={items} by={(item) => item.id}>
  {(item, index) => <Text>{item.name}</Text>}
</For>
```

Duplicate keys or keys the host cannot represent fail explicitly at mount and panic on later updates instead of mis-rendering rows.

### `<Suspense>`: waiting for data

The embedded engine has no `fetch` and no timers, so data comes from Rust. Put an `AsyncCallback` in the props: it is an async function on the Rust side and one returning a promise in TypeScript.

```rust
use waterui::prelude::*;
use waterui::ts::AsyncCallback;

#[derive(TsType)]
struct User {
    name: String,
}

#[derive(TsProps)]
struct ProfileProps {
    user_id: Binding<u32>,
    load_user: AsyncCallback<u32, User>,
}

fn profile_props(
    user_id: Binding<u32>,
    fetch_user: impl AsyncFn(u32) -> Result<User, waterui::Error> + 'static,
) -> ProfileProps {
    ProfileProps {
        user_id,
        load_user: AsyncCallback::new(fetch_user),
    }
}
```

`fetch_user` is your application's own async function, such as an HTTP request. It runs on the main thread, so await blocking work from a thread pool rather than doing it inline.

`createResource(source, fetcher)` turns that function into a signal, and `<Suspense>` presents its `fallback` until every resource its children read has a value:

```tsx
import { Button, Show, Suspense, Text, VStack, createResource } from "waterui";
import type { Signal } from "waterui";

export interface ProfileProps {
  userId: Signal<number>;
  loadUser: (id: number) => Promise<{ name: string }>;
}

export default function Profile(props: ProfileProps) {
  const [user, { refetch }] = createResource(props.userId, props.loadUser);
  return (
    <Suspense fallback={<Text>Loading…</Text>}>
      <VStack>
        <Text>{user()?.name}</Text>
        <Show when={user.error}>
          <Button onTap={refetch}>Try again</Button>
        </Show>
      </VStack>
    </Suspense>
  );
}
```

- The fetcher runs for the current source and again whenever the source changes. `undefined`, `null`, and `false` mean there is nothing to fetch yet. A slow answer to an earlier source never replaces a newer one.
- `user()` is `undefined` until the first value arrives, and the children are built before that, so read it as `user()?.name`. It keeps the last value while a later run is in flight and when one fails.
- `user.loading` and `user.error` describe the latest run. An `Err` from Rust rejects the promise and becomes `user.error`. A failure also ends the wait, so show it inside the children; one that nothing reads is logged.
- A boundary reveals its children once. `refetch` keeps them on screen instead of bringing the fallback back.
- Without a `fallback`, `<Suspense>` shows the platform's loading indicator.
- Unmounting the module cancels the Rust futures still running.

### `<Box>`: a modifier scope

`<Box>` emits no native node of its own. It takes one element child and applies its modifier attributes to that child in written order. Use it to wrap a component subtree in modifiers, or to apply the same modifier twice (which JSX's unique-attribute rule forbids on a single tag):

```tsx
<Box padding={8}>
  <Box padding={16} background={accent}>
    <Text>Framed</Text>
  </Box>
</Box>
```

`<Box>` accepts only modifier attributes; passing a configuration attribute or a non-element child raises an error.

## Contexts, theme, and locale

`createContext` and `useContext` propagate values down the reactive owner chain. Wrapping a subtree in `<Context.Provider value={...}>` overrides the default for descendants:

```tsx
import { createContext, useContext } from "waterui";

const Density = createContext("comfortable");

function Row() {
  const density = useContext(Density);
  return <Text>{density}</Text>;
}

<Density.Provider value="compact">
  <Row />
</Density.Provider>
```

Two read-only framework contexts are seeded from the Rust `Environment` at mount:

```tsx
import { useLocale, useTheme } from "waterui";

const theme = useTheme();   // Accessor<{ colorScheme: "light" | "dark", ...tokens }>
const locale = useLocale(); // Accessor<{ identifier, languageCode, textDirection }>

<Box background={theme().surface}>
  <Text>{() => locale().identifier}</Text>
</Box>
```

`useTheme()` exposes `colorScheme` and every installed color token (`surface`, `accent`, `foreground`, and the rest), omitting any token not installed in the environment rather than inventing a fallback. `useLocale()` exposes `identifier` (canonical BCP 47 tag like `"en-US"`), `languageCode` (like `"en"`), and `textDirection` (`"ltr"` or `"rtl"`). Both throw if called outside a mounted tree.

### Localization

Text slots follow the same verbatim-versus-localized boundary as Rust's `text!` and `text(...)`. Runtime JavaScript strings and numbers always render verbatim so user data is never looked up in `TranslationCatalog`. Literal JSX text (emitted by the transform as `{ key }` or `{ key, args }`) and explicit `t(...)` / `` t`...` `` calls from `"waterui"` resolve through the active `TranslationCatalog`:

```tsx
import { t } from "waterui";

<Text>Settings</Text>                 // JSX literal -> catalog lookup for "Settings"
<Text>Hello, {name()}</Text>          // interpolated literal -> lookup "Hello, {name}" with args
<Text>{() => order().title}</Text>    // runtime string -> verbatim, never looked up
<Avatar name={user().displayName} />  // always verbatim
<Card title={t("Order {id}", { id })} />
<Card title={t`Settings`} />
```

When a catalog has no entry for a key, lookup falls back to the key template before interpolating placeholders, and reactive accessors inside `args` update in place alongside locale changes. See [Internationalization](06-i18n.md) for catalog structure and locale fallback rules.

## Bundling

At runtime, the engine never reads raw `.tsx` files. Your modules compile into a single bundle: one script containing the WaterUI JavaScript library and every module your binary mounts, paired with a manifest recording each module's contract hash.

`tsx!` and `#[derive(TsProps)]` emit metadata records (`waterui_meta_tsx_*` and `waterui_meta_tsprops_*` in debug builds) into the compiled artifact so tooling discovers mounted modules and their schemas from the build artifact rather than scanning source files.

Each bundle manifest also carries a `RuntimeFingerprint` (`waterui::ts::RUNTIME_FINGERPRINT`) hashed from the embedded JavaScript library and the component catalog. At startup, `waterui::ts::Loader` verifies the baseline bundle built into the binary against that fingerprint and every required module contract, and returns a `Launched` handle with the runtime and bundle translations installed in the environment.

`water components` prints the compiled catalog your modules build against — every component tag and modifier name with a one-line summary and its TypeScript signature — and `--json` emits the same report with full attribute schemas for tooling. It reads the `waterui_meta_ts_catalog` record out of a built host library, so pass `--path <dir>` when you are not at the project root and `--features <flags>` to match the feature set your build enables.

When a project links `waterui-ts` and mounts `tsx!` modules, any command that initializes a managed backend (such as `water build`, `run`, `package`, `preview`, or `mcp`) also writes editor-facing declarations into the managed build cache at `~/.water/build_cache/<absolute-project-path>/managed_backends/ts_types/`: `waterui/index.d.ts` and `waterui/jsx-runtime.d.ts` for the framework modules, one `.d.ts` per mounted module under `modules/`, and `mount-checks.ts`, which makes `tsc` fail when a mounted module's default export does not accept its `Props`. Point `tsconfig.json`'s `paths` at that directory to type-check `.tsx` sources against the exact catalog the host compiled. The generated leaf crate receives `requirement.json` and `src/ts_requirement.rs` — the binary requirement manifest that OTA verification compares each bundle's module contract hashes against.

> **Note:** The `water` CLI has no TSX bundler and no `water test` subcommand: you compile `.tsx` sources and produce the bundle plus its unsigned `manifest.json` with your own toolchain, while the framework verifies whatever it loads.

## Engines and platform support

The JavaScript engine is selected automatically by target platform:

| Target | Engine |
| --- | --- |
| iOS, macOS, tvOS, visionOS | System JavaScriptCore (`waterui-ts-engine-jsc`), with no extra engine binary size |
| Android, Linux, Windows | Embedded QuickJS-NG (`waterui-ts-engine-quickjs`) |
| watchOS | Unsupported (compile error) |

watchOS ships no JavaScriptCore, and embedding QuickJS-NG on watchOS is intentionally unsupported, so enabling `ts` on watchOS fails at compile time. See [Platforms](../01-getting-started/05-platforms.md) for the rest of WaterUI's platform matrix.

## Testing a mounted module

Test `tsx!` views with `#[waterui::test]` by enabling the `ts` feature on `waterui-testing`:

```toml
[dev-dependencies]
waterui-testing = { version = "0.7", features = ["ts"] }
```

With that feature enabled, `waterui_testing::ui()` reads the bundle path from the `WATERUI_TS_BUNDLE` environment variable (`waterui::ts::BUNDLE_VARIABLE`) and installs the runtime for the mounted view. `mount_app` uses your application's own environment and loader instead, ignoring `WATERUI_TS_BUNDLE`.

Path resolution rules for `WATERUI_TS_BUNDLE`:
- An absolute path is opened as given.
- A relative path resolves against `CARGO_MANIFEST_DIR` (never the current working directory).
- An empty variable or an unreadable/invalid bundle fails the test session immediately, naming the path.
- When `WATERUI_TS_BUNDLE` is unset, tests that never mount a `tsx!` view run unaffected; reaching a `tsx!` mount fails with a message naming the variable.

Until CLI bundling ships, set `WATERUI_TS_BUNDLE` explicitly and run `cargo nextest run`. See [Testing](../07-tools/03-testing.md) for the rest of the UI testing workflow.

## Over-the-air bundles

Enabling `ts-ota` adds `waterui::ts::Ota` and `BundleStore` so an app can fetch newer view bundles without shipping a new binary. `Ota` downloads a signed manifest and its referenced bundle, verifies both, and caches the bundle for the next cold launch.

The verification and startup rules are strict:
- The baseline bundle embedded in the binary is always available as the floor and is never marked bad.
- Before caching any downloaded bundle, the client verifies an ed25519 signature against the embedded public key, the `RuntimeFingerprint`, the contract hash of every mounted module, valid translation catalog syntax, the manifest's size limit, and the bundle's SHA-256 digest. Only bundles newer than the baseline are downloaded.
- Bundle selection runs only on cold start (there is no live hot-swap). Cached versions are tried newest first, skipping any marked bad. If a bundle throws during evaluation, or if a previous launch crashed before reporting its first frame, that version is marked bad so a broken release cannot loop. If no cached bundle succeeds, the baseline runs.
- A bundle may include updated translations that shadow the compiled-in catalog.

The CLI owns the signing side of a release. `water ota keygen` generates an Ed25519 key pair, stores the private key under `~/.water/ota/` with owner-only permissions, and records the public key in `Water.toml` under `[ota]` — `--manifest-url <url>` also stores the manifest URL the app polls, and `--force` rotates an existing key. `water ota publish --bundle <file> --out <dir>` then verifies the unsigned bundle manifest (read from `<bundle_dir>/manifest.json` unless `--manifest <file>` says otherwise) — the runtime fingerprint, every mounted module's contract hash, and the bundle's declared size and SHA-256 against the real file — signs it, and writes the bundle plus a signed `manifest.json` into `<dir>`. The signing key comes from the environment variable named by `--signing-key-env` (`WATERUI_OTA_SIGNING_KEY` by default, holding the 64-hex seed for CI) or from `~/.water/ota/`. Without `--requirement <file>`, `publish` builds the project's host library to extract `requirement.json` itself, forwarding `--features` when given.

Because contract hashes are verified before loading, an over-the-air update can change layout, styling, behavior, and copy, but changing a `TsProps` contract requires shipping a new binary. Full wire and storage details are specified in `components/platform/ts/OTA.md` inside the WaterUI repository.

## Next steps

Try defining a small `#[derive(TsProps)]` contract alongside a matching `.tsx` component to see how Rust bindings and callbacks cross the bridge. From there, read [Suspense](03-suspense.md) for the same boundary in Rust views or [Testing](../07-tools/03-testing.md) for asserting over mounted view trees.
