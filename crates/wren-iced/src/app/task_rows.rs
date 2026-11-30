//! Writes from the task view (discovery/tasks.md §9 and §10;
//! discovery/tasks-build.md item 10.4): keys, clicks and menus on a row
//! change its task in its note, through the one path every write from
//! outside the editor takes ([`App::write_task_row`], `task_target.rs`).
//!
//! - **Keys** on the selected row, while the list has the keyboard: Space,
//!   and `markdown.toggle_task`'s key (⌘↵), toggle done; S opens the status
//!   menu, P the priority menu, D the calendar and E the task form; + and −
//!   raise and lower the priority; R refreshes the list. `edit.undo`'s key
//!   (⌘Z / Ctrl+Z) undoes the last task write.
//! - **Clicks:** the box cycles the status (open → doing → done → open,
//!   cancelled → open), except a box whose symbol has no status of its
//!   own, which shows that symbol and is only selected; the priority opens the priority menu and
//!   the due date the calendar; a right-click on a row opens its task menu:
//!   the editor's rows, then "Open the note at this line" and "Hide tasks
//!   in <note>".
//! - **A card moved** to another column of the board (a drop, or the keys
//!   that move it) is one status write, [`App::move_card_to`], with the
//!   message "Moved to <Column>".
//! - **Menus** are the editor's rows (`task_menus.rs`) drawn by the host
//!   ([`super::host_menu`]) under the row's cell, for the task the row
//!   showed when they opened. The calendar and the form open over the row
//!   with the same target (`calendar.rs`, `task_form.rs`).
//! - **Every write** shows a message naming what changed and the note's
//!   line, with Undo (`notice.rs`), and so does every undo ("Undone: …",
//!   or "Nothing undone: …" with why). A row whose task changed since it
//!   was listed is refused with "This task changed; the list was
//!   refreshed", the list shows the note as it is now, and the rest of
//!   the batch is dropped: it was typed for the row refused.
//! - **A held key** repeats nothing that writes or opens: Space, the
//!   toggle and undo chords, Enter, S, P, D, E, F2, + and -, and on the
//!   board ⇧← and ⇧→, act once (`task_list_view/keys.rs`).
//! - **Rows stay put until R.** A task written keeps each of its rows in
//!   its group and at its place there, and stays shown whatever the filters
//!   say of it now ([`super::task_list::Hold`]), so the next key acts on the
//!   row the user is looking at. The hold expects the line the write left:
//!   a task moved in its note is followed there, one gone or there twice is
//!   let go. R, another filter or another scope lets the rows move to where
//!   they now belong.
//! - **In input order.** The two chords act when the list reads them in
//!   their batch, and the app's later copies of them are spent; a press on
//!   a menu's row after a key reached that menu in the same batch chooses
//!   nothing (discovery/tasks.md §6.2).
//! - **A row's task is read where its box is,** as the task index found it
//!   ([`wren_core::tasks::TaskRecord::box_at`]): a task nested in a quote or
//!   a list may be no task in its line read alone. What a menu opened for a
//!   row writes, and what opens from it, is for the task the row showed
//!   when it opened.

use iced::keyboard::key::Named;
use iced::keyboard::Key;
use iced::{Rectangle, Task};
use wren_editor::{Accelerator, Row};
use wren_markdown::date::Date;
use wren_markdown::status::{self, StatusType};
use wren_markdown::task::{Change, Priority};

use super::commands::CommandId;
use super::notice::{Notice, Part, Undo};
use super::task_list::{alike, reading, Place, RowKey};
use super::task_list_view::{Cell, Control, MenuFor};
use super::task_menus::{self, Follow, MenuKind, TaskRow};
use super::task_target::{Refusal, RowChange, RowTarget, RowWrite, TaskWrite, Undone};
use super::{App, Message};
use crate::list_keys::Press;

/// The task menu's own rows, after the editor's.
const OPEN_ROW: u32 = 1;
const HIDE_ROW: u32 = 2;

/// What a key of the list does to the selected row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RowAct {
    Toggle,
    StatusMenu,
    PriorityMenu,
    Calendar,
    Form,
    Raise,
    Lower,
    Refresh,
}

impl RowAct {
    /// The act a plain key names, if any.
    pub(super) fn of(press: &Press) -> Option<Self> {
        if press.key == Key::Named(Named::Space) {
            return Some(Self::Toggle);
        }
        if let Key::Character(text) = &press.key {
            match text.as_str() {
                "+" | "=" => return Some(Self::Raise),
                "-" | "_" => return Some(Self::Lower),
                _ => {}
            }
        }
        match press.key.to_latin(press.physical)?.to_ascii_lowercase() {
            's' => Some(Self::StatusMenu),
            'p' => Some(Self::PriorityMenu),
            'd' => Some(Self::Calendar),
            'e' => Some(Self::Form),
            'r' => Some(Self::Refresh),
            _ => None,
        }
    }
}

/// What a write did, as its message says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum What {
    /// Space or ⌘↵: done, or back to open.
    Toggle,
    /// A click on the box.
    Cycle,
    /// A status menu's row.
    Status,
    Priority(Option<Priority>),
    Raise,
    Lower,
    Due(Option<Date>),
    /// The task form.
    Saved,
    /// The description edited in place.
    Description,
    /// A card of the board moved to the column of this status: by ⇧← or
    /// ⇧→, or dropped there.
    Moved(StatusType),
}

impl What {
    /// The message's first words, for a task whose line reads `after` now,
    /// its box at byte `boxed` when that is known.
    fn label(self, after: &str, boxed: Option<usize>) -> String {
        let status = boxed
            .and_then(|at| task_menus::row_task(after, at))
            .map(|line| line.task().status);
        match self {
            Self::Toggle if status == Some(StatusType::Done) => "Done".into(),
            Self::Toggle => "Reopened".into(),
            Self::Cycle | Self::Status => {
                format!("Marked {}", status.unwrap_or(StatusType::Open).name())
            }
            Self::Priority(Some(level)) => format!("{} priority", level.name()),
            Self::Priority(None) => "Priority cleared".into(),
            Self::Raise => "Priority raised".into(),
            Self::Lower => "Priority lowered".into(),
            Self::Due(Some(date)) => format!("Due {}", date.short()),
            Self::Due(None) => "Due date cleared".into(),
            Self::Saved => "Saved".into(),
            Self::Description => "Description changed".into(),
            Self::Moved(column) => {
                format!("Moved to {}", super::task_list::column_name(column))
            }
        }
    }

    fn of_row(row: TaskRow) -> Self {
        match row {
            TaskRow::Priority(level) => Self::Priority(level),
            _ => Self::Status,
        }
    }
}

/// A row's task: the target its writes expect, and where its box is in
/// its line as the task index found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RowTask {
    pub target: RowTarget,
    pub boxed: usize,
}

impl App {
    /// The entry of the selected row, while it is one.
    fn selected_row(&self) -> Option<usize> {
        let entry = self.task_list.selected.as_ref()?.entry;
        self.task_list.listing.record(entry).map(|_| entry)
    }

    pub(super) fn entry_task(&self, entry: usize) -> Option<RowTask> {
        self.task_list.listing.record(entry).map(|record| RowTask {
            target: RowTarget::listed(record, &self.task_list.listing.records),
            boxed: record.box_at,
        })
    }

    /// Where a row's cell was last drawn, else the row, else the middle of
    /// the window.
    fn cell_anchor(&self, entry: Option<usize>, cell: Cell) -> Rectangle {
        let drawn = |control: Control| self.task_control_at(control);
        entry
            .and_then(|entry| {
                drawn(Control::Cell(entry, cell)).or_else(|| drawn(Control::Row(entry)))
            })
            .unwrap_or_else(|| self.unplaced_anchor())
    }

    /// A key of the list on the selected row. Returns whether it stops its
    /// batch: one that opens a menu, the calendar or the form does.
    pub(super) fn row_key(&mut self, act: RowAct) -> (Task<Message>, bool) {
        self.cancel_describe();
        let Some(entry) = self.selected_row().filter(|_| act != RowAct::Refresh) else {
            if act == RowAct::Refresh {
                self.task_list.held.clear();
                self.task_list.reveal = true;
            }
            return (Task::none(), false);
        };
        let write = |app: &mut Self, change, what| (app.write_entry(entry, change, what), false);
        match act {
            RowAct::Toggle => write(self, Change::ToggleDone, What::Toggle),
            RowAct::Raise => write(self, Change::RaisePriority, What::Raise),
            RowAct::Lower => write(self, Change::LowerPriority, What::Lower),
            RowAct::StatusMenu => (self.open_entry_menu(MenuKind::Status, entry), true),
            RowAct::PriorityMenu => (self.open_entry_menu(MenuKind::Priority, entry), true),
            RowAct::Calendar => (self.open_entry_calendar(entry), true),
            RowAct::Form => (self.open_entry_form(entry), true),
            RowAct::Refresh => (Task::none(), false),
        }
    }

    /// `markdown.toggle_task`'s key and `edit.undo`'s, read by the list at
    /// their place in its input: the selected row's done toggle, and the
    /// undo of the last task write. `None` for any other command, or with
    /// the view without the keyboard; nothing while a menu over the view is
    /// open.
    pub(super) fn task_view_shortcut(&mut self, id: CommandId) -> Option<Task<Message>> {
        if !matches!(id, CommandId::ToggleTask | CommandId::EditUndo) || !self.task_view_has_keys()
        {
            return None;
        }
        if self.task_list.menu.is_some() || self.task_list.describe.is_some() {
            return Some(Task::none());
        }
        Some(match id {
            CommandId::ToggleTask => match self.selected_row() {
                Some(entry) if self.task_list.focus.is_none() => {
                    self.write_entry(entry, Change::ToggleDone, What::Toggle)
                }
                _ => Task::none(),
            },
            _ => self.undo_view_write(),
        })
    }

    /// A click on a cell of the row at `entry`, which is selected.
    pub(super) fn click_cell(&mut self, entry: usize, cell: Cell) -> Task<Message> {
        match cell {
            Cell::Box => {
                let Some(record) = self.task_list.listing.record(entry) else {
                    return Task::none();
                };
                // A symbol of no status of its own is never cycled away.
                if status::status(record.symbol).name == status::UNKNOWN {
                    return Task::none();
                }
                self.write_entry(entry, Change::Cycle, What::Cycle)
            }
            Cell::Priority => self.open_entry_menu(MenuKind::Priority, entry),
            Cell::Due => self.open_entry_calendar(entry),
            // A click selects; a double-click edits it in place.
            Cell::Description => Task::none(),
        }
    }

    fn write_entry(&mut self, entry: usize, change: Change, what: What) -> Task<Message> {
        match self.entry_task(entry) {
            Some(task) => {
                self.write_view_row(&task.target, Some(task.boxed), change, what)
                    .gateway
                    .task
            }
            None => Task::none(),
        }
    }

    /// Change the task of the row `target` from the view: through
    /// [`App::write_task_row`], with a message with Undo, the row held
    /// where it stands; refused, the message says why. `boxed` is where its
    /// box is, when known, for the message's words.
    pub(super) fn write_view_row(
        &mut self,
        target: &RowTarget,
        boxed: Option<usize>,
        change: Change,
        what: What,
    ) -> TaskWrite<RowWrite> {
        let target = &self.as_listed(target);
        // The task as the list shown has it: its line there, and the text
        // read on that line.
        let listed = self.listed_line(target);
        let listed = listed
            .as_ref()
            .map(|(line, source)| (*line, source.as_str()));
        let places = self.hold_places(target, listed.map(|(line, _)| line));
        // Where undoing this write puts the task back.
        let before = listed.map(|listed| {
            super::task_list::stands(&self.task_list.held, target.note, listed, &places)
        });
        let written = self.write_task_row(target, &RowChange::Change(change));
        match &written.result {
            Ok(write) if write.changed => {
                self.holds_follow_write(write);
                self.hold_row(places, target.note, listed, write);
                let like = reading(write.note, write.line, &write.after);
                let hold = (self.task_list.held.iter()).find(|hold| hold.is_of(write.line, like));
                if let (Some(hold), Some(places)) = (hold, before) {
                    let stood = super::task_target::Stood {
                        hold: hold.id,
                        places,
                    };
                    self.task_writes.stand_newest(stood);
                }
                let label = what.label(&write.after, boxed);
                let words = format!(
                    "{label} \u{b7} wrote line {} of {}",
                    write.line + 1,
                    write.path.as_path().display()
                );
                self.task_writes.name_newest(label);
                let notice = Notice::new(vec![Part::Text(words)]);
                self.notify(match self.task_writes.mark() {
                    Some(mark) => notice.with_undo(Undo::TaskWrite(mark)),
                    None => notice,
                });
            }
            Ok(_) => {}
            Err(refusal) => {
                // What else its batch holds was typed for the row refused.
                self.task_list.stopped = true;
                self.refused_in_view(refusal);
            }
        }
        written
    }

    /// Say why a write from the view wrote nothing: in the message, in
    /// place of the banner the write path left.
    fn refused_in_view(&mut self, refusal: &Refusal) {
        if self.banner.as_deref() == Some(refusal.message.as_str()) {
            self.banner = None;
        }
        self.notify(Notice::new(vec![Part::Text(refusal.message.clone())]));
    }

    /// `edit.undo`'s key in the view: undo the last task write, through the
    /// same path and with the same check.
    pub(super) fn undo_view_write(&mut self) -> Task<Message> {
        if !self.can_undo_task_write() {
            self.notify(Notice::new(vec![Part::Text(
                "Nothing to undo here.".into(),
            )]));
            return Task::none();
        }
        self.undo_and_report().task
    }

    /// Undo the last task write and report it as the view does, for its
    /// key and for a message's Undo alike: the rows and the selection
    /// follow what it put back, and the message says what was undone and
    /// where (the write may be in a note out of sight, or under a group
    /// the view no longer shows), or why nothing was.
    pub(super) fn undo_and_report(&mut self) -> super::commands::Gateway {
        let what = self
            .task_writes
            .newest()
            .unwrap_or("Task changed")
            .to_owned();
        let stood = self.task_writes.stood_newest().cloned();
        let undone = self.undo_task_write();
        match &undone.result {
            Ok(done) => {
                let words = match done {
                    Undone::Line(write) => format!(
                        "Undone: {what} \u{b7} wrote line {} of {}",
                        write.line + 1,
                        write.path.as_path().display()
                    ),
                    Undone::Switch(write) => format!(
                        "Undone: {what} \u{b7} wrote the front matter of {}",
                        write.path.as_path().display()
                    ),
                };
                if let Undone::Line(write) = done {
                    self.holds_follow_write(write);
                    // The hold of the task undone, and never another's: the
                    // one on the line the undo wrote, reading as the undo
                    // found it; else, the undo having found its task on
                    // another line than its hold has, the very hold the
                    // write undone left (by its number), still reading so.
                    // A hold that only reads the same is a twin's: with
                    // this task's own hold let go, none is touched.
                    let held = &mut self.task_list.held;
                    let like = reading(write.note, write.line, &write.before);
                    let left = stood.as_ref().map(|stood| stood.hold);
                    let at = (held.iter())
                        .position(|hold| hold.is_of(write.line, like))
                        .or_else(|| {
                            held.iter()
                                .position(|hold| Some(hold.id) == left && hold.reading() == like)
                        });
                    if let Some(hold) = at.map(|at| &mut held[at]) {
                        hold.line = write.line;
                        hold.source.clone_from(&write.after);
                        hold.print = write.prints.map(|(_, left)| left);
                        hold.twinned = write.twinned.is_some();
                        // Where the write undone found it, while its hold
                        // is the one that write left: a card goes back to
                        // the place its move took it from.
                        if let Some(stood) = stood.filter(|stood| stood.hold == hold.id) {
                            hold.places = stood.places;
                        }
                    }
                    self.rekey_selection(
                        write.note,
                        (write.line, &write.before),
                        write.line,
                        &write.after,
                    );
                }
                self.notify(Notice::new(vec![Part::Text(words)]));
            }
            Err(refusal) => {
                // As a refused write does: what else its batch holds was
                // typed for the list before the refresh.
                self.task_list.stopped = true;
                if self.banner.as_deref() == Some(refusal.message.as_str()) {
                    self.banner = None;
                }
                self.notify(Notice::new(vec![Part::Text(format!(
                    "Nothing undone: {}",
                    refusal.message
                ))]));
            }
        }
        undone.gateway
    }

    /// `target` as the list shown lists its task. A target may be older
    /// than the list (a menu, the calendar or the form opened before the
    /// list was built again): taken while its task had no twin, it carries
    /// no print, and once the list shows another task of its note reading
    /// the same, the lone task's rule (its line, else the one other line of
    /// its text) could reach that twin. Its task standing on its line in
    /// the list shown, it is written as listed there: on its own line, in
    /// its note as the list read it. With tasks that read as it does in
    /// the list shown and none of them on its line, it is lost among them
    /// (the lone task's rule would take whichever of them an edit outside
    /// then left alone): it is given its note's print as the list read it,
    /// which no line of the note matches, so the write is refused as one
    /// whose task changed is, the note read again. Any other target is as
    /// it was.
    fn as_listed(&self, target: &RowTarget) -> RowTarget {
        if target.twinned.is_some() {
            return target.clone();
        }
        let records = &self.task_list.listing.records;
        let found = alike(records, reading(target.note, target.line, &target.expect));
        if found.len() < 2 {
            return target.clone();
        }
        match found.iter().find(|record| record.line == target.line) {
            Some(own) => RowTarget::listed(own, records),
            None => RowTarget {
                twinned: Some(super::task_target::listed_print(target.note, records)),
                ..target.clone()
            },
        }
    }

    /// The line the list as shown has the task `target` on, with the
    /// text read there: its own line while it reads as expected there,
    /// else the one line of its note that does.
    fn listed_line(&self, target: &RowTarget) -> Option<(usize, String)> {
        let like = reading(target.note, target.line, &target.expect);
        let found = alike(&self.task_list.listing.records, like);
        let own = found.iter().find(|record| record.line == target.line);
        let listed = match (own, found.as_slice()) {
            (Some(own), _) => Some(*own),
            (None, &[one]) => Some(one),
            _ => None,
        };
        listed.map(|record| (record.line, record.source.clone()))
    }

    /// The view wrote `write`: the holds of its note's other tasks know
    /// the note as the write left it, when they knew it as the write found
    /// it (`task_list::holds_follow`), so only a change from outside ever
    /// lets a hold beside a twin go.
    fn holds_follow_write(&mut self, write: &RowWrite) {
        if let Some(prints) = write.prints {
            super::task_list::holds_follow(&mut self.task_list.held, write.note, prints);
        }
    }

    /// Where each row of the task on `line` of the note `target` names
    /// stands in the list as shown: what holds them there once it is
    /// written.
    fn hold_places(&self, target: &RowTarget, line: Option<usize>) -> Vec<Place> {
        line.map_or_else(Vec::new, |line| {
            self.task_list.listing.places(target.note, line)
        })
    }

    /// Hold the task of `note` that the list shows as `listed` (its line
    /// and the text read there), written as `write`: where its rows stood
    /// when it was first written since the list was refreshed, expecting
    /// the line the write left.
    fn hold_row(
        &mut self,
        places: Vec<Place>,
        note: wren_core::model::NoteId,
        listed: Option<(usize, &str)>,
        write: &RowWrite,
    ) {
        let Some(listed) = listed else {
            return;
        };
        super::task_list::hold_written(
            &mut self.task_list.held,
            &mut self.task_list.holds,
            note,
            listed,
            places,
            (write.line, &write.after),
            (write.prints.map(|(_, left)| left), write.twinned.is_some()),
        );
        self.rekey_selection(note, listed, write.line, &write.after);
    }

    /// The selection on the task at `line` of `note`, which read `was`,
    /// follows it to `moved`, where it reads `source`, in the group it was
    /// selected in. A selection on another task, listed at that line before
    /// the note's lines moved, stays where it is.
    fn rekey_selection(
        &mut self,
        note: wren_core::model::NoteId,
        (line, was): (usize, &str),
        moved: usize,
        source: &str,
    ) {
        if let Some(selected) = &mut self.task_list.selected {
            if selected.key.line == line && selected.key.reading() == reading(note, line, was) {
                selected.key = RowKey {
                    note,
                    line: moved,
                    source: source.to_owned(),
                };
            }
        }
    }

    pub(super) fn open_entry_menu(&mut self, kind: MenuKind, entry: usize) -> Task<Message> {
        match self.entry_task(entry) {
            Some(task) => self.open_row_menu(kind, task, Some(entry)),
            None => Task::none(),
        }
    }

    /// Open the status, priority or task menu of the row `task`, under the
    /// box of the row at `entry`, or its priority for the priority menu.
    /// The task menu opens on "Open the note at this line", which Enter
    /// chooses.
    fn open_row_menu(
        &mut self,
        kind: MenuKind,
        task: RowTask,
        entry: Option<usize>,
    ) -> Task<Message> {
        let Some(line) = task_menus::row_task(&task.target.expect, task.boxed) else {
            return Task::none();
        };
        let mut rows = task_menus::rows(kind, &line);
        let mut selected = None;
        if kind == MenuKind::Task {
            rows.push(
                Row::new(OPEN_ROW, "Open the note at this line")
                    .glyph("\u{21b5}")
                    .accelerator(Accelerator::plain('o')),
            );
            rows.push(
                Row::new(
                    HIDE_ROW,
                    format!("Hide tasks in {}", self.note_title(task.target.note)),
                )
                .glyph("\u{2298}")
                .accelerator(Accelerator::plain('h')),
            );
            selected = Some(OPEN_ROW);
        }
        let cell = match kind {
            MenuKind::Priority => Cell::Priority,
            MenuKind::Status | MenuKind::Task => Cell::Box,
        };
        let anchor = self.cell_anchor(entry, cell);
        let purpose = MenuFor::Row {
            kind,
            target: task.target,
            boxed: task.boxed,
            entry: entry.unwrap_or(usize::MAX),
            generation: self.task_list.generation,
        };
        self.open_host_menu(purpose, None, rows, anchor, selected)
    }

    /// Open the calendar over the row at `entry`, under its due date.
    fn open_entry_calendar(&mut self, entry: usize) -> Task<Message> {
        match self.entry_task(entry) {
            Some(task) => self.open_task_calendar(task, Some(entry)),
            None => Task::none(),
        }
    }

    fn open_task_calendar(&mut self, task: RowTask, entry: Option<usize>) -> Task<Message> {
        let anchor = self.cell_anchor(entry, Cell::Due);
        self.task_list.menu = None;
        self.open_row_calendar(task.target, task.boxed, anchor)
            .unwrap_or_else(Task::none)
    }

    /// Open the task form over the row at `entry`.
    fn open_entry_form(&mut self, entry: usize) -> Task<Message> {
        let Some(task) = self.entry_task(entry) else {
            return Task::none();
        };
        self.task_list.menu = None;
        self.open_row_task_form(task.target, task.boxed)
            .unwrap_or_else(Task::none)
    }

    /// The entry the row `target` is at now: `entry` while the listing it
    /// was found in still shows, else where the list finds that task. Only
    /// where what opens next hangs: what it writes is for `target`.
    fn entry_of(&self, target: &RowTarget, entry: usize, generation: u64) -> Option<usize> {
        let listing = &self.task_list.listing;
        let key = RowKey {
            note: target.note,
            line: target.line,
            source: target.expect.clone(),
        };
        let same = |entry: usize| (listing.record(entry)).is_some_and(|record| key.names(record));
        if generation == self.task_list.generation && same(entry) {
            return Some(entry);
        }
        listing.find(&key, None)
    }

    /// Act on the row `row` of a row's menu, opened for `target`, whose box
    /// is at byte `boxed` of its line.
    pub(super) fn choose_row_menu(
        &mut self,
        target: &RowTarget,
        boxed: usize,
        entry: usize,
        generation: u64,
        row: u32,
    ) -> Task<Message> {
        let entry = self.entry_of(target, entry, generation);
        let task = RowTask {
            target: target.clone(),
            boxed,
        };
        match row {
            // The menu's own task, found as a write finds it: never a twin
            // the list followed the row to.
            OPEN_ROW => self.open_task(target),
            HIDE_ROW => {
                // Only while the row's task is in the note as the hide reads
                // it: a row whose task has gone hides nothing.
                let written = self.hide_tasks_for_row(target);
                match &written.result {
                    Ok(_) => self.say_switched(target.note, true, &written),
                    Err(refusal) => self.refused_in_view(refusal),
                }
                written.gateway.task
            }
            id => match TaskRow::from_id(id) {
                Some(chosen) => match chosen.act() {
                    Ok(change) => {
                        self.write_view_row(target, Some(boxed), change, What::of_row(chosen))
                            .gateway
                            .task
                    }
                    Err(Follow::PriorityMenu) => {
                        self.open_row_menu(MenuKind::Priority, task, entry)
                    }
                    Err(Follow::Due) => self.open_task_calendar(task, entry),
                    Err(Follow::Edit) => self
                        .open_row_task_form(task.target, task.boxed)
                        .unwrap_or_else(Task::none),
                },
                None => Task::none(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use iced::keyboard::key::{NativeCode, Physical};
    use iced::keyboard::Modifiers;
    use wren_core::fs_store::RelPath;
    use wren_core::ops::Session;

    use super::super::calendar::Event as CalendarEvent;
    use super::super::commands::Command;
    use super::super::host_menu;
    use super::super::task_form::Event as FormEvent;
    use super::super::task_list_view::Click;
    use super::super::tasks_view::{Event, Scope};
    use super::super::Options;
    use super::*;
    use crate::date_field::FieldEvent;
    use crate::keys::{Input, Nav};
    use crate::list_keys::ListKey;

    const A: &str = "# A\n\n- [ ] Mail the deck 📅 2026-12-01\n- [ ] Book the room\n";
    const B: &str = "# B\n\n- [ ] Order lunch\n";
    const LUNCH: &str = "- [ ] Order lunch";
    const CHANGED: &str = "This task changed; the list was refreshed";

    /// An app on a workspace whose group `Work/Tasks` holds the notes `A`
    /// (open) and `B`, with the group's task view showing and today pinned
    /// to Thursday 19 November 2026.
    fn fixture_with(engine: &str, a: &str, b: &str) -> (tempfile::TempDir, App) {
        let directory = crate::test_support::tempdir();
        let root = directory.path().join("workspace");
        for (path, text) in [("Work/Tasks/A.md", a), ("Work/Tasks/B.md", b)] {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let config = directory.path().join("config.conf");
        std::fs::write(&config, format!("tasks = on\neditor-engine = {engine}\n")).unwrap();
        let options = Options {
            editor: true,
            ..Options::default()
        };
        let (mut app, _) = App::with_config(options, None, Some(config));
        app.workspace_mode = true;
        app.session = Some(Session::open_with(&root, app.session_options()).unwrap());
        app.sync_editor(true);
        app.hydrate_navigation();
        app.pin_today(Date::new(2026, 11, 19).unwrap());
        let note = note(&app, "A");
        let target = app.note_target(note);
        assert!(app
            .dispatch(Command::OpenNote(target))
            .processed
            .disposition
            .committed());
        show(&mut app);
        (directory, app)
    }

    fn fixture() -> (tempfile::TempDir, App) {
        fixture_with("advanced", A, B)
    }

    fn show(app: &mut App) {
        let scope = Scope::Group(RelPath::new("Work/Tasks").unwrap());
        let _ = app.dispatch(Command::ShowTasks(scope));
        let _ = app.update(Message::Tick);
        assert!(app.task_view_has_keys());
    }

    fn note(app: &App, title: &str) -> wren_core::model::NoteId {
        (app.model().unwrap().notes.iter())
            .find(|note| note.title == title)
            .unwrap()
            .id
    }

    fn on_disk(directory: &tempfile::TempDir, title: &str) -> String {
        let path = directory
            .path()
            .join(format!("workspace/Work/Tasks/{title}.md"));
        std::fs::read_to_string(path).unwrap()
    }

    fn draft(app: &App) -> String {
        app.session
            .as_ref()
            .unwrap()
            .document()
            .unwrap()
            .text
            .clone()
    }

    /// The entry of the row whose description is `description`.
    fn entry(app: &App, description: &str) -> usize {
        let listing = &app.task_list.listing;
        listing
            .rows()
            .find(|&row| listing.record(row).unwrap().description == description)
            .unwrap_or_else(|| panic!("no row {description:?}"))
    }

    fn rows(app: &App) -> Vec<String> {
        let listing = &app.task_list.listing;
        (listing.rows())
            .map(|row| listing.record(row).unwrap().description.clone())
            .collect()
    }

    /// The rows of the note `title`, in the list's order: the notes'
    /// groups stand in the order of their files' times, which a test does
    /// not pin.
    fn rows_in(app: &App, title: &str) -> Vec<String> {
        let note = note(app, title);
        let listing = &app.task_list.listing;
        (listing.rows())
            .map(|row| listing.record(row).unwrap())
            .filter(|record| record.note == note)
            .map(|record| record.description.clone())
            .collect()
    }

    fn press(key: Key, modifiers: Modifiers, text: Option<&str>) -> Press {
        Press {
            key,
            physical: Physical::Unidentified(NativeCode::Unidentified),
            modifiers,
            text: text.map(str::to_owned),
            repeat: false,
        }
    }

    fn letter(text: &str) -> Press {
        press(Key::Character(text.into()), Modifiers::empty(), Some(text))
    }

    fn space() -> Press {
        press(Key::Named(Named::Space), Modifiers::empty(), Some(" "))
    }

    fn escape() -> Press {
        press(Key::Named(Named::Escape), Modifiers::empty(), None)
    }

    /// The chord the keymap binds to `action`, with the key `key`.
    fn chord(app: &App, action: &str, key: Key) -> Press {
        [Modifiers::CTRL, Modifiers::ALT, Modifiers::LOGO]
            .into_iter()
            .map(|modifiers| press(key.clone(), modifiers, None))
            .find(|press| {
                crate::keys::shortcut(&press.key, press.physical, press.modifiers)
                    .is_some_and(|accel| app.preferences.keymap.action(&accel) == Some(action))
            })
            .unwrap_or_else(|| panic!("{action} is bound to no chord of {key:?}"))
    }

    fn undo_key(app: &App) -> Press {
        chord(app, "edit.undo", Key::Character("z".into()))
    }

    fn toggle_key(app: &App) -> Press {
        chord(app, "markdown.toggle_task", Key::Named(Named::Enter))
    }

    /// One batch of presses: the view's key wrapper reports each, then
    /// the app hears its own copies of Escape and the shortcuts.
    fn batch(app: &mut App, presses: &[Press]) {
        let serial = app.task_list.next_serial();
        in_batch(app, serial, presses);
    }

    fn in_batch(app: &mut App, serial: u64, presses: &[Press]) {
        for press in presses {
            let _ = app.update(Message::TaskView(Event::Key(ListKey {
                press: press.clone(),
                serial,
                after_press: false,
            })));
        }
        for press in presses {
            if press.is_plain_escape() {
                let _ = app.update(Message::Key(Input::Nav(Nav::Escape)));
            } else if let Some(accel) =
                crate::keys::shortcut(&press.key, press.physical, press.modifiers)
            {
                let _ = app.update(Message::Key(Input::Accel(accel)));
            }
        }
    }

    fn click(app: &mut App, click: Click) {
        let serial = app.task_list.next_serial();
        let _ = app.update(Message::TaskView(Event::Click { serial, click }));
    }

    fn select(app: &mut App, description: &str) {
        let entry = entry(app, description);
        let generation = app.task_list.generation;
        click(app, Click::Select { generation, entry });
        assert_eq!(app.selected_row(), Some(entry));
    }

    fn cell(app: &mut App, description: &str, cell: Cell) {
        let entry = entry(app, description);
        let generation = app.task_list.generation;
        click(
            app,
            Click::Cell {
                generation,
                entry,
                cell,
            },
        );
    }

    fn right_click(app: &mut App, description: &str) {
        let entry = entry(app, description);
        let generation = app.task_list.generation;
        click(app, Click::RowMenu { generation, entry });
    }

    fn notice(app: &App) -> Option<String> {
        app.notice().map(|shown| shown.notice.text())
    }

    fn menu_kind(app: &App) -> Option<MenuKind> {
        match &app.task_list.menu.as_ref()?.purpose {
            MenuFor::Row { kind, .. } => Some(*kind),
            _ => None,
        }
    }

    fn menu_labels(app: &App) -> Vec<String> {
        let menu = app.task_list.menu.as_ref().expect("a menu is open");
        menu.rows().iter().map(|row| row.label.clone()).collect()
    }

    /// The menu's row `label`: its id, and where its middle is drawn.
    fn menu_row(app: &App, label: &str) -> (u64, u32, iced::Point) {
        let menu = app.task_list.menu.as_ref().expect("a menu is open");
        let row = (menu.rows().iter())
            .find(|row| row.label.starts_with(label))
            .unwrap_or_else(|| panic!("no row {label:?}"));
        let at = menu.row_bounds(row.id, app.viewport).unwrap().center();
        (menu.instance(), row.id, at)
    }

    /// A press on the menu's row `label`, of the primary button or not, in
    /// the batch `serial`.
    fn press_row(app: &mut App, serial: u64, label: &str, primary: bool) {
        let (instance, _, at) = menu_row(app, label);
        let click = Click::Menu(host_menu::Event::Pressed {
            instance,
            at,
            primary,
        });
        let _ = app.update(Message::TaskView(Event::Click { serial, click }));
    }

    /// The release of a press on the menu's row `label`, in the batch
    /// `serial`.
    fn release_row(app: &mut App, serial: u64, label: &str) {
        let (instance, row, _) = menu_row(app, label);
        let click = Click::Menu(host_menu::Event::Choose { instance, row });
        let _ = app.update(Message::TaskView(Event::Click { serial, click }));
    }

    /// The menu's row `label` pressed and released in a batch of its own.
    fn choose(app: &mut App, label: &str) {
        let serial = app.task_list.next_serial();
        press_row(app, serial, label, true);
        release_row(app, serial, label);
    }

    fn undo_by_notice(app: &mut App) {
        let serial = app.notice().expect("a message").serial;
        let _ = app.undo_notice(serial);
        let _ = app.update(Message::Tick);
    }

    #[test]
    fn each_key_writes_a_closed_note_with_a_message_and_undo() {
        let (directory, mut app) = fixture();
        select(&mut app, "Order lunch");
        let medium = Priority::Medium.glyph();
        let low = Priority::Low.glyph();
        let cases: [(Press, String, &str); 4] = [
            (
                space(),
                "- [x] Order lunch ✅ 2026-11-19".into(),
                "Done · wrote line 3 of Work/Tasks/B.md",
            ),
            (
                toggle_key(&app),
                "- [x] Order lunch ✅ 2026-11-19".into(),
                "Done · wrote line 3 of Work/Tasks/B.md",
            ),
            (
                letter("+"),
                format!("- [ ] Order lunch {medium}"),
                "Priority raised · wrote line 3 of Work/Tasks/B.md",
            ),
            (
                letter("-"),
                format!("- [ ] Order lunch {low}"),
                "Priority lowered · wrote line 3 of Work/Tasks/B.md",
            ),
        ];
        for (key, line, message) in cases {
            batch(&mut app, std::slice::from_ref(&key));
            assert_eq!(on_disk(&directory, "B"), B.replace(LUNCH, &line), "{key:?}");
            assert_eq!(notice(&app).as_deref(), Some(message), "{key:?}");
            // The message's Undo, then the same key and ⌘Z in the view:
            // each says what it undid, and where.
            let undone = format!("Undone: {message}");
            undo_by_notice(&mut app);
            assert_eq!(on_disk(&directory, "B"), B, "{key:?}");
            assert_eq!(notice(&app).as_deref(), Some(undone.as_str()));
            assert_eq!(app.notice().unwrap().notice.undo, None);
            batch(&mut app, std::slice::from_ref(&key));
            assert_eq!(on_disk(&directory, "B"), B.replace(LUNCH, &line), "{key:?}");
            let undo = undo_key(&app);
            batch(&mut app, &[undo]);
            assert_eq!(on_disk(&directory, "B"), B, "{key:?}");
            assert_eq!(notice(&app).as_deref(), Some(undone.as_str()));
            assert_eq!(selected_description(&app), "Order lunch");
        }
        // Undone to the bottom, ⌘Z says so.
        let undo = undo_key(&app);
        batch(&mut app, &[undo]);
        assert_eq!(notice(&app).as_deref(), Some("Nothing to undo here."));
        // The open note was never touched.
        assert_eq!(draft(&app), A);
    }

    fn selected_description(app: &App) -> String {
        let entry = app.selected_row().expect("a row is selected");
        app.task_list
            .listing
            .record(entry)
            .unwrap()
            .description
            .clone()
    }

    #[test]
    fn a_write_to_the_open_note_goes_through_its_editor_on_both_engines() {
        for engine in ["classic", "advanced"] {
            let (directory, mut app) = fixture_with(engine, A, B);
            let caret = app.editor.cursor();
            select(&mut app, "Book the room");
            batch(&mut app, &[space()]);
            let done = A.replace("- [ ] Book the room", "- [x] Book the room ✅ 2026-11-19");
            assert_eq!(draft(&app), done, "{engine}");
            assert_eq!(on_disk(&directory, "A"), A, "a draft until autosave");
            assert_eq!(
                notice(&app).as_deref(),
                Some("Done · wrote line 4 of Work/Tasks/A.md")
            );
            assert_eq!(app.editor.cursor(), caret, "{engine}");
            let undo = undo_key(&app);
            batch(&mut app, &[undo]);
            assert_eq!(draft(&app), A, "{engine}");
            assert_eq!(app.editor.cursor(), caret, "{engine}");
            // The editor's own history holds the write and its undo as
            // steps of its own: undone there, the write is back.
            let _ = app.dispatch(Command::Run(CommandId::Back));
            assert_eq!(app.surface(), super::super::board::Surface::Text);
            let _ = app.edit(wren_editor::Message::Undo);
            assert_eq!(draft(&app), done, "{engine}");
        }
    }

    #[test]
    fn a_click_on_the_box_cycles_and_space_toggles() {
        let (directory, mut app) =
            fixture_with("advanced", A, "# B\n\n- [ ] Order lunch\n- [?] Ask\n");
        let b = |line: &str| format!("# B\n\n{line}\n- [?] Ask\n");
        for (line, message) in [
            ("- [/] Order lunch", "Marked doing"),
            ("- [x] Order lunch ✅ 2026-11-19", "Marked done"),
            ("- [ ] Order lunch", "Marked open"),
        ] {
            cell(&mut app, "Order lunch", Cell::Box);
            assert_eq!(on_disk(&directory, "B"), b(line));
            assert!(notice(&app).unwrap().starts_with(message), "{message}");
            assert_eq!(selected_description(&app), "Order lunch");
        }
        batch(&mut app, &[space()]);
        assert_eq!(
            on_disk(&directory, "B"),
            b("- [x] Order lunch ✅ 2026-11-19")
        );
        assert!(notice(&app).unwrap().starts_with("Done"));
        batch(&mut app, &[space()]);
        assert_eq!(on_disk(&directory, "B"), b(LUNCH));
        assert!(notice(&app).unwrap().starts_with("Reopened"));
        // A box of no status of its own is selected, never cycled.
        let before = notice(&app);
        cell(&mut app, "Ask", Cell::Box);
        assert_eq!(selected_description(&app), "Ask");
        assert_eq!(on_disk(&directory, "B"), b(LUNCH));
        assert_eq!(notice(&app), before);
    }

    #[test]
    fn a_stale_row_is_refused_and_the_list_shows_the_note_as_it_is() {
        let (directory, mut app) = fixture();
        select(&mut app, "Order lunch");
        let theirs = B.replace("Order lunch", "Order dinner");
        std::fs::write(directory.path().join("workspace/Work/Tasks/B.md"), &theirs).unwrap();
        assert!(
            rows(&app).contains(&"Order lunch".to_owned()),
            "not yet read"
        );
        batch(&mut app, &[space()]);
        assert_eq!(on_disk(&directory, "B"), theirs);
        assert_eq!(notice(&app).as_deref(), Some(CHANGED));
        assert_eq!(app.banner, None, "said once, in the message");
        assert!(rows(&app).contains(&"Order dinner".to_owned()));
        assert!(!rows(&app).contains(&"Order lunch".to_owned()));
    }

    /// Review of item 12.3, finding 1, and of 12.4, finding 1: a row listed
    /// beside a twin (another task line of its note that read the same) is
    /// refused once its note's task lines changed before the list was built
    /// again: its line renamed (the twin is now the one line of its text) or
    /// the first of the two deleted (the twin shifts onto its line). The
    /// twin is never written, and the rest of the batch is dropped: in a
    /// closed note and in the open one alike.
    #[test]
    fn a_twinned_rows_key_never_writes_its_twin() {
        const TWINS_A: &str = "# A\n\n- [ ] same\n- [ ] same\n";
        const TWINS_B: &str = "# B\n\n- [ ] lunch\n- [ ] lunch\n";
        let pick = |app: &mut App, title: &str| {
            let listing = &app.task_list.listing;
            let entry = (listing.rows())
                .find(|&row| {
                    let record = listing.record(row).unwrap();
                    record.line == 2 && record.path.as_path().ends_with(format!("{title}.md"))
                })
                .unwrap();
            let generation = app.task_list.generation;
            click(app, Click::Select { generation, entry });
            assert_eq!(app.selected_row(), Some(entry));
        };
        let renamed = |text: &str, word: &str| {
            text.replacen(
                &format!("- [ ] {word}"),
                &format!("- [ ] {word}, renamed"),
                1,
            )
        };
        let shifted = |text: &str, word: &str| text.replacen(&format!("- [ ] {word}\n"), "", 1);
        for theirs in [renamed, shifted] {
            let (directory, mut app) = fixture_with("advanced", TWINS_A, TWINS_B);
            // B, closed: changed on disk behind the list's back.
            pick(&mut app, "B");
            let changed = theirs(TWINS_B, "lunch");
            write_b(&directory, &changed);
            batch(&mut app, &[space(), space()]);
            assert_eq!(on_disk(&directory, "B"), changed);
            assert_eq!(notice(&app).as_deref(), Some(CHANGED));
            assert!(!app.can_undo_task_write());
            // A, open: changed on disk and read again into its editor before
            // the list is built again.
            pick(&mut app, "A");
            let changed = theirs(TWINS_A, "same");
            std::fs::write(directory.path().join("workspace/Work/Tasks/A.md"), &changed).unwrap();
            let _ = app.apply_core(wren_core::ops::Op::Reconcile).unwrap();
            assert_eq!(app.editor.text(), changed, "read again");
            batch(&mut app, &[space(), space()]);
            assert_eq!(app.editor.text(), changed);
            assert_eq!(draft(&app), changed);
            assert_eq!(notice(&app).as_deref(), Some(CHANGED));
            assert!(!app.can_undo_task_write());
        }
    }

    /// Ring 2's review (astra 6): undoing a write changes the hold of the
    /// task undone and no other. A's own hold let go (R) and its twin B
    /// held since, A's undo finds no hold on its line: B's, the one hold
    /// that reads as A did, is B's still, on B's line. In a closed note
    /// and in the open one.
    #[test]
    fn an_undo_never_takes_the_hold_of_a_twin() {
        const DONE: &str = "- [x] same \u{2705} 2026-11-19";
        let note_of = |title: &str| format!("# {title}\n\n- [ ] same\n{DONE}\n");
        let (directory, mut app) = fixture_with("advanced", &note_of("A"), &note_of("B"));
        let pick = |app: &mut App, title: &str, line: usize| {
            let listing = &app.task_list.listing;
            let entry = (listing.rows())
                .find(|&row| {
                    let record = listing.record(row).unwrap();
                    record.line == line && record.path.as_path().ends_with(format!("{title}.md"))
                })
                .unwrap();
            let generation = app.task_list.generation;
            click(app, Click::Select { generation, entry });
            assert_eq!(app.selected_row(), Some(entry));
        };
        let holds = |app: &App, title: &str| -> Vec<(usize, String)> {
            let note = note(app, title);
            (app.task_list.held.iter())
                .filter(|hold| hold.note == note)
                .map(|hold| (hold.line, hold.source.clone()))
                .collect()
        };
        let text = |app: &App, title: &str| match title {
            "A" => app.editor.text(),
            _ => on_disk(&directory, title),
        };
        let undo = undo_key(&app);
        for title in ["B", "A"] {
            let twins = format!("# {title}\n\n{DONE}\n{DONE}\n");
            // The first done: it reads as the second does. Its hold let go.
            pick(&mut app, title, 2);
            batch(&mut app, &[space()]);
            assert_eq!(text(&app, title), twins, "{title}");
            assert_eq!(holds(&app, title), [(2, DONE.to_owned())], "{title}");
            batch(&mut app, &[letter("r")]);
            assert!(app.task_list.held.is_empty(), "{title}");
            // The second opened, and that undone: it is held, on its line.
            pick(&mut app, title, 3);
            batch(&mut app, &[space()]);
            assert_eq!(holds(&app, title), [(3, "- [ ] same".to_owned())]);
            batch(&mut app, std::slice::from_ref(&undo));
            assert_eq!(text(&app, title), twins, "{title}");
            assert_eq!(holds(&app, title), [(3, DONE.to_owned())], "{title}");
            // The first's write undone: the bytes are the first's, and the
            // second's hold is not moved onto the first's line.
            batch(&mut app, std::slice::from_ref(&undo));
            assert_eq!(text(&app, title), note_of(title), "{title}");
            let said = notice(&app).unwrap_or_default();
            assert!(
                said.starts_with("Undone: ") && said.contains("wrote line 3 of"),
                "{title}: {said}"
            );
            assert_eq!(holds(&app, title), [(3, DONE.to_owned())], "{title}");
            batch(&mut app, &[letter("r")]);
        }
    }

    /// A hold's print follows the view's own writes, so only a change from
    /// outside lets a hold beside a twin go. Two identical tasks toggled
    /// one after the other under the Open chip both stay where they stood,
    /// each a twin of the other, through a third write to their note and
    /// its undo, until R; in the open note and in a closed one. Then a task
    /// line of the note changed outside: neither line proves which of the
    /// two it holds, and both holds go.
    #[test]
    fn twins_the_view_wrote_stay_held_until_r_or_an_edit_outside() {
        const DONE: &str = "- [x] Same \u{2705} 2026-11-19";
        let note_of = |title: &str| format!("# {title}\n\n- [ ] Same\n- [ ] Same\n- [ ] Other\n");
        for by_r in [true, false] {
            let (directory, mut app) = fixture_with("advanced", &note_of("A"), &note_of("B"));
            only_open(&mut app);
            let pick = |app: &mut App, title: &str, line: usize| {
                let listing = &app.task_list.listing;
                let entry = (listing.rows())
                    .find(|&row| {
                        let record = listing.record(row).unwrap();
                        record.line == line
                            && record.path.as_path().ends_with(format!("{title}.md"))
                    })
                    .unwrap();
                let generation = app.task_list.generation;
                click(app, Click::Select { generation, entry });
            };
            let held = |app: &App, title: &str| -> Vec<(usize, bool)> {
                let note = note(app, title);
                (app.task_list.held.iter())
                    .filter(|hold| hold.note == note)
                    .map(|hold| (hold.line, hold.twinned))
                    .collect()
            };
            for title in ["B", "A"] {
                pick(&mut app, title, 2);
                batch(&mut app, &[space()]);
                assert_eq!(held(&app, title), [(2, false)], "{title}");
                pick(&mut app, title, 3);
                batch(&mut app, &[space()]);
                // Both done, both shown, each known to have a twin.
                assert_eq!(lines_in(&app, title), [2, 3, 4], "{title}");
                assert_eq!(held(&app, title), [(2, true), (3, true)], "{title}");
                // A third task of the note written by the view, and that
                // undone: the two are held still.
                pick(&mut app, title, 4);
                batch(&mut app, &[letter("+")]);
                assert_eq!(held(&app, title).len(), 3, "{title}");
                assert_eq!(lines_in(&app, title), [2, 3, 4], "{title}");
                let undo = undo_key(&app);
                batch(&mut app, &[undo]);
                assert_eq!(lines_in(&app, title), [2, 3, 4], "{title}");
                assert_eq!(held(&app, title)[..2], [(2, true), (3, true)], "{title}");
            }
            let twins = format!("# B\n\n{DONE}\n{DONE}\n- [ ] Other\n");
            assert_eq!(on_disk(&directory, "B"), twins);
            if by_r {
                batch(&mut app, &[letter("r")]);
                assert!(app.task_list.held.is_empty());
                assert_eq!(
                    (lines_in(&app, "A"), lines_in(&app, "B")),
                    (vec![4], vec![4])
                );
                continue;
            }
            // A task line of B changed outside: its two holds go, and A's
            // stay.
            write_b(&directory, &twins.replace("Other", "Another"));
            refresh(&mut app);
            assert_eq!(lines_in(&app, "B"), [4]);
            assert_eq!(held(&app, "B"), [], "the third no longer reads as held");
            assert_eq!(lines_in(&app, "A"), [2, 3, 4]);
            assert_eq!(held(&app, "A")[..2], [(2, true), (3, true)]);
        }
    }

    /// The fix round's review, finding 4: a hold made beside a twin is its
    /// task's only while its note's task lines all read as they did. In a
    /// note that starts with a byte order mark, the first task is done and
    /// reads as the second: it is held, and shown though only open work
    /// is. Its line and the mark deleted outside, the second stands on
    /// line one reading as the hold expects, and is another task: the hold
    /// is let go, and the second is not shown in the first's place.
    #[test]
    fn a_surviving_twin_never_inherits_a_hold() {
        const DONE: &str = "- [x] lunch \u{2705} 2026-11-19";
        let marked = format!("\u{feff}- [ ] lunch\n{DONE}\n- [ ] dinner\n");
        let (directory, mut app) = fixture_with("advanced", A, &marked);
        let open = super::super::task_list::CHIPS
            .iter()
            .position(|status| *status == StatusType::Open)
            .unwrap();
        click(&mut app, Click::Control(Control::Chip(open)));
        assert_eq!(rows_in(&app, "B"), ["lunch", "dinner"]);
        select(&mut app, "lunch");
        batch(&mut app, &[space()]);
        assert_eq!(
            on_disk(&directory, "B"),
            format!("\u{feff}{DONE}\n{DONE}\n- [ ] dinner\n")
        );
        assert_eq!(rows_in(&app, "B"), ["lunch", "dinner"], "held");
        let held = &app.task_list.held;
        assert_eq!(held.len(), 1);
        assert_eq!((held[0].line, held[0].twinned), (0, true));
        // Another note changed: the hold stays.
        let other = directory.path().join("workspace/Work/Tasks/A.md");
        std::fs::write(&other, format!("{A}- [ ] More\n")).unwrap();
        refresh(&mut app);
        assert_eq!(app.task_list.held.len(), 1);
        assert_eq!(rows_in(&app, "B"), ["lunch", "dinner"]);
        // The first line and the mark deleted outside.
        write_b(&directory, &format!("{DONE}\n- [ ] dinner\n"));
        refresh(&mut app);
        assert!(app.task_list.held.is_empty());
        assert_eq!(rows_in(&app, "B"), ["dinner"], "the survivor is done");
    }

    /// The other half of that rule: an undo that finds its task on another
    /// line than its hold has (the note's lines moved since, and the list
    /// not yet built again) changes that very hold, known by its number.
    #[test]
    fn an_undo_that_finds_its_task_moved_keeps_its_own_hold() {
        let (directory, mut app) = fixture();
        select(&mut app, "Order lunch");
        batch(&mut app, &[space()]);
        let done = on_disk(&directory, "B");
        let held = app.task_list.held.clone();
        assert_eq!(held.len(), 1);
        assert_eq!(
            (held[0].line, held[0].source.as_str()),
            (2, &done[5..done.len() - 1])
        );
        write_b(&directory, &done.replace("# B\n\n", "# B\n\nIntro.\n\n"));
        let undo = undo_key(&app);
        batch(&mut app, &[undo]);
        assert_eq!(
            on_disk(&directory, "B"),
            "# B\n\nIntro.\n\n- [ ] Order lunch\n"
        );
        let now = &app.task_list.held;
        assert_eq!(now.len(), 1);
        assert_eq!(
            (now[0].id, now[0].line, now[0].source.as_str()),
            (held[0].id, 4, LUNCH)
        );
    }

    #[test]
    fn rows_written_stay_put_until_r() {
        let (directory, mut app) = fixture();
        let lunch = || "Order lunch".to_owned();
        assert_eq!(rows_in(&app, "A"), ["Mail the deck", "Book the room"]);
        // Done sorts below open work, but the row stays where it stood,
        // and a second write to it keeps it there.
        select(&mut app, "Mail the deck");
        batch(&mut app, &[space()]);
        assert_eq!(rows_in(&app, "A"), ["Mail the deck", "Book the room"]);
        assert_eq!(selected_description(&app), "Mail the deck");
        batch(&mut app, &[letter("+")]);
        assert_eq!(rows_in(&app, "A"), ["Mail the deck", "Book the room"]);
        assert!(draft(&app).contains("- [x] Mail the deck"));
        // Only open work shown: a row done stays until R.
        let open = super::super::task_list::CHIPS
            .iter()
            .position(|status| *status == StatusType::Open)
            .unwrap();
        click(&mut app, Click::Control(Control::Chip(open)));
        assert_eq!(rows_in(&app, "A"), ["Book the room"]);
        select(&mut app, "Order lunch");
        batch(&mut app, &[space()]);
        assert!(rows(&app).contains(&lunch()));
        assert!(on_disk(&directory, "B").contains("- [x] Order lunch"));
        batch(&mut app, &[letter("r")]);
        assert!(!rows(&app).contains(&lunch()));
        // Without the chip, R puts the rows written back in order.
        click(&mut app, Click::Control(Control::Chip(open)));
        select(&mut app, "Book the room");
        batch(&mut app, &[space()]);
        assert_eq!(rows_in(&app, "A"), ["Book the room", "Mail the deck"]);
        batch(&mut app, &[letter("R")]);
        assert_eq!(rows_in(&app, "A"), ["Mail the deck", "Book the room"]);
        assert_eq!(selected_description(&app), "Book the room");
    }

    #[test]
    fn undo_in_the_view_is_the_views_and_in_the_editor_the_editors() {
        let (directory, mut app) = fixture();
        select(&mut app, "Order lunch");
        batch(&mut app, &[space()]);
        assert!(on_disk(&directory, "B").contains("[x]"));
        let _ = app.dispatch(Command::Run(CommandId::Back));
        assert_eq!(app.surface(), super::super::board::Surface::Text);
        // ⌘Z over the note is the editor's: the closed note stays written.
        let key = undo_key(&app);
        let accel = crate::keys::shortcut(&key.key, key.physical, key.modifiers).unwrap();
        let _ = app.update(Message::Key(Input::Accel(accel)));
        assert!(on_disk(&directory, "B").contains("[x]"));
        assert!(app.can_undo_task_write());
        let _ = app.dispatch(Command::Run(CommandId::Forward));
        let _ = app.update(Message::Tick);
        assert!(app.task_view_has_keys());
        let undo = undo_key(&app);
        batch(&mut app, &[undo]);
        assert_eq!(on_disk(&directory, "B"), B);
    }

    #[test]
    fn the_menus_open_by_key_and_click_and_write_their_row() {
        let (directory, mut app) = fixture();
        select(&mut app, "Order lunch");
        // S: the status menu under the box; a key of its own writes.
        batch(&mut app, &[letter("s")]);
        assert_eq!(menu_kind(&app), Some(MenuKind::Status));
        assert_eq!(menu_labels(&app), ["Open", "Doing", "Done", "Cancelled"]);
        batch(&mut app, &[letter("/")]);
        assert!(app.task_list.menu.is_none());
        assert_eq!(on_disk(&directory, "B"), B.replace("[ ]", "[/]"));
        assert_eq!(
            notice(&app).as_deref(),
            Some("Marked doing · wrote line 3 of Work/Tasks/B.md")
        );
        // P, then H: High.
        batch(&mut app, &[letter("p")]);
        assert_eq!(menu_kind(&app), Some(MenuKind::Priority));
        batch(&mut app, &[letter("h")]);
        let high = Priority::High.glyph();
        assert_eq!(
            on_disk(&directory, "B"),
            format!("# B\n\n- [/] Order lunch {high}\n")
        );
        assert!(notice(&app).unwrap().starts_with("High priority"));
        // A click on the priority opens its menu; a row clicked clears it.
        cell(&mut app, "Order lunch", Cell::Priority);
        choose(&mut app, "None");
        assert_eq!(on_disk(&directory, "B"), B.replace("[ ]", "[/]"));
        assert!(notice(&app).unwrap().starts_with("Priority cleared"));
        // A right-click: the task menu, the editor's rows and the view's.
        let entry = entry(&app, "Order lunch");
        let generation = app.task_list.generation;
        click(&mut app, Click::RowMenu { generation, entry });
        assert_eq!(menu_kind(&app), Some(MenuKind::Task));
        assert_eq!(
            menu_labels(&app),
            [
                "Open",
                "Doing",
                "Done",
                "Cancelled",
                "Set due date…",
                "Priority…",
                "Edit task…",
                "Open the note at this line",
                "Hide tasks in B",
            ]
        );
        // Its Priority… row opens the priority menu for the same row.
        batch(&mut app, &[letter("p")]);
        assert_eq!(menu_kind(&app), Some(MenuKind::Priority));
        batch(&mut app, &[escape()]);
        assert!(app.task_list.menu.is_none());
        // H hides the note's tasks, with Undo.
        right_click(&mut app, "Order lunch");
        batch(&mut app, &[letter("h")]);
        assert!(on_disk(&directory, "B").starts_with("---\ntasks: off\n---\n"));
        assert!(!rows(&app).contains(&"Order lunch".to_owned()));
        assert!(notice(&app).unwrap().starts_with("Tasks in B hidden"));
        undo_by_notice(&mut app);
        assert_eq!(on_disk(&directory, "B"), B.replace("[ ]", "[/]"));
        assert!(rows(&app).contains(&"Order lunch".to_owned()));
        // O opens the note at the task's line.
        select(&mut app, "Order lunch");
        right_click(&mut app, "Order lunch");
        batch(&mut app, &[letter("o")]);
        assert_eq!(app.surface(), super::super::board::Surface::Text);
        assert_eq!(app.selected_note, Some(note(&app, "B")));
        assert_eq!(app.editor.cursor().position.line, 2);
    }

    #[test]
    fn the_calendar_and_the_form_open_over_the_row_and_write_it() {
        let (directory, mut app) = fixture();
        select(&mut app, "Order lunch");
        // D: the calendar on today; typed and picked, the date is written.
        batch(&mut app, &[letter("d")]);
        assert!(app.calendar.is_some());
        assert!(!app.task_view_has_keys());
        let _ = app.update(Message::Calendar(CalendarEvent::Field(FieldEvent::Typed(
            "fri".into(),
        ))));
        let _ = app.update(Message::Calendar(CalendarEvent::Field(FieldEvent::Enter)));
        assert!(app.calendar.is_none());
        assert!(app.task_view_has_keys());
        assert_eq!(
            on_disk(&directory, "B"),
            B.replace(LUNCH, "- [ ] Order lunch 📅 2026-11-20")
        );
        assert_eq!(
            notice(&app).as_deref(),
            Some("Due Fri 20 Nov · wrote line 3 of Work/Tasks/B.md")
        );
        // A click on the due date opens it there; Clear clears it.
        cell(&mut app, "Order lunch", Cell::Due);
        assert!(app.calendar.as_ref().unwrap().has_due());
        let _ = app.update(Message::Calendar(CalendarEvent::Clear));
        assert_eq!(on_disk(&directory, "B"), B);
        assert!(notice(&app).unwrap().starts_with("Due date cleared"));
        // Escape writes nothing and gives the list the keyboard.
        batch(&mut app, &[letter("d")]);
        let _ = app.update(Message::Calendar(CalendarEvent::Field(FieldEvent::Escape)));
        let _ = app.update(Message::Key(Input::Nav(Nav::Escape)));
        assert!(app.calendar.is_none() && app.task_view_has_keys());
        assert_eq!(on_disk(&directory, "B"), B);
        // E: the form over the row; saved, it writes, with a message.
        batch(&mut app, &[letter("e")]);
        assert!(app.task_form.is_some());
        let _ = app.update(Message::TaskForm(FormEvent::Description(
            "Order tea".into(),
        )));
        let _ = app.update(Message::TaskForm(FormEvent::Save));
        assert!(app.task_form.is_none() && app.task_view_has_keys());
        assert_eq!(on_disk(&directory, "B"), B.replace("lunch", "tea"));
        assert_eq!(
            notice(&app).as_deref(),
            Some("Saved · wrote line 3 of Work/Tasks/B.md")
        );
        // Cancelled, it writes nothing.
        batch(&mut app, &[letter("E")]);
        let _ = app.update(Message::TaskForm(FormEvent::Description(
            "Order cake".into(),
        )));
        let _ = app.update(Message::TaskForm(FormEvent::Cancel));
        assert!(app.task_form.is_none());
        assert_eq!(on_disk(&directory, "B"), B.replace("lunch", "tea"));
    }

    #[test]
    fn a_key_that_opens_something_drops_the_rest_of_its_batch() {
        let (directory, mut app) = fixture();
        select(&mut app, "Order lunch");
        // [S, Escape] and [S, x]: the menu opens and stays, nothing written.
        for (rest, what) in [(escape(), "Escape"), (letter("x"), "x")] {
            batch(&mut app, &[letter("s"), rest]);
            assert!(app.task_list.menu.is_some(), "{what}");
            assert_eq!(on_disk(&directory, "B"), B, "{what}");
            batch(&mut app, &[escape()]);
            assert!(app.task_list.menu.is_none(), "{what}");
        }
        // [D, Escape]: the calendar opens and stays.
        batch(&mut app, &[letter("d"), escape()]);
        assert!(app.calendar.is_some());
        let _ = app.update(Message::Calendar(CalendarEvent::Field(FieldEvent::Escape)));
        let _ = app.update(Message::Key(Input::Nav(Nav::Escape)));
        assert!(app.calendar.is_none());
        // [E, Escape]: the form opens and stays.
        batch(&mut app, &[letter("e"), escape()]);
        assert!(app.task_form.is_some());
        let _ = app.update(Message::TaskForm(FormEvent::Cancel));
        // A click on the box and Space in one batch: the click alone.
        let serial = app.task_list.next_serial();
        let generation = app.task_list.generation;
        let entry = entry(&app, "Order lunch");
        let _ = app.update(Message::TaskView(Event::Click {
            serial,
            click: Click::Cell {
                generation,
                entry,
                cell: Cell::Box,
            },
        }));
        in_batch(&mut app, serial, &[space()]);
        assert_eq!(on_disk(&directory, "B"), B.replace("[ ]", "[/]"));
        // Nothing of all that is left to swallow a later Escape.
        batch(&mut app, &[letter("s")]);
        batch(&mut app, &[escape()]);
        assert!(app.task_list.menu.is_none());
    }

    /// Read the notes again from the disk, as the watcher's next poll does.
    fn refresh(app: &mut App) {
        let _ = app.apply_core(wren_core::ops::Op::Reconcile).unwrap();
        let _ = app.update(Message::Tick);
    }

    fn write_b(directory: &tempfile::TempDir, text: &str) {
        let path = directory.path().join("workspace/Work/Tasks/B.md");
        std::fs::write(path, text).unwrap();
    }

    fn down() -> Press {
        press(Key::Named(Named::ArrowDown), Modifiers::empty(), None)
    }

    #[test]
    fn the_views_chords_act_in_their_place_in_the_batch() {
        let (directory, mut app) = fixture();
        assert_eq!(rows_in(&app, "A"), ["Mail the deck", "Book the room"]);
        // [Mod+Enter, Down]: the row selected when the chord was pressed.
        select(&mut app, "Mail the deck");
        let toggle = toggle_key(&app);
        batch(&mut app, &[toggle, down()]);
        assert!(draft(&app).contains("- [x] Mail the deck"));
        assert!(draft(&app).contains("- [ ] Book the room"));
        assert_eq!(selected_description(&app), "Book the room");
        // [Mod+Z, Space]: the undo of what came before, then the toggle.
        select(&mut app, "Order lunch");
        batch(&mut app, &[space()]);
        assert!(on_disk(&directory, "B").contains("- [x] Order lunch"));
        select(&mut app, "Book the room");
        let undo = undo_key(&app);
        batch(&mut app, &[undo, space()]);
        assert_eq!(on_disk(&directory, "B"), B, "the earlier write undone");
        assert!(
            draft(&app).contains("- [x] Book the room"),
            "Space wrote after it"
        );
        // Each copy was spent: a later Escape is the list's to read.
        batch(&mut app, &[letter("s")]);
        batch(&mut app, &[escape()]);
        assert!(app.task_list.menu.is_none());
    }

    #[test]
    fn a_submenu_writes_for_the_task_its_menu_opened_on() {
        let (directory, mut app) = fixture();
        right_click(&mut app, "Order lunch");
        assert_eq!(menu_kind(&app), Some(MenuKind::Task));
        // The line changes, and two copies of it are left further down.
        let theirs = "# B\n\n- [ ] Order dinner\n- [ ] Order lunch\n- [ ] Order lunch\n";
        write_b(&directory, theirs);
        refresh(&mut app);
        assert_eq!(
            rows(&app)
                .iter()
                .filter(|row| *row == "Order lunch")
                .count(),
            2
        );
        assert_eq!(menu_kind(&app), Some(MenuKind::Task));
        batch(&mut app, &[letter("p")]);
        assert_eq!(menu_kind(&app), Some(MenuKind::Priority));
        batch(&mut app, &[letter("h")]);
        assert_eq!(on_disk(&directory, "B"), theirs, "neither copy is the task");
        assert_eq!(notice(&app).as_deref(), Some(CHANGED));
    }

    /// Ring 2's review, astra 2's case for a menu: opened on a task that
    /// had no twin, its target carries no print. A twin written under the
    /// task and listed, then the task renamed on disk before the list is
    /// built again, the menu's choice is refused: the list shown has the
    /// task beside a twin, so it is written only on its own line, in its
    /// note as listed, and never at the one other line of its text.
    #[test]
    fn a_menu_opened_before_a_twin_came_never_writes_the_twin() {
        const TWINS: &str = "# B\n\n- [ ] Order lunch\n- [ ] Order lunch\n";
        const RENAMED: &str = "# B\n\n- [ ] Order brunch\n- [ ] Order lunch\n";
        let (directory, mut app) = fixture();
        let open_menu = |app: &mut App| {
            right_click(app, "Order lunch");
            assert_eq!(menu_kind(app), Some(MenuKind::Task));
        };
        open_menu(&mut app);
        write_b(&directory, TWINS);
        refresh(&mut app);
        assert_eq!(menu_kind(&app), Some(MenuKind::Task), "the menu stays");
        write_b(&directory, RENAMED);
        batch(&mut app, &[letter("p")]);
        batch(&mut app, &[letter("h")]);
        assert_eq!(on_disk(&directory, "B"), RENAMED, "the twin is left");
        assert_eq!(notice(&app).as_deref(), Some(CHANGED));
        assert!(!app.can_undo_task_write());
        // With nothing changed once the twin is listed, the choice writes
        // the menu's own task, on its line.
        write_b(&directory, "# B\n\n- [ ] Order lunch\n");
        refresh(&mut app);
        open_menu(&mut app);
        write_b(&directory, TWINS);
        refresh(&mut app);
        batch(&mut app, &[letter("p")]);
        batch(&mut app, &[letter("h")]);
        assert_eq!(
            on_disk(&directory, "B"),
            "# B\n\n- [ ] Order lunch \u{23eb}\n- [ ] Order lunch\n"
        );
    }

    /// The fix round's review, finding 3: a menu opened on a task that had
    /// no twin, whose note then has a paragraph written in above the task
    /// and a twin under it, both listed. The list shown has two tasks that
    /// read as the menu's, neither on the line it was opened on: the
    /// menu's task is lost among them, and its choice is refused there
    /// and then. Left to the lone task's rule, the first renamed on disk
    /// before the list was built again, the choice was written at the
    /// second, the one line that still read so.
    #[test]
    fn a_menu_whose_task_is_lost_among_twins_writes_nothing() {
        const MOVED: &str = "# B\n\nA paragraph.\n\n- [ ] Order lunch\n- [ ] Order lunch\n";
        const RENAMED: &str = "# B\n\nA paragraph.\n\n- [ ] Order brunch\n- [ ] Order lunch\n";
        for renamed in [true, false] {
            let (directory, mut app) = fixture();
            select(&mut app, "Order lunch");
            batch(&mut app, &[letter("p")]);
            assert_eq!(menu_kind(&app), Some(MenuKind::Priority));
            write_b(&directory, MOVED);
            refresh(&mut app);
            assert_eq!(menu_kind(&app), Some(MenuKind::Priority), "it stays");
            let theirs = if renamed { RENAMED } else { MOVED };
            write_b(&directory, theirs);
            batch(&mut app, &[letter("h"), space()]);
            assert_eq!(on_disk(&directory, "B"), theirs, "renamed: {renamed}");
            assert_eq!(notice(&app).as_deref(), Some(CHANGED));
            assert_eq!(app.banner, None, "said once, in the message");
            assert!(!app.can_undo_task_write());
            // As the message says, the list was refreshed: it shows the
            // note as it is now, though no poll has read it since.
            let listed = if renamed {
                ["Order brunch", "Order lunch"]
            } else {
                ["Order lunch", "Order lunch"]
            };
            assert_eq!(rows_in(&app, "B"), listed, "renamed: {renamed}");
        }
    }

    #[test]
    fn a_press_after_a_key_reached_the_menu_in_its_batch_chooses_nothing() {
        let (directory, mut app) = fixture();
        select(&mut app, "Order lunch");
        batch(&mut app, &[letter("s")]);
        // [Down, press on Done, release].
        let serial = app.task_list.next_serial();
        in_batch(&mut app, serial, &[down()]);
        press_row(&mut app, serial, "Done", true);
        release_row(&mut app, serial, "Done");
        assert_eq!(on_disk(&directory, "B"), B);
        assert!(app.task_list.menu.is_some());
        // [Mod+Z, which the open menu holds, press on Done]: its release
        // in the next batch chooses nothing either.
        let serial = app.task_list.next_serial();
        let undo = undo_key(&app);
        in_batch(&mut app, serial, &[undo]);
        press_row(&mut app, serial, "Done", true);
        let serial = app.task_list.next_serial();
        release_row(&mut app, serial, "Done");
        assert_eq!(on_disk(&directory, "B"), B);
        // [right press, left press on Done]: only the first press of a
        // batch may choose.
        let serial = app.task_list.next_serial();
        press_row(&mut app, serial, "Done", false);
        press_row(&mut app, serial, "Done", true);
        release_row(&mut app, serial, "Done");
        assert_eq!(on_disk(&directory, "B"), B);
        assert!(app.task_list.menu.is_some());
        // A press of its own, released in the next batch, chooses.
        let serial = app.task_list.next_serial();
        press_row(&mut app, serial, "Done", true);
        let serial = app.task_list.next_serial();
        release_row(&mut app, serial, "Done");
        assert!(on_disk(&directory, "B").contains("- [x] Order lunch"));
    }

    #[test]
    fn shortcuts_after_a_key_that_opened_the_form_are_dropped_first() {
        let (directory, mut app) = fixture();
        // A draft Quit would flush.
        select(&mut app, "Book the room");
        batch(&mut app, &[space()]);
        assert_ne!(draft(&app), on_disk(&directory, "A"));
        select(&mut app, "Order lunch");
        // [E, Mod+Z, Escape]: the form stays, and nothing is undone.
        let undo = undo_key(&app);
        batch(&mut app, &[letter("e"), undo, escape()]);
        assert!(app.task_form.is_some());
        assert!(draft(&app).contains("- [x] Book the room"));
        let _ = app.update(Message::TaskForm(FormEvent::Cancel));
        // [E, Mod+Q]: Quit is not run from the batch that opened the form.
        let quit = chord(&app, "app.quit", Key::Character("q".into()));
        batch(&mut app, &[letter("e"), quit]);
        assert!(app.task_form.is_some());
        assert_eq!(on_disk(&directory, "A"), A, "nothing flushed for a quit");
    }

    #[test]
    fn a_click_on_the_due_date_leaves_the_calendar_the_keyboard() {
        let (_directory, mut app) = fixture();
        select(&mut app, "Order lunch");
        app.focus_given.borrow_mut().clear();
        cell(&mut app, "Order lunch", Cell::Due);
        assert!(app.calendar.is_some());
        assert_eq!(
            *app.focus_given.borrow(),
            Vec::new(),
            "nothing takes it back"
        );
        // A click that opens nothing gives the list the keyboard.
        let _ = app.update(Message::Calendar(CalendarEvent::Outside));
        app.focus_given.borrow_mut().clear();
        cell(&mut app, "Order lunch", Cell::Priority);
        assert!(!app.focus_given.borrow().is_empty());
    }

    #[test]
    fn a_task_shown_twice_stays_in_each_place_it_stood() {
        use super::super::task_list::GroupKey;
        let (directory, mut app) =
            fixture_with("advanced", A, "# B\n\n- [ ] Order lunch @amy @bob\n");
        click(&mut app, Click::Control(Control::GroupBy));
        choose(&mut app, "Owner");
        let lunch: Vec<usize> = {
            let listing = &app.task_list.listing;
            (listing.rows())
                .filter(|&row| listing.record(row).unwrap().source.contains("Order lunch"))
                .collect()
        };
        assert_eq!(lunch.len(), 2);
        let generation = app.task_list.generation;
        click(
            &mut app,
            Click::Select {
                generation,
                entry: lunch[1],
            },
        );
        let bob = app.task_list.selected.as_ref().unwrap().group.clone();
        assert_eq!(bob, GroupKey::Owner("bob".into()));
        batch(&mut app, &[space()]);
        assert!(on_disk(&directory, "B").contains("- [x] Order lunch"));
        let listing = &app.task_list.listing;
        let shown = (listing.rows())
            .filter(|&row| listing.record(row).unwrap().source.contains("Order lunch"))
            .count();
        assert_eq!(shown, 2, "under @amy and under @bob");
        assert_eq!(app.task_list.selected.as_ref().unwrap().group, bob);
    }

    #[test]
    fn a_hold_follows_its_task_and_lets_go_of_one_it_cannot_find() {
        let (directory, mut app) = fixture();
        let open = super::super::task_list::CHIPS
            .iter()
            .position(|status| *status == StatusType::Open)
            .unwrap();
        click(&mut app, Click::Control(Control::Chip(open)));
        select(&mut app, "Order lunch");
        batch(&mut app, &[space()]);
        assert!(rows(&app).contains(&"Order lunch".to_owned()));
        // Another finished task takes its line: the hold follows the task.
        let written = on_disk(&directory, "B");
        let moved = written.replace("- [x] Order lunch", "- [x] Other\n- [x] Order lunch");
        write_b(&directory, &moved);
        refresh(&mut app);
        assert!(rows(&app).contains(&"Order lunch".to_owned()));
        assert!(!rows(&app).contains(&"Other".to_owned()));
        // Off its line, and there twice: which one was written is unknown,
        // so neither is held.
        let twice = moved.replace(
            "- [x] Order lunch",
            "- [x] Order dinner\n- [x] Order lunch ✅ 2026-11-19\n- [x] Order lunch",
        );
        write_b(&directory, &twice);
        refresh(&mut app);
        assert!(!rows(&app).contains(&"Order lunch".to_owned()));
        assert!(app.task_list.held.is_empty());
    }

    #[test]
    fn hiding_from_a_row_whose_task_has_gone_is_refused() {
        let (directory, mut app) =
            fixture_with("advanced", A, "# B\n\n- [ ] Order lunch\n- [ ] Order tea\n");
        right_click(&mut app, "Order lunch");
        let theirs = "# B\n\n- [ ] Order tea\n";
        write_b(&directory, theirs);
        refresh(&mut app);
        batch(&mut app, &[letter("h")]);
        assert_eq!(on_disk(&directory, "B"), theirs);
        assert_eq!(notice(&app).as_deref(), Some(CHANGED));
        assert!(rows(&app).contains(&"Order tea".to_owned()));
    }

    #[test]
    fn a_task_nested_in_a_quote_opens_its_menus_calendar_and_form() {
        let quoted = "# B\n\n> - Parent\n>     - [ ] Child\n";
        let (directory, mut app) = fixture_with("advanced", A, quoted);
        select(&mut app, "Child");
        batch(&mut app, &[letter("p")]);
        assert_eq!(menu_kind(&app), Some(MenuKind::Priority));
        batch(&mut app, &[letter("h")]);
        let high = Priority::High.glyph();
        assert_eq!(
            on_disk(&directory, "B"),
            format!("# B\n\n> - Parent\n>     - [ ] Child {high}\n")
        );
        batch(&mut app, &[letter("s")]);
        assert_eq!(menu_kind(&app), Some(MenuKind::Status));
        batch(&mut app, &[escape()]);
        batch(&mut app, &[letter("d")]);
        assert!(app.calendar.is_some());
        let _ = app.update(Message::Calendar(CalendarEvent::Field(FieldEvent::Escape)));
        let _ = app.update(Message::Key(Input::Nav(Nav::Escape)));
        batch(&mut app, &[letter("e")]);
        let form = app.task_form.as_ref().expect("the form opens");
        assert_eq!(form.form.description(), "Child");
        let _ = app.update(Message::TaskForm(FormEvent::Description("Kid".into())));
        let _ = app.update(Message::TaskForm(FormEvent::Save));
        assert_eq!(
            on_disk(&directory, "B"),
            format!("# B\n\n> - Parent\n>     - [ ] Kid {high}\n")
        );
    }

    #[test]
    fn enter_on_a_right_clicked_row_opens_its_note() {
        let (_directory, mut app) = fixture();
        right_click(&mut app, "Order lunch");
        batch(
            &mut app,
            &[press(Key::Named(Named::Enter), Modifiers::empty(), None)],
        );
        assert_eq!(app.surface(), super::super::board::Surface::Text);
        assert_eq!(app.selected_note, Some(note(&app, "B")));
    }

    #[test]
    fn the_messages_undo_says_a_refusal_in_the_message() {
        let (directory, mut app) = fixture();
        select(&mut app, "Order lunch");
        batch(&mut app, &[space()]);
        write_b(&directory, &B.replace("Order lunch", "Order dinner"));
        undo_by_notice(&mut app);
        let refused = format!("Nothing undone: {CHANGED}");
        assert_eq!(notice(&app).as_deref(), Some(refused.as_str()));
        assert_eq!(app.banner, None);
    }

    /// Ring judge: a box whose symbol has no status of its own shows its
    /// symbol (discovery/tasks.md §5.1), and a click on it only selects.
    #[test]
    fn an_unknown_box_shows_its_symbol_and_a_click_only_selects() {
        use super::super::task_list_view::box_face;
        let b = "# B\n\n- [?] Ask legal\n- [>] Move the call\n";
        let (directory, mut app) = fixture_with("advanced", A, b);
        let face = |app: &App, description: &str| {
            let entry = entry(app, description);
            box_face(app.task_list.listing.record(entry).unwrap())
        };
        assert_eq!(face(&app, "Ask legal"), Err('?'));
        assert_eq!(face(&app, "Move the call"), Err('>'));
        assert_eq!(face(&app, "Book the room"), Ok(StatusType::Open));
        select(&mut app, "Mail the deck");
        cell(&mut app, "Ask legal", Cell::Box);
        assert_eq!(on_disk(&directory, "B"), b);
        assert_eq!(selected_description(&app), "Ask legal");
    }

    /// Ring judge: ↵ on a task of the note already open under the view
    /// records no visit, but Back from it is still the view, and Forward
    /// from the view is the note again.
    #[test]
    fn back_after_opening_the_note_under_the_view_is_the_view() {
        use super::super::board::Surface;
        let (_directory, mut app) = fixture();
        let step = |app: &mut App, id: CommandId| {
            let _ = app.dispatch(Command::Run(id));
            let _ = app.update(Message::Tick);
            app.surface()
        };
        select(&mut app, "Book the room");
        batch(
            &mut app,
            &[press(Key::Named(Named::Enter), Modifiers::empty(), None)],
        );
        assert_eq!(app.surface(), Surface::Text);
        assert_eq!(app.selected_note, Some(note(&app, "A")));
        assert_eq!(app.editor.cursor().position.line, 3);
        assert_eq!(step(&mut app, CommandId::Back), Surface::Tasks);
        assert_eq!(step(&mut app, CommandId::Forward), Surface::Text);
        assert!(!app.can_step(false), "nothing past the note");
        assert_eq!(step(&mut app, CommandId::Back), Surface::Tasks);
        // Back past the view is the note it was shown over, and no further.
        assert_eq!(step(&mut app, CommandId::Back), Surface::Text);
        assert!(!app.can_step(true));
        assert_eq!(step(&mut app, CommandId::Forward), Surface::Tasks);
        assert_eq!(step(&mut app, CommandId::Forward), Surface::Text);
        assert_eq!(app.selected_note, Some(note(&app, "A")));
        // Another view opened from the note opened again comes after the
        // first: Back from it is that note, then the first view.
        let _ = app.dispatch(Command::ShowTasks(Scope::Note(
            RelPath::new("Work/Tasks/A.md").unwrap(),
        )));
        let _ = app.update(Message::Tick);
        assert_eq!(app.surface(), Surface::Tasks);
        assert_eq!(step(&mut app, CommandId::Back), Surface::Text);
        assert_eq!(step(&mut app, CommandId::Back), Surface::Tasks);
        let group = Scope::Group(RelPath::new("Work/Tasks").unwrap());
        assert_eq!(app.task_view(), Some(&group));
        // From the note opened again, another note: Back from it is the
        // note opened again, then the view, then the note it was over;
        // Forward walks the same way back to B.
        assert_eq!(step(&mut app, CommandId::Forward), Surface::Text);
        let a = note(&app, "A");
        let b = note(&app, "B");
        let open_b = |app: &mut App| {
            let target = app.note_target(b);
            let _ = app.dispatch(Command::OpenNote(target));
            let _ = app.update(Message::Tick);
            assert_eq!(app.selected_note, Some(b));
        };
        open_b(&mut app);
        assert_eq!(step(&mut app, CommandId::Back), Surface::Text);
        assert_eq!(app.selected_note, Some(a));
        assert_eq!(step(&mut app, CommandId::Back), Surface::Tasks);
        assert_eq!(app.task_view(), Some(&group));
        assert_eq!(step(&mut app, CommandId::Back), Surface::Text);
        assert!(!app.can_step(true));
        for surface in [Surface::Tasks, Surface::Text, Surface::Text] {
            assert_eq!(step(&mut app, CommandId::Forward), surface);
        }
        assert_eq!(app.selected_note, Some(b));

        // Ring fix review, sol 3, as it was found: A, the view, ↵ on A's
        // task, B; Back is A, then the view.
        let (_directory, mut app) = fixture();
        select(&mut app, "Book the room");
        batch(
            &mut app,
            &[press(Key::Named(Named::Enter), Modifiers::empty(), None)],
        );
        open_b(&mut app);
        assert_eq!(step(&mut app, CommandId::Back), Surface::Text);
        assert_eq!(app.selected_note, Some(a));
        assert_eq!(step(&mut app, CommandId::Back), Surface::Tasks);
    }

    /// Ring review, astra 7: a note's group a held row keeps names the
    /// note as it is now, renamed inside Wren since.
    #[test]
    fn a_held_rows_note_header_follows_a_rename() {
        let (directory, mut app) = fixture();
        select(&mut app, "Order lunch");
        batch(&mut app, &[space()]);
        assert!(on_disk(&directory, "B").contains("[x]"));
        let b = note(&app, "B");
        let renamed = app.process_core(wren_core::ops::Op::Rename {
            target: wren_core::model::ItemRef::Note(b),
            new_name: "Lunch".into(),
        });
        assert!(renamed.processed.disposition.committed());
        let _ = app.update(Message::Tick);
        let listing = &app.task_list.listing;
        let group = (listing.groups.iter())
            .find(|group| group.key == super::super::task_list::GroupKey::Note(b))
            .expect("B's group, held");
        assert_eq!(group.label, "Lunch");
        assert!(listing.groups.iter().all(|group| group.label != "B"));
    }

    /// Ring review, astra 6: Enter opens the note at the task as a write
    /// finds it, never at a twin of its text in a fence; with no task
    /// left to find, the note opens where it was and the message says so.
    #[test]
    fn enter_opens_the_note_at_the_task_not_a_fenced_twin() {
        let enter = || press(Key::Named(Named::Enter), Modifiers::empty(), None);
        let (directory, mut app) = fixture();
        select(&mut app, "Order lunch");
        write_b(
            &directory,
            "# B\n```\n- [ ] Order lunch\n```\n\n- [ ] Order lunch\n",
        );
        batch(&mut app, &[enter()]);
        assert_eq!(app.selected_note, Some(note(&app, "B")));
        assert_eq!(app.editor.cursor().position.line, 5);
        // Gone from the note: it opens, and says why not at the task.
        let (directory, mut app) = fixture();
        select(&mut app, "Order lunch");
        write_b(&directory, "# B\n\nNo tasks here.\n");
        batch(&mut app, &[enter()]);
        assert_eq!(app.selected_note, Some(note(&app, "B")));
        assert_eq!(
            notice(&app).as_deref(),
            Some(super::super::task_list_view::STALE_OPEN)
        );
    }

    /// CodeRabbit on PR #13: the menu's "Open the note at this line"
    /// opens its own task as a write finds it, never a twin the list
    /// followed its row to; with none to find, the note opens and says so.
    #[test]
    fn the_menus_open_goes_to_its_own_task_not_a_twin() {
        let (directory, mut app) = fixture();
        right_click(&mut app, "Order lunch");
        assert!(app.task_list.menu.is_some());
        write_b(
            &directory,
            "# B

Lunch is sorted.

- [ ] Order lunch
- [ ] Order lunch
",
        );
        let _ = app.process_core(wren_core::ops::Op::Reconcile);
        let _ = app.update(Message::Tick);
        choose(&mut app, "Open the note at this line");
        assert_eq!(app.selected_note, Some(note(&app, "B")));
        assert_eq!(
            notice(&app).as_deref(),
            Some(super::super::task_list_view::STALE_OPEN)
        );
        assert_ne!(app.editor.cursor().position.line, 4);
        assert_ne!(app.editor.cursor().position.line, 5);
    }

    /// CodeRabbit on PR #13: an undo that finds its line moved by another
    /// program leaves a selection on another task, listed at that line
    /// before, where it is.
    #[test]
    fn an_undo_keeps_a_selection_on_another_task() {
        let (directory, mut app) = fixture();
        write_b(&directory, "# B\n\n- [ ] Order lunch\n- [ ] Call Kim\n");
        let _ = app.process_core(wren_core::ops::Op::Reconcile);
        let _ = app.update(Message::Tick);
        select(&mut app, "Order lunch");
        batch(&mut app, &[space()]);
        let done = on_disk(&directory, "B");
        assert!(done.contains("[x] Order lunch"), "{done}");
        select(&mut app, "Call Kim");
        write_b(&directory, &done.replace("# B\n\n", "# B\n\nIntro.\n"));
        let undo = undo_key(&app);
        batch(&mut app, &[undo]);
        let _ = app.update(Message::Tick);
        assert_eq!(
            on_disk(&directory, "B"),
            "# B\n\nIntro.\n- [ ] Order lunch\n- [ ] Call Kim\n"
        );
        let selected = app.selected_row().expect("a row selected");
        let record = app.task_list.listing.record(selected).unwrap();
        assert_eq!(record.description, "Call Kim");
    }

    /// A rescan keeps the list where the user left it, even when it moves
    /// the selected row out of sight; regrouping, which the user asks for,
    /// keeps a selected row that was in sight in sight (CodeRabbit on
    /// PR #13, and its review).
    #[test]
    fn a_rescan_keeps_the_offset_and_regrouping_keeps_the_selection_in_sight() {
        let (directory, mut app) = fixture();
        select(&mut app, "Order lunch");
        assert_eq!(app.task_list.scroll, 0.0);
        let mut text = String::from("# B\n\n");
        for at in 0..300 {
            text.push_str(&format!("- [ ] Early {at}\n"));
        }
        text.push_str(LUNCH);
        text.push('\n');
        write_b(&directory, &text);
        let _ = app.process_core(wren_core::ops::Op::Reconcile);
        let _ = app.update(Message::Tick);
        let entry = app.selected_row().expect("a row selected");
        assert_eq!(
            app.task_list.listing.record(entry).unwrap().description,
            "Order lunch"
        );
        assert_eq!(app.task_list.scroll, 0.0, "a rescan keeps the offset");

        // In sight, then regrouped by owner: Kim's group comes after the
        // three hundred of Me, and the list goes to the row.
        let mut text = String::from("# B\n\n");
        text.push_str(LUNCH);
        text.push_str(" @kim\n");
        for at in 0..300 {
            text.push_str(&format!("- [ ] Early {at}\n"));
        }
        write_b(&directory, &text);
        let _ = app.process_core(wren_core::ops::Op::Reconcile);
        let _ = app.update(Message::Tick);
        select(&mut app, "Order lunch @kim");
        assert_eq!(app.task_list.scroll, 0.0);
        app.change_filters(|filters| {
            filters.group_by = wren_core::tasks_file::GroupBy::Owner;
        });
        let _ = app.update(Message::Tick);
        let entry = app.selected_row().expect("a row selected");
        assert_eq!(
            app.task_list.listing.record(entry).unwrap().description,
            "Order lunch @kim"
        );
        let top = app.task_list.listing.tops[entry];
        assert!(app.task_list.scroll > 0.0, "scrolled to it");
        assert!(top >= app.task_list.scroll);
    }

    /// Ring review, astra 2: an app shortcut runs at its place in the
    /// list's batch. The palette's chord then Space opens the palette and
    /// toggles nothing; its copy is spent, so it opens once.
    #[test]
    fn an_app_shortcut_runs_in_batch_order_and_stops_what_follows() {
        let (directory, mut app) = fixture();
        select(&mut app, "Order lunch");
        let palette = chord(&app, "palette.commands", Key::Character("k".into()));
        batch(&mut app, &[palette, space()]);
        assert!(app.palette.is_some(), "the palette opened, once");
        assert_eq!(on_disk(&directory, "B"), B, "Space toggled nothing");
        assert!(app.task_list.copies.is_empty());
        let _ = app.update(Message::Escape);
        let _ = app.update(Message::Tick);
        batch(&mut app, &[space()]);
        assert!(on_disk(&directory, "B").contains("[x]"));
    }

    /// Ring judge: a held key's repeats toggle nothing and open nothing;
    /// arrows still move.
    #[test]
    fn a_held_keys_repeats_toggle_and_open_nothing() {
        let (directory, mut app) = fixture();
        select(&mut app, "Order lunch");
        let held = |press: Press| Press {
            repeat: true,
            ..press
        };
        batch(&mut app, &[space(), held(space())]);
        assert!(on_disk(&directory, "B").contains("[x]"), "toggled once");
        let toggle = toggle_key(&app);
        batch(&mut app, &[held(toggle)]);
        assert!(
            on_disk(&directory, "B").contains("[x]"),
            "the chord's repeat"
        );
        assert!(app.task_list.copies.is_empty(), "its copy was spent");
        for key in ["s", "p", "d", "e"] {
            batch(&mut app, &[held(letter(key))]);
            assert!(app.task_list.menu.is_none(), "{key}");
            assert!(app.calendar.is_none() && app.task_form.is_none(), "{key}");
        }
        let enter = press(Key::Named(Named::Enter), Modifiers::empty(), None);
        batch(&mut app, &[held(enter)]);
        assert_eq!(app.surface(), super::super::board::Surface::Tasks);
        let down = press(Key::Named(Named::ArrowDown), Modifiers::empty(), None);
        let before = app.selected_row();
        batch(&mut app, &[held(down)]);
        assert_ne!(app.selected_row(), before, "an arrow's repeat moves");
    }

    /// CodeRabbit on PR #13: a held undo chord undoes one write, and a
    /// held + or - raises or lowers one level.
    #[test]
    fn a_held_undo_or_priority_key_acts_once() {
        let (directory, mut app) = fixture();
        select(&mut app, "Order lunch");
        let held = |press: Press| Press {
            repeat: true,
            ..press
        };
        batch(&mut app, &[letter("=")]);
        let raised = on_disk(&directory, "B");
        assert_ne!(raised, B);
        batch(&mut app, &[held(letter("="))]);
        assert_eq!(on_disk(&directory, "B"), raised, "+ repeats nothing");
        batch(&mut app, &[space()]);
        assert!(on_disk(&directory, "B").contains("[x]"));
        let undo = undo_key(&app);
        batch(&mut app, &[undo.clone(), held(undo.clone())]);
        assert_eq!(on_disk(&directory, "B"), raised, "one write undone");
        batch(&mut app, &[held(undo)]);
        assert_eq!(
            on_disk(&directory, "B"),
            raised,
            "a repeat alone undoes nothing"
        );
        assert!(app.task_list.copies.is_empty(), "the copies were spent");
        batch(&mut app, &[letter("-")]);
        let lowered = on_disk(&directory, "B");
        assert_ne!(lowered, raised);
        batch(&mut app, &[held(letter("-"))]);
        assert_eq!(on_disk(&directory, "B"), lowered, "- repeats nothing");
    }

    /// Ring judge: a refused write stops the rest of its batch, which was
    /// typed for the row refused, not for the row the refresh selects.
    #[test]
    fn a_refused_write_stops_the_rest_of_its_batch() {
        let (directory, mut app) = fixture();
        select(&mut app, "Order lunch");
        let theirs = B.replace("Order lunch", "Order dinner");
        write_b(&directory, &theirs);
        batch(&mut app, &[space(), space()]);
        assert_eq!(on_disk(&directory, "B"), theirs);
        assert_eq!(notice(&app).as_deref(), Some(CHANGED));
        // The next batch acts again.
        select(&mut app, "Order dinner");
        batch(&mut app, &[space()]);
        assert!(on_disk(&directory, "B").contains("- [x] Order dinner"));
    }

    /// Ring fix review, sol 6: a refused undo stops the rest of its batch,
    /// as a refused write does.
    #[test]
    fn a_refused_undo_stops_the_rest_of_its_batch() {
        let (directory, mut app) = fixture();
        select(&mut app, "Order lunch");
        batch(&mut app, &[space()]);
        assert!(on_disk(&directory, "B").contains("[x]"));
        let theirs = "# B\n\n- [ ] Order dinner\n";
        write_b(&directory, theirs);
        let undo = undo_key(&app);
        batch(&mut app, &[undo, space()]);
        assert_eq!(on_disk(&directory, "B"), theirs);
        let refused = format!("Nothing undone: {CHANGED}");
        assert_eq!(notice(&app).as_deref(), Some(refused.as_str()));
    }

    /// Ring judge, sev 4: an undo from the view says what it undid and
    /// where, even when the row it wrote is out of sight: here under a
    /// group no longer shown.
    #[test]
    fn an_undo_out_of_sight_says_what_it_undid_and_where() {
        let (directory, mut app) = fixture();
        select(&mut app, "Order lunch");
        batch(&mut app, &[space()]);
        assert!(on_disk(&directory, "B").contains("[x]"));
        // Narrow the list to open work: the done row is let go and hidden.
        app.change_filters(|filters| filters.statuses = vec![StatusType::Open]);
        let _ = app.update(Message::Tick);
        let undo = undo_key(&app);
        batch(&mut app, &[undo]);
        assert_eq!(on_disk(&directory, "B"), B);
        assert_eq!(
            notice(&app).as_deref(),
            Some("Undone: Done · wrote line 3 of Work/Tasks/B.md")
        );
        // A hide of a note, undone from its message's Undo, says so too.
        right_click(&mut app, "Order lunch");
        choose(&mut app, "Hide tasks in");
        undo_by_notice(&mut app);
        assert_eq!(
            notice(&app).as_deref(),
            Some("Undone: Tasks hidden · wrote the front matter of Work/Tasks/B.md")
        );
        assert_eq!(on_disk(&directory, "B"), B);
    }

    fn write_a(directory: &tempfile::TempDir, text: &str) {
        let path = directory.path().join("workspace/Work/Tasks/A.md");
        std::fs::write(path, text).unwrap();
    }

    /// The lines of the note `title`'s rows, in the list's order.
    fn lines_in(app: &App, title: &str) -> Vec<usize> {
        let note = note(app, title);
        let listing = &app.task_list.listing;
        (listing.rows())
            .map(|row| listing.record(row).unwrap())
            .filter(|record| record.note == note)
            .map(|record| record.line)
            .collect()
    }

    fn only_open(app: &mut App) {
        let open = super::super::task_list::CHIPS
            .iter()
            .position(|status| *status == StatusType::Open)
            .unwrap();
        click(app, Click::Control(Control::Chip(open)));
    }

    #[test]
    fn hide_from_a_row_reads_the_note_as_it_is_written() {
        // The open note, its task gone on disk before any poll saw it.
        let (directory, mut app) = fixture();
        right_click(&mut app, "Book the room");
        let theirs = "# A\n\n- [ ] Mail the deck 📅 2026-12-01\n";
        write_a(&directory, theirs);
        batch(&mut app, &[letter("h")]);
        assert_eq!(on_disk(&directory, "A"), theirs);
        assert_eq!(notice(&app).as_deref(), Some(CHANGED));
        assert!(!app.can_undo_task_write());
        // A note not open: its line changed, and two copies of it below.
        let (directory, mut app) = fixture();
        right_click(&mut app, "Order lunch");
        let theirs = "# B\n\n- [ ] Order dinner\n- [ ] Order lunch\n- [ ] Order lunch\n";
        write_b(&directory, theirs);
        refresh(&mut app);
        batch(&mut app, &[letter("h")]);
        assert_eq!(on_disk(&directory, "B"), theirs);
        assert_eq!(notice(&app).as_deref(), Some(CHANGED));
        // While it is there, it hides.
        right_click(&mut app, "Order dinner");
        batch(&mut app, &[letter("h")]);
        assert!(on_disk(&directory, "B").starts_with("---\ntasks: off\n---\n"));
    }

    #[test]
    fn a_hold_never_passes_to_another_task_of_the_same_text() {
        let b = "# B\n\n- [ ] Order lunch\n- [x] Order lunch ✅ 2026-11-19\n";
        let (directory, mut app) = fixture_with("advanced", A, b);
        only_open(&mut app);
        select(&mut app, "Order lunch");
        batch(&mut app, &[space()]);
        assert_eq!(lines_in(&app, "B"), [2]);
        // The written line is replaced: the done task below it reads as it
        // did, but was another task all along.
        let theirs = "# B\n\n- [ ] Something else\n- [x] Order lunch ✅ 2026-11-19\n";
        write_b(&directory, theirs);
        refresh(&mut app);
        assert_eq!(rows_in(&app, "B"), ["Something else"]);
        assert!(app.task_list.held.is_empty());
    }

    #[test]
    fn undo_updates_the_hold_of_the_line_it_undid() {
        let (_directory, mut app) = fixture_with("advanced", A, "# B\n\n- [ ] Same\n- [ ] Same\n");
        only_open(&mut app);
        assert_eq!(lines_in(&app, "B"), [2, 3]);
        let b = note(&app, "B");
        let listing = &app.task_list.listing;
        let rows: Vec<usize> = (listing.rows())
            .filter(|&row| listing.record(row).unwrap().note == b)
            .collect();
        let generation = app.task_list.generation;
        let (first, second) = (rows[0], rows[1]);
        click(
            &mut app,
            Click::Select {
                generation,
                entry: first,
            },
        );
        batch(&mut app, &[space()]);
        let generation = app.task_list.generation;
        click(
            &mut app,
            Click::Select {
                generation,
                entry: second,
            },
        );
        batch(&mut app, &[space()]);
        assert_eq!(lines_in(&app, "B"), [2, 3]);
        let undo = undo_key(&app);
        batch(&mut app, &[undo]);
        assert_eq!(lines_in(&app, "B"), [2, 3], "each where it stood");
        assert_eq!(app.task_list.held.len(), 2);
    }

    #[test]
    fn a_write_holds_the_rows_of_the_task_it_wrote() {
        use super::super::task_list::GroupKey;
        let (directory, mut app) = fixture_with("advanced", A, "# B\n\n- [ ] Order lunch @amy\n");
        click(&mut app, Click::Control(Control::GroupBy));
        choose(&mut app, "Owner");
        let lunch = {
            let listing = &app.task_list.listing;
            (listing.rows())
                .find(|&row| listing.record(row).unwrap().source.contains("Order lunch"))
                .unwrap()
        };
        let generation = app.task_list.generation;
        click(
            &mut app,
            Click::RowMenu {
                generation,
                entry: lunch,
            },
        );
        assert_eq!(menu_kind(&app), Some(MenuKind::Task));
        // Another task takes its line before the menu's choice.
        write_b(
            &directory,
            "# B\n\n- [ ] Call @bob\n- [ ] Order lunch @amy\n",
        );
        refresh(&mut app);
        batch(&mut app, &[letter("p")]);
        batch(&mut app, &[letter("h")]);
        assert!(on_disk(&directory, "B").contains("Order lunch @amy ⏫"));
        let listing = &app.task_list.listing;
        let groups: Vec<GroupKey> = (listing.rows())
            .filter_map(|row| {
                let record = listing.record(row).unwrap();
                let super::super::task_list::Entry::Row { group, .. } = listing.entries[row] else {
                    return None;
                };
                record
                    .source
                    .contains("Order lunch")
                    .then(|| listing.groups[group].key.clone())
            })
            .collect();
        assert_eq!(groups, [GroupKey::Owner("amy".into())]);
        let held = &app.task_list.held;
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].line, 3);
    }
}
