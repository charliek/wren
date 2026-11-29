# Wren — Project Conventions

Wren is a structured Markdown notes app for macOS and Linux: plain `.md`
files in a fixed *Workspace → Section → Group → Note* hierarchy, one open
document at a time, and autosave. `docs/` (published with Zensical to
https://charliek.github.io/wren/) describes current behavior for users and
contributors. `discovery/` holds designs that are planned or in progress;
when one lands, move what users need into `docs/` and trim the note.

## Layout

- `crates/wren-board/`: boards (`Name.wren-board`), the second note kind.
  `docs/reference/board-format.md` is the file format's specification
  (schema 1, locked) and `discovery/boards.md` the design record.
  Toolkit-neutral, with no iced or Wren dependency (only `toml` and
  `unicode-segmentation`).
  `lib.rs` holds the model (`Board`, `Node`, `Edge`; unknown content kept
  as `toml` values) and the theme's `Palette`; `scene.rs` holds the display
  list, built from a board, a `Palette` and a text `Measure`, that both the
  canvas and the SVG writer draw, so the two cannot disagree.
  `FixedMeasure` is the font-free measurer for tests. `read.rs`,
  `write.rs` and `check.rs` are the loader, the canonical writer and the
  integrity check; `edit.rs` plus `edit/` plan each editing `Intent`;
  `route.rs` routes connectors; `svg.rs` and `drawio.rs` write the
  exports. `golden/format/` holds the bytes the canonical writer must
  reproduce: each `<name>.in.wren-board` writes to `<name>.out.wren-board`,
  and an `.out` alone writes to itself. `lock.rs` pins the length and
  digest of every file there: schema 1 is locked, so nothing in that folder
  changes. Full-count property tests and timings are
  ignored tests named `fuzz_*` and `perf_*`, run by `make fuzz-board` and
  `make perf-board`.
- `crates/wren-canvas/`: the board widget, kept free of Wren types as
  `wren-editor` is. It must not depend on `wren-core` or know app messages;
  the host passes in a `Palette`, a style, the font and a key policy. It
  paints a `wren_board::scene` through iced's geometry API as a custom
  advanced widget (not `canvas::Program`), and its interaction machine is a
  pure function. Test-only accessors sit behind its `test-support`
  feature, which `wren-iced/smoke-test` enables.
- `crates/wren-core/`: toolkit-neutral core, with no iced dependency.
  `ops.rs` holds the ordered `Session`, the one owner of every mutation.
  The rest: `scan.rs`/`reconcile.rs` (disk → model, with reconciliation off
  the UI thread), `fs_store.rs` (descriptor-relative, no-follow storage),
  `autosave.rs`, `index.rs` (search), `config.rs` (the app-managed workspace
  registry, `config.toml`), `settings.rs` (the user-owned `config.conf`),
  `keybind.rs` (triggers, platform default bindings, and the board
  layer), `kind.rs` (`NoteKind`, the kind a file name gives), and
  `theme.rs` (built-in palettes, with each theme's board hues and its task
  date and owner colours), `tasks.rs` (the task index: a record for each
  task line, fed by `index.rs` wherever it takes a note's text, queried by
  path, and built only with tasks on), `tasks_file.rs` (the app-managed
  `.wren/tasks.toml`: folder exclusions and each view's filters),
  `task_write.rs` (the line and front-matter plans a write from outside
  the editor makes, for `Op::EditTaskLine` and `Op::EditTaskSwitch`), and
  `owners.rs` (the `@owner`s that suggestions offer, read from the task
  index's records).
- `crates/wren-editor/`: the Markdown editor widget, kept free of Wren
  types so it can be extracted later. It must not depend on `wren-core` or
  `wren-spell`, or know app messages; the host passes in a `Style`, a
  `Palette`, the font, and spell check's `Proofreader`.
  `lib.rs` holds `EditorView` and `Message`; `widget.rs` is a fork of iced's
  text editor with the gutter, current line, and caret; `backend/` holds
  the two text engines behind `Content` (`iced.rs`, iced's own editor, and
  `owned.rs`, an owned cosmic-text editor drawn with `fill_raw`), and the
  editor tests run on both; plus `edit.rs` (range edits and the line
  endings their breaks take), `plain.rs` (the keys' plain plans while
  Markdown assist is off), `highlighter.rs` (spans and per-line
  decorations from `wren_markdown::block`), `history.rs` (snapshot
  undo), `find.rs`, `keys.rs` (the editor's own shortcuts), and
  `proof.rs` (the `Proofreader` trait and the suggestions menu),
  `popover.rs` plus `popover/` (the anchored popover that menu and the
  host's task menus and suggestions share, in Menu and Suggest modes),
  `hit.rs` (one hit test for a misspelling and the classifier's spans), and
  `line_edit.rs` (a host's whole-task-line edits, applied as one undo
  step). Test-only accessors sit behind its `test-support` feature, which
  `wren-iced/smoke-test` enables.
- `crates/wren-iced/`: the desktop app (binary `wren`).
  - `app.rs` holds `App`, `Message`, `update`, `view`, and `subscription`;
    its submodules live in `app/`: `commands.rs` (the command table and
    gateway), `palette.rs`, `preferences.rs` (settings, keymap, and theme),
    `spelling.rs` (the dictionary, `words.txt`, and the editor's
    proofreader), `workspace.rs` (loading and core events),
    `workspace_view.rs`, `navigation.rs`, `board.rs` (the board surface,
    the single writer and the export commands), `board_find.rs` (the jump
    palette and search reveal), `board_keys.rs` (the footer's hint line
    and the keys sheet), `board_dock.rs` (the tool dock over the canvas),
    `board_style_bar.rs` (the style bar over the canvas),
    `board_footer.rs` (the footer's undo, redo and zoom buttons),
    `board_harness.rs` (the `board.*` test
    requests), `board_edit_tests.rs`, and `board_spike.rs`
    (`--board-spike N`).
  - `board_export.rs` writes a board as SVG, PNG (through resvg) or
    draw.io, for the app and for `wren export`, which `cli.rs` parses;
    `tests/export_cli.rs` runs that command with no display.
  - `theme.rs` maps a `wren_core` theme to iced's and to the editor's
    `Style` and `Palette`.
  - Tasks, all behind the restart-only `tasks` setting:
    `app/tasks.rs` (the one clock, `App::today()`, and the day change),
    `app/task_commands.rs` (the line commands and the toggle),
    `app/task_menus.rs` (the status, priority and task menus and the box
    click), `app/task_footer.rs` (the status-bar line, fitted to its
    room), `app/task_suggest.rs` (suggestions and the owner cache),
    `app/calendar.rs` with `date_field.rs` (the calendar overlay and its
    text field), `app/task_form.rs` with `form_keys.rs` (the task form and
    its key wrapper), `app/tasks_view.rs` (the task view's surface in the
    editor pane, its scope, and its stops in Back and Forward history),
    `app/task_list.rs` (the view's list as data: filters, groups, order and
    held rows), `app/task_list_view.rs` with `app/task_list_view/` (the
    view's state; what any layout of it shares: `build.rs` the listing,
    `controls.rs` the filter bar and its menus, `menu.rs` the menu over
    the view, `keys.rs` and `clicks.rs` its input, `copies.rs` the app's
    copies of the keys it read, always dropped, `open.rs` a row's note
    opened, `footer.rs` the pane's footer; `list.rs`, the list
    layout's body, rows and keys; and the board layout: `board.rs` its
    columns, `board_keys.rs` its keys, `card.rs` a card, `card_drag.rs`
    the pure machine of a card dragged between columns and
    `card_pointer.rs` the app's side of it),
    `list_keys.rs` (the view's key wrapper), `card_drag_view.rs` (the
    board's pointer wrapper and the dragged card's ghost),
    `app/host_menu.rs`
    (a menu the app draws over the view), `app/task_target.rs` (the one
    write path for a row or the open note, and undo), `app/task_rows.rs`
    (a row's keys, clicks and writes), `app/task_describe.rs` (a row's
    description edited in place), `app/task_entry.rs` (header counts,
    Show tasks, the two hides and their marks), `app/notice.rs` (the
    message with Undo), `app/tasks_harness.rs` (the `tasks.*` test requests)
    and `app/tasks_baseline.rs` (the pinned behaviour with tasks off).
  - Widgets: `panes.rs` (resize), `drag*.rs` (drag and drop),
    `ellipsis.rs`, `keys.rs`, `field_keys.rs` (the text fields' editing
    keys, from the keymap), `line_field.rs` (a one-line field that hands
    Enter and Escape to its host), and `layers.rs` (a stack whose layers
    all hear a press something before them took).
  - `macos_menu.rs` is the native menu bar, built from the table in
    `menu.rs`, which is compiled on macOS, in tests and with `smoke-test`
    so its rules are checked on Linux.
- `crates/wren-markdown/`: Markdown structure and editing rules, with no
  iced or Wren dependency (only `unicode-segmentation`), so it can be
  extracted later. `block.rs` is the line classifier and container scanner,
  `outline.rs` the heading outline, and `edit.rs` plus `edit/` plan each
  editing `Intent` as an `EditPlan` of replacements. `block` is Wren's one
  classifier: the editor's highlighter and the search index's previews use
  it. Tasks live here too: `status.rs` (the status table), `date.rs`
  (civil dates and the date words), `span.rs` (typed spans of a line: its
  inline Markdown and a task's tokens), `task.rs` plus `task/` (reading a
  task line, writing it back token by token, `Change` and the line edit,
  `summary.rs` for the status-bar words, `suggest.rs` for what typing
  offers, `form.rs` for the task form's model), and `calendar.rs` (the
  calendar's model).
- `crates/wren-spell/`: spell checking, with no iced or Wren dependency
  (only `spellbook` and `unicode-segmentation`), so it can be extracted
  later. A `Speller` asks its `WordSource`s in order: a `Hunspell`
  dictionary (the bundled SCOWL `en_US` in `dict/`, described by
  `dict/SOURCE.md`) and the user's `WordList`.
- `crates/wren-sparkle/`: the macOS Sparkle updater bridge (`dlopen` plus
  Objective-C calls), the only crate allowed `unsafe`. It is empty on Linux.
- `vendor/`: patched copies of crates.io crates (`cosmic-text`,
  `iced_tiny_skia`, `iced_winit`, `swash`), wired in by the root
  `[patch.crates-io]`; `make check-patches` asserts they are the ones built.
  Each has a `WREN.md` describing its changes; `wren-editor`'s hanging
  indent needs the cosmic-text one, the spelling zigzag's cost on
  tiny-skia the iced_tiny_skia one, and the harness's screenshots and a
  board's trackpad pinch (macOS) the iced_winit one, which records each
  pinch for its window's next frame (`iced_winit::pinch`).
- `docs/`: the documentation site (`zensical.toml` at the root). Keep it
  in step with behavior changes: keybindings, settings, and on-disk rules.
- `discovery/`: working design notes, deliberately outside `docs/` because
  everything under `docs/` is published.
- `tools/`: the Python functional harness (`wrentest/`, which drives a real
  window over a private test socket), its unit tests (`wrentest_unit/`),
  packaging (`package.py`), `capture_scenes.py` for visual review,
  `check_updater.py` (the Sparkle check on a Mac), `update_appcast.py`
  (the release's appcast entry), `board_spike.py` (looks at and times
  the board viewer through `wren --board-spike N`), and `board_format.py`,
  a second implementation of the board file format, with which
  `board_fixtures.py` writes the board fixtures
  (`wrentest/fixtures/boards/`, a sample workspace) and `wren-board`'s
  format golden files.

## Architecture rules

- Every mutation goes through `Session` ops. Clicks, drags, palette
  commands, shortcuts, menu items, and tests all reach the same command
  path (`App::dispatch(Command::Run(id))`). The UI never keeps its own copy
  of the truth.
- Keybindings come from `wren_core::keybind` plus the user's `keybind`
  lines. Command keys (`note.new`, `palette.commands`, …) are the stable
  names for config, the palette, menus, and the test protocol. To add a
  command, add a `CommandId` and a `definitions!` row, and handle it in
  `run_command`. A row's scope is `App`, or `Editor` for a command whose key
  only the focused editor runs (through the `KeyPolicy` built from the
  keymap); `App::key_input` ignores Editor keys. A `board.*` command is
  `Board` scope: its key lives in the keymap's board layer, which only a
  focused board reads, and no board default shares a trigger with an App
  command. A board command is a `wren_canvas::Command` variant with its
  `key()`, a `BOARD_DEFINITIONS` row in `app/commands.rs` and, if it has a
  key, a `keybind::default_board_bindings` entry.
- One command key, **Mod**: ⌘ on macOS, Ctrl on Linux by default, and Alt on
  Linux with `linux-modifier = alt` (a palette command switches it live). A
  default table is written once with the logical `mod` and `opt` tokens (`opt`
  is the board's second key: ⌥ on macOS, the other of Ctrl and Alt on Linux),
  and `wren_core::keybind::Scheme` (a `Platform` plus a `LinuxModifier`)
  resolves them; `keybind` lines may use them too, so an override follows the
  switch. The few keys that do not follow Mod (move line Alt+↑/↓, spell
  suggest, word motion, board pointer modifiers) are exceptions, each with a
  comment and a test. `keys::alt_filter` still drops the text of Alt presses
  on Linux so shortcuts never type their letter.
- Autosave is a primary reliability requirement. Every note or workspace
  transition, and quit, flushes first, and a failed flush blocks the
  transition and keeps the draft.
- A board has one writer: `App::board_changed()` is the only place it sends
  `Op::EditDraft`, reached through `App::board_edit` or `dispatch`. Opening
  a board never writes it (the pristine rule), and only the visible surface
  writes, so the hidden editor never touches a board.
- Settle before any non-passive op: `App::settle_board()` commits an open
  label, cancels a gesture and drops a preview before a note switch, a
  palette or dialog, a blur, or quit, so a flush never writes half a drag.
- A task view is not a document. While `Surface::Tasks` shows, the note
  under it stays `Session.document`, and neither the editor nor the board
  viewer is mounted: `App::edit` and `App::board_edit` drop what is
  addressed to them, and the keyboard goes to the view
  (`App::pane_focus`), never to `note-editor`. A view's stops in Back and
  Forward history live in the app (`tasks_view::Trail`), hung after the
  Session's visits by their serials; the Session's history holds notes
  only, so nothing of a view is written to `.wren/workspace.toml`. Back
  and Forward run through `App::history_step`, and a view opens through
  `Command::ShowTasks`.
- With `tasks = off` (restart-only) the shared classifier
  accepts only the boxes it always did, the toggle writes no stamp, and no
  task command, key or file exists (the harness's `tasks.get` alone still
  answers, `{"tasks": false}`): `tasks_baseline.rs` and
  `test_tasks_baseline.py` pin it. No task index is built, and
  `.wren/tasks.toml` is neither read nor written; with tasks on it is
  created only once something is set. Task dates come from `App::today()`,
  which `WREN_TEST_TODAY` pins under `smoke-test`. A structured change to an
  existing task (menus, commands, suggestions, the form's edits) goes
  through `wren_markdown::task::edit`, as one `EditPlan` that carries the
  line it expects; ordinary typing and the form's conversion of a plain
  line do not.
- With `boards = off` no board is listed, opened or written, and the state
  file stays byte-identical to what Wren 0.1 writes. Its v1 keys
  `history`, `history_position`, `recent` and `last_open_note` hold
  Markdown paths only (`selection` may name a board); the mixed lists go
  in `[navigation]`.

## Style

- Flat modules and concrete types. No `Manager`/`Service`/`Helper` names.
- Errors are returned, not logged and swallowed.
- Unit tests live inline in `#[cfg(test)] mod tests`; filesystem
  integration tests go in `crates/wren-core/tests/`.
- Comments only for a non-obvious *why*. No committed `TODO`s.
- `unsafe_code` is forbidden workspace-wide; macOS integration uses safe
  crates (`muda`). The one exception is `crates/wren-sparkle`, because
  Sparkle has no safe binding. Keep its Objective-C surface minimal, and give
  every `unsafe` block a `SAFETY:` comment (clippy enforces it).

## Verifying changes

```sh
make check                       # fmt, clippy (normal + smoke-test), all Rust tests, Python units
ICED_BACKEND=tiny-skia make smoke-x11   # real-window functional suite under Xvfb (~2.5 min)
make smoke-wayland               # same suite on headless Weston, minus X11-native cases
uv run --locked --group docs zensical build --strict  # docs site; run for changes under docs/
make fuzz-board && make perf-board   # after changing wren-board; perf-board needs a quiet machine
make perf-tasks                  # after changing the task index (wren-core `tasks.rs`); a quiet machine
```

- Task changes: `make smoke-tasks` runs `tools/wrentest/test_tasks_*.py` on
  both engines with `tasks` off and then on, and CI runs one lane (X11,
  tiny-skia) with `WRENTEST_TASKS=on`. `capture_scenes.py --only tasks`
  shoots the task scenes.
- **Never run a normal `cargo build` while a smoke suite is running.** It
  replaces `target/debug/wren` (the smoke-test build), and every later
  launch in that run fails with "unsupported or duplicate option".
- To look at the real screens, build with `--features smoke-test`, then run
  `tools/capture_scenes.py` (under `tools/run_display.py x11 -- …` on
  Linux). It writes one PNG per scene to `target/scenes/<theme>/`
  (`--engine advanced` writes to `target/scenes/advanced/<theme>/`).
- Board changes: run the board files alone with
  `make smoke-x11 SMOKE_TESTS='tools/wrentest/test_board*.py'`, the whole
  X11 suite with `WRENTEST_BOARDS=off` and again with `on`, and
  `capture_scenes.py --only boards`. After touching `keybind.rs`,
  `app/commands.rs`, `app/preferences.rs` or `macos_menu.rs`, lint the
  macOS code from Linux:
  `cargo clippy --locked --target aarch64-apple-darwin -p wren-iced --all-targets --features smoke-test -- -D warnings`.
- macOS over ssh: rsync the tree (excluding `target/`, `.venv/`,
  `.claude/`) to a Mac and build there. `capture_scenes.py` works over ssh
  against a real Metal window when a user is logged in at the console.
  Synthetic keystrokes through `osascript` need an Accessibility grant
  that ssh sessions don't have.
- Updater changes: on a Mac, `cargo build --features smoke-test`,
  `third_party/sparkle/fetch.sh`, then `python3 tools/check_updater.py`.

## Branches and commits

Work lands directly on `main` in small verified commits, and each commit
must build and pass the gates above. CI's aggregate `ci-success` check
covers the Rust jobs (Linux and macOS), the harness units, and all four
Linux display/renderer smoke lanes.
