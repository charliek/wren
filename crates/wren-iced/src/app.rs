use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use iced::theme::Mode;
use iced::widget::{button, column, container, responsive, row, text, text_input};
use iced::{Element, Fill, Subscription, Task};
use wren_core::model::{GroupId, NoteId, SectionId};
use wren_core::ops::{Op, Session};
use wren_core::theme::{self as definitions, Theme};
use wren_editor::EditorView;

pub use crate::cli::Options;
use crate::{fonts, theme};

mod board;
mod board_dock;
mod board_find;
mod board_footer;
mod board_keys;
mod board_spike;
mod board_style_bar;
mod calendar;
mod columns;
mod workspace;
mod workspace_view;

pub(crate) mod commands;
mod gestures;
mod host_menu;
mod navigation;
mod notice;
mod palette;
mod preferences;
mod spelling;
mod task_commands;
mod task_describe;
mod task_entry;
mod task_footer;
mod task_form;
mod task_list;
mod task_list_view;
mod task_menus;
mod task_rows;
mod task_suggest;
mod task_target;
mod tasks;
mod tasks_view;
mod workspaces;

use crate::panes::Widths;
use commands::{Command, Processed};
use navigation::Filters;
use palette::Palette;
use workspace::{Dialog, LoadOutcome, Loading};

#[cfg(feature = "smoke-test")]
mod board_harness;
#[cfg(feature = "smoke-test")]
mod tasks_harness;
#[cfg(feature = "smoke-test")]
mod test_requests;

pub struct App {
    definition: Theme,
    toolkit_theme: iced::Theme,
    system_mode: Mode,
    /// A theme forced by the smoke/test harness, bypassing settings.
    theme_override: Option<Theme>,
    /// The theme or font picker row shown live; see `sync_preview`.
    preview: preferences::Preview,
    preferences: preferences::Preferences,
    spelling: spelling::Spelling,
    clock: tasks::Clock,
    /// What the status bar's task line last found; see `App::caret_task`.
    task_memo: tasks::TaskMemo,
    /// The calendar, while it is open over the note.
    calendar: Option<calendar::Open>,
    /// Presses of Escape the calendar's field took that the app's key
    /// handling has yet to hear of.
    calendar_escapes: u32,
    /// The task form, while it is open over the note.
    task_form: Option<task_form::Open>,
    /// Presses of Escape the task form, its calendar or its fields took
    /// that the app's key handling has yet to hear of.
    form_escapes: u32,
    /// The editor's source of menus: the task menus' and the calendar's.
    task_source: std::sync::Arc<calendar::TaskSource>,
    /// What the calendar's source was last told the caret's line is for.
    due_key: Option<calendar::DueKey>,
    /// The editor's source of suggestions on task lines.
    suggestions: std::sync::Arc<task_suggest::TaskSuggestions>,
    /// Whether the editor has been given it.
    suggest_installed: bool,
    /// The owners the suggestions offer, kept up with the index.
    owners: wren_core::owners::Owners,
    /// The footers' measured label widths; see `task_footer::Widths`.
    label_widths: task_footer::Widths,
    /// The task views in Back and Forward history, and the one in the
    /// pane; see `tasks_view::Trail`. Empty with tasks off.
    task_views: tasks_view::Trail,
    /// The task writes made from outside the editor that can be undone;
    /// see `task_target`.
    task_writes: task_target::Writes,
    /// The list of the task view in the pane: what it shows, its
    /// selection, its keyboard and its menu; see `task_list_view`.
    task_list: task_list_view::ListState,
    /// The message with Undo at the foot of the pane, while it shows; see
    /// `notice`. Never with tasks off.
    notice: Option<notice::Shown>,
    /// How many messages have shown, which numbers the next.
    notice_serial: u64,
    /// Each time the keyboard was given to a column: the surface the pane
    /// showed when it was the pane's, `None` for a browser column.
    #[cfg(test)]
    focus_given: std::cell::RefCell<Vec<Option<board::Surface>>>,
    editor: EditorView,
    /// The open note as a board, when it is one and its text parses; see
    /// `board::Surface`. The editor is empty meanwhile.
    board: Option<wren_canvas::BoardView>,
    /// Why the open board is shown as raw text in the editor instead.
    board_error: Option<wren_board::ParseError>,
    board_viewports: board::Viewports,
    /// How many drafts the open board has sent, plus its reloads.
    board_revision: u64,
    /// The tool dock's open menu, if any.
    dock_menu: Option<board_dock::Menu>,
    /// The shape last armed, which the dock's folded shapes button shows
    /// while none is.
    dock_shape: wren_board::Shape,
    /// The style bar's open menu, if any.
    style_menu: Option<board_style_bar::Menu>,
    /// The style bar's control the pointer is over, whose command the
    /// board previews; see `App::style_bar_patch`.
    style_hover: Option<wren_canvas::Command>,
    /// The generated board of `--board-spike`, shown in place of the editor.
    board_spike: Option<wren_canvas::BoardView>,
    /// What the Board menu's items were last enabled from; `None` until the
    /// first sync and after the menu is built again.
    #[cfg(any(target_os = "macos", test))]
    menu_inputs: Option<preferences::MenuInputs>,
    /// How many times the Board menu was recomputed, and what it showed.
    #[cfg(test)]
    menu_syncs: usize,
    #[cfg(test)]
    menu_synced: Vec<(&'static str, bool)>,
    find_open: bool,
    find_query: String,
    words: usize,
    /// When `words` is next recounted, after an edit.
    words_due: Option<Instant>,
    edit_revision: u64,
    edit_micros: Vec<u64>,
    window: Option<iced::window::Id>,
    session: Option<Session>,
    workspace_mode: bool,
    workspace_path: String,
    loading: Option<Loading>,
    load_generation: u64,
    selected_section: Option<SectionId>,
    selected_group: Option<GroupId>,
    selected_note: Option<NoteId>,
    editor_note: Option<NoteId>,
    banner: Option<String>,
    conflict_copy: Option<(u64, wren_core::fs_store::RelPath)>,
    dialog: Option<Dialog>,
    quit_pending: bool,
    flush_on_load: bool,
    config: Option<wren_core::config::Config>,
    registry_warning: Option<String>,
    metadata_warning: Option<String>,
    banner_kind: workspace::WarningKind,
    registration_name: Option<String>,
    folder_serial: u64,
    folder_request: Option<u64>,
    folder_correlation: Option<u64>,
    /// A board export waiting for its save dialog or being written; see
    /// `board::Export`.
    board_export: Option<board::Export>,
    /// A quit asked for while an export was being written, which runs
    /// once it is.
    quit_after_export: bool,
    action_serial: u64,
    last_processed: Option<Processed>,
    palette: Option<Palette>,
    /// Where the outline palette opened; see `sync_outline`.
    outline_origin: Option<palette::OutlineOrigin>,
    /// Where the jump palette opened on a board; see `sync_board_nodes`.
    board_nodes: Option<board_find::NodesOrigin>,
    /// The board the actions palette opened on; see `sync_actions`.
    actions_origin: Option<palette::ActionsOrigin>,
    widths: Widths,
    column: columns::Column,
    /// Browser panes folded from the left (0–2) by keyboard moves.
    fold: usize,
    focus: bool,
    filters: Filters,
    viewport: iced::Size,
    /// The window's scale factor, which a board needs for precise wheel
    /// deltas and iced does not give a widget.
    scale_factor: f32,
    spring_section: Option<SectionId>,
    gesture_generation: u64,
    drag_preview: Option<crate::drag::Preview>,
    resizing: Option<(crate::panes::Pane, f32)>,
    #[cfg(feature = "smoke-test")]
    test_sandbox: Option<PathBuf>,
    #[cfg(feature = "smoke-test")]
    workspace_reply: Option<Arc<crate::test_ipc::Request>>,
    #[cfg(feature = "smoke-test")]
    quit_reply: Option<Arc<crate::test_ipc::Request>>,
    #[cfg(feature = "smoke-test")]
    ready: bool,
    #[cfg(feature = "smoke-test")]
    smoke: Option<crate::smoke::Request>,
    #[cfg(feature = "smoke-test")]
    endpoint: Option<crate::test_ipc::Endpoint>,
    #[cfg(feature = "smoke-test")]
    capture_pending: bool,
    /// A test holds the session's timer, so autosave cannot write a draft
    /// before the test has armed a storage fault.
    #[cfg(feature = "smoke-test")]
    timer_held: bool,
    #[cfg(feature = "smoke-test")]
    frames: crate::test_capture::Frames,
    /// How long each recent `view` took to build, for the harness's idle
    /// and per-key ceilings. `view` takes `&self`, hence the cell.
    #[cfg(feature = "smoke-test")]
    view_micros: std::cell::RefCell<std::collections::VecDeque<u64>>,
    #[cfg(feature = "smoke-test")]
    board_perf: board_spike::Perf,
    /// A clipboard of the app's own, which the harness turns on where the
    /// display server gives the app none (headless Weston): its text, or
    /// `None` for the system clipboard.
    #[cfg(feature = "smoke-test")]
    test_clipboard: Option<String>,
    /// When the app was built, which `perf.board` times a board's opening from.
    #[cfg(feature = "smoke-test")]
    launched: Instant,
}

#[derive(Debug, Clone)]
pub enum Message {
    SystemTheme(Mode),
    ChooseTheme(Option<Theme>),
    Editor(wren_editor::Message),
    /// Input from the board viewer that shows the open note.
    Board(wren_canvas::Message),
    BoardSpike(wren_canvas::Message),
    Core(Op),
    Command(Command),
    /// Input from the calendar's card.
    Calendar(calendar::Event),
    /// Input from the task form.
    TaskForm(task_form::Event),
    /// Input from the task view in the pane.
    TaskView(tasks_view::Event),
    /// Input from the message with Undo.
    Notice(notice::Event),
    /// The board's tool dock opens one of its menus, or closes it.
    DockMenu(Option<board_dock::Menu>),
    /// The board's style bar opens one of its menus, or closes it.
    StyleMenu(Option<board_style_bar::Menu>),
    /// The pointer comes onto a style bar control that previews, or leaves.
    StyleHover(board_style_bar::Hover),
    PaletteOpen(palette::Mode),
    PaletteQuery(String),
    PaletteChoose(u64, palette::Key),
    PaletteClose,
    PaletteRevealed,
    Key(crate::keys::Input),
    /// The app's copy of a shortcut press the task form took
    /// (`task_form::keys_with_form`).
    FormShortcut(wren_core::keybind::Accel),
    /// A command key chosen from the native menu bar.
    #[cfg(target_os = "macos")]
    MenuCommand(String),
    FolderChosen(u64, Option<PathBuf>),
    /// Where the save dialog of the board export with this tag was told
    /// to write, if anywhere.
    BoardExportChosen(u64, Option<PathBuf>),
    /// The worker of the board export with this tag has finished.
    BoardExportWritten(u64),
    Revealed {
        correlation: u64,
        generation: u64,
        result: Result<(), String>,
    },
    Drag(u64, crate::drag::DragEvent),
    Resize(u64, crate::panes::ResizeEvent),
    Tick,
    /// The tasks timer asks whether the local date has changed.
    DayCheck,
    Loaded(u64, Arc<Mutex<Option<LoadOutcome>>>),
    /// The dictionary and the first read of `words.txt`, loaded off the UI
    /// thread at launch.
    SpellLoaded(spelling::Loaded),
    Reconciled(wren_core::reconcile::ReconcileResult),
    DialogName(String),
    /// A kind pill of the New note dialog was clicked.
    DialogNoteKind(wren_core::kind::NoteKind),
    /// Tab (`false`) or Shift+Tab (`true`) that no widget took: the New
    /// note dialog steps its kind pills, and a browser column moves one
    /// column right or left.
    Tab(bool),
    /// Tab's column move, after [`Message::Tab`] found no filter box typing.
    ColumnTab(bool),
    SubmitDialog,
    ConfirmTrash,
    CancelDialog,
    DismissBanner,
    FindChanged(String),
    FindNext,
    FindPrevious,
    FindClose,
    Escape,
    Window(iced::window::Id, iced::window::Event),
    #[cfg(feature = "smoke-test")]
    FirstFrame(Result<(), String>),
    /// A redraw began while `perf.board` was timing the board.
    #[cfg(feature = "smoke-test")]
    BoardPulse(Result<(), String>),
    #[cfg(feature = "smoke-test")]
    CaptureFailed(std::sync::Arc<crate::test_ipc::Request>, String),
    #[cfg(feature = "smoke-test")]
    RendererReady(iced::window::Id, iced::system::Information),
    #[cfg(feature = "smoke-test")]
    Captured(iced::window::Screenshot),
    #[cfg(feature = "smoke-test")]
    Test(crate::test_ipc::Incoming),
    #[cfg(feature = "smoke-test")]
    RpcCaptured(
        std::sync::Arc<crate::test_ipc::Request>,
        std::path::PathBuf,
        iced::window::Screenshot,
    ),
    #[cfg(feature = "smoke-test")]
    Reply(
        std::sync::Arc<crate::test_ipc::Request>,
        Result<serde_json::Value, String>,
    ),
    /// Where the board widget sits and whether it has the keyboard, read
    /// for a `board.*` harness request.
    #[cfg(feature = "smoke-test")]
    BoardProbed(
        std::sync::Arc<crate::test_ipc::Request>,
        Box<board_harness::Placement>,
    ),
    /// An editor command's shortcut, routed as the editor widget routes
    /// it: `Some` only while the editor has the keyboard.
    #[cfg(feature = "smoke-test")]
    EditorShortcut(
        std::sync::Arc<crate::test_ipc::Request>,
        Option<wren_editor::KeyRoute>,
    ),
    /// A board command's shortcut, as the board widget publishes it:
    /// `Some` only while a board has the keyboard.
    #[cfg(feature = "smoke-test")]
    BoardShortcut(
        std::sync::Arc<crate::test_ipc::Request>,
        Option<wren_canvas::Command>,
    ),
}

/// The evaluation editor's text size: iced's default, which its footer's
/// labels take.
const EVALUATION_TEXT: f32 = 16.0;

/// How long the footer's word count may lag the text. Counting reads the
/// whole note, too slow in a debug build to repeat on every keystroke.
const WORD_COUNT_DELAY: Duration = Duration::from_millis(250);

pub fn spike_text(large: bool) -> String {
    if large {
        (0..5000)
            .map(|line| {
                format!("- Line {line:04}: Markdown **editing**, `code`, and Unicode café 🐦.")
            })
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        "# Wren editor spike\n\nThis is an in-memory editor evaluation, not a saved note.\n\n## Try the editor\n\n- Type Markdown, select text, and use the system clipboard.\n- Use **Ctrl+Z** to undo and **Ctrl+Shift+Z** to redo.\n- Press Ctrl+F to find text; Enter moves to the next match.\n- Soft wrap is enabled. Emoji and accents remain plain UTF-8.\n\n```rust\nlet notes = \"files are the truth\";\n```\n\n- [ ] Evaluate typing and navigation\n- [x] Keep the editor behind a toolkit seam\n".into()
    }
}

impl App {
    pub fn new(options: Options) -> (Self, Task<Message>) {
        // Unit tests must never read or write the user's real configuration.
        if cfg!(test) {
            return Self::with_config(options, None, None);
        }
        let config = (!options.editor).then(wren_core::config::Config::load);
        Self::with_config(options, config, wren_core::settings::path())
    }

    fn with_config(
        options: Options,
        config: Option<wren_core::config::Config>,
        settings_path: Option<PathBuf>,
    ) -> (Self, Task<Message>) {
        #[cfg(feature = "smoke-test")]
        let theme_override = options.smoke.as_ref().map(|request| request.theme);
        #[cfg(not(feature = "smoke-test"))]
        let theme_override: Option<Theme> = None;
        let words_path = settings_path
            .as_deref()
            .map(wren_core::settings::words_path);
        #[cfg(feature = "smoke-test")]
        let launched = Instant::now();
        let board_spike = options.board_spike;
        let preferences = preferences::Preferences::load(settings_path);
        let definition = preferences.theme(Mode::None).0;
        let mut registry_warning = config
            .as_ref()
            .and_then(|config| config.warning().map(str::to_owned));
        let workspace = options.workspace.clone().or_else(|| {
            let config = config.as_ref()?;
            let active = config.active()?;
            match config.validate_registration(active) {
                Ok(path) => Some(path),
                Err(error) => {
                    registry_warning = Some(match registry_warning.take() {
                        Some(warning) => format!("{warning} {error}"),
                        None => error,
                    });
                    None
                }
            }
        });
        let contents = if options.editor {
            spike_text(options.large_spike)
        } else {
            String::new()
        };
        let words = contents.split_whitespace().count();
        let engine = preferences::backend_kind(preferences.settings.editor_engine);
        let tasks = preferences.tasks;
        let mut app = Self {
            definition,
            toolkit_theme: theme::from_definition(definition),
            system_mode: Mode::None,
            theme_override,
            preview: preferences::Preview::default(),
            preferences,
            spelling: spelling::Spelling::new(words_path.clone()),
            #[cfg(feature = "smoke-test")]
            clock: tasks::Clock::launch(options.today, tasks),
            #[cfg(not(feature = "smoke-test"))]
            clock: tasks::Clock::launch(None, tasks),
            task_memo: tasks::TaskMemo::default(),
            calendar: None,
            calendar_escapes: 0,
            task_form: None,
            form_escapes: 0,
            task_source: std::sync::Arc::default(),
            due_key: None,
            suggestions: std::sync::Arc::default(),
            suggest_installed: false,
            owners: wren_core::owners::Owners::default(),
            label_widths: task_footer::Widths::default(),
            task_views: tasks_view::Trail::default(),
            task_writes: task_target::Writes::default(),
            task_list: task_list_view::ListState::default(),
            notice: None,
            notice_serial: 0,
            #[cfg(test)]
            focus_given: Default::default(),
            editor: EditorView::with_backend(engine, &contents),
            board: None,
            board_error: None,
            board_viewports: board::Viewports::new(),
            board_revision: 0,
            dock_menu: None,
            dock_shape: wren_board::Shape::Rect,
            style_menu: None,
            style_hover: None,
            board_spike: None,
            #[cfg(any(target_os = "macos", test))]
            menu_inputs: None,
            #[cfg(test)]
            menu_syncs: 0,
            #[cfg(test)]
            menu_synced: Vec::new(),
            find_open: false,
            find_query: String::new(),
            words,
            words_due: None,
            edit_revision: 0,
            edit_micros: Vec::new(),
            window: None,
            session: None,
            workspace_mode: !options.editor,
            workspace_path: String::new(),
            loading: None,
            load_generation: 0,
            selected_section: None,
            selected_group: None,
            selected_note: None,
            editor_note: None,
            banner: None,
            conflict_copy: None,
            dialog: None,
            quit_pending: false,
            flush_on_load: false,
            config,
            registry_warning,
            metadata_warning: None,
            banner_kind: workspace::WarningKind::General,
            registration_name: None,
            folder_serial: 0,
            folder_request: None,
            folder_correlation: None,
            board_export: None,
            quit_after_export: false,
            action_serial: 0,
            last_processed: None,
            palette: None,
            outline_origin: None,
            board_nodes: None,
            actions_origin: None,
            widths: Widths::default(),
            column: columns::Column::Editor,
            fold: 0,
            focus: false,
            filters: Filters::default(),
            viewport: iced::Size::new(1280.0, 800.0),
            scale_factor: 1.0,
            spring_section: None,
            gesture_generation: 1,
            drag_preview: None,
            resizing: None,
            #[cfg(feature = "smoke-test")]
            test_sandbox: options
                .test_socket
                .as_ref()
                .and_then(|path| path.parent())
                .map(PathBuf::from),
            #[cfg(feature = "smoke-test")]
            workspace_reply: None,
            #[cfg(feature = "smoke-test")]
            quit_reply: None,
            #[cfg(feature = "smoke-test")]
            ready: false,
            #[cfg(feature = "smoke-test")]
            smoke: options.smoke.map(|request| *request),
            #[cfg(feature = "smoke-test")]
            endpoint: options.endpoint,
            #[cfg(feature = "smoke-test")]
            capture_pending: false,
            #[cfg(feature = "smoke-test")]
            timer_held: false,
            #[cfg(feature = "smoke-test")]
            frames: crate::test_capture::Frames::default(),
            #[cfg(feature = "smoke-test")]
            view_micros: Default::default(),
            #[cfg(feature = "smoke-test")]
            board_perf: Default::default(),
            #[cfg(feature = "smoke-test")]
            test_clipboard: None,
            #[cfg(feature = "smoke-test")]
            launched,
        };
        app.apply_preferences();
        if let Some(count) = board_spike {
            if let Err(error) = app.open_board_spike(count) {
                app.banner = Some(error);
            }
        }
        if let Some(warning) = app.startup_settings_warning() {
            app.banner = Some(warning);
        }
        let opening = workspace.map_or_else(Task::none, |path| {
            app.apply_core(Op::OpenWorkspace { path })
                .unwrap_or_else(|error| {
                    app.banner = Some(error);
                    Task::none()
                })
        });
        (
            app,
            Task::batch([
                iced::system::theme().map(Message::SystemTheme),
                opening,
                spelling::load(words_path),
            ]),
        )
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        let task = self.handle(message);
        // The palette and the dialogs take the keyboard, so the suggestions
        // menu, or any popover of the editor's, never stays open under one
        // (rule 4.4.8).
        if self.palette.is_some() || self.dialog.is_some() {
            self.editor.close_popover();
        }
        // With tasks off (a setting read at launch) none of it exists, and
        // the app does no work for it.
        let (calendar, form) = if self.preferences.tasks {
            let calendar = self.sync_calendar();
            let form = self.sync_task_form();
            let list = self.sync_task_list();
            self.sync_due_target();
            self.sync_suggestions();
            (calendar, Task::batch([form, list]))
        } else {
            (Task::none(), Task::none())
        };
        // The note, the loading state and the setting can each change on any
        // message, and the editor must see the proofreader before it draws.
        self.sync_proofreader();
        // Every way a picker row gets highlighted, or the picker closes,
        // arrives as a message, so the preview follows from here.
        let preview = self.sync_preview();
        #[cfg(any(target_os = "macos", test))]
        self.sync_menu();
        Task::batch([task, preview, calendar, form])
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            #[cfg(feature = "smoke-test")]
            Message::Test(event) => match event {
                crate::test_ipc::Incoming::Request(request) => return self.handle_test(request),
                crate::test_ipc::Incoming::Failed(error) => {
                    self.banner = Some(format!("Test transport stopped: {error}. The window remains open so unsaved changes can be recovered."));
                }
            },
            #[cfg(feature = "smoke-test")]
            Message::RpcCaptured(request, path, capture) => {
                self.capture_pending = false;
                request.respond(crate::smoke::save_capture(&capture, &path)
                    .map(|()| serde_json::json!({"width":capture.size.width,"height":capture.size.height}))
                    .map_err(|error| error.to_string()));
            }
            #[cfg(feature = "smoke-test")]
            Message::Reply(request, result) => request.respond(result),
            #[cfg(feature = "smoke-test")]
            Message::BoardProbed(request, placement) => {
                return self.board_probed(&request, *placement)
            }
            #[cfg(feature = "smoke-test")]
            Message::EditorShortcut(request, route) => {
                let message = match route {
                    Some(wren_editor::KeyRoute::Intent(intent)) => {
                        Some(wren_editor::Message::Intent(intent))
                    }
                    Some(wren_editor::KeyRoute::Suggest) => Some(wren_editor::Message::Spell(
                        wren_editor::SpellEvent::OpenAtCaret,
                    )),
                    Some(wren_editor::KeyRoute::Popover(id)) => Some(wren_editor::Message::Spell(
                        wren_editor::SpellEvent::Request(id),
                    )),
                    Some(wren_editor::KeyRoute::Command(payload)) => {
                        Some(wren_editor::Message::Command(payload))
                    }
                    Some(wren_editor::KeyRoute::Edit(wren_editor::EditKey::Undo)) => {
                        Some(wren_editor::Message::Undo)
                    }
                    Some(wren_editor::KeyRoute::Edit(wren_editor::EditKey::Redo)) => {
                        Some(wren_editor::Message::Redo)
                    }
                    Some(wren_editor::KeyRoute::Edit(wren_editor::EditKey::SelectAll)) => Some(
                        wren_editor::Message::Action(iced::widget::text_editor::Action::SelectAll),
                    ),
                    // The clipboard keys need the widget's clipboard, which
                    // the request refuses them for.
                    Some(
                        wren_editor::KeyRoute::Edit(_)
                        | wren_editor::KeyRoute::Host
                        | wren_editor::KeyRoute::Pass,
                    )
                    | None => None,
                };
                let task = message
                    .map_or_else(Task::none, |message| self.update(Message::Editor(message)));
                request.respond(Ok(self.navigation_snapshot()));
                return task;
            }
            #[cfg(feature = "smoke-test")]
            Message::BoardShortcut(request, command) => {
                let epoch = self.board.as_ref().map_or(0, wren_canvas::BoardView::epoch);
                let task = command.map_or_else(Task::none, |command| {
                    self.update(Message::Board(wren_canvas::Message::Command(
                        epoch, command,
                    )))
                });
                request.respond(Ok(self.navigation_snapshot()));
                return task;
            }
            Message::SystemTheme(mode) => {
                self.system_mode = mode;
                self.apply_theme();
                self.retheme_board_spike();
            }
            Message::ChooseTheme(definition) => {
                self.theme_override = definition;
                self.apply_theme();
                self.retheme_board_spike();
            }
            Message::Editor(message) => return self.edit(message),
            Message::Board(message) => return self.board_edit(message),
            Message::BoardSpike(message) => return self.board_spike_input(message),
            Message::Core(op) => return self.process_core(op).task,
            Message::Command(command) => return self.dispatch(command).task,
            Message::Calendar(event) => return self.calendar_event(event),
            Message::TaskForm(event) => return self.task_form_event(event),
            Message::TaskView(event) => return self.task_view_event(event),
            Message::Notice(event) => return self.notice_event(event),
            // Opening a menu of a bar finishes an open label first, as a
            // click on one of its controls does: the keys typed next are
            // not the label's, and a style menu's rows preview on the
            // board, which an open label keeps to itself. A draft that did
            // not reach the Session is on the banner, and the menu stays
            // shut.
            Message::DockMenu(menu) => {
                if menu.is_some() && self.settle_board().is_err() {
                    return Task::none();
                }
                self.dock_menu = menu;
                self.style_menu = None;
            }
            Message::StyleMenu(menu) => {
                if menu.is_some() && self.settle_board().is_err() {
                    return Task::none();
                }
                self.style_menu = menu;
                self.dock_menu = None;
            }
            Message::StyleHover(hover) => match hover {
                board_style_bar::Hover::Enter(command) => self.style_hover = Some(command),
                board_style_bar::Hover::Leave(command) => {
                    if self.style_hover == Some(command) {
                        self.style_hover = None;
                    }
                }
            },
            Message::PaletteOpen(mode) => return self.open_palette(mode).task,
            Message::PaletteQuery(query) => return self.palette_query(query).task,
            Message::PaletteChoose(generation, key) => {
                return self.activate_palette_key(generation, key).task
            }
            Message::PaletteClose => return self.close_palette().task,
            Message::PaletteRevealed => {}
            Message::FolderChosen(tag, path) => return self.folder_chosen(tag, path).task,
            Message::BoardExportChosen(tag, path) => {
                return self.board_export_chosen(tag, path).task
            }
            Message::BoardExportWritten(tag) => return self.board_export_written(tag),
            Message::Revealed {
                correlation,
                generation,
                result,
            } => {
                if generation != self.workspace_generation() {
                    return Task::none();
                }
                let warning = result
                    .err()
                    .map(|error| format!("Could not reveal item: {error}"));
                if let Some(warning) = &warning {
                    self.banner = Some(warning.clone());
                    self.banner_kind = workspace::WarningKind::General;
                }
                self.last_processed = Some(Processed {
                    correlation,
                    disposition: if warning.is_some() {
                        commands::Disposition::Blocked
                    } else {
                        commands::Disposition::Completed
                    },
                    warning,
                });
            }
            Message::Drag(generation, event) => return self.drag_event(generation, event),
            Message::Resize(generation, event) => return self.resize_event(generation, event),
            Message::Key(input) => return self.key_input(input),
            Message::FormShortcut(accel) => return self.form_shortcut(&accel),
            #[cfg(target_os = "macos")]
            Message::MenuCommand(key) => return self.menu_command(&key),
            Message::DayCheck => self.check_day(),
            Message::Tick => {
                // A card dragged near a side of the task board scrolls it.
                // A card is held only with tasks on: with them off no
                // clock is read for one.
                let scrolled = self.card_drag_tick();
                self.count_words(Instant::now());
                #[cfg(feature = "smoke-test")]
                if self.timer_held {
                    return scrolled;
                }
                // A message exists only with tasks on: with them off no
                // clock is read for one.
                if self.notice.is_some() {
                    self.expire_notice(Instant::now());
                }
                if self.session.is_some() {
                    let task = self.process_core(Op::Tick).task;
                    return Task::batch([scrolled, self.spawn_reconcile(task)]);
                }
                return scrolled;
            }
            Message::Reconciled(result) => return self.reconciled(result),
            Message::Loaded(generation, outcome) => {
                return self.workspace_loaded(generation, outcome)
            }
            Message::SpellLoaded(loaded) => self.spell_loaded(loaded),
            Message::DialogName(name) => {
                if let Some(dialog) = &mut self.dialog {
                    dialog.name = name;
                }
            }
            Message::DialogNoteKind(kind) => return self.choose_note_kind(kind),
            Message::Tab(reverse) => return self.tab(reverse),
            Message::ColumnTab(reverse) => return self.column_tab(reverse),
            Message::SubmitDialog => return self.submit_dialog(false),
            Message::ConfirmTrash => return self.submit_dialog(true),
            Message::CancelDialog => {
                self.dialog = None;
                return self.pane_focus();
            }
            Message::DismissBanner => {
                self.conflict_copy = None;
                if self.banner.is_some() {
                    if self.banner == self.metadata_warning {
                        self.metadata_warning = None;
                    }
                    self.banner = self.metadata_warning.clone();
                    self.banner_kind = workspace::WarningKind::Metadata;
                } else {
                    self.registry_warning = None;
                }
            }
            Message::FindChanged(query) => {
                self.find_query = query;
                self.editor.set_find_query(&self.find_query);
                self.editor.find_next();
            }
            Message::FindNext => {
                self.editor.find_next();
            }
            Message::FindPrevious => {
                self.editor.find_previous();
            }
            Message::FindClose => {
                self.find_open = false;
                return self.pane_focus();
            }
            Message::Escape => {
                // The calendar and the task form are above everything else
                // either can be open with.
                if self.calendar.is_some() {
                    return self.cancel_calendar();
                }
                if self.task_form.is_some() {
                    return self.escape_task_form();
                }
                // Then a row's description edited in place, the menu over
                // the task view, and a control of the view's, each of which
                // gives the keyboard back to its list.
                if self.cancel_describe() {
                    return self.task_view_focus();
                }
                if self.close_task_menu() || self.unfocus_task_control() {
                    return Task::none();
                }
                // An open suggestions menu, or any popover of the editor's,
                // is the topmost thing Escape closes; the editor keeps the
                // keyboard and the find bar stays.
                if self.editor.dismiss_popover() {
                    return Task::none();
                }
                // So is a menu of the board's bars, and the board keeps it.
                if self.close_board_menus() {
                    return Task::none();
                }
                self.cancel_gestures();
                // Esc closes the topmost overlay and keeps the active column;
                // with none open, it returns the keyboard to the editor, or
                // to the task view in its place, where it does nothing more
                // (discovery/tasks-build.md §10, the Escape rule).
                if self.palette.take().is_some() || self.dialog.take().is_some() {
                    return self.column_focus();
                }
                self.find_open = false;
                return self.return_to_editor();
            }
            Message::Window(id, event) => match event {
                iced::window::Event::Opened { size, .. } => {
                    self.viewport = size;
                    self.window = Some(id);
                    // A window opened at its scale says nothing of it.
                    let scale = iced::window::scale_factor(id).map(move |factor| {
                        Message::Window(id, iced::window::Event::Rescaled(factor))
                    });
                    #[cfg(target_os = "macos")]
                    {
                        self.install_menu();
                        // A missing framework (a bare binary, a bundle built
                        // without Sparkle) only leaves the menu item disabled.
                        let _ = wren_sparkle::start();
                        crate::macos_menu::sync_updates();
                    }
                    #[cfg(feature = "smoke-test")]
                    {
                        if self.smoke.is_some() {
                            return iced::system::information()
                                .map(move |info| Message::RendererReady(id, info));
                        }
                        if self.endpoint.is_some() {
                            return Task::batch([
                                focus_editor().chain(
                                    Task::future(self.frames.next(id)).map(Message::FirstFrame),
                                ),
                                scale,
                            ]);
                        }
                        return Task::batch([focus_editor(), scale]);
                    }
                    #[cfg(not(feature = "smoke-test"))]
                    return Task::batch([focus_editor(), scale]);
                }
                iced::window::Event::Resized(size) => {
                    self.viewport = size;
                }
                iced::window::Event::Rescaled(factor) => {
                    self.scale_factor = factor;
                }
                iced::window::Event::CloseRequested => {
                    return self.request_quit().unwrap_or_else(|_| Task::none());
                }
                iced::window::Event::Unfocused => {
                    let calendar = self.close_calendar_for_window();
                    let _ = self.window_unfocused();
                    return calendar;
                }
                iced::window::Event::Focused => {
                    let _ = self.reload_settings(false);
                    #[cfg(target_os = "macos")]
                    crate::macos_menu::sync_updates();
                }
                _ => {}
            },
            #[cfg(feature = "smoke-test")]
            Message::FirstFrame(result) => match result {
                Ok(()) => {
                    self.ready = true;
                    return self.time_board_open();
                }
                Err(error) => eprintln!("Wren test readiness: {error}"),
            },
            #[cfg(feature = "smoke-test")]
            Message::BoardPulse(pulse) => return self.board_pulse(pulse),
            #[cfg(feature = "smoke-test")]
            Message::CaptureFailed(request, error) => {
                self.capture_pending = false;
                request.respond(Err(error));
            }
            #[cfg(feature = "smoke-test")]
            Message::RendererReady(id, information) => {
                eprintln!("WREN_SMOKE_BACKEND={}", information.graphics_backend);
                eprintln!("WREN_SMOKE_ADAPTER={}", information.graphics_adapter);
                return iced::window::screenshot(id).map(Message::Captured);
            }
            #[cfg(feature = "smoke-test")]
            Message::Captured(capture) => {
                if let Some(request) = &self.smoke {
                    if let Err(error) = request.save(&capture) {
                        eprintln!("Wren smoke capture: {error}");
                    }
                }
                return iced::exit();
            }
        }
        Task::none()
    }

    /// Whether the app's copy of a plain Escape (no Ctrl, Alt or logo key)
    /// was a press a widget already took, so the app does nothing more.
    ///
    /// The one Escape contract: every plain Escape a widget consumes gives
    /// exactly one credit, to the calendar's, the form's or the editor's
    /// ledger, and the app's copy of each plain Escape, which iced delivers
    /// after the widgets' messages of its batch, takes exactly one credit,
    /// here, before any other routing. A layer that opens later in that
    /// batch (the form after Escape on an editor menu) must not see the
    /// copy, and a credit left over would swallow a later Escape.
    pub(super) fn take_escape_claim(&mut self) -> bool {
        for ledger in [&mut self.calendar_escapes, &mut self.form_escapes] {
            if *ledger > 0 {
                *ledger -= 1;
                return true;
            }
        }
        // An Escape the task view read in its place, or dropped with the
        // rest of a batch.
        if self.take_task_list_copy(&task_list_view::AppCopy::Escape) {
            return true;
        }
        self.editor.take_claimed_escape()
    }

    /// A key in the batch of the handover to the calendar or the form,
    /// which the editor dropped: a plain Escape (no Ctrl, Alt or logo
    /// key), which the app's key handling hears of too, is claimed for it
    /// so that it closes nothing. Any other Escape the key handling reads
    /// as a shortcut, which claims nothing, so neither does it here.
    fn claim_handover_escape(
        &mut self,
        named: Option<iced::keyboard::key::Named>,
        modifiers: iced::keyboard::Modifiers,
    ) {
        if named != Some(iced::keyboard::key::Named::Escape)
            || !wren_editor::is_plain_escape(modifiers)
        {
            return;
        }
        if self.calendar.is_some() {
            self.calendar_escapes += 1;
        } else if self.task_form.is_some() {
            self.form_escapes += 1;
        }
    }

    fn edit(&mut self, message: wren_editor::Message) -> Task<Message> {
        if self.ensure_editor_ready().is_err() || self.dialog.is_some() || self.palette.is_some() {
            return Task::none();
        }
        // The calendar or the task form has the keyboard: what the editor
        // publishes after the request that opened it, in that request's
        // batch of events, was typed before it could be seen, and is no
        // one's.
        if self.calendar.is_some() || self.task_form.is_some() {
            // An Escape in that batch, after "Due date…" chosen from the
            // suggestions, which the app's key handling hears of too: it
            // is dropped there, and does not close what it could not see.
            // So is one after the request that opened the form.
            if let wren_editor::Message::Spell(wren_editor::SpellEvent::Stroke(stroke)) = message {
                self.claim_handover_escape(stroke.named(), stroke.modifiers());
            }
            return Task::none();
        }
        let started = Instant::now();
        let mut task = Task::none();
        let changed = match message {
            wren_editor::Message::Action(action) => {
                // Scrolling reaches an unfocused editor; anything else means
                // the editor has the keyboard.
                if !matches!(action, iced::widget::text_editor::Action::Scroll { .. }) {
                    self.column = columns::Column::Editor;
                }
                self.editor.perform(action)
            }
            wren_editor::Message::Intent(intent) => {
                self.column = columns::Column::Editor;
                self.editor.intent(intent)
            }
            wren_editor::Message::Spell(event) => {
                use wren_editor::SpellEvent;
                // Only these mean the editor has the keyboard; a close also
                // comes from a press elsewhere that may pick another column.
                if matches!(
                    event,
                    SpellEvent::OpenAtCaret
                        | SpellEvent::OpenAt(_)
                        | SpellEvent::Context { .. }
                        | SpellEvent::Accept(_)
                        | SpellEvent::AcceptSelected
                        | SpellEvent::AcceptOf { .. }
                        | SpellEvent::Key(_)
                        | SpellEvent::Stroke(_)
                        | SpellEvent::Request(_)
                        | SpellEvent::Press(_)
                ) {
                    self.column = columns::Column::Editor;
                }
                // A right-click takes the keyboard from a text field too,
                // which a right press alone does not unfocus.
                if matches!(event, SpellEvent::OpenAt(_) | SpellEvent::Context { .. }) {
                    task = focus_editor();
                }
                // A request for the task form, the calendar or a task menu:
                // the app opens it at the caret's task, as the command does.
                if let SpellEvent::Request(id) = event {
                    if let Some(opened) = self.request_task_form(id) {
                        return opened;
                    }
                    if let Some(opened) = self.request_calendar(id) {
                        return opened;
                    }
                    if let Some(opened) = self.request_task_menu(id) {
                        return opened;
                    }
                }
                let changed = self.editor.spell(event);
                // A provider that took a right-click by taking the keyboard:
                // the calendar, on a due date.
                // Its field alone takes the keyboard: no focus of the
                // editor's competes with it.
                if let Some((_, clicked)) = self.editor.take_keyboard() {
                    let opened = self.calendar_for_click(&clicked);
                    return if self.calendar.is_some() {
                        opened
                    } else {
                        task
                    };
                }
                // A row that runs a command runs it, for the place its menu
                // was opened on. Any other row is its menu's owner's: the
                // provider's that opened it for a right-click, or the
                // app's own.
                let chosen = if let Some(choice) = self.editor.take_command() {
                    Some(self.run_command_row(&choice))
                } else if let Some((provider, choice)) = self.editor.take_provided() {
                    Some(self.provided_row(provider, &choice))
                } else {
                    (self.editor.take_choice()).map(|choice| self.chosen_row(&choice))
                };
                if let Some(chosen) = chosen {
                    if changed {
                        self.text_changed(started);
                    }
                    return Task::batch([task, chosen]);
                }
                changed
            }
            wren_editor::Message::Command(payload) => return self.run_payload(payload),
            wren_editor::Message::BoxClick(click) => return self.click_box(click),
            wren_editor::Message::HandbackOver => {
                self.editor.handback_over();
                false
            }
            wren_editor::Message::Clip(clip) => {
                self.column = columns::Column::Editor;
                self.editor.clip(clip)
            }
            wren_editor::Message::Undo => self.editor.undo(),
            wren_editor::Message::Redo => self.editor.redo(),
        };
        if changed {
            self.text_changed(started);
        }
        task
    }

    /// What follows every change to the editor's text: the session draft,
    /// which autosave saves, the edit revision, and a word recount on a
    /// later tick.
    ///
    /// Under a task view the editor still holds the open note's text, and
    /// takes no input: [`App::edit`] refuses every message of its own. An
    /// edit the app itself applies to it there (a task changed from the
    /// view) is the note's draft like any other, and calls this.
    fn text_changed(&mut self, started: Instant) {
        // The editor behind a board is not its writer, whatever changed it.
        if self.document_surface() == board::Surface::Board {
            return;
        }
        if let Some(note) = self.selected_note {
            let _ = self.apply_core(Op::EditDraft {
                note,
                contents: self.editor.text(),
            });
        }
        self.edit_revision += 1;
        self.words_due.get_or_insert(started + WORD_COUNT_DELAY);
        if self.edit_micros.len() == 256 {
            self.edit_micros.remove(0);
        }
        self.edit_micros
            .push(started.elapsed().as_micros().try_into().unwrap_or(u64::MAX));
    }

    /// Recount the words once an edit's delay has passed.
    fn count_words(&mut self, now: Instant) {
        if self.words_due.is_some_and(|due| now >= due) {
            self.set_words(&self.editor.text());
        }
    }

    fn set_words(&mut self, text: &str) {
        self.words = text.split_whitespace().count();
        self.words_due = None;
    }

    #[cfg(feature = "smoke-test")]
    fn capture_frame(
        &self,
        request: Arc<crate::test_ipc::Request>,
        path: PathBuf,
    ) -> Task<Message> {
        let Some(window) = self.window else {
            return Task::done(Message::CaptureFailed(request, "window is not open".into()));
        };
        Task::future(self.frames.next(window)).then(move |result| match result {
            Ok(()) => {
                let request = Arc::clone(&request);
                let path = path.clone();
                iced::window::screenshot(window).map(move |capture| {
                    Message::RpcCaptured(Arc::clone(&request), path.clone(), capture)
                })
            }
            Err(error) => Task::done(Message::CaptureFailed(Arc::clone(&request), error)),
        })
    }

    pub fn view(&self) -> Element<'_, Message> {
        #[cfg(feature = "smoke-test")]
        let started = Instant::now();
        let view = crate::keys::alt_filter(self.calendar_view(self.contents())).into();
        #[cfg(feature = "smoke-test")]
        {
            let mut times = self.view_micros.borrow_mut();
            if times.len() == 256 {
                times.pop_front();
            }
            times.push_back(started.elapsed().as_micros().try_into().unwrap_or(u64::MAX));
        }
        view
    }

    fn contents(&self) -> Element<'_, Message> {
        #[cfg(feature = "smoke-test")]
        if self.smoke.is_some() {
            return self.smoke_view();
        }
        if self.workspace_mode {
            return self.workspace_view();
        }
        if let Some(view) = &self.board_spike {
            return self.board_spike_view(view);
        }
        let colors = self.definition.colors;
        let header = container(
            row![
                text("Wren").size(18).color(theme::color(colors.accent)),
                text("Editor spike · in memory").size(13),
                iced::widget::space::horizontal(),
                button("System").on_press(Message::ChooseTheme(None)),
                button("Dark").on_press(Message::ChooseTheme(Some(definitions::DARK))),
                button("Light").on_press(Message::ChooseTheme(Some(definitions::LIGHT))),
            ]
            .spacing(10)
            .align_y(iced::Center),
        )
        .padding([10, 16])
        .width(Fill)
        .style(move |_| container::Style {
            background: Some(theme::color(colors.titlebar).into()),
            ..Default::default()
        });
        let mut body = column![
            header,
            container(
                text(
                    self.banner
                        .as_deref()
                        .unwrap_or("Editor evaluation only — this buffer is not saved to disk.")
                )
                .color(theme::color(colors.warning))
            )
            .padding([8, 16])
            .width(Fill),
        ];
        if self.find_open {
            body = body.push(
                container(
                    row![
                        crate::field_keys::field_keys(
                            text_input("Find literal text", &self.find_query)
                                .id("find-query")
                                .on_input(Message::FindChanged)
                                .on_submit(Message::FindNext),
                            &self.preferences.field_keys,
                        ),
                        text(format!(
                            "{} / {}",
                            self.editor.find_current().map_or(0, |n| n + 1),
                            self.editor.find_count()
                        )),
                        button("Previous").on_press(Message::FindPrevious),
                        button("Next").on_press(Message::FindNext),
                        button("Close").on_press(Message::FindClose),
                    ]
                    .spacing(8)
                    .align_y(iced::Center),
                )
                .padding([8, 16]),
            );
        }
        let (style, palette) = theme::editor_colors(self.definition);
        body = body.push(
            self.editor
                .view(style, palette, self.editor_measure())
                .map(Message::Editor),
        );
        // With tasks on, the footer learns its width, to fit the caret's
        // task in; its height is then set to the one its text gives it.
        body = body.push(
            if self.preferences.tasks {
                container(responsive(move |size| {
                    self.evaluation_footer(Some(size.width))
                }))
                .height(EVALUATION_TEXT * 1.3 + 2.0 * 8.0)
            } else {
                container(self.evaluation_footer(None))
            }
            .padding([8, 16])
            .width(Fill),
        );
        self.palette_view(body.width(Fill).height(Fill).into())
    }

    /// The evaluation editor's footer row, `width` wide inside its insets
    /// when the caret's task may show in it.
    fn evaluation_footer(&self, width: Option<f32>) -> Element<'_, Message> {
        let colors = self.definition.colors;
        let cursor = self.editor.cursor();
        let position = format!(
            "Ln {}, byte col {}",
            cursor.position.line + 1,
            cursor.position.column + 1
        );
        let saved = "Not saved · spike";
        // The caret's task after the line count, in the room the rest
        // leaves, as under a note.
        let task = width.and_then(|width| {
            let summary = self.caret_task()?;
            let counts = format!("Markdown · {} lines", self.editor.line_count());
            let label = |content: &str, font| self.label_widths.of(content, EVALUATION_TEXT, font);
            let room = width
                - label(&counts, fonts::UI)
                - label(&position, fonts::EDITOR)
                - label(saved, fonts::UI)
                - 3.0 * 20.0;
            Some((counts, self.task_line(&summary, room, EVALUATION_TEXT)?))
        });
        let (counts, middle) = task.unwrap_or_else(|| {
            (
                format!(
                    "Markdown · {} lines · {} words",
                    self.editor.line_count(),
                    self.words
                ),
                iced::widget::space::horizontal().into(),
            )
        });
        row![
            text(counts),
            middle,
            text(position).font(fonts::EDITOR),
            text(saved).color(theme::color(colors.warning)),
        ]
        .spacing(20)
        .into()
    }

    #[cfg(feature = "smoke-test")]
    fn smoke_view(&self) -> Element<'_, Message> {
        let colors = self.definition.colors;
        container(
            column![
                text("Wren").size(36).color(theme::color(colors.accent)),
                text("Renderer verification").size(24),
                text("Linux tooling and renderer verification.").size(16),
                text("The editor is exercised separately through the real application.")
                    .color(theme::color(colors.muted)),
                row![
                    button("System").on_press(Message::ChooseTheme(None)),
                    button("Dark").on_press(Message::ChooseTheme(Some(definitions::DARK))),
                    button("Light").on_press(Message::ChooseTheme(Some(definitions::LIGHT))),
                ]
                .spacing(8),
                text(self.definition.name).color(theme::color(colors.muted)),
            ]
            .spacing(16)
            .padding(32),
        )
        .center_x(Fill)
        .center_y(Fill)
        .into()
    }

    pub fn theme(&self) -> iced::Theme {
        self.toolkit_theme.clone()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions = vec![
            iced::system::theme_changes().map(Message::SystemTheme),
            iced::window::events().map(|(id, event)| Message::Window(id, event)),
            // With tasks on, a shortcut the task form took is told apart.
            if self.preferences.tasks {
                iced::event::listen_with(task_form::keys_with_form)
            } else {
                iced::event::listen_with(key_message)
            },
        ];
        if self.session.is_some() || self.words_due.is_some() {
            subscriptions.push(iced::time::every(Duration::from_millis(25)).map(|_| Message::Tick));
        }
        subscriptions.extend(self.day_subscription());
        #[cfg(target_os = "macos")]
        subscriptions.push(crate::macos_menu::events().map(Message::MenuCommand));
        #[cfg(feature = "smoke-test")]
        let subscriptions = {
            let mut subscriptions = subscriptions;
            if let Some(endpoint) = &self.endpoint {
                subscriptions.push(endpoint.subscription().map(Message::Test));
                subscriptions.push(self.frames.subscription());
            }
            subscriptions
        };
        Subscription::batch(subscriptions)
    }
}

/// The app's copy of a key press: a navigation key or a shortcut, or a
/// Tab no widget took.
fn key_message(
    event: iced::Event,
    status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<Message> {
    match event {
        iced::Event::Keyboard(event) => crate::keys::input(&event)
            .filter(|input| crate::keys::reaches_app(input, status))
            .map(|input| Message::Key(crate::keys::with_status(input, status)))
            .or_else(|| {
                (status == iced::event::Status::Ignored)
                    .then(|| workspace::tab(&event))
                    .flatten()
                    .map(Message::Tab)
            }),
        _ => None,
    }
}

fn focus_editor() -> Task<Message> {
    iced::widget::operation::focus("note-editor")
}

#[cfg(test)]
mod board_edit_tests;

#[cfg(test)]
mod navigation_tests;

#[cfg(test)]
mod tasks_baseline;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_theme_stays_selected_until_system_mode_is_restored() {
        let (mut app, _) = App::new(Options {
            editor: true,
            ..Options::default()
        });
        let _ = app.update(Message::SystemTheme(Mode::Light));
        assert_eq!(app.definition, definitions::LIGHT);
        let _ = app.update(Message::ChooseTheme(Some(definitions::DARK)));
        let _ = app.update(Message::SystemTheme(Mode::Light));
        assert_eq!(app.definition, definitions::DARK);
        let _ = app.update(Message::ChooseTheme(None));
        assert_eq!(app.definition, definitions::LIGHT);
    }

    /// iced's column leaves out a child whose size is fixed at 0, so a
    /// banner slot of that size would move the editor to a new place in
    /// the widget tree when a banner appears, and the editor or the board
    /// would lose the keyboard to it (§5.15 rule 4).
    #[test]
    fn the_warning_slot_keeps_its_place_in_the_widget_tree() {
        let (mut app, _) = App::new(Options {
            editor: true,
            ..Options::default()
        });
        for banner in [None, Some("A notice".to_owned())] {
            app.registry_warning = None;
            app.banner = banner;
            let slot = app.warning_slot();
            assert!(!slot.as_widget().size_hint().is_void(), "{:?}", app.banner);
        }
    }

    #[test]
    fn the_word_count_follows_edits_on_a_later_tick() {
        use iced::widget::text_editor::{Action, Edit, Motion};

        let (mut app, _) = App::new(Options {
            editor: true,
            ..Options::default()
        });
        let words = app.words;
        let _ = app.update(Message::Editor(wren_editor::Message::Action(Action::Move(
            Motion::DocumentEnd,
        ))));
        assert_eq!(app.words_due, None);
        let _ = app.update(Message::Editor(wren_editor::Message::Action(Action::Edit(
            Edit::Paste(Arc::new(" two words".into())),
        ))));
        let due = app.words_due.expect("a recount is due");
        assert_eq!(app.words, words);
        // Later edits keep the first deadline, so typing cannot starve it.
        let _ = app.update(Message::Editor(wren_editor::Message::Intent(
            wren_editor::Intent::Enter,
        )));
        assert_eq!(app.words_due, Some(due));
        app.count_words(due - Duration::from_millis(1));
        assert_eq!(app.words, words);
        app.count_words(due);
        assert_eq!(app.words, words + 2);
        assert_eq!(app.words_due, None);
        assert_eq!(app.edit_revision, 2);
    }

    #[test]
    fn large_fixture_is_five_thousand_lines_and_keeps_unicode() {
        let contents = spike_text(true);
        assert_eq!(contents.lines().count(), 5000);
        assert!(contents.contains("café 🐦"));
    }
}
