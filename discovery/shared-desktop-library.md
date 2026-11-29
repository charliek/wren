# A shared desktop library for the iced apps

Status: **discovery (2026-11-28); direction agreed, nothing built.** The owner agreed the direction on 2026-11-28 and set two rules (§2). The owner's later answers are recorded there too; what is still open is in §9. This note lives in Wren because the discovery ran here; once the library's repository exists, its rules move into that repository's `CLAUDE.md` and this note is trimmed to what concerns Wren.

Upstream facts were checked on 2026-11-28 against crates.io and GitHub. File references to Wren and Roost are to their `main` branches on that date.

## 1. The problem

Three desktop apps use iced 0.14 on macOS and Linux:

- **Roost**, a terminal, used for hours every day.
- **Wren**, the owner's main notes app.
- **Cadence desktop**, a tray app, new and little used.

They share a lot of code, all of it by copying. Each copy then drifts. The question was whether to start one iced fork, or shared libraries, so the same problem is solved once.

**The answer: build a shared library now; do not start an iced fork yet.** Almost everything solved more than once sits outside iced (§3), so a fork would not have saved the repeated work. A fork is a later, smaller step with a clear trigger (§7).

## 2. Decisions (owner, 2026-11-28)

1. **The direction.** A shared desktop library, and no iced fork for now.
2. **The same guidance as `stridelabs-rust`.** The library follows the rules of the owner's shared backend crates (the `stridelabs-rust` repository, its `CLAUDE.md`). §4 restates them for desktop and marks what desktop adds.
3. **Framework-agnostic where possible.** iced code is isolated so the other crates name no UI framework. The code must be usable from Roost's mobile app (Flutter, through `flutter_rust_bridge`) and from an experiment with another toolkit, GPUI being the one in mind. §5 is the rule.
4. **A repository of its own.** The library is a sibling of `stridelabs-rust`, and not more crates inside it (§4). Its name and its owner on GitHub are open (§9); this note calls it `stridelabs-desktop` until they are settled.
5. **The Python tooling lives in the same repository.** The harness client and its helpers are a package in the library's repository that apps pin by tag through `uv`, so one tag covers a Rust test socket and the Python client that speaks to it.
6. **Turning hinting off on macOS is a feature on the shared swash patch.** The feature (`disable-macos-hinting`, say) is off by default, so glyphs are hinted as upstream and Wren hint them. Roost enables it and keeps its unhinted macOS text. No app's rendering changes on adoption, and each app can try the other setting in its own build before choosing.
7. **Weight of evidence.** Roost's needs set the bar, Wren's come second, and Cadence consumes what is shared without driving it. This is `stridelabs-rust`'s "evidence from production apps outweighs evidence from experimental ones".

## 3. What is solved more than once today

All three apps pin stock `iced =0.14.0` from crates.io. Between them the sources document about 180 workarounds of iced, winit, cosmic-text, the renderers and the platforms.

In the table, a path that starts with a crate's name is under that app's `crates/` directory (Cadence's under `desktop/crates/`); `vendor/`, `third_party/` and `tools/` are at the workspace root. A number in brackets is the file's line count.

| Solved more than once | Wren | Roost | Cadence |
|---|---|---|---|
| Sparkle `dlopen` bridge | `wren-sparkle/src/lib.rs` (396) | `roost-iced/src/macos/sparkle.rs` (534) | `desktop-macos/src/sparkle.rs` (462), a copy of Wren's with additions |
| swash guards for malformed fonts | `vendor/swash` | `third_party/swash`, plus hinting off on macOS | not patched |
| `config.conf`: parse, rewrite one line in place, atomic write | `wren-core/src/settings.rs` | `roost-ui-model/src/config.rs`, `roost-iced/src/config_writer.rs` | `desktop-theme/src/config.rs`, its own copy |
| Keybind trigger grammar and keymap | `wren-core/src/keybind.rs` | `roost-ui-model/src/keybind.rs` | none |
| Crash hook, single-instance lock, logging | none | `roost-engine/src/{crash,single_instance}.rs` | `desktop-shell/src/{crash,lock,logging}.rs`, a reduced copy of Roost's |
| Scroll a row into view (a widget `Operation`) | `wren-iced/src/palette_scroll.rs` | `roost-iced/src/palette_scroll.rs` | its own |
| Text that ends in an ellipsis (iced has none) | `wren-iced/src/ellipsis.rs` | `roost-iced/src/chrome.rs` | a fixed-width budget |
| Who holds keyboard focus | an `Operation` in `app/columns.rs` | `roost-iced/src/focus_probe.rs` | a hand-made focus model |
| Resize grips that own an event before the content sees it | `wren-iced/src/panes.rs` | `roost-iced/src/resize_grip.rs` | none |
| iced key event to an accelerator | `wren-iced/src/keys.rs` | `roost-iced/src/input.rs` | hard-coded keys |
| Bundled fonts loaded before the first window | `wren-iced/src/fonts.rs` | `roost-iced/src/fonts.rs`, `font_registry.rs` | its own |
| Test socket, frame barrier, screenshots | `wren-iced/src/{test_ipc,test_capture}.rs` | test ops on the product socket, `screenshot.rs` | a copy of Wren's |
| Python harness: client, PNG reader, private display | `tools/wrentest`, `tools/run_display.py` | `tools/roosttest`, `tools/screenshot`, `tools/input` | a copy of both |
| Sign, notarize, DMG, appcast, `.deb` scripts | adapted from Roost's | the original | adapted from Wren's |

What the copies have already cost:

- **The two swash patches differ.** Roost turns hinting off on macOS; Wren deliberately does not.
- **The Sparkle bridges differ.** Cadence's copy has calls that Wren's lacks.
- **The app with the least use has the cleanest shell.** Cadence's `desktop-shell`, `desktop-theme`, `desktop-tray` and `desktop-macos` crates were written to be lifted out and name no iced type. Their code is copied all the same (the shell from Roost, reduced; the Sparkle bridge and the config reader from Wren), and it has had the least testing in use.
- **Wren has no shell at all:** no crash hook, no log file, no single-instance guard. Roost solved all three.
- **A fix does not reach the app that did not copy it.** Cadence carries neither swash patch. Whether it can hit the same crashes has not been tested.

Not worth sharing: command palette views, drag and drop over an app's own model, the native menu bar (Wren uses `muda`, Roost hand-written `objc2`), and anything shaped by one app's data. Their models can be shared (§5) while their views stay in the app.

## 4. The library, and its rules

A sibling repository to `stridelabs-rust`, named **`stridelabs-desktop`** (decided, §2). It is library-only: no binary and no app. It is not part of `stridelabs-rust` because that workspace versions in lockstep: every desktop change would advance the one version its backend consumers follow, giving them releases with nothing in them, and its gate would gain macOS runners and the whole iced graph.

The rules are `stridelabs-rust`'s, restated. Where a rule goes further than its source, it says so.

1. **What earns a place.** Either reason is enough: it codifies a convention the apps should share (config syntax, keybind grammar, crash and log layout, release steps), or it is a capability two or more apps reuse.
2. **What stays in the app.** Code only one app needs stays there, written so it can be lifted: an internal crate with a narrow API, no dependency on the app's types, and its own tests. Moving it is then a copy and not a refactor. Wren's `wren-markdown`, `wren-spell`, `wren-board` and `wren-canvas` already follow this.
3. **Additive and opt-in.** A change made for one app must not limit another. New behaviour goes behind a feature (most crates are `default = []`). Desktop also accepts a parameter that keeps today's default. Policy stays with the consumer: paths, names, timeouts, key tables, which async runtime.
4. **The library never holds an app back.** If a crate is a poor fit, the app does not adopt it, or adopts part, and says why. If an upstream change would block an app's milestone, the app implements it locally and upstreams it in parallel.
5. **Curate.** Patterns one app uses, and complexity kept only for parity with an old copy, are trimmed. Prefer deleting code to adding machinery.
6. **Lockstep versions, never published.** Every crate ships at one workspace version with `publish = false`. Apps take a **git dependency pinned by tag**, all crates on the same tag. A merged but untagged change is pinned by `rev` until a tag includes it. Desktop adds: an app's bump is its own commit, passes the app's full gate, and its review reads the library's diff between the two tags.
7. **`[patch]` for co-development is never committed.** A `[patch]` that points a library crate at a local checkout is for local work only. This is separate from the committed `[patch.crates-io]` entries for third-party crates (§6), which stay.
8. **Releases.** Tag at good milestones, when a consumer benefits. First coordinate with the active consumers and with anyone who has unreleased work on `main`; afterwards tell the consumers the tag. The version bump, the release merge and the annotated tag follow the source's procedure.
9. **Conventions.** Typed errors (`thiserror`), no `anyhow` in a library crate (the source's one exception is a backend crate, and desktop has none). Tests fail loudly and never skip. No test mutates the process environment: code that reads it takes an injectable lookup. Each crate's README documents its features. `Cargo.lock` is committed and CI builds `--locked`.
10. **Changes land as reviewed pull requests,** with a CHANGELOG entry under `[Unreleased]`. This differs from Wren, where work lands on `main`.

Desktop adds two things to that list:

- **The gate runs on Linux and macOS,** since several crates are platform code. Linux also lints the macOS code with a cross-target clippy, as Wren does.
- **The framework rule of §5,** with a guard in CI.

Tag pinning is what protects the daily driver: a shared change reaches Roost only when Roost's pin moves.

## 5. Keeping the crates free of a UI framework

### 5.1 Why

Roost already proves the need. Its mobile app loads `roost-ui-model` and `roost-client` through `flutter_rust_bridge`, with no iced in the build, and `roost-client` was split out of `roost-iced` for that purpose. Shared code that named iced could not follow it there.

An experiment with GPUI would meet the same wall. GPUI brings its own platform layer in place of winit (the crates `gpui_macos` and `gpui_linux` in the Zed repository), and its own keymap, text system and menus. Whatever is tied to iced or winit is rewritten for it; whatever is not carries over.

### 5.2 The layers

| Layer | May depend on | Holds |
|---|---|---|
| **Core** | `std` and small pure-Rust crates. No UI framework, no windowing, no desktop services. | Keybind grammar, accelerators and the keymap builder; `config.conf` reading and single-line rewriting; the theme model, palettes and contrast checks; models of a palette, a menu, a context menu, a reorder, a notice. Builds for mobile. |
| **Shell** | Core, plus OS services (`zbus`, `x11rb`, `libc`). No UI framework. | Paths and identity, single-instance lock and activate socket, crash hook, logging, opening URLs and files, autostart, notifications, the tray, the pre-window display probe. |
| **macOS** | `objc2`, its framework crates (`objc2-foundation` and the like) and `libc`. No UI framework. The one crate allowed `unsafe`. | Sparkle, login item, wake observer, Dock badge, pasteboard, accent colour. |
| **Framework adapter** | Core, Shell, and exactly one framework. | For iced: key event to accelerator, theme to `iced::Theme`, the small widgets and operations of §3, early font loading, the test socket's subscription, the frame barrier and screenshots. |

Core and Shell are separate crates because a mobile build must not pull `zbus`, `x11rb` or AppKit. One of today's copies shows the failure: a sign-in crate that depends on a whole shell crate, X11 included, for one file lock.

### 5.3 The rules

1. **Only an adapter crate names a UI framework.** CI fails if `cargo tree` for any other crate shows `iced`, `winit` or `gpui`. Roost's `make check-iced` already guards `roost-engine` this way.
2. **Neutral crates own their types.** `Accel`, `Rgb`, `Rect` and the like are defined in Core and never re-export a framework's. The adapter converts.
3. **Model and view are split.** A feature's logic is a state machine: events in, actions out, time injected. The adapter draws it and feeds it. The apps already do this in places: Wren's board interaction machine is a pure function, Roost's `roost-ui-model` holds its palette, context-menu and reorder models, and Wren's menu bar is a table in `menu.rs` that `muda` only renders.
4. **No runtime is imposed.** Neutral crates expose plain functions, threads and channels, or a callback. The adapter turns those into the framework's subscriptions and tasks. The consumer picks tokio or not.
5. **Thread rules are in the signature.** A macOS call that needs the main thread takes a `MainThreadMarker`.
6. **The test for where code goes:** would a Flutter or GPUI front end want this? If yes, it belongs below the adapter, and the adapter keeps only the translation.

### 5.4 What cannot be shared across frameworks

Custom widgets, the handling of iced's event batches, font-system loading and screenshot plumbing are costs of one framework. A second framework pays them again. The aim is that this is all it pays.

### 5.5 A note on GPUI

Checked 2026-11-28, as context for a later experiment and not a plan:

- The official `gpui` crate on crates.io is 0.2.2, published 2025-10-22. Development is in the Zed repository.
- The most active component library, `gpui-component` (0.11.0, 2026-11-23, releasing weekly), does not depend on that crate. It depends on a republished snapshot, `gpui-pre =0.3.14`.
- So using GPUI also means pinning a moving upstream, by git revision or through a third party's republish. It does not remove the problem of §7; it changes whose release schedule it is.
- GPUI is Apache-2.0. iced, Wren and Roost are MIT; Cadence desktop is proprietary.

## 6. Shared patches to third-party crates

The apps patch four crates between them. Only swash has two owners.

| Patch | Carried by | Share now? |
|---|---|---|
| swash 0.2.10: guards for malformed font tables | Wren, Roost | **Yes.** One source for all three apps. |
| `iced_winit`: screenshots of a presented frame, trackpad pinch, `try_recv` | Wren | When a second app wants it. Roost and Cadence both work around screenshot timing today. |
| `iced_tiny_skia`: merged damage groups | Wren | No. iced 0.15 removes the renderer (§7.2). |
| cosmic-text: a hanging indent | Wren | No. Only Wren's editor uses it. |

Two facts about the mechanism:

- **Cargo reads a manifest's `[patch]` only from the top-level workspace.** A shared crate cannot impose a patched dependency, so each app keeps its own `[patch.crates-io]` lines. Sharing a patch means one source that those lines point at (a git tag), in place of a vendored copy in each app.
- **Each app keeps a check that the patch still applies,** as Wren's `make check-patches` does. A patch shadows only the version it matches. The check must find exactly one `swash` in the app's graph, from the patched source: once an app also names `swash` directly (below), a check that only looks for the patched copy would pass while the renderer resolved a second, unpatched one.

The one difference between the two copies is that Roost's turns hinting off on macOS. That becomes a feature Roost enables (§2). A `[patch.crates-io]` line cannot turn on a feature, so Roost names `swash` as a direct dependency, at the same pinned version, with the feature set.

## 7. An iced fork: not yet

### 7.1 Why not now

- **The delta is small, and almost all Wren's.** About 130 lines in `iced_winit`, one function in `iced_tiny_skia`, 85 lines in cosmic-text.
- **Most workarounds are adaptations, not patches.** They cope with iced's event batching and its widget state keyed by tree position. A fork cannot change those without diverging deeply.
- **The next release moves the ground** (§7.2). A fork taken at 0.14 is rebased across it at once.

### 7.2 Where upstream stands (checked 2026-11-28)

- iced 0.14.0 (2025-12-07) is the latest release; 0.13.0 was 2024-09-18. Master is `0.15.0-dev`, with 10 items open in the 0.15 milestone and no date.
- **0.15 replaces tiny-skia with `vello_cpu`** as the software renderer, and moves wgpu from 27 to 30. Wren's `iced_tiny_skia` patch then has nothing to apply to; every software-rendered lane and Cadence's renderer change.
- iced itself depends on thin forks pinned by revision: `iced-rs/winit` (12 commits over winit 0.30.13) and `hecrj/cosmic-text`.
- Upstreaming is slow. A pinch-gesture pull request for iced (#3377) has been open since 2026-06-30, and a swash fix for zero long metrics (#136) since 2026-08-05, with swash 0.2.10 still the latest release. iced's `CONTRIBUTING.md` says a change that costs more to review than to rewrite is dismissed, and that an answer can take months.

### 7.3 How others handle it

| Model | Example | What it shows |
|---|---|---|
| Thin fork | Halloy: `squidowl/iced`, 12 commits over a pinned upstream master revision, wired in with `[patch.crates-io]` | The model to copy when a fork is needed. |
| Platform toolkit | COSMIC: `libcosmic` carries `pop-os/iced` as a submodule, 289 commits ahead of upstream and 787 behind | Takes a funded team. |
| Personal toolkit | `icy_ui`: one developer's fork for their own suite of apps, adding menus, clipboard and drag and drop | The closest to this situation, and where a broad fork ends: a toolkit owned alone. |
| Stay stock | Sniffnet: crates.io iced, no patches | Works while the app needs nothing iced lacks. |

### 7.4 When to fork, and how

**The trigger** is a change needed inside `iced_core` or `iced_widget` that no side channel can carry. Two candidates exist today: a pinch event (Wren reaches it through a side channel in its vendored `iced_winit`, because `iced_core` is not vendored) and left and right Option for dead keys (Roost, deferred as its issue 582).

**The moment** to ask again is the port to 0.15, when every patch is re-applied anyway. The port does not by itself call for a fork: the trigger above still has to be met.

**The shape** is Halloy's: a git fork holding a short patch branch over a pinned upstream revision, each commit either offered upstream or justified in a line, consumed through each app's `[patch.crates-io]`. It is not a renamed toolkit.

### 7.5 The 0.15 port

- **Wren cannot move first.** Its own plan allows no iced upgrade while the classic editor engine exists (`discovery/markdown-editor.md`), and it still does. Wren also carries a fork of iced's `text_editor` widget, the largest thing to re-port.
- **Cadence is the natural canary:** the smallest app and the least used. It renders in software only, so it tests `vello_cpu` first.
- **Roost moves last,** after the adapter crate and one other app have run on 0.15.
- **The adapter crate and lockstep versions.** While apps sit on different iced versions, the adapter cannot serve both from one tag. That choice waits for the port (§9, item 2).

## 8. What to extract, and in what order

Each extraction follows `stridelabs-rust`'s practice: lift from the best existing copy, then prove it by adopting it back into an app. The first adopter is never Roost unless the code came from Roost unchanged.

| Step | What | Reference copy | Adoption |
|---|---|---|---|
| 0 | The repository: workspace, the rules of §4 and §5 in `CLAUDE.md`, CI on Linux and macOS, the `cargo tree` guard | `stridelabs-rust`'s scaffold | n/a |
| 1 | swash patch, one source | Roost's and Wren's, which agree apart from hinting (a feature, §2) | All three; Cadence gains the fixes |
| 2 | Sparkle bridge, in the macOS crate | Wren's `wren-sparkle`, plus the calls Cadence's copy added | Wren first, Roost last |
| 3 | Shell: crash hook, single-instance lock, logging, opening URLs | Roost's `crash.rs`, `single_instance.rs`, `url_launcher.rs` for the code; Cadence's `desktop-shell` for the crate's shape | Wren first (it gains all of them), then Roost as a swap with no behaviour change |
| 4 | Core: `config.conf` and the keybind grammar | Wren's `keybind.rs` for the `mod` and `opt` scheme; Roost's `roost-ui-model/src/config.rs` for the file lock and atomic update. The queue that keeps the UI's writes in order (`roost-iced/src/config_writer.rs`) uses tokio and stays in the app or the adapter | One app at a time; default key tables stay in each app |
| 5 | iced adapter: scroll into view, focus probe, ellipsis, resize-grip ownership, key conversion, test socket, frame barrier, screenshot | Whichever copy has no app types: `palette_scroll.rs` and `focus_probe.rs` lift as they are | Wren and Cadence, then Roost |
| 6 | Tooling: harness client, PNG reader, private display runner, input injectors, release scripts | Wren's `run_display.py` and `wrentest/client.py`; Roost's `tools/input` | A Python package in the same repository, pinned by tag through `uv` (§2) |

Steps 1 to 4 involve no iced code, so they survive any iced upgrade. They are also where most of the duplication is.

The crates those steps create, in order. The names are placeholders until the repository's name is settled (§9); each crate is added when its first code arrives, never as an empty scaffold.

| Step | Crate | Layer (§5.2) |
|---|---|---|
| 1 | a patched `swash` 0.2.10, vendored; not a library crate | none: a third-party patch (§6) |
| 2 | `stridelabs-desktop-macos` | macOS |
| 3 | `stridelabs-desktop-shell` | Shell |
| 4 | `stridelabs-desktop-core` | Core |
| 5 | `stridelabs-desktop-iced` | Framework adapter |

`core` depends on no other crate here, `shell` may depend on `core`, `macos` depends on neither, and `iced` sits on `core` and `shell`. A mobile build takes `core` only.

Things step 4 has to reconcile:

- Wren resolves logical `mod` and `opt` tokens through a `Scheme`; Roost writes per-platform tables.
- Wren's keymap has a built-in board layer, and Roost's action type is a closed enum. The shared builder needs a generic action and caller-defined layers.
- Wren re-reads settings on focus; Roost applies most on restart. That is policy and stays in the app.

## 9. Open decisions

1. **The repository's owner and name.** The owner is considering the `stridelabs-ai` organization, as a public repository, in place of a personal account. Standard GitHub-hosted runners are free for public repositories under either (GitHub's Actions billing page, read 2026-11-28); the limit on concurrent jobs follows the owning account's plan (20 on Free, 5 of them macOS). Under the organization a `stridelabs-` prefix on the repository repeats the owner, so the name is open too. Crate names keep a prefix of their own whatever the repository is called: an unpublished crate that shares a name with one on crates.io is confusing in a dependency tree.
2. **The adapter crate across an iced upgrade. Deferred: nothing to decide or build until iced 0.15 is released and an app starts its port.** No iced upgrade is planned. When one is, the choice is a short-lived maintenance branch for the old iced version, or adapters in their own repository with their own tags. The second would split the Rust test socket from the Python client that one tag is meant to cover (§2, item 5), so it reopens that decision. Leaning to the maintenance branch, with the apps ported close together to keep the window short.

## 10. Costs, stated plainly

- **Three pins to move.** Every shared fix is a library pull request, a tag, and a bump commit in each app that wants it.
- **Upgrades in step.** Apps that share the iced adapter move iced versions close together, or pay for a maintenance branch.
- **A wrong abstraction is worse than a copy.** "What earns a place" and "the library never holds an app back" are the guard: when a shared crate fits badly, the app keeps its own code and says why.
- **The neutral layers cost a little indirection** in each adapter. It is the price of using the code from mobile and from a second toolkit, and the owner has chosen to pay it.
