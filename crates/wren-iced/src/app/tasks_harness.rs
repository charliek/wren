//! The task requests of the test harness (discovery/tasks-build.md §1):
//! `tasks.get`, the caret line's task model, how the editor draws its
//! tokens and how the status bar spells the task out (`footer`, `null` off
//! a task line), the effective `tasks` setting and today; and
//! `tasks.set_today`, which pins the clock. With tasks off every request
//! but `tasks.get` is refused, and `tasks.get` says only that they are off,
//! so a lane with the setting off can assert the gate.
//!
//! The calendar (item 4.1): `tasks.calendar`, what it shows and where;
//! `tasks.calendar_type`, the field's text set as a paste or an input
//! method's commit sets it; and `tasks.calendar_click`, a click on a day,
//! a quick pick, a month arrow, Clear, inside the card off its controls,
//! or outside it, or `{"target": "enter"}`, Enter in its field (over a task
//! view's row, where `editor.key` is refused). While it is open over the
//! note `editor.key` presses a key in its field ([`App::calendar_key`]).
//!
//! Suggestions (item 5.1): `tasks.owners`, the owners they offer after an
//! `@`, best first, and whether those have been read from the index as it
//! is now; the suggestions themselves are `editor.get`'s `popover`.
//!
//! The task form (item 6.1): `tasks.form`, what it shows; `tasks.form_type`,
//! a field's text set as typing or a paste sets it; and `tasks.form_click`,
//! a click on a status, a priority, an owner's suggestion or remove button,
//! the calendar button, Save, Cancel or outside, or on the calendar over
//! the form. While it is open `editor.key` presses a key in it
//! ([`App::form_key`]).
//!
//! The task view (item 10.1): `tasks.view`. With no parameters it says what
//! the pane shows: `{"tasks": true, "open", "scope", "path", "label",
//! "keys"}`, the scope's kind and path `null` with no view open and `keys`
//! whether the view has the keyboard; with tasks off, `{"tasks": false}`.
//! With `{"open": {"scope": "workspace" | "section" | "group" | "note",
//! "path": …}}` it opens the view of that scope, as any entry point does
//! (through `dispatch`), and answers that with the action's `disposition`
//! and `warning` beside it. With `{"key": {"key": …, "mods": […]}}` it
//! presses a key while the view has the keyboard, which no widget takes
//! and the app's key handling reads. With tasks off both are refused.
//!
//! Writes from the view (item 9.1), each through the function the view's
//! keys and menus call (`task_target.rs`); with tasks off each answers
//! `{"tasks": false}` and does nothing:
//! `{"write": {"path", "line", "expect"?, "twinned"?, "change"}}` changes
//! the task on that line of the note (`expect` is the line a row holds, for
//! a row out of date, and `twinned` whether it was listed beside a twin,
//! with the print of the note's tasks as the index lists them when the
//! request runs, not as they were when a row listed them: a replay after
//! the index changed is not a stale twinned target; without `expect`, the
//! task the index has there, twinned as the index lists it), where
//! `change` is
//! `"toggle"`, `"cycle"`, `"raise"`, `"lower"`, or an object with one of
//! `status`, `due`, `priority`, `add_owner`, `remove_owner`,
//! `description`, or `line` (the whole line); `{"hide": {"path",
//! "hidden"}}` writes or removes the note's `tasks: off`; and `{"undo":
//! true}` undoes the last write. The answer is the view's, with `write`
//! (`path`, `line`, `before`, `after`, `changed`, `open`, `warning`) or
//! `switch` (the front matter `before` and `after`), `refused`
//! (`message`, `refresh`) when nothing was written, `note` (what the task
//! index holds now of the note the request was for, written or not:
//! `hidden`, and each task's `line` and `source`), `can_undo`, and the
//! action's `disposition` and `warning`.
//!
//! The view's own writes (item 10.4) are its keys (`{"key": …}`) and its
//! clicks: `{"click": {"cell": {"row": n, "cell": "box" | "priority" |
//! "due"}}}` clicks a cell of the nth row and `{"click": {"right": n}}`
//! right-clicks it; `{"click": {"menu": label}}` presses a row of the menu
//! over the view and releases it, as a pointer does. With `{"list": true}` each row says whether it is
//! `held` where a write left it, and where it and its cells were drawn
//! (`bounds`, `cells`).
//!
//! The layout (item 12.1): the list's `layout` is `"list"` or `"board"`,
//! and `board` the board (`null` on the list). `{"click":
//! {"layout": "list" | "board"}}` clicks that segment of the List | Board
//! switch, and `{"click": {"control": "layout"}}` presses the switch as
//! Enter on it does, flipping it.
//!
//! The board (item 12.2): `board` holds its `columns`, each with its
//! `status`, `label`, `note` (what its head says after its name: `"14
//! days"` while Hide done hides its older work), `count`, `scroll` and
//! `cards`, each card with its `row` (its place among `rows`, which are
//! the cards column by column, so a row's requests reach a card), `path`,
//! `line`, `description`, `selected`, `held`, `built` (whether it is one
//! of the cards drawn) and `bounds`; and the board's `x` (how far it is
//! scrolled sideways), `room` (the pane's width), `width` (all four
//! columns), `column` (one column's width) and `min_column`.
//! `{"scroll": {"x": f}}` scrolls the board sideways and `{"scroll":
//! {"column": n, "y": f}}` the nth column, as far as each goes.
//!
//! A card dragged (item 12.4): `{"drag": …}` sends what the board's
//! pointer wrapper reports, each in a batch of its own. `{"press": {"row":
//! n}}` presses the nth card in the middle of its description, or at `x`
//! and `y`: the card's
//! click, then the wrapper's press, which holds the card only when that
//! place is on it. `{"press": {"x", "y"}}`, with no row, is the wrapper's
//! press alone. `{"move": {"x", "y"}}` moves the
//! pointer there, and `{"move": {"column": n}}` to the middle of the part
//! of the nth column in the pane (`y` may place it). `{"release": true}`
//! lets go where the pointer is, and `{"release": {…}}` at a place named
//! as a move's; any other value is refused, nothing let go. `{"leave":
//! true}` takes the pointer out of the window, `{"blur": true}` the
//! keyboard from the window, `{"interrupt": true}` presses another button
//! with the first still down, and `{"tick": ms}` scrolls the board as that
//! long near a side of the pane does. `{"from": row, "to": column,
//! "steps": n}` is a whole drag: a press, `n` moves (1 to 64, four when
//! not given) and the release. The board then reports `drag`, the card
//! held (`null` with none: its `row`, `dragging`, `from`,
//! `target`, `at` and `ghost`), `ended`, how the last one was let go, and
//! each column's `bounds`.
//!
//! A description edited in place (item 10.5): `{"key": {"key": "f2"}}` on
//! the selected row, or `{"click": {"describe": n}}`, a double-click on the
//! nth row's description, opens its field. While it is open `{"key": …}`
//! presses a key in the field, as iced's text input takes it at the end of
//! its text, and `{"type": text}` sets the field's text as a paste or an
//! input method's commit does. The list's `describe` is the field's `row`,
//! `text` and where it was drawn (`bounds`), or `null`.

use std::sync::Arc;

use iced::{Color, Task};
use serde_json::{json, Value};
use wren_markdown::date::Date;
use wren_markdown::span::SpanKind;
use wren_markdown::task::DateField;

use super::calendar::Event as CalendarEvent;
use super::task_form::{Event as FormEvent, Slot, PRIORITIES};
use super::test_requests::string;
use super::{App, Message};
use crate::test_ipc::Request;

impl App {
    pub(super) fn tasks_request(
        &mut self,
        request: &Arc<Request>,
    ) -> Result<Task<Message>, String> {
        match request.op.as_str() {
            "tasks.get" => request.respond(Ok(self.tasks_snapshot())),
            "tasks.set_today" => {
                if !self.preferences.tasks {
                    return Err("Tasks are off".into());
                }
                let text = string(&request.params, "date")?;
                let date = Date::parse_iso(text)
                    .ok_or_else(|| format!("date must be YYYY-MM-DD, not {text:?}"))?;
                self.pin_today(date);
                request.respond(Ok(self.tasks_snapshot()));
            }
            "tasks.view" => {
                if let Some(written) = self.task_write_request(request)? {
                    return Ok(written);
                }
                let press = request.params.get("key");
                let open = request.params.get("open");
                let click = request.params.get("click");
                let typed = request.params.get("type");
                let scroll = request.params.get("scroll");
                let drag = request.params.get("drag");
                let list = request.params.get("list").and_then(Value::as_bool) == Some(true);
                if (press.is_some()
                    || open.is_some()
                    || click.is_some()
                    || typed.is_some()
                    || scroll.is_some()
                    || drag.is_some())
                    && !self.preferences.tasks
                {
                    return Err("Tasks are off".into());
                }
                // What the list shows follows every message (`App::update`);
                // the answer is read before this one's turn ends.
                let synced = |app: &mut Self, task: Task<Message>| {
                    let list = if app.preferences.tasks {
                        app.sync_task_list()
                    } else {
                        Task::none()
                    };
                    Task::batch([task, list])
                };
                let answer = |app: &Self| {
                    let mut answer = app.task_view_snapshot();
                    if list && app.preferences.tasks {
                        answer["list"] = app.task_list_snapshot();
                    }
                    answer
                };
                if let Some(press) = press {
                    if !self.task_view_has_keys() {
                        return Err("The task view does not have the keyboard".into());
                    }
                    let scheme = self.preferences.keymap.scheme();
                    let (key, modifiers) = super::test_requests::key_press(press, scheme)?;
                    let task = self.task_view_press(key, modifiers);
                    let task = synced(self, task);
                    request.respond(Ok(answer(self)));
                    return Ok(task);
                }
                if let Some(typed) = typed {
                    let text = typed.as_str().ok_or("type must be a string")?.to_owned();
                    let task = self.describe_typed(text)?;
                    let task = synced(self, task);
                    request.respond(Ok(answer(self)));
                    return Ok(task);
                }
                if let Some(click) = click {
                    let task = self.task_view_click(click)?;
                    let task = synced(self, task);
                    request.respond(Ok(answer(self)));
                    return Ok(task);
                }
                if let Some(drag) = drag {
                    let task = self.task_view_drag(drag)?;
                    let task = synced(self, task);
                    request.respond(Ok(answer(self)));
                    return Ok(task);
                }
                if let Some(scroll) = scroll {
                    if self.task_view().is_none()
                        || self.task_list.layout() != wren_core::tasks_file::Layout::Board
                    {
                        return Err("The board is not showing".into());
                    }
                    // A field present is a number, whichever form it is
                    // then read as.
                    let number = |name: &str| match scroll.get(name) {
                        None => Ok(None),
                        Some(value) => (value.as_f64().map(Some))
                            .ok_or_else(|| format!("scroll's {name} must be a number")),
                    };
                    let (x, y) = (number("x")?, number("y")?);
                    let column = match scroll.get("column") {
                        None => None,
                        Some(column) => Some(
                            (column.as_u64())
                                .and_then(|column| usize::try_from(column).ok())
                                .filter(|column| *column < 4)
                                .ok_or("scroll's column must be 0, 1, 2 or 3")?,
                        ),
                    };
                    let task = match (x, column, y) {
                        (Some(x), None, None) => self.scroll_board(None, x as f32),
                        (None, Some(column), Some(y)) => self.scroll_board(Some(column), y as f32),
                        _ => return Err("scroll needs x, or column (0 to 3) and y".into()),
                    };
                    let task = synced(self, task);
                    request.respond(Ok(answer(self)));
                    return Ok(task);
                }
                let Some(open) = open else {
                    let task = synced(self, Task::none());
                    request.respond(Ok(answer(self)));
                    return Ok(task);
                };
                let scope = super::tasks_view::Scope::parse(
                    string(open, "scope")?,
                    open.get("path").and_then(Value::as_str),
                )?;
                let outcome = self.dispatch(super::commands::Command::ShowTasks(scope));
                let task = synced(self, outcome.task);
                let mut reply = answer(self);
                reply["disposition"] = json!(outcome.processed.disposition.key());
                reply["warning"] = json!(outcome.processed.warning);
                request.respond(Ok(reply));
                return Ok(task);
            }
            "tasks.calendar"
            | "tasks.calendar_type"
            | "tasks.calendar_click"
            | "tasks.owners"
            | "tasks.form"
            | "tasks.form_type"
            | "tasks.form_click"
                if !self.preferences.tasks =>
            {
                return Err("Tasks are off".into());
            }
            "tasks.form" => request.respond(Ok(self.form_snapshot())),
            "tasks.form_type" | "tasks.form_click" => {
                if self.task_form.is_none() {
                    return Err("The task form is not open".into());
                }
                let event = if request.op == "tasks.form_type" {
                    let text = string(&request.params, "text")?.to_owned();
                    match string(&request.params, "field")? {
                        "description" => FormEvent::Description(text),
                        "due" => FormEvent::Due(text),
                        "owners" => FormEvent::Owner(text),
                        other => return Err(format!("unknown form field {other:?}")),
                    }
                } else {
                    self.form_click(&request.params)?
                };
                let task = self.update(Message::TaskForm(event));
                request.respond(Ok(self.form_snapshot()));
                return Ok(task);
            }
            "tasks.calendar" => request.respond(Ok(self.calendar_snapshot())),
            "tasks.owners" => request.respond(Ok(self.owners_snapshot())),
            "tasks.calendar_type" | "tasks.calendar_click" => {
                if self.calendar.is_none() {
                    return Err("The calendar is not open".into());
                }
                let event = if request.op == "tasks.calendar_type" {
                    CalendarEvent::Field(crate::date_field::FieldEvent::Typed(
                        string(&request.params, "text")?.to_owned(),
                    ))
                } else {
                    self.calendar_click(&request.params)?
                };
                let task = self.update(Message::Calendar(event));
                request.respond(Ok(self.calendar_snapshot()));
                return Ok(task);
            }
            _ => return Err(format!("unknown test operation: {}", request.op)),
        }
        Ok(Task::none())
    }

    /// What `tasks.calendar_click` names: `{"day": "YYYY-MM-DD"}`, a day
    /// the grid shows; `{"chip": label}`; or `{"target": "previous" |
    /// "next" | "clear" | "inside" | "outside"}`.
    fn calendar_click(&self, params: &Value) -> Result<CalendarEvent, String> {
        let open = self.calendar.as_ref().ok_or("The calendar is not open")?;
        if let Some(day) = params.get("day").and_then(Value::as_str) {
            let date = Date::parse_iso(day).ok_or_else(|| format!("{day:?} is no date"))?;
            let shown = open
                .model
                .grid()
                .iter()
                .flatten()
                .flatten()
                .any(|cell| cell.date == date);
            return if shown {
                Ok(CalendarEvent::Pick(date))
            } else {
                Err(format!("{day} is not in the grid"))
            };
        }
        if let Some(label) = params.get("chip").and_then(Value::as_str) {
            return super::calendar::chip_date(label, open.model.today())
                .map(CalendarEvent::Pick)
                .ok_or_else(|| format!("no quick pick {label:?}"));
        }
        Ok(match string(params, "target")? {
            "previous" => CalendarEvent::Show(-1),
            "next" => CalendarEvent::Show(1),
            "clear" if open.has_due() => CalendarEvent::Clear,
            "clear" => return Err("Clear is not shown for a task with no due date".into()),
            "inside" => CalendarEvent::Refocus,
            "outside" => CalendarEvent::Outside,
            // Enter in its field, as the field reports it.
            "enter" => CalendarEvent::Field(crate::date_field::FieldEvent::Enter),
            other => return Err(format!("unknown calendar target {other:?}")),
        })
    }

    /// A key pressed in the calendar's field, as the field and then the
    /// app's own key handling take it: the calendar's keys, a character
    /// typed (with no Ctrl, Alt or logo key) or Backspace, as iced's text
    /// input takes them at the end of the text, and Escape and shortcuts
    /// heard by the app as a real press is.
    pub(super) fn calendar_key(
        &mut self,
        key: iced::keyboard::Key,
        modifiers: iced::keyboard::Modifiers,
    ) -> Task<Message> {
        let Some(open) = &self.calendar else {
            return Task::none();
        };
        let typed = open.model.typed().to_owned();
        self.calendar_field_key(&typed, key, modifiers, Message::Calendar)
    }

    /// [`App::calendar_key`] for a calendar whose field holds `typed`, its
    /// input sent as `send` makes it a message.
    fn calendar_field_key(
        &mut self,
        typed: &str,
        key: iced::keyboard::Key,
        modifiers: iced::keyboard::Modifiers,
        send: fn(CalendarEvent) -> Message,
    ) -> Task<Message> {
        use iced::keyboard::key::Named;
        use iced::keyboard::Key;
        let typed = typed.to_owned();
        let mut tasks = Vec::new();
        let plain = !(modifiers.control() || modifiers.alt() || modifiers.logo());
        let captured = match crate::date_field::route(&key, modifiers, false, typed.is_empty()) {
            Some(taken) => {
                if let Some(event) = taken {
                    tasks.push(self.update(send(CalendarEvent::Field(event))));
                }
                true
            }
            None => {
                let text = match key.as_ref() {
                    Key::Character(character) if plain => Some(format!("{typed}{character}")),
                    Key::Named(Named::Space) if plain => Some(format!("{typed} ")),
                    Key::Named(Named::Backspace) => {
                        let mut text = typed.clone();
                        text.pop();
                        Some(text)
                    }
                    _ => None,
                };
                match text {
                    Some(text) => {
                        if text != typed {
                            tasks.push(self.update(send(CalendarEvent::Field(
                                crate::date_field::FieldEvent::Typed(text),
                            ))));
                        }
                        true
                    }
                    None => false,
                }
            }
        };
        let status = if captured {
            iced::event::Status::Captured
        } else {
            iced::event::Status::Ignored
        };
        let event = iced::keyboard::Event::KeyPressed {
            modified_key: key.clone(),
            key,
            physical_key: iced::keyboard::key::Physical::Unidentified(
                iced::keyboard::key::NativeCode::Unidentified,
            ),
            location: iced::keyboard::Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        };
        if let Some(input) =
            crate::keys::input(&event).filter(|input| crate::keys::reaches_app(input, status))
        {
            tasks.push(self.update(Message::Key(crate::keys::with_status(input, status))));
        }
        Task::batch(tasks)
    }

    /// What `tasks.form_click` names: `{"target": "save" | "cancel" |
    /// "outside" | "calendar"}`, `{"status": name}`, `{"priority": name}`
    /// (`"None"` for none), `{"suggestion": name}`, `{"remove": name}`, an
    /// owner's remove button; and on the calendar over the form, `{"day":
    /// "YYYY-MM-DD"}`, `{"chip": label}` or `{"calendar": "previous" |
    /// "next" | "clear" | "inside" | "outside"}`.
    fn form_click(&self, params: &Value) -> Result<FormEvent, String> {
        let open = self.task_form.as_ref().ok_or("The task form is not open")?;
        let text = |key: &str| params.get(key).and_then(Value::as_str);
        if let Some(model) = &open.calendar {
            let calendar = if let Some(day) = text("day") {
                let date = Date::parse_iso(day).ok_or_else(|| format!("{day:?} is no date"))?;
                let shown = model
                    .grid()
                    .iter()
                    .flatten()
                    .flatten()
                    .any(|cell| cell.date == date);
                if !shown {
                    return Err(format!("{day} is not in the grid"));
                }
                CalendarEvent::Pick(date)
            } else if let Some(label) = text("chip") {
                super::calendar::chip_date(label, model.today())
                    .map(CalendarEvent::Pick)
                    .ok_or_else(|| format!("no quick pick {label:?}"))?
            } else {
                match text("calendar").ok_or("the calendar over the form takes the clicks")? {
                    "previous" => CalendarEvent::Show(-1),
                    "next" => CalendarEvent::Show(1),
                    "clear" if !open.form.due().trim().is_empty() => CalendarEvent::Clear,
                    "clear" => return Err("Clear is not shown with no due date".into()),
                    "inside" => CalendarEvent::Refocus,
                    "outside" => CalendarEvent::Outside,
                    other => return Err(format!("unknown calendar target {other:?}")),
                }
            };
            return Ok(FormEvent::Calendar(calendar));
        }
        if let Some(name) = text("status") {
            return wren_markdown::status::STATUSES
                .iter()
                .find(|row| row.name == name)
                .map(|row| FormEvent::Status(row.kind))
                .ok_or_else(|| format!("no status {name:?}"));
        }
        if let Some(name) = text("priority") {
            return PRIORITIES
                .iter()
                .find(|level| level.map_or("None", |level| level.name()) == name)
                .map(|level| FormEvent::Priority(*level))
                .ok_or_else(|| format!("no priority {name:?}"));
        }
        if let Some(name) = text("suggestion") {
            return if self.owner_suggestions().iter().any(|each| each == name) {
                Ok(FormEvent::AddOwner(name.to_owned()))
            } else {
                Err(format!("@{name} is not suggested"))
            };
        }
        if let Some(name) = text("remove") {
            return if open.form.owners().iter().any(|each| each == name) {
                Ok(FormEvent::RemoveOwner(name.to_owned()))
            } else {
                Err(format!("@{name} is no owner of the task"))
            };
        }
        Ok(match string(params, "target")? {
            "save" => FormEvent::Save,
            "cancel" | "outside" => FormEvent::Cancel,
            "calendar" => FormEvent::OpenCalendar,
            other => return Err(format!("unknown form target {other:?}")),
        })
    }

    /// A key pressed in the task form, as its keys and then the app's own
    /// key handling take it: the form's keys ([`crate::form_keys::route`]),
    /// a character typed (with no Ctrl, Alt or logo key) or Backspace, at
    /// the end of the focused field's text, and Escape and shortcuts heard
    /// by the app as a real press is. With the calendar open over the form,
    /// its field takes the key.
    pub(super) fn form_key(
        &mut self,
        key: iced::keyboard::Key,
        modifiers: iced::keyboard::Modifiers,
    ) -> Task<Message> {
        use crate::form_keys::{next_slot, route, FormKey, Routed};
        use iced::keyboard::key::Named;
        use iced::keyboard::Key;
        let Some(open) = &self.task_form else {
            return Task::none();
        };
        if let Some(model) = &open.calendar {
            let typed = model.typed().to_owned();
            return self.calendar_field_key(&typed, key, modifiers, |event| {
                Message::TaskForm(FormEvent::Calendar(event))
            });
        }
        let focus = open.focus;
        let typed = !open.form.pending_owner().trim().is_empty()
            || (focus == Slot::Owners && open.suggestion.is_some());
        let text = match focus {
            Slot::Description => Some(open.form.description().to_owned()),
            Slot::Due => Some(open.form.due().to_owned()),
            Slot::Owners => Some(open.form.pending_owner().to_owned()),
            _ => None,
        };
        let plain = !(modifiers.control() || modifiers.alt() || modifiers.logo());
        let mut tasks = Vec::new();
        let mut send = |app: &mut Self, event| tasks.push(app.update(Message::TaskForm(event)));
        // The form's save keys, as its keys read the keymap.
        let save = crate::keys::shortcut(
            &key,
            iced::keyboard::key::Physical::Unidentified(
                iced::keyboard::key::NativeCode::Unidentified,
            ),
            modifiers,
        )
        .and_then(|accel| {
            self.preferences
                .keymap
                .action(&accel)
                .and_then(super::commands::CommandId::parse)
        })
        .is_some_and(|id| {
            matches!(
                id,
                super::commands::CommandId::TaskEdit | super::commands::CommandId::ToggleTask
            )
        });
        let captured = match route(focus.kind(), &key, modifiers, false, typed, save) {
            Routed::Drop => true,
            Routed::Tab(back) => {
                if focus == Slot::Owners && typed {
                    send(self, FormEvent::Key(FormKey::Complete));
                }
                let next = next_slot(focus.index(), Slot::ALL.len(), back);
                send(self, FormEvent::Key(FormKey::Focus(next)));
                tasks.push(Slot::ALL[next].focus());
                true
            }
            Routed::Key(form_key) => {
                let form_key = match form_key {
                    FormKey::Press(_) => FormKey::Press(focus.index()),
                    other => other,
                };
                send(self, FormEvent::Key(form_key));
                true
            }
            Routed::Pass => {
                let changed = text.and_then(|text| match key.as_ref() {
                    Key::Character(character) if plain => Some(format!("{text}{character}")),
                    Key::Named(Named::Space) if plain => Some(format!("{text} ")),
                    Key::Named(Named::Backspace) => {
                        let mut text = text;
                        text.pop();
                        Some(text)
                    }
                    _ => None,
                });
                match changed {
                    Some(changed) => {
                        let event = match focus {
                            Slot::Description => FormEvent::Description(changed),
                            Slot::Due => FormEvent::Due(changed),
                            _ => FormEvent::Owner(changed),
                        };
                        send(self, event);
                        true
                    }
                    None => false,
                }
            }
        };
        let status = if captured {
            iced::event::Status::Captured
        } else {
            iced::event::Status::Ignored
        };
        let event = iced::keyboard::Event::KeyPressed {
            modified_key: key.clone(),
            key,
            physical_key: iced::keyboard::key::Physical::Unidentified(
                iced::keyboard::key::NativeCode::Unidentified,
            ),
            location: iced::keyboard::Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        };
        if let Some(input) =
            crate::keys::input(&event).filter(|input| crate::keys::reaches_app(input, status))
        {
            tasks.push(self.update(Message::Key(crate::keys::with_status(input, status))));
        }
        Task::batch(tasks)
    }

    /// The task form as it is drawn: `{"open": false}` while it is closed.
    fn form_snapshot(&self) -> Value {
        let Some(open) = &self.task_form else {
            return json!({"open": false});
        };
        let form = &open.form;
        let (caption, invalid) = super::task_form::due_caption(form);
        let rectangle = |bounds: iced::Rectangle| json!({"x": bounds.x, "y": bounds.y, "width": bounds.width, "height": bounds.height});
        json!({
            "open": true,
            "kind": match form.kind() {
                wren_markdown::task::FormKind::Edit => "edit",
                wren_markdown::task::FormKind::New => "new",
                wren_markdown::task::FormKind::Make => "make",
            },
            "title": open.title(),
            "line": form.line(),
            "focus": open.focus.name(),
            "description": form.description(),
            "status": super::task_form::status_name(form.status()),
            "due": form.due(),
            "due_value": super::task_form::due_value_name(form),
            "due_caption": caption,
            "due_invalid": invalid,
            "priority": form.priority().map(|level| level.name()),
            "owners": form.owners(),
            "owner_text": open.form.pending_owner(),
            "suggestions": self.owner_suggestions(),
            "suggestion": super::task_form::chosen_at(open, &self.owner_suggestions()),
            "writes": form.preview(),
            "error": open.error,
            "calendar": open.calendar.as_ref().map(|model| json!({
                "typed": model.typed(),
                "selected": model.selected().to_string(),
                "month": model.month().to_string(),
                "caption": model.caption().to_string(),
                "bounds": self.task_form_calendar_bounds().map(rectangle),
            })),
            "due_bounds": self.task_form_due_bounds().map(rectangle),
        })
    }

    /// The calendar as it is drawn: `{"open": false}` while it is closed.
    fn calendar_snapshot(&self) -> Value {
        let Some(open) = &self.calendar else {
            return json!({"open": false});
        };
        let model = &open.model;
        let caption = model.caption();
        let (anchor_line, anchor) = match open.anchor() {
            wren_editor::Anchor::Range { line, range } => {
                (Some(*line), Some([range.start, range.end]))
            }
            wren_editor::Anchor::Caret => (None, None),
        };
        let card = self.calendar_bounds();
        json!({
            "open": true,
            "line": open.line(),
            "typed": model.typed(),
            "selected": model.selected().to_string(),
            "today": model.today().to_string(),
            "current": model.current().map(|date| date.to_string()),
            "month": model.month().to_string(),
            "caption": caption.to_string(),
            "invalid": caption.is_invalid(),
            "clear": open.has_due(),
            "anchor": {"line": anchor_line, "range": anchor},
            "bounds": card.map(|card| json!({
                "x": card.x, "y": card.y, "width": card.width, "height": card.height,
            })),
        })
    }

    /// A key pressed while the task view has the keyboard, as one batch of
    /// its own: the view's key wrapper reports it first, and the app's key
    /// handling then reads its copy, if the wrapper let it through.
    fn task_view_press(
        &mut self,
        key: iced::keyboard::Key,
        modifiers: iced::keyboard::Modifiers,
    ) -> Task<Message> {
        if self.task_list.describe.is_some() {
            return self.describe_press(key, modifiers);
        }
        let text = match &key {
            iced::keyboard::Key::Character(c) => Some(c.to_string()),
            iced::keyboard::Key::Named(iced::keyboard::key::Named::Space) => Some(" ".into()),
            _ => None,
        };
        let physical = iced::keyboard::key::Physical::Unidentified(
            iced::keyboard::key::NativeCode::Unidentified,
        );
        let press = crate::list_keys::Press {
            key: key.clone(),
            physical,
            modifiers,
            text: text.filter(|_| !(modifiers.control() || modifiers.alt() || modifiers.logo())),
            repeat: false,
        };
        let passes = press.is_shortcut() || press.is_plain_escape();
        let listed = self.update(Message::TaskView(super::tasks_view::Event::Key(
            crate::list_keys::ListKey {
                press,
                serial: self.task_list.next_serial(),
                after_press: false,
            },
        )));
        if !passes {
            return listed;
        }
        let event = iced::keyboard::Event::KeyPressed {
            modified_key: key.clone(),
            key,
            physical_key: physical,
            location: iced::keyboard::Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        };
        let status = iced::event::Status::Ignored;
        let copy = match crate::keys::input(&event)
            .filter(|input| crate::keys::reaches_app(input, status))
        {
            Some(input) => self.update(Message::Key(crate::keys::with_status(input, status))),
            None => Task::none(),
        };
        Task::batch([listed, copy])
    }

    /// A key pressed in the field of a description edited in place, as one
    /// batch of its own: the field reports it (a shortcut, Enter, Escape)
    /// or the text input types it at the end of its text, and the app's
    /// key handling then reads its copy, as a real press is.
    fn describe_press(
        &mut self,
        key: iced::keyboard::Key,
        modifiers: iced::keyboard::Modifiers,
    ) -> Task<Message> {
        use iced::keyboard::key::Named;
        use iced::keyboard::Key;
        let Some(describe) = &self.task_list.describe else {
            return Task::none();
        };
        let (instance, typed, composing) =
            (describe.instance, describe.text.clone(), describe.composing);
        let serial = self.task_list.next_serial();
        let send = |app: &mut Self, event| {
            app.update(Message::TaskView(super::tasks_view::Event::Field {
                serial,
                instance,
                event,
            }))
        };
        let physical = iced::keyboard::key::Physical::Unidentified(
            iced::keyboard::key::NativeCode::Unidentified,
        );
        let mut tasks = Vec::new();
        let plain = !(modifiers.control() || modifiers.alt() || modifiers.logo());
        let taken = crate::line_field::route(&key, modifiers, composing);
        if let Some(accel) = crate::keys::shortcut(&key, physical, modifiers) {
            tasks.push(send(
                self,
                crate::line_field::LineEvent::Shortcut {
                    accel,
                    held: taken.is_some(),
                },
            ));
        }
        let captured = match taken {
            Some(taken) => {
                if let Some(event) = taken {
                    tasks.push(send(self, event));
                }
                true
            }
            None => {
                let text = match key.as_ref() {
                    Key::Character(character) if plain => Some(format!("{typed}{character}")),
                    Key::Named(Named::Space) if plain => Some(format!("{typed} ")),
                    Key::Named(Named::Backspace) => {
                        let mut text = typed.clone();
                        text.pop();
                        Some(text)
                    }
                    _ => None,
                };
                match text {
                    Some(text) => {
                        if text != typed {
                            tasks.push(send(self, crate::line_field::LineEvent::Typed(text)));
                        }
                        true
                    }
                    None => false,
                }
            }
        };
        let status = if captured {
            iced::event::Status::Captured
        } else {
            iced::event::Status::Ignored
        };
        let event = iced::keyboard::Event::KeyPressed {
            modified_key: key.clone(),
            key,
            physical_key: physical,
            location: iced::keyboard::Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        };
        if let Some(input) =
            crate::keys::input(&event).filter(|input| crate::keys::reaches_app(input, status))
        {
            tasks.push(self.update(Message::Key(crate::keys::with_status(input, status))));
        }
        Task::batch(tasks)
    }

    /// The field of a description edited in place now holds `text`, as a
    /// paste or an input method's commit leaves it.
    fn describe_typed(&mut self, text: String) -> Result<Task<Message>, String> {
        let instance = (self.task_list.describe.as_ref())
            .ok_or("No description is being edited")?
            .instance;
        let serial = self.task_list.next_serial();
        Ok(
            self.update(Message::TaskView(super::tasks_view::Event::Field {
                serial,
                instance,
                event: crate::line_field::LineEvent::Typed(text),
            })),
        )
    }

    /// A click in the task view: on a control (`{"control": name}`), on a
    /// row (`{"row": n}`, the nth row in the list's order) or its source
    /// (`{"source": n}`), on a row of the menu over the view
    /// (`{"menu": label}`), or outside that menu (`{"outside": true}`).
    fn task_view_click(&mut self, click: &Value) -> Result<Task<Message>, String> {
        use super::task_list_view::{Click, Control};
        use super::tasks_view::Event;
        if self.task_view().is_none() {
            return Err("No task view is open".into());
        }
        let row = |name: &str| -> Result<Option<usize>, String> {
            click
                .get(name)
                .map(|row| {
                    let row = row
                        .as_u64()
                        .ok_or_else(|| format!("{name} must be a number"))?;
                    self.task_list
                        .listing
                        .rows()
                        .nth(row as usize)
                        .ok_or_else(|| format!("the list has no row {row}"))
                })
                .transpose()
        };
        let event = if let Some(name) = click.get("control").and_then(Value::as_str) {
            let controls = [
                Control::Scope,
                Control::Layout,
                Control::Chip(0),
                Control::Chip(1),
                Control::Chip(2),
                Control::Chip(3),
                Control::ShowAll,
                Control::Owner,
                Control::GroupBy,
                Control::Due,
                Control::Priority,
                Control::HideOld,
            ];
            let control = controls
                .into_iter()
                .find(|control| control.name() == name)
                .ok_or_else(|| format!("no control {name:?}"))?;
            Click::Control(control)
        } else if let Some(layout) = click.get("layout") {
            Click::Layout(match layout.as_str() {
                Some("list") => wren_core::tasks_file::Layout::List,
                Some("board") => wren_core::tasks_file::Layout::Board,
                other => return Err(format!("no layout {other:?}: list or board")),
            })
        } else if let Some(entry) = row("row")? {
            // The harness's click is of no frame: it selects a card out
            // of sight, or one not yet drawn, as it always did.
            self.task_list.board.unseen_click = true;
            Click::Select {
                generation: self.task_list.generation,
                entry,
            }
        } else if let Some(entry) = row("source")? {
            Click::Open {
                generation: self.task_list.generation,
                entry,
            }
        } else if let Some(entry) = row("describe")? {
            // The second press of a double-click: its row selected, then
            // the edit, in one batch.
            let generation = self.task_list.generation;
            let serial = self.task_list.next_serial();
            self.task_list.board.unseen_click = true;
            let select = self.update(Message::TaskView(Event::Click {
                serial,
                click: Click::Select { generation, entry },
            }));
            self.task_list.board.unseen_click = true;
            let describe = self.update(Message::TaskView(Event::Click {
                serial,
                click: Click::Describe { generation, entry },
            }));
            self.task_list.board.unseen_click = false;
            return Ok(Task::batch([select, describe]));
        } else if let Some(entry) = row("right")? {
            self.task_list.board.unseen_click = true;
            Click::RowMenu {
                generation: self.task_list.generation,
                entry,
            }
        } else if let Some(cell) = click.get("cell") {
            use super::task_list_view::Cell;
            let entry = cell
                .get("row")
                .and_then(Value::as_u64)
                .ok_or("cell needs a row number")?;
            let entry = (self.task_list.listing.rows().nth(entry as usize))
                .ok_or_else(|| format!("the list has no row {entry}"))?;
            let cell = match cell.get("cell").and_then(Value::as_str) {
                Some("box") => Cell::Box,
                Some("priority") => Cell::Priority,
                Some("due") => Cell::Due,
                Some("description") => Cell::Description,
                other => {
                    return Err(format!(
                        "no cell {other:?}: box, priority, due or description"
                    ))
                }
            };
            self.task_list.board.unseen_click = true;
            Click::Cell {
                generation: self.task_list.generation,
                entry,
                cell,
            }
        } else if let Some(label) = click.get("menu").and_then(Value::as_str) {
            let menu = self.task_list.menu.as_ref().ok_or("No menu is open")?;
            let found = menu
                .rows()
                .iter()
                .find(|row| row.label == label || row.label.starts_with(&format!("{label} (")))
                .ok_or_else(|| format!("the menu has no row {label:?}"))?;
            Click::Menu(super::host_menu::Event::Choose {
                instance: click
                    .get("instance")
                    .and_then(Value::as_u64)
                    .unwrap_or(menu.instance()),
                row: found.id,
            })
        } else if click.get("outside").and_then(Value::as_bool) == Some(true) {
            let menu = self.task_list.menu.as_ref().ok_or("No menu is open")?;
            Click::Menu(super::host_menu::Event::Outside {
                instance: menu.instance(),
            })
        } else {
            return Err(
                "click needs control, layout, row, source, describe, right, cell, menu or outside"
                    .into(),
            );
        };
        let serial = self.task_list.next_serial();
        // A row of the menu is chosen as a pointer chooses it: a press on
        // it, then its release.
        let pressed = match &event {
            Click::Menu(super::host_menu::Event::Choose { instance, row }) => {
                let menu = self.task_list.menu.as_ref().ok_or("No menu is open")?;
                let at = (menu.row_bounds(*row, self.viewport))
                    .ok_or("the row is not drawn")?
                    .center();
                self.update(Message::TaskView(Event::Click {
                    serial,
                    click: Click::Menu(super::host_menu::Event::Pressed {
                        instance: *instance,
                        at,
                        primary: true,
                    }),
                }))
            }
            _ => Task::none(),
        };
        let clicked = self.update(Message::TaskView(Event::Click {
            serial,
            click: event,
        }));
        self.task_list.board.unseen_click = false;
        Ok(Task::batch([pressed, clicked]))
    }

    /// A card dragged with the pointer: what the board's wrapper reports of
    /// it, as the module's description lists.
    fn task_view_drag(&mut self, drag: &Value) -> Result<Task<Message>, String> {
        use super::task_list_view::{Click, Control};
        use super::tasks_view::Event;
        use crate::card_drag_view::Pointer;
        if self.task_view().is_none()
            || self.task_list.layout() != wren_core::tasks_file::Layout::Board
        {
            return Err("The board is not showing".into());
        }
        let board = (self.task_list.drawn(Control::List)).ok_or("the board is not drawn")?;
        let lanes = self.lanes_in(board);
        let number = |of: &Value, name: &str| of.get(name).and_then(Value::as_f64);
        // A place named by `x` and `y`, or by a column: the middle of the
        // part of it in the pane.
        let place = |app: &Self, of: &Value| -> Result<iced::Point, String> {
            if let Some(column) = of.get("column") {
                let lanes = app.lanes_in(board);
                let lane = (column.as_u64())
                    .and_then(|column| lanes.columns.get(column as usize))
                    .ok_or("column must be 0 to 3")?;
                let shown = (lane.intersection(&board)).ok_or("the column is out of the pane")?;
                let y = number(of, "y").map_or(shown.center_y(), |y| y as f32);
                return Ok(iced::Point::new(shown.center_x(), y));
            }
            match (number(of, "x"), number(of, "y")) {
                (Some(x), Some(y)) => Ok(iced::Point::new(x as f32, y as f32)),
                _ => Err("a place needs x and y, or a column".into()),
            }
        };
        let row = |app: &Self, of: &Value, name: &str| -> Result<usize, String> {
            let row = of
                .get(name)
                .and_then(Value::as_u64)
                .ok_or_else(|| format!("{name} must be a row's number"))?;
            (app.task_list.listing.rows().nth(row as usize))
                .ok_or_else(|| format!("the board has no row {row}"))
        };
        let pointer = |app: &mut Self, event: Pointer| {
            let serial = app.task_list.next_serial();
            app.update(Message::TaskView(Event::Pointer { serial, event }))
        };
        // The card's own click, then the wrapper's report of the press:
        // on its description when no place is given, as its priority and
        // its date take a press for themselves.
        let press = |app: &mut Self, entry: usize, at: Option<iced::Point>| {
            use super::task_list_view::Cell;
            let at = match at {
                Some(at) => at,
                None => (app.task_control_at(Control::Cell(entry, Cell::Description)))
                    .or_else(|| app.task_control_at(Control::Row(entry)))
                    .ok_or("the card is not drawn")?
                    .center(),
            };
            let serial = app.task_list.next_serial();
            let generation = app.task_list.generation;
            let selected = app.update(Message::TaskView(Event::Click {
                serial,
                click: Click::Select { generation, entry },
            }));
            let pressed = app.update(Message::TaskView(Event::Pointer {
                serial,
                event: Pointer::Pressed { at, board },
            }));
            Ok::<_, String>(Task::batch([selected, pressed]))
        };
        let last = |app: &Self| app.card_held_at().unwrap_or(lanes.board.center());
        if let Some(of) = drag.get("press") {
            let at = match (number(of, "x"), number(of, "y")) {
                (Some(x), Some(y)) => Some(iced::Point::new(x as f32, y as f32)),
                _ => None,
            };
            // With no row, the wrapper's report alone: a press no card's
            // click came with.
            if of.get("row").is_none() {
                let at = at.ok_or("a press with no row needs x and y")?;
                return Ok(pointer(self, Pointer::Pressed { at, board }));
            }
            let entry = row(self, of, "row")?;
            return press(self, entry, at);
        }
        if let Some(of) = drag.get("move") {
            let at = place(self, of)?;
            return Ok(pointer(self, Pointer::Moved { at, board }));
        }
        if let Some(of) = drag.get("release") {
            let at = match of {
                Value::Bool(true) => last(self),
                Value::Object(_) => place(self, of)?,
                _ => return Err("release must be true or a place".into()),
            };
            return Ok(pointer(
                self,
                Pointer::Released {
                    at: Some(at),
                    board,
                },
            ));
        }
        if drag.get("leave").and_then(Value::as_bool) == Some(true) {
            return Ok(pointer(self, Pointer::Left));
        }
        if drag.get("blur").and_then(Value::as_bool) == Some(true) {
            return Ok(pointer(self, Pointer::Blurred));
        }
        if drag.get("interrupt").and_then(Value::as_bool) == Some(true) {
            return Ok(pointer(self, Pointer::Interrupted));
        }
        if let Some(elapsed) = drag.get("tick").and_then(Value::as_u64) {
            return Ok(self.card_drag_scroll(std::time::Duration::from_millis(elapsed)));
        }
        if drag.get("from").is_some() {
            let entry = row(self, drag, "from")?;
            let to = place(self, &json!({"column": drag.get("to")}))?;
            let steps = match drag.get("steps") {
                None => 4,
                Some(steps) => (steps.as_u64())
                    .filter(|steps| (1..=64).contains(steps))
                    .ok_or("steps must be 1 to 64")?,
            };
            let mut tasks = vec![press(self, entry, None)?];
            let from = last(self);
            for step in 1..=steps {
                let part = step as f32 / steps as f32;
                let at = iced::Point::new(
                    from.x + (to.x - from.x) * part,
                    from.y + (to.y - from.y) * part,
                );
                tasks.push(pointer(self, Pointer::Moved { at, board }));
            }
            tasks.push(pointer(
                self,
                Pointer::Released {
                    at: Some(to),
                    board,
                },
            ));
            return Ok(Task::batch(tasks));
        }
        Err("drag needs press, move, release, leave, blur, interrupt, tick, or from and to".into())
    }

    /// The task view's list, its filters, its menu and where its controls
    /// were drawn.
    fn task_list_snapshot(&self) -> Value {
        use super::task_list_view::{due_cell, note_source, source_text, Cell, Control};
        let Some(scope) = self.task_view() else {
            return Value::Null;
        };
        let list = &self.task_list;
        let listing = &list.listing;
        let filters = self.task_filters(scope);
        let today = self.today();
        let rectangle = |at: iced::Rectangle| json!({"x": at.x, "y": at.y, "width": at.width, "height": at.height});
        let by_note = filters.group_by == wren_core::tasks_file::GroupBy::Note;
        let on_board = filters.layout == wren_core::tasks_file::Layout::Board;
        let rows: Vec<Value> = listing
            .rows()
            .map(|entry| {
                let record = listing.record(entry).expect("a row");
                let group = match listing.entries[entry] {
                    super::task_list::Entry::Row { group, .. } => group,
                    super::task_list::Entry::Header(_) => unreachable!(),
                };
                let title = self
                    .model()
                    .and_then(|model| model.note(record.note))
                    .map(|note| note.title.clone())
                    .unwrap_or_default();
                let due = due_cell(record, today);
                let finished = record.status.is_finished();
                json!({
                    "entry": entry,
                    "group": group,
                    "path": record.path.as_path().to_string_lossy(),
                    "line": record.line,
                    "status": record.status.name(),
                    "symbol": record.symbol.to_string(),
                    "description": super::task_list::plain(record),
                    "owners": record.owners,
                    "struck": finished,
                    "dimmed": finished,
                    "overdue": record.is_overdue(today),
                    "priority": record.priority.map(|level| level.name()),
                    "due": due.as_ref().map(|cell| cell.text.clone()),
                    "due_look": due.as_ref().map(|cell| cell.look),
                    // A card names its note; a row, what its grouping
                    // leaves unsaid.
                    "source": if on_board {
                        note_source(record, &title)
                    } else {
                        source_text(record, &title, by_note)
                    },
                    "selected": list.selected.as_ref().is_some_and(|selected| selected.entry == entry),
                    "source_bounds": self.task_control_at(Control::Source(entry)).map(rectangle),
                    "bounds": self.task_control_at(Control::Row(entry)).map(rectangle),
                    "cells": {
                        "box": self.task_control_at(Control::Cell(entry, Cell::Box)).map(rectangle),
                        "priority": self.task_control_at(Control::Cell(entry, Cell::Priority)).map(rectangle),
                        "due": self.task_control_at(Control::Cell(entry, Cell::Due)).map(rectangle),
                        "description": self.task_control_at(Control::Cell(entry, Cell::Description)).map(rectangle),
                    },
                    "held": list.held.iter().any(|hold| hold.holds(record)),
                })
            })
            .collect();
        let groups: Vec<Value> = listing
            .groups
            .iter()
            .map(|group| json!({"label": group.label, "detail": group.detail, "count": group.rows.len()}))
            .collect();
        let chips: Vec<Value> = super::task_list::CHIPS
            .iter()
            .enumerate()
            .map(|(index, status)| {
                json!({
                    "status": status.name(),
                    "count": listing.chip_counts[index],
                    "pressed": filters.statuses.contains(status),
                })
            })
            .collect();
        let owner = match &filters.owner {
            wren_core::tasks_file::OwnerFilter::Anyone => "anyone".to_owned(),
            wren_core::tasks_file::OwnerFilter::Me => "me".to_owned(),
            wren_core::tasks_file::OwnerFilter::Name(name) => format!("@{name}"),
        };
        let menu = list.menu.as_ref().map(|menu| {
            json!({
                "instance": menu.instance(),
                "for": menu.purpose.name(),
                "title": menu.title(),
                "selected": menu.selected(),
                "rows": menu.rows().iter().map(|row| json!({
                    "id": row.id,
                    "label": row.label,
                    "checked": row.checked,
                    "enabled": row.enabled,
                    "key": row.accelerator.map(wren_editor::Accelerator::label),
                })).collect::<Vec<_>>(),
                "anchor": rectangle(menu.anchor()),
                "bounds": rectangle(menu.bounds(self.viewport)),
            })
        });
        let mut bounds = serde_json::Map::new();
        for (control, at) in list.drawn.borrow().iter() {
            if !matches!(
                control,
                Control::Source(_) | Control::Row(_) | Control::Cell(..)
            ) {
                bounds.insert(control.name(), rectangle(*at));
            }
        }
        let (counts, left_out) = self.task_list_counts(scope);
        let board = filters.layout == wren_core::tasks_file::Layout::Board;
        let board = board.then(|| {
            let frame = self.board_frame();
            let (scrolls, x) = self.board_offsets();
            let built = self.built_card_entries();
            let lanes = list.drawn(Control::List).map(|pane| self.lanes_in(pane));
            let (drag, ended) = self.card_drag_snapshot();
            let columns: Vec<Value> = super::task_list::COLUMNS
                .iter()
                .enumerate()
                .map(|(column, status)| {
                    let cards: Vec<Value> = (listing.groups.get(column))
                        .map_or(&[][..], |group| &group.rows[..])
                        .iter()
                        .enumerate()
                        .filter_map(|(index, &row)| {
                            let entry = listing.entry_at(column, index)?;
                            let record = &listing.records[row];
                            Some(json!({
                                // Each column before it has a head among
                                // the entries, and so has its own.
                                "row": entry - column - 1,
                                "path": record.path.as_path().to_string_lossy(),
                                "line": record.line,
                                "description": super::task_list::plain(record),
                                "selected": (list.selected.as_ref())
                                    .is_some_and(|selected| selected.entry == entry),
                                "held": list.held.iter().any(|hold| hold.holds(record)),
                                "built": built.contains(&entry),
                                "bounds": self.task_control_at(Control::Row(entry)).map(rectangle),
                            }))
                        })
                        .collect();
                    json!({
                        "status": status.name(),
                        "label": super::task_list::column_name(*status),
                        "note": (filters.hide_old && status.is_finished())
                            .then(|| format!("{} days", super::task_list::OLD_DAYS)),
                        "count": cards.len(),
                        "scroll": scrolls[column],
                        "bounds": lanes.map(|lanes| rectangle(lanes.columns[column])),
                        "cards": cards,
                    })
                })
                .collect();
            json!({
                "columns": columns,
                "drag": drag,
                "ended": ended,
                "x": x,
                "room": frame.room,
                "width": frame.wide,
                "column": frame.column,
                "min_column": super::task_list_view::MIN_COLUMN,
            })
        });
        json!({
            "layout": if board.is_some() { "board" } else { "list" },
            "board": board,
            "filters": {
                "statuses": filters.statuses.iter().map(|status| status.name()).collect::<Vec<_>>(),
                "owner": owner,
                "group": match filters.group_by {
                    wren_core::tasks_file::GroupBy::Note => "note",
                    wren_core::tasks_file::GroupBy::Due => "due",
                    wren_core::tasks_file::GroupBy::Priority => "priority",
                    wren_core::tasks_file::GroupBy::Owner => "owner",
                },
                "hide_old": filters.hide_old,
                "due": filters.due.map(wren_core::tasks_file::DueBucket::label),
                "priority": filters.priority.map(|priority| match priority {
                    wren_core::tasks_file::PriorityFilter::Unset => "None",
                    wren_core::tasks_file::PriorityFilter::Level(level) => level.name(),
                }),
            },
            "chips": chips,
            "groups": groups,
            "rows": rows,
            "shown": listing.shown,
            "open": counts.open_and_doing,
            "overdue": counts.overdue,
            "left_out": left_out,
            "hint": self.task_view_hint(),
            "empty": listing.entries.is_empty().then(|| {
                super::task_list_view::empty_hint(
                    &filters,
                    &self.task_view_label(scope),
                    listing.old_hidden > 0,
                )
            }),
            "focus": list.focus.map_or_else(|| "list".to_owned(), Control::name),
            "menu": menu,
            "describe": list.describe.as_ref().map(|describe| {
                let entry = Some(describe.entry);
                json!({
                    "row": entry.and_then(|entry| listing.rows().position(|row| row == entry)),
                    "text": describe.text,
                    "composing": describe.composing,
                    "bounds": entry
                        .and_then(|entry| self.task_control_at(Control::Cell(entry, Cell::Description)))
                        .map(rectangle),
                })
            }),
            "bounds": bounds,
            "scroll": list.scroll,
        })
    }

    pub(super) fn task_view_snapshot(&self) -> Value {
        if !self.preferences.tasks {
            return json!({"tasks": false});
        }
        let scope = self.task_view();
        json!({
            "tasks": true,
            "open": scope.is_some(),
            "scope": scope.map(super::tasks_view::Scope::kind),
            "path": scope
                .and_then(super::tasks_view::Scope::prefix)
                .map(|path| path.as_path().to_string_lossy().into_owned()),
            "label": scope.map(|scope| self.task_view_label(scope)),
            "keys": self.task_view_has_keys(),
        })
    }

    fn tasks_snapshot(&self) -> Value {
        if !self.preferences.tasks {
            return json!({"tasks": false});
        }
        let (line, tokens) = self.caret_line();
        json!({
            "tasks": true,
            "today": self.today().to_string(),
            "seen": self.clock.seen().to_string(),
            "day_changes": self.clock.changes(),
            "engine": match self.editor.backend() {
                wren_editor::BackendKind::Iced => "classic",
                wren_editor::BackendKind::Owned => "advanced",
            },
            "line": line,
            "tokens": tokens,
            "footer": self.caret_task().map(|summary| json!({
                "text": summary.text(),
                "overdue": summary.overdue(),
                "pieces": summary.pieces.iter().map(|piece| json!({
                    "text": piece.text,
                    "look": piece.look.name(),
                })).collect::<Vec<_>>(),
            })),
        })
    }

    /// The caret's line, read once by a highlighter run through it.
    ///
    /// First, the line as the task model reads it so far: its number, its
    /// text, and its task as the classifier reads it with the app's own
    /// options, `null` when the line opens none. A task is its box's byte
    /// range in the line, the symbol in the box, and its status' name and
    /// type.
    ///
    /// Second, its task spans other than the box, each as the editor's
    /// highlighter draws it: its kind, its text and byte range, the
    /// palette role its first byte is drawn in (`null` for the body
    /// colour, which no span sets) and whether it is bold. The line is
    /// highlighted with [`ROLES`], a palette whose roles all have colours
    /// of their own, so a colour names one role whatever the theme.
    ///
    /// Both are `null` unless a Markdown note is in the editor, or the
    /// in-memory evaluation text outside a workspace.
    fn caret_line(&self) -> (Value, Value) {
        if !self.markdown_in_editor() {
            return (Value::Null, Value::Null);
        }
        let number = self.editor.cursor().position.line;
        let Some((text, highlights, read)) = self.editor.highlighted_line(number, roles_palette())
        else {
            return (Value::Null, Value::Null);
        };
        let task = read.spans.iter().find_map(|span| match span.kind {
            SpanKind::Box(task) => Some(task),
            _ => None,
        });
        let line = json!({
            "number": number,
            "text": text,
            "task": task.map(|task| json!({
                "box": [task.start, task.end],
                "symbol": task.symbol.to_string(),
                "status": task.row().name,
                "type": task.status.name(),
            })),
        });
        let tokens = read.spans.iter().filter_map(|span| {
            let kind = match span.kind {
                SpanKind::Date { field, .. } => match field {
                    DateField::Due => "due",
                    DateField::Done => "done",
                    DateField::Cancelled => "cancelled",
                },
                SpanKind::Priority(_) => "priority",
                SpanKind::Owner { .. } => "owner",
                SpanKind::Id { .. } => "id",
                SpanKind::Tag => "tag",
                SpanKind::BlockId => "block id",
                SpanKind::Kept(_) => "kept",
                _ => return None,
            };
            let format = highlights
                .iter()
                .find(|(range, _)| range.contains(&span.range.start))
                .map(|(_, highlight)| highlight.to_format());
            let colour = format.and_then(|format| format.color).map(|colour| {
                ROLES
                    .iter()
                    .find(|(_, role)| *role == colour)
                    .map_or_else(|| format!("{colour:?}"), |(name, _)| (*name).to_owned())
            });
            let bold = format
                .and_then(|format| format.font)
                .is_some_and(|font| font.weight == iced::font::Weight::Bold);
            Some(json!({
                "kind": kind,
                "text": text.get(span.range.clone()),
                "start": span.range.start,
                "end": span.range.end,
                "colour": colour,
                "bold": bold,
            }))
        });
        let tokens = Value::Array(tokens.collect());
        (line, tokens)
    }
}

/// Every role of the editor's palette with a colour of its own, so the
/// colour of a highlight names its role.
const ROLES: [(&str, Color); 13] = [
    ("text", Color::from_rgb8(1, 0, 0)),
    ("muted", Color::from_rgb8(2, 0, 0)),
    ("faint", Color::from_rgb8(3, 0, 0)),
    ("accent", Color::from_rgb8(4, 0, 0)),
    ("heading", Color::from_rgb8(5, 0, 0)),
    ("heading2", Color::from_rgb8(6, 0, 0)),
    ("link", Color::from_rgb8(7, 0, 0)),
    ("code", Color::from_rgb8(8, 0, 0)),
    ("quote", Color::from_rgb8(9, 0, 0)),
    ("completed", Color::from_rgb8(10, 0, 0)),
    ("date", Color::from_rgb8(11, 0, 0)),
    ("overdue", Color::from_rgb8(12, 0, 0)),
    ("owner", Color::from_rgb8(13, 0, 0)),
];

/// The palette of [`ROLES`].
fn roles_palette() -> wren_editor::Palette {
    let role = |name: &str| {
        ROLES
            .iter()
            .find(|(role, _)| *role == name)
            .map_or(Color::BLACK, |(_, color)| *color)
    };
    wren_editor::Palette {
        text: role("text"),
        muted: role("muted"),
        faint: role("faint"),
        accent: role("accent"),
        heading: role("heading"),
        heading2: role("heading2"),
        link: role("link"),
        code: role("code"),
        quote: role("quote"),
        completed: role("completed"),
        date: role("date"),
        overdue: role("overdue"),
        owner: role("owner"),
    }
}
