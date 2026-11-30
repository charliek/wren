//! A card dragged with the pointer, as the app runs it (discovery/tasks.md
//! §11; item 12.4). The gesture's arithmetic is [`super::card_drag`]'s, and
//! the board's wrapper reports the pointer (`crate::card_drag_view`).
//!
//! - **Which card.** A press on a card selects it at once, through the
//!   card's own click (`card.rs`), and the wrapper's report of the same
//!   press, next in the same batch, says where the button went down. The
//!   card is held only when the two provably agree: the click leaves a
//!   one-use record ([`Pickup`]) of the card it selected and of where that
//!   card showed before the selection scrolled anything, the next click of
//!   any kind tears it up, and the report spends it, taking the card only
//!   when the button went down on the part of the card that could be
//!   pressed: what of it showed in its column's scroller and in the pane,
//!   off its priority and its date, which open things of their own. iced
//!   tests a click against one cursor for a whole batch, so a press on
//!   one card that moved onto another in its batch clicks the second, and
//!   a press on a column's head over a card scrolled under it, or on a
//!   card's priority, that moved onto the card's face clicks the card:
//!   that area refuses each. The ghost is still the whole card's size. A
//!   press that selected none (a scrollbar, a column's ground),
//!   opened something (the priority menu, the calendar, the field of a
//!   double-click), was refused, came where no card is known to be drawn,
//!   or whose place the wrapper came to doubt holds none. When in doubt,
//!   nothing is held, so nothing is written.
//! - **A press before the frame.** A card pressed in a listing built
//!   again and not yet drawn was aimed at what the old frame showed: it
//!   neither selects nor scrolls nor takes the keyboard
//!   ([`App::card_click_stands`]).
//! - **Dragged** past the threshold, the card is dimmed where it stands,
//!   its ghost follows the pointer, and the column under the pointer has
//!   the accent's border when a release there would move the card.
//! - **A drop on another column** is one write, [`App::move_card_to`]: the
//!   box rewritten through the view's write path, the stamps following,
//!   with the message "Moved to <Column> · wrote line N of <path>" and its
//!   Undo, the card in its new column at once and shown there. A stale
//!   line is refused with the list's message. A drop on its own column,
//!   off the board, or at a place unknown writes nothing.
//! - **What ends it with nothing written:** Escape, the pointer leaving
//!   the window, the window losing the keyboard, another button pressed
//!   over the board with the first still down, any click in the view or
//!   on its menu, and anything that takes the board from under the card:
//!   a dialog, the palette, a menu, another layout, scope or surface. A
//!   scope shown in place of the card's ends the gesture before anything
//!   of the new listing is looked at, though the task be in it too.
//!   Whatever ends a card being dragged stops the rest of its batch: what
//!   was typed there was typed with the card in the air.
//! - **Escape** puts down a card held, dragged or not yet, and does
//!   nothing else: one credit through the view's copies
//!   (`App::take_escape_claim`). It is read before the batch's gate, so
//!   an Escape in the batch of the press itself still puts the card down,
//!   also when that press took the keyboard from another column: the
//!   view's key wrapper, built before the press, reports that one key all
//!   the same (`crate::list_keys`).
//! - **Keys.** While a card is dragged no other key does anything, and
//!   what else the batch of its release holds is dropped (drop, don't
//!   forward). A key while a card is held but not yet dragged lets go of
//!   it and acts as it would: the user is typing, not dragging.
//! - **A listing built again under it** (the watcher, a reconcile) keeps
//!   the card on its task, by note, line and source line, or ends the
//!   gesture when the task is gone or cannot be told from another
//!   ([`super::card_drag::follow`]): a task picked up beside a twin in its
//!   note is kept only while that note's task lines all read as they did
//!   at the pickup, for a twin that goes may leave the other on its very
//!   line, and two that change places leave both lines where they stood.
//!   A task rewritten from outside, its status included, reads otherwise
//!   and is let go.
//! - **The drop writes the task picked up.** The press takes the task as
//!   listed then (`RowTarget::listed`), with its note's print when it has
//!   a twin, and the release writes that target through the view's one
//!   path (`App::write_view_row`): never a target read afresh from the
//!   listing at the release, which would name whatever stands on the line
//!   by then. A task picked up alone is written where the rebuilds found
//!   it. The drop checks once more that the card it moves is that task's,
//!   and the write path's own check of the line is the last.
//! - **One geometry.** The column lit and the column a release writes are
//!   read from the same pane and the same sideways offset: the wrapper
//!   tells of every pane it is laid out in, and after every message the
//!   target is read again where the board now stands.
//! - **Near a side of the pane** a board wider than it scrolls sideways
//!   under the card, on the app's tick.

use std::time::{Duration, Instant};

use iced::{Element, Point, Rectangle, Task};
use wren_core::tasks_file::Layout;

use super::board::Frame;
use super::card::{Face, PAD_X};
use super::card_drag::{follow, CardDrag, End, Lanes};
use super::Cell;
use super::Control;
use crate::app::task_list::{alike, RowKey, COLUMNS};
use crate::app::task_rows::RowTask;
use crate::app::task_target::{self, RowTarget};
use crate::app::tasks_view::Scope;
use crate::app::{App, Message};
use crate::card_drag_view::Pointer;

/// The card a click selected, for the wrapper's report of that press to
/// take up: good for one report, in the click's own batch.
#[derive(Debug)]
pub(in crate::app) struct Pickup {
    batch: u64,
    generation: u64,
    entry: usize,
    /// Where the card showed before its selection scrolled anything;
    /// `None` when it was not known to be drawn. The ghost's size.
    card: Option<Rectangle>,
    /// What of the card could be pressed: the part in its column's
    /// scroller and in the pane.
    area: Option<Rectangle>,
    /// Its priority and its date, which a press opens and does not take
    /// the card up by.
    cells: [Option<Rectangle>; 2],
}

/// The card the pointer holds.
#[derive(Debug)]
pub(in crate::app) struct Held {
    pub drag: CardDrag,
    /// Its card's entry in the listing numbered `generation`.
    entry: usize,
    generation: u64,
    /// The scope whose board it was taken from.
    scope: Scope,
    /// The task as it was listed at the press: what the drop writes. One
    /// that had a twin then keeps the print of its note's task lines as
    /// they read then, to the release; one that had none is on the line it
    /// was last found on.
    target: RowTarget,
    /// The board's pane, as the wrapper last reported it.
    board: Rectangle,
    /// When the board last scrolled under it.
    ticked: Option<Instant>,
}

impl App {
    /// Where the board's pane `board` and its columns show.
    pub(in crate::app) fn lanes_in(&self, board: Rectangle) -> Lanes {
        let frame = Frame::of(board.size());
        frame.lanes(board, self.task_list.board.x.clamp(0.0, frame.reach()))
    }

    /// The lines of the tasks of the note of `key` that read as it does,
    /// in the listing shown, by the view's one rule for it
    /// (`task_list::alike`).
    fn twin_lines(&self, key: &RowKey) -> Vec<usize> {
        (alike(&self.task_list.listing.records, key.reading()).iter())
            .map(|record| record.line)
            .collect()
    }

    /// Let go of the card held, with nothing written. One that was being
    /// dragged stops the rest of its batch.
    pub(in crate::app) fn end_card_drag(&mut self, end: End) -> bool {
        let Some(held) = self.task_list.board.drag.take() else {
            return false;
        };
        self.note_end(end);
        if held.drag.is_dragging() {
            self.task_list.stopped = true;
        }
        true
    }

    /// A click selected the card at `entry` of the listing `generation`,
    /// which is about to be selected: the wrapper's report of this press
    /// may take it up, where it shows now.
    pub(super) fn note_card_click(&mut self, generation: u64, entry: usize) {
        let list = &self.task_list;
        let pickup = (list.layout() == Layout::Board).then(|| {
            let card = self.task_control_at(Control::Row(entry));
            // The card's part under its column's head or past the pane's
            // side is drawn nowhere: no press goes down on it.
            let area = (|| {
                let pane = list.drawn(Control::List)?;
                let (column, _) = list.listing.spot(entry)?;
                let frame = Frame::of(pane.size());
                let x = list.board.x.clamp(0.0, frame.reach());
                let view = frame.cards_view(pane, column, x);
                card?.intersection(&view)?.intersection(&pane)
            })();
            Pickup {
                batch: list.batch,
                generation,
                entry,
                card,
                area,
                cells: [Cell::Priority, Cell::Due]
                    .map(|cell| self.task_control_at(Control::Cell(entry, cell))),
            }
        });
        self.task_list.board.pickup = pickup;
    }

    /// Whether a click on `part` of a card of the board (the card, or one
    /// of its cells) is one on what a frame showed where it stands: that
    /// part has been drawn since the listing was built. On the list every
    /// click stands, and so it does where nothing of the view was ever
    /// drawn: there is no older frame the press could have been aimed at.
    pub(super) fn card_click_stands(&mut self, part: Control) -> bool {
        #[cfg(feature = "smoke-test")]
        if std::mem::take(&mut self.task_list.board.unseen_click) {
            return true;
        }
        let list = &self.task_list;
        list.layout() != Layout::Board
            || list.drawn(Control::List).is_none()
            || list.drawn(part).is_some()
    }

    /// The entry of the card being dragged: the one drawn dimmed.
    pub(super) fn dragged_card(&self) -> Option<usize> {
        let held = self.task_list.board.drag.as_ref()?;
        (held.drag.is_dragging() && held.generation == self.task_list.generation)
            .then_some(held.entry)
    }

    /// The ghost of the card being dragged, and where it shows.
    pub(super) fn card_ghost(&self) -> Option<(Element<'_, Message>, Rectangle)> {
        let entry = self.dragged_card()?;
        let at = self.task_list.board.drag.as_ref()?.drag.ghost()?;
        let record = self.task_list.listing.record(entry)?;
        let width = (at.width - 2.0 * PAD_X).max(0.0);
        let face = self.task_card(entry, record, width, at.height, 0, Face::Ghost);
        Some((face, at))
    }

    /// What the board's wrapper reported, in its batch.
    pub(super) fn card_pointer(&mut self, event: Pointer) -> Task<Message> {
        match event {
            Pointer::Pressed { at, board } => self.card_pressed(at, board),
            Pointer::Moved { at, board } => {
                let lanes = self.lanes_in(board);
                if let Some(held) = &mut self.task_list.board.drag {
                    held.board = board;
                    held.drag.moved(at, &lanes);
                }
            }
            Pointer::Released { at, board } => return self.card_released(at, board),
            Pointer::Left => {
                self.end_card_drag(End::PointerLeft);
            }
            Pointer::Blurred => {
                self.end_card_drag(End::Blur);
            }
            Pointer::Doubted | Pointer::Interrupted => {
                self.end_card_drag(End::Taken);
            }
        }
        // No report but the one right after its click takes a card up.
        self.task_list.board.pickup = None;
        Task::none()
    }

    /// The left button went down over the board at `at`: the card this
    /// press's own click selected is held, when the button went down on
    /// it.
    fn card_pressed(&mut self, at: Point, board: Rectangle) {
        // A card still held never heard its release.
        self.end_card_drag(End::Taken);
        let Some(pickup) = self.task_list.board.pickup.take() else {
            return;
        };
        let list = &self.task_list;
        if pickup.batch != list.batch
            || pickup.generation != list.generation
            || list.layout() != Layout::Board
            || list.describe.is_some()
            || list.menu.is_some()
            || !self.task_view_has_keys()
            || (list.selected.as_ref()).is_none_or(|selected| selected.entry != pickup.entry)
        {
            return;
        }
        // The click was tested against the batch's one cursor: the card
        // it selected is the one pressed only if the button went down on
        // what of that card could be pressed, in the pane, and off the
        // parts of it that open something of their own.
        let on_card = board.contains(at)
            && pickup.area.is_some_and(|area| area.contains(at))
            && !(pickup.cells.iter().flatten()).any(|cell| cell.contains(at));
        let Some(card) = pickup.card.filter(|_| on_card) else {
            return;
        };
        let Some(scope) = self.task_view().cloned() else {
            return;
        };
        let entry = pickup.entry;
        let Some((record, (column, _))) = (list.listing.record(entry))
            .zip(list.listing.spot(entry))
            .filter(|(_, (column, _))| *column < COLUMNS.len())
        else {
            return;
        };
        let key = RowKey::of(record);
        let target = RowTarget::listed(record, &list.listing.records);
        self.task_list.board.drag = Some(Held {
            drag: CardDrag::press(key, column, at, card),
            entry,
            generation: pickup.generation,
            scope,
            target,
            board,
            ticked: None,
        });
    }

    /// The button came up at `at`: a card dragged onto another column
    /// moves there, and anything else writes nothing.
    fn card_released(&mut self, at: Option<Point>, board: Rectangle) -> Task<Message> {
        let lanes = self.lanes_in(board);
        self.task_list.board.pickup = None;
        let Some(held) = self.task_list.board.drag.take() else {
            return Task::none();
        };
        // What else its batch holds was typed while the card was in the
        // pointer's hand.
        if held.drag.is_dragging() {
            self.task_list.stopped = true;
        }
        let key = held.drag.key.clone();
        let mut end = held.drag.release(at, &lanes);
        let list = &self.task_list;
        // The card is its task's still: the listing it was found in, and
        // the line it was found on.
        let found = (list.listing.record(held.entry))
            .filter(|record| held.generation == list.generation && key.names(record))
            .map(|record| record.box_at);
        if matches!(end, End::Drop(_)) && found.is_none() {
            end = End::Gone;
        }
        self.note_end(end);
        match (end, found) {
            // Never the card's own column: the gesture has no target there.
            // The task as it was picked up, not as the listing has its
            // line now; moved, the card is shown where it went, as ⇧← and
            // ⇧→ show it.
            (End::Drop(column), Some(boxed)) => {
                let task = RowTask {
                    target: held.target,
                    boxed,
                };
                self.move_task_to(&task, column).0
            }
            _ => Task::none(),
        }
    }

    /// How the gesture just let go ended, kept for the tests and the
    /// harness only.
    fn note_end(&mut self, end: End) {
        #[cfg(any(test, feature = "smoke-test"))]
        {
            self.task_list.board.ended = Some(end);
        }
        #[cfg(not(any(test, feature = "smoke-test")))]
        let _ = end;
    }

    /// Escape reached the view. Returns whether it put a card down, held
    /// or dragged, which is then all it does.
    pub(super) fn card_drag_escape(&mut self) -> bool {
        self.end_card_drag(End::Escape)
    }

    /// A key but Escape reached the view. Returns whether it is spent, as
    /// every key is while a card is dragged. A card held but not yet
    /// dragged is let go, and the key acts as it would.
    pub(super) fn card_drag_key(&mut self) -> bool {
        let Some(held) = &self.task_list.board.drag else {
            return false;
        };
        if held.drag.is_dragging() {
            return true;
        }
        self.end_card_drag(End::Taken);
        false
    }

    /// A click in the view or on its menu: no report after it takes up
    /// the card of a click before it, and a card held is let go. Returns
    /// whether the click is dropped: one that came while the card was
    /// dragged.
    pub(super) fn card_drag_click(&mut self) -> bool {
        self.task_list.board.pickup = None;
        let dragged =
            (self.task_list.board.drag.as_ref()).is_some_and(|held| held.drag.is_dragging());
        self.end_card_drag(End::Taken);
        dragged
    }

    /// After every message, the view brought up to date: the card held
    /// stays held only while its own scope's board can still be dragged
    /// on, and its target is read again where the board now stands (a
    /// wheel, a column brought into sight).
    pub(super) fn keep_card_drag(&mut self) {
        let list = &self.task_list;
        let Some(held) = &list.board.drag else {
            return;
        };
        let live = self.task_view() == Some(&held.scope)
            && list.layout() == Layout::Board
            && list.menu.is_none()
            && list.describe.is_none()
            && self.task_view_has_keys();
        if !live {
            self.end_card_drag(End::Taken);
            return;
        }
        // A listing no rebuild placed the card in is not its listing.
        if held.generation != list.generation {
            self.end_card_drag(End::Gone);
            return;
        }
        let lanes = self.lanes_in(held.board);
        if let Some(held) = &mut self.task_list.board.drag {
            held.drag.refresh(&lanes);
        }
    }

    /// The listing was built again, and the board settled where it shows
    /// it (`build.rs`): the card held stays on its own task there, or is
    /// let go. Another scope (`new_scope`) ends the gesture before
    /// anything of its listing is looked at, though the task be in it too.
    pub(super) fn follow_card_drag(&mut self, new_scope: bool) {
        let list = &self.task_list;
        let Some(held) = &list.board.drag else {
            return;
        };
        if new_scope || self.task_view() != Some(&held.scope) {
            self.end_card_drag(End::Taken);
            return;
        }
        let key = &held.drag.key;
        let records = &list.listing.records;
        let lines = self.twin_lines(key);
        // Picked up beside a twin: whether its note's task lines all read
        // as they did then, by the print its write carries.
        let listed = (held.target.twinned)
            .map(|print| task_target::listed_print(key.note, records) == print);
        let found = follow(key.line, listed, &lines).and_then(|line| {
            let record =
                (records.iter()).find(|record| record.line == line && key.reads(record))?;
            // On the task's own line: never a line that reads alike.
            let entry = list.listing.locate(&RowKey::of(record), None)?;
            let (column, _) = list.listing.spot(entry)?;
            (column < COLUMNS.len()).then_some((record, entry, column))
        });
        let Some((record, entry, column)) = found else {
            self.end_card_drag(End::Gone);
            return;
        };
        // A task picked up alone is written where it is found; one picked
        // up beside a twin keeps what it was listed as.
        let (key, alone) = (RowKey::of(record), RowTarget::of(record));
        let generation = list.generation;
        let lanes = self.lanes_in(held.board);
        if let Some(held) = &mut self.task_list.board.drag {
            held.drag.found(key, column, &lanes);
            held.entry = entry;
            held.generation = generation;
            if held.target.twinned.is_none() {
                held.target = alone;
            }
        }
    }

    /// The app's tick: a card dragged near a side of the pane scrolls the
    /// board under it.
    pub(in crate::app) fn card_drag_tick(&mut self) -> Task<Message> {
        let Some(held) = &mut self.task_list.board.drag else {
            return Task::none();
        };
        let now = Instant::now();
        let elapsed = (held.ticked.replace(now)).map_or(Duration::ZERO, |last| now - last);
        self.card_drag_scroll(elapsed)
    }

    /// Where the pointer is with a card held, for the harness.
    #[cfg(feature = "smoke-test")]
    pub(in crate::app) fn card_held_at(&self) -> Option<Point> {
        (self.task_list.board.drag.as_ref()).map(|held| held.drag.at)
    }

    /// The card held and how the last one was let go, for the harness:
    /// `drag` (`null` with none held) is its `row` among the view's rows,
    /// whether it is `dragging`, the column it stands in (`from`), the
    /// column a release would move it to (`target`), where the pointer is
    /// (`at`) and where its `ghost` shows; `ended` is `"click"`, `"drop"`,
    /// `"own_column"`, `"outside"`, `"escape"`, `"pointer_left"`, `"blur"`,
    /// `"gone"` or `"taken"`.
    #[cfg(feature = "smoke-test")]
    pub(in crate::app) fn card_drag_snapshot(&self) -> (serde_json::Value, serde_json::Value) {
        use serde_json::json;
        let board = &self.task_list.board;
        let held = board.drag.as_ref().map(|held| {
            let drag = &held.drag;
            let listing = &self.task_list.listing;
            json!({
                "row": listing.rows().position(|row| row == held.entry),
                "dragging": drag.is_dragging(),
                "from": drag.from,
                "target": drag.target(),
                "at": {"x": drag.at.x, "y": drag.at.y},
                "ghost": drag.ghost().map(|at| json!({
                    "x": at.x, "y": at.y, "width": at.width, "height": at.height,
                })),
            })
        });
        (json!(held), json!(board.ended.map(End::name)))
    }

    /// Scroll the board as the card held asks of `elapsed`.
    pub(in crate::app) fn card_drag_scroll(&mut self, elapsed: Duration) -> Task<Message> {
        let Some(held) = &self.task_list.board.drag else {
            return Task::none();
        };
        let board = held.board;
        let step = held.drag.edge_step(&self.lanes_in(board), elapsed);
        let reach = Frame::of(board.size()).reach();
        let x = self.task_list.board.x.clamp(0.0, reach);
        let wanted = (x + step).clamp(0.0, reach);
        if wanted == x {
            return Task::none();
        }
        // The view's own scroll, not the user's: it ends no edit and
        // cancels no reveal.
        let scrolled = self.put_board(wanted);
        let lanes = self.lanes_in(board);
        if let Some(held) = &mut self.task_list.board.drag {
            held.drag.refresh(&lanes);
        }
        scrolled
    }
}

#[cfg(test)]
mod tests {
    use iced::Size;

    use super::super::test_support::*;
    use super::super::Cell;
    use super::*;
    use crate::app::commands::CommandId;
    use crate::app::task_menus::MenuKind;

    const STANDUP: &str = "Work/Meetings/Standup.md";
    const BADGES: &str = "- [ ] Order badges \u{1f53a}";
    const CHANGED: &str = "This task changed; the list was refreshed";

    /// The board's pane in these tests: wide enough for its four columns.
    const PANE: Rectangle = Rectangle {
        x: 300.0,
        y: 80.0,
        width: 1000.0,
        height: 1200.0,
    };
    /// A pane the board is wider than.
    const NARROW: Rectangle = Rectangle {
        width: 600.0,
        ..PANE
    };
    /// A pane the Open column's cards are taller than.
    const SHORT: Rectangle = Rectangle {
        height: 300.0,
        ..PANE
    };

    /// The M11 fixture on its board, laid out in `pane`.
    fn board_in(pane: Rectangle) -> (tempfile::TempDir, App) {
        let (directory, mut app) = fixture();
        batch(&mut app, &[letter("b")]);
        assert_eq!(app.task_list.layout(), Layout::Board);
        app.task_list.board.laid_out(pane.size());
        (directory, app)
    }

    fn board() -> (tempfile::TempDir, App) {
        board_in(PANE)
    }

    fn entry(app: &App, description: &str) -> usize {
        let listing = &app.task_list.listing;
        (listing.rows())
            .find(|&row| listing.record(row).unwrap().description == description)
            .unwrap_or_else(|| panic!("no card {description:?}"))
    }

    /// The column the card `description` stands in.
    fn column(app: &App, description: &str) -> usize {
        app.task_list
            .listing
            .spot(entry(app, description))
            .unwrap()
            .0
    }

    fn on_disk(directory: &tempfile::TempDir, note: &str) -> String {
        std::fs::read_to_string(root(directory).join(note)).unwrap()
    }

    fn notice(app: &App) -> Option<String> {
        app.notice().map(|shown| shown.notice.text())
    }

    fn held(app: &App) -> Option<&Held> {
        app.task_list.board.drag.as_ref()
    }

    fn ended(app: &App) -> Option<End> {
        app.task_list.board.ended
    }

    /// The middle of the column at `column`, as `pane` shows it.
    fn over(app: &App, pane: Rectangle, column: usize) -> Point {
        let lane = app.lanes_in(pane).columns[column];
        Point::new(lane.center_x(), lane.y + 200.0)
    }

    /// What the board's wrapper reports, in the batch `serial`.
    fn pointer_in(app: &mut App, serial: u64, event: Pointer) {
        let _ = app.update(Message::TaskView(Event::Pointer { serial, event }));
    }

    fn pointer(app: &mut App, event: Pointer) {
        let serial = app.task_list.next_serial();
        pointer_in(app, serial, event);
    }

    /// Record where the card `description` was drawn, as a frame of the
    /// board in `pane` does, with the pane itself, and say where it shows.
    fn draw(app: &App, pane: Rectangle, description: &str) -> Rectangle {
        let entry = entry(app, description);
        let (column, index) = app.task_list.listing.spot(entry).unwrap();
        let lane = Frame::of(pane.size()).lanes(pane, 0.0).columns[column];
        let laid = Rectangle::new(
            Point::new(lane.x + 8.0, lane.y + 34.0 + index as f32 * 76.0),
            Size::new(lane.width - 16.0, 70.0),
        );
        let mut drawn = app.task_list.drawn.borrow_mut();
        drawn.retain(|(control, _)| {
            !matches!(control, Control::List) && *control != Control::Row(entry)
        });
        drawn.push((Control::List, pane));
        drawn.push((Control::Row(entry), laid));
        drop(drawn);
        app.task_control_at(Control::Row(entry)).unwrap()
    }

    /// Record where a cell of the card at `entry` was drawn.
    fn draw_cell(app: &App, entry: usize, cell: Cell, at: Rectangle) {
        (app.task_list.drawn.borrow_mut()).push((Control::Cell(entry, cell), at));
    }

    /// Forget where every card was drawn, as a listing built again does
    /// until its first frame.
    fn undraw(app: &App) {
        (app.task_list.drawn.borrow_mut())
            .retain(|(control, _)| !matches!(control, Control::Row(_)));
    }

    /// The card's own click, in the batch `serial`.
    fn select_in(app: &mut App, serial: u64, description: &str) {
        let generation = app.task_list.generation;
        let entry = entry(app, description);
        let _ = app.update(Message::TaskView(Event::Click {
            serial,
            click: Click::Select { generation, entry },
        }));
    }

    /// A press whose click is the card `description`'s, with the button
    /// gone down at `at`: the click, then the wrapper's report, in one
    /// batch, whose serial is returned.
    fn press_at(app: &mut App, pane: Rectangle, description: &str, at: Point) -> u64 {
        let serial = app.task_list.next_serial();
        select_in(app, serial, description);
        pointer_in(app, serial, Pointer::Pressed { at, board: pane });
        serial
    }

    /// A press in the middle of the card `description`, drawn in `pane`.
    fn press_card_in(app: &mut App, pane: Rectangle, description: &str) -> u64 {
        let at = draw(app, pane, description).center();
        press_at(app, pane, description, at)
    }

    fn press_card(app: &mut App, description: &str) {
        press_card_in(app, PANE, description);
    }

    /// A key of the batch `serial` that came after a press in it, as the
    /// view's key wrapper reports it, and the app's copy of it.
    fn key_after_press(app: &mut App, serial: u64, press: Press) {
        let _ = app.update(Message::TaskView(Event::Key(ListKey {
            press: press.clone(),
            serial,
            after_press: true,
        })));
        copies(app, &[press]);
    }

    fn move_to(app: &mut App, pane: Rectangle, at: Point) {
        pointer(app, Pointer::Moved { at, board: pane });
    }

    fn release(app: &mut App, pane: Rectangle, at: Option<Point>) {
        pointer(app, Pointer::Released { at, board: pane });
        let _ = app.update(Message::Tick);
    }

    /// The card `description` pressed, dragged over the column at `to`,
    /// and let go there.
    fn drag(app: &mut App, description: &str, to: usize) {
        press_card(app, description);
        let at = over(app, PANE, to);
        move_to(app, PANE, at);
        assert!(held(app).is_some_and(|held| held.drag.is_dragging()));
        release(app, PANE, Some(at));
    }

    /// Read the notes again from the disk, as the watcher's next poll does.
    fn refresh(app: &mut App) {
        let _ = app.apply_core(Op::Reconcile).unwrap();
        let _ = app.update(Message::Tick);
    }

    fn write(directory: &tempfile::TempDir, note: &str, text: &str) {
        std::fs::write(root(directory).join(note), text).unwrap();
    }

    fn undo_key(app: &App) -> Press {
        chord(app, "edit.undo", "z")
    }

    /// A drop on another column is one write: the box, the stamp that
    /// follows it, the message with Undo, the card in its new column at
    /// once and still selected.
    #[test]
    fn a_drop_on_another_column_writes_once_with_a_message_and_undo() {
        let (directory, mut app) = board();
        let before = on_disk(&directory, STANDUP);
        assert!(before.contains(&format!("{BADGES}\n")));
        assert_eq!(column(&app, "Order badges"), 0);

        // Held at the press, selected, and nothing shown until it moves.
        press_card(&mut app, "Order badges");
        assert_eq!(selected(&app), "Order badges");
        let card = held(&app).expect("the card is held");
        assert!(!card.drag.is_dragging());
        assert_eq!(app.dragged_card(), None);
        assert!(app.card_ghost().is_none());
        // Dragged over Doing: the ghost shows, and Doing is the target.
        let at = over(&app, PANE, 1);
        move_to(&mut app, PANE, at);
        let card = held(&app).unwrap();
        assert!(card.drag.is_dragging());
        assert_eq!(card.drag.target(), Some(1));
        assert_eq!(app.dragged_card(), Some(entry(&app, "Order badges")));
        let (_, ghost) = app.card_ghost().expect("the ghost");
        assert!(
            ghost.contains(at),
            "{ghost:?} is under the pointer at {at:?}"
        );
        assert_eq!(
            on_disk(&directory, STANDUP),
            before,
            "nothing until the drop"
        );
        // Dropped.
        release(&mut app, PANE, Some(at));
        assert!(held(&app).is_none());
        assert_eq!(ended(&app), Some(End::Drop(1)));
        assert_eq!(
            on_disk(&directory, STANDUP),
            before.replace(BADGES, "- [/] Order badges \u{1f53a}")
        );
        assert_eq!(
            notice(&app).as_deref(),
            Some("Moved to Doing \u{b7} wrote line 5 of Work/Meetings/Standup.md")
        );
        assert!(app.notice().unwrap().notice.undo.is_some());
        assert_eq!(column(&app, "Order badges"), 1, "in Doing at once");
        assert_eq!(selected(&app), "Order badges");
        // One write: one undo puts it back, a second finds nothing.
        let undo = undo_key(&app);
        batch(&mut app, std::slice::from_ref(&undo));
        let _ = app.update(Message::Tick);
        assert_eq!(on_disk(&directory, STANDUP), before);
        assert_eq!(column(&app, "Order badges"), 0);
        assert_eq!(
            notice(&app).as_deref(),
            Some("Undone: Moved to Doing \u{b7} wrote line 5 of Work/Meetings/Standup.md")
        );
        batch(&mut app, &[undo]);
        assert_eq!(notice(&app).as_deref(), Some("Nothing to undo here."));

        // Done and Cancelled take their stamps, as the status menu's do.
        drag(&mut app, "Order badges", 2);
        assert_eq!(
            on_disk(&directory, STANDUP),
            before.replace(BADGES, "- [x] Order badges \u{1f53a} \u{2705} 2026-11-19")
        );
        assert_eq!(
            notice(&app).as_deref(),
            Some("Moved to Done \u{b7} wrote line 5 of Work/Meetings/Standup.md")
        );
        drag(&mut app, "Order badges", 3);
        assert_eq!(
            on_disk(&directory, STANDUP),
            before.replace(BADGES, "- [-] Order badges \u{1f53a} \u{274c} 2026-11-19")
        );
        assert_eq!(column(&app, "Order badges"), 3);
        // Back to Open: the stamp goes.
        drag(&mut app, "Order badges", 0);
        assert_eq!(on_disk(&directory, STANDUP), before);
        assert_eq!(
            notice(&app).as_deref(),
            Some("Moved to Open \u{b7} wrote line 5 of Work/Meetings/Standup.md")
        );
    }

    /// A drop on its own column, off the board, between nothing, or at a
    /// place unknown writes nothing and says nothing; a release before the
    /// threshold was a click.
    #[test]
    fn a_drop_anywhere_else_writes_nothing() {
        let (directory, mut app) = board();
        let before = on_disk(&directory, STANDUP);
        let quiet = |app: &App, directory: &tempfile::TempDir| {
            assert_eq!(on_disk(directory, STANDUP), before);
            assert_eq!(notice(app), None);
            assert!(held(app).is_none());
            assert!(!app.can_undo_task_write());
            assert_eq!(selected(app), "Order badges");
        };
        drag(&mut app, "Order badges", 0);
        assert_eq!(ended(&app), Some(End::OwnColumn));
        quiet(&app, &directory);
        // Off the board: over the browser columns, and under the pane.
        for at in [
            Point::new(PANE.x - 40.0, PANE.y + 200.0),
            Point::new(PANE.x + 400.0, PANE.y + PANE.height + 5.0),
        ] {
            press_card(&mut app, "Order badges");
            let doing = over(&app, PANE, 1);
            move_to(&mut app, PANE, doing);
            assert_eq!(held(&app).unwrap().drag.target(), Some(1));
            move_to(&mut app, PANE, at);
            assert_eq!(held(&app).unwrap().drag.target(), None);
            release(&mut app, PANE, Some(at));
            assert_eq!(ended(&app), Some(End::Outside));
            quiet(&app, &directory);
        }
        // A place unknown, though the last one known was over Doing.
        press_card(&mut app, "Order badges");
        let doing = over(&app, PANE, 1);
        move_to(&mut app, PANE, doing);
        release(&mut app, PANE, None);
        assert_eq!(ended(&app), Some(End::Outside));
        quiet(&app, &directory);
        // Under the threshold: a click, which selected at its press.
        press_card(&mut app, "Order badges");
        let pressed = held(&app).unwrap().drag.at;
        let at = Point::new(pressed.x + 2.0, pressed.y + 1.0);
        move_to(&mut app, PANE, at);
        assert!(!held(&app).unwrap().drag.is_dragging());
        release(&mut app, PANE, Some(at));
        assert_eq!(ended(&app), Some(End::Click));
        quiet(&app, &directory);
        // A release with no card held is no one's.
        release(&mut app, PANE, Some(doing));
        assert_eq!(ended(&app), Some(End::Click), "as it was");
        quiet(&app, &directory);
    }

    /// Escape puts the card down and does nothing else; the release that
    /// follows is no drop, and what was typed after Escape in its batch is
    /// dropped. Each Escape's copy for the app is spent.
    #[test]
    fn escape_puts_the_card_down_and_does_nothing_else() {
        let (directory, mut app) = board();
        let before = on_disk(&directory, STANDUP);
        press_card(&mut app, "Order badges");
        let doing = over(&app, PANE, 1);
        move_to(&mut app, PANE, doing);
        batch(&mut app, &[named(Named::Escape), named(Named::Space)]);
        assert!(held(&app).is_none());
        assert_eq!(ended(&app), Some(End::Escape));
        assert!(app.task_list.copies.is_empty(), "the app's copy is spent");
        assert_eq!(app.task_view(), Some(&Scope::Workspace));
        assert_eq!(app.task_list.layout(), Layout::Board);
        // The button comes up over Doing: nothing.
        release(&mut app, PANE, Some(doing));
        assert_eq!(ended(&app), Some(End::Escape));
        assert_eq!(on_disk(&directory, STANDUP), before);
        assert_eq!(notice(&app), None);
        // Nothing is left to swallow a later key.
        batch(&mut app, &[named(Named::Space)]);
        assert_eq!(
            on_disk(&directory, STANDUP),
            before.replace(BADGES, "- [x] Order badges \u{1f53a} \u{2705} 2026-11-19")
        );
    }

    /// While a card is dragged no key but Escape does anything, and the
    /// keys in the batch of its release are dropped.
    #[test]
    fn keys_do_nothing_while_a_card_is_dragged_or_in_the_batch_that_ends_it() {
        let (directory, mut app) = board();
        let before = on_disk(&directory, STANDUP);
        press_card(&mut app, "Order badges");
        let doing = over(&app, PANE, 1);
        move_to(&mut app, PANE, doing);
        let palette = chord(&app, "palette.commands", "k");
        let undo = undo_key(&app);
        batch(
            &mut app,
            &[
                named(Named::Space),
                letter("b"),
                letter("s"),
                named(Named::Enter),
                named(Named::ArrowDown),
                undo.clone(),
                palette,
            ],
        );
        assert!(held(&app).is_some_and(|held| held.drag.target() == Some(1)));
        assert_eq!(on_disk(&directory, STANDUP), before);
        assert_eq!(app.task_list.layout(), Layout::Board);
        assert!(app.task_list.menu.is_none() && app.palette.is_none());
        assert_eq!(app.task_view(), Some(&Scope::Workspace));
        assert!(
            app.task_list.copies.is_empty(),
            "the chords' copies are spent"
        );
        assert_eq!(selected(&app), "Order badges");
        // The drop, and Space and the undo chord typed in its batch.
        let serial = app.task_list.next_serial();
        pointer_in(
            &mut app,
            serial,
            Pointer::Released {
                at: Some(doing),
                board: PANE,
            },
        );
        in_batch(&mut app, serial, &[named(Named::Space), undo.clone()]);
        let moved = before.replace(BADGES, "- [/] Order badges \u{1f53a}");
        assert_eq!(on_disk(&directory, STANDUP), moved, "moved, and no more");
        assert!(app.task_list.copies.is_empty());
        // The next batch's keys are the board's again.
        batch(&mut app, &[undo]);
        assert_eq!(on_disk(&directory, STANDUP), before);
    }

    /// A key while a card is held but not yet dragged lets go of it and
    /// acts: the pointer then drags nothing.
    #[test]
    fn a_key_before_the_threshold_lets_go_of_the_card_and_acts() {
        let (directory, mut app) = board();
        let before = on_disk(&directory, STANDUP);
        press_card(&mut app, "Order badges");
        // `-` lowers the highest priority, so the key that lets the card
        // go is seen to act in the same batch.
        batch(&mut app, &[letter("-")]);
        assert!(held(&app).is_none());
        assert_eq!(ended(&app), Some(End::Taken));
        assert_eq!(
            on_disk(&directory, STANDUP),
            before.replace(BADGES, "- [ ] Order badges \u{23eb}")
        );
        let doing = over(&app, PANE, 1);
        move_to(&mut app, PANE, doing);
        assert!(held(&app).is_none());
        release(&mut app, PANE, Some(doing));
        assert_eq!(column(&app, "Order badges"), 0);
    }

    /// A card takes a row's clicks: a press selects, on the priority or
    /// the date it opens that menu or the calendar, a right-press opens the
    /// task menu, and a double-click on the description edits it. None of
    /// the presses that open something holds the card, and no click
    /// cycles a box the card does not draw.
    #[test]
    fn a_card_takes_a_rows_clicks_and_none_cycles() {
        let (directory, mut app) = board();
        let before = on_disk(&directory, STANDUP);
        let at = draw(&app, PANE, "Follow up with legal @priya").center();
        let menu = |app: &App| match &app.task_list.menu.as_ref()?.purpose {
            MenuFor::Row { kind, .. } => Some(*kind),
            _ => None,
        };
        // A click in the batch `serial`, then the wrapper's press.
        let click_then_press = |app: &mut App, clicks: &[Click]| {
            let serial = app.task_list.next_serial();
            for click in clicks {
                let _ = app.update(Message::TaskView(Event::Click {
                    serial,
                    click: click.clone(),
                }));
            }
            pointer_in(app, serial, Pointer::Pressed { at, board: PANE });
        };
        let generation = app.task_list.generation;
        let entry = entry(&app, "Follow up with legal @priya");
        // A frame drew the parts of the card each click is on.
        let part = Rectangle::new(at, Size::new(10.0, 10.0));
        for cell in [Cell::Priority, Cell::Due, Cell::Description] {
            draw_cell(&app, entry, cell, part);
        }

        // The priority: its menu, hung for this card, which is selected.
        click_then_press(
            &mut app,
            &[Click::Cell {
                generation,
                entry,
                cell: Cell::Priority,
            }],
        );
        assert_eq!(selected(&app), "Follow up with legal @priya");
        assert_eq!(menu(&app), Some(MenuKind::Priority));
        assert!(
            held(&app).is_none(),
            "a press that opened a menu holds none"
        );
        release(&mut app, PANE, Some(at));
        batch(&mut app, &[named(Named::Escape)]);
        assert!(app.task_list.menu.is_none());
        // The date: the calendar.
        click_then_press(
            &mut app,
            &[Click::Cell {
                generation,
                entry,
                cell: Cell::Due,
            }],
        );
        assert!(app.calendar.is_some());
        assert!(held(&app).is_none());
        let _ = app.update(Message::Calendar(crate::app::calendar::Event::Outside));
        let _ = app.update(Message::Tick);
        assert!(app.calendar.is_none());
        // A right-press: the task menu.
        click(&mut app, Click::RowMenu { generation, entry });
        assert_eq!(menu(&app), Some(MenuKind::Task));
        batch(&mut app, &[named(Named::Escape)]);
        // A double-click on the description: its second press selects,
        // then edits in place, and holds no card.
        click_then_press(
            &mut app,
            &[
                Click::Select { generation, entry },
                Click::Describe { generation, entry },
            ],
        );
        let describe = app.task_list.describe.as_ref().expect("the field");
        assert_eq!(describe.text, "Follow up with legal @priya");
        assert!(held(&app).is_none());
        let instance = describe.instance;
        let _ = app.update(Message::TaskView(Event::Field {
            serial: app.task_list.next_serial(),
            instance,
            event: crate::line_field::LineEvent::Escape,
        }));
        let _ = app.update(Message::Key(Input::Nav(Nav::Escape)));
        assert!(app.task_list.describe.is_none());
        // A click that names a box, which a card does not draw, selects
        // and cycles nothing (the card drawn, as any click on it needs).
        let badges = self::entry(&app, "Order badges");
        draw(&app, PANE, "Order badges");
        click(
            &mut app,
            Click::Cell {
                generation,
                entry: badges,
                cell: Cell::Box,
            },
        );
        assert_eq!(selected(&app), "Order badges");
        assert_eq!(on_disk(&directory, STANDUP), before);
        assert_eq!(notice(&app), None);
    }

    /// Only the card this press's own click selected is held: a press no
    /// click came with, one whose click was another batch's or another
    /// listing's, and one on the list hold nothing.
    #[test]
    fn a_press_that_selected_no_card_holds_none() {
        let (_directory, mut app) = board();
        let at = draw(&app, PANE, "Order badges").center();
        // A scrollbar, a column's ground: no card's click came first.
        pointer(&mut app, Pointer::Pressed { at, board: PANE });
        assert!(held(&app).is_none());
        move_to(&mut app, PANE, Point::new(at.x + 300.0, at.y));
        release(&mut app, PANE, Some(at));
        assert_eq!(ended(&app), None);
        // The click was the batch before's.
        let serial = app.task_list.next_serial();
        select_in(&mut app, serial, "Order badges");
        pointer(&mut app, Pointer::Pressed { at, board: PANE });
        assert!(held(&app).is_none());
        // A click of a listing since built again selects nothing.
        let generation = app.task_list.generation;
        let entry = entry(&app, "Order badges");
        let serial = app.task_list.next_serial();
        let _ = app.update(Message::TaskView(Event::Click {
            serial,
            click: Click::Select {
                generation: generation - 1,
                entry,
            },
        }));
        pointer_in(&mut app, serial, Pointer::Pressed { at, board: PANE });
        assert!(held(&app).is_none());
        // The same press with its own click holds the card.
        press_at(&mut app, PANE, "Order badges", at);
        assert!(held(&app).is_some());
        release(&mut app, PANE, Some(at));
        // On the list a row's click holds nothing.
        batch(&mut app, &[letter("b")]);
        assert_eq!(app.task_list.layout(), Layout::List);
        let entry = self::entry(&app, "Order badges");
        app.task_list.drawn.borrow_mut().push((
            Control::Row(entry),
            Rectangle::new(Point::new(at.x - 50.0, at.y - 20.0), Size::new(100.0, 40.0)),
        ));
        press_at(&mut app, PANE, "Order badges", at);
        assert_eq!(selected(&app), "Order badges");
        assert!(held(&app).is_none());
    }

    /// The card's click is tested against the batch's one cursor, so a
    /// press that went down on one card and was over another by the end
    /// of its batch clicks the second: the card is taken only when the
    /// button went down where the card clicked showed. A card not known
    /// to be drawn is never taken.
    #[test]
    fn a_press_takes_a_card_only_where_the_button_went_down_on_it() {
        let (directory, mut app) = board();
        let before = on_disk(&directory, STANDUP);
        let badges = draw(&app, PANE, "Order badges");
        let date = draw(&app, PANE, "Fix the date");
        assert!(!date.contains(badges.center()));
        // Down on Order badges, over Fix the date when the click was read.
        press_at(&mut app, PANE, "Fix the date", badges.center());
        assert_eq!(selected(&app), "Fix the date", "the click still selects");
        assert!(held(&app).is_none());
        // Carried on to Done and let go: no card was taken, none moves.
        let done = over(&app, PANE, 2);
        move_to(&mut app, PANE, done);
        release(&mut app, PANE, Some(done));
        assert_eq!(ended(&app), None);
        assert_eq!(on_disk(&directory, STANDUP), before);
        assert_eq!(column(&app, "Fix the date"), 0);
        assert_eq!(column(&app, "Order badges"), 0);
        // Just outside the card clicked, by a pixel: no.
        let outside = Point::new(date.x + date.width + 1.0, date.center_y());
        press_at(&mut app, PANE, "Fix the date", outside);
        assert!(held(&app).is_none());
        // Inside it, at its corner: taken.
        let corner = Point::new(date.x + 1.0, date.y + 1.0);
        press_at(&mut app, PANE, "Fix the date", corner);
        assert!(held(&app).is_some_and(|held| held.drag.key.source.contains("Fix the date")));
        release(&mut app, PANE, Some(corner));
        // Where no card is known to be drawn (a listing built again, not
        // yet shown), none is taken.
        undraw(&app);
        press_at(&mut app, PANE, "Fix the date", date.center());
        assert_eq!(selected(&app), "Fix the date");
        assert!(held(&app).is_none());
        assert_eq!(on_disk(&directory, STANDUP), before);
    }

    /// The record a click leaves is good for one report: a second press
    /// in the batch, whose own click was refused or which had none, takes
    /// no card, and what it drags writes nothing.
    #[test]
    fn a_second_press_in_a_batch_takes_no_card() {
        let (directory, mut app) = board();
        let before = on_disk(&directory, STANDUP);
        let badges = draw(&app, PANE, "Order badges").center();
        let doing = over(&app, PANE, 1);
        for clicked_again in [true, false] {
            // Pressed and let go, then pressed again, in one batch.
            let serial = press_at(&mut app, PANE, "Order badges", badges);
            assert!(held(&app).is_some());
            let up = Pointer::Released {
                at: Some(badges),
                board: PANE,
            };
            pointer_in(&mut app, serial, up);
            assert!(held(&app).is_none());
            if clicked_again {
                // The second press's click is refused: its batch stopped.
                select_in(&mut app, serial, "Order badges");
            }
            let down = Pointer::Pressed {
                at: badges,
                board: PANE,
            };
            pointer_in(&mut app, serial, down);
            assert!(held(&app).is_none(), "the first press's click is spent");
            move_to(&mut app, PANE, doing);
            release(&mut app, PANE, Some(doing));
            assert_eq!(ended(&app), Some(End::Click), "the first press's end");
            assert_eq!(on_disk(&directory, STANDUP), before);
            assert_eq!(column(&app, "Order badges"), 0);
        }
        // A click on a card and then a click on something else in its
        // batch: the report after takes up neither.
        let serial = app.task_list.next_serial();
        select_in(&mut app, serial, "Order badges");
        let _ = app.update(Message::TaskView(Event::Click {
            serial,
            click: Click::Control(Control::HideOld),
        }));
        let down = Pointer::Pressed {
            at: badges,
            board: PANE,
        };
        pointer_in(&mut app, serial, down);
        assert!(held(&app).is_none());
    }

    /// The watcher builds the listing again under a card dragged: the
    /// card stays on its task when its line moved, and the drop writes
    /// that line.
    #[test]
    fn a_rebuild_during_a_drag_keeps_the_card_on_its_task() {
        let (directory, mut app) = board();
        let before = on_disk(&directory, STANDUP);
        press_card(&mut app, "Order badges");
        let doing = over(&app, PANE, 1);
        move_to(&mut app, PANE, doing);
        let was = (held(&app).unwrap().entry, app.task_list.generation);
        // Two tasks written above it, from outside.
        let theirs = before.replace(
            "# Standup\n\n",
            "# Standup\n\n- [ ] Aardvark first \u{1f53a}\n- [/] Bring the cables\n",
        );
        write(&directory, STANDUP, &theirs);
        refresh(&mut app);
        let card = held(&app).expect("still held");
        assert_ne!(
            app.task_list.generation, was.1,
            "the listing was built again"
        );
        assert_eq!(card.drag.key.line, 6);
        assert_eq!(card.entry, entry(&app, "Order badges"));
        assert_ne!(card.entry, was.0, "another card stands where it stood");
        assert_eq!(card.drag.target(), Some(1));
        assert_eq!(app.dragged_card(), Some(card.entry));
        release(&mut app, PANE, Some(doing));
        assert_eq!(
            on_disk(&directory, STANDUP),
            theirs.replace(BADGES, "- [/] Order badges \u{1f53a}")
        );
        assert_eq!(
            notice(&app).as_deref(),
            Some("Moved to Doing \u{b7} wrote line 7 of Work/Meetings/Standup.md")
        );
    }

    /// A task that is gone, or that cannot be told from another, ends the
    /// drag with nothing written; one whose status changed under it has
    /// its new column for its own.
    #[test]
    fn a_rebuild_that_loses_the_task_ends_the_drag_cleanly() {
        let (directory, mut app) = board();
        let before = on_disk(&directory, STANDUP);
        let doing = over(&app, PANE, 1);
        // Deleted from outside.
        press_card(&mut app, "Order badges");
        move_to(&mut app, PANE, doing);
        let theirs = before.replace(&format!("{BADGES}\n"), "");
        write(&directory, STANDUP, &theirs);
        refresh(&mut app);
        assert!(held(&app).is_none());
        assert_eq!(ended(&app), Some(End::Gone));
        assert!(app.card_ghost().is_none());
        release(&mut app, PANE, Some(doing));
        assert_eq!(on_disk(&directory, STANDUP), theirs);
        assert_eq!(notice(&app), None);

        // Rewritten from outside: no task reads as the one held did.
        press_card(&mut app, "Ping finance @SAM");
        move_to(&mut app, PANE, doing);
        let theirs = theirs.replace("Ping finance", "Ping accounts");
        write(&directory, STANDUP, &theirs);
        refresh(&mut app);
        assert_eq!(ended(&app), Some(End::Gone));
        release(&mut app, PANE, Some(doing));
        assert_eq!(on_disk(&directory, STANDUP), theirs);

        // Two lines that read alike: when one goes and the other is not
        // on the held one's line, which is left cannot be told.
        let twins = format!("{theirs}- [ ] Call the venue\n\n- [ ] Call the venue\n");
        write(&directory, STANDUP, &twins);
        refresh(&mut app);
        let listing = &app.task_list.listing;
        let first = entry(&app, "Call the venue");
        let line = listing.record(first).unwrap().line;
        press_card(&mut app, "Call the venue");
        move_to(&mut app, PANE, doing);
        assert_eq!(held(&app).unwrap().drag.key.line, line);
        let one = format!("{theirs}\n\n- [ ] Call the venue\n");
        write(&directory, STANDUP, &one);
        refresh(&mut app);
        assert_eq!(ended(&app), Some(End::Gone));
        assert!(held(&app).is_none());
        release(&mut app, PANE, Some(doing));
        assert_eq!(on_disk(&directory, STANDUP), one);

        // Marked doing from outside while it is dragged over Doing: that
        // column is its own now, and a drop there writes nothing.
        press_card(&mut app, "Follow up with legal @priya");
        move_to(&mut app, PANE, doing);
        assert_eq!(held(&app).unwrap().drag.target(), Some(1));
        let theirs = one.replace("- [ ] Follow up", "- [/] Follow up");
        write(&directory, STANDUP, &theirs);
        refresh(&mut app);
        // Its line reads otherwise now, so it is no longer the task held.
        assert_eq!(ended(&app), Some(End::Gone));
        release(&mut app, PANE, Some(doing));
        assert_eq!(on_disk(&directory, STANDUP), theirs);
    }

    /// A task whose line changed on disk before the list read it again is
    /// refused at the drop with the list's message.
    #[test]
    fn a_stale_card_is_refused_at_the_drop() {
        let (directory, mut app) = board();
        let before = on_disk(&directory, STANDUP);
        let theirs = before.replace("Order badges", "Order lanyards");
        write(&directory, STANDUP, &theirs);
        drag(&mut app, "Order badges", 1);
        assert_eq!(ended(&app), Some(End::Drop(1)));
        assert_eq!(on_disk(&directory, STANDUP), theirs);
        assert_eq!(notice(&app).as_deref(), Some(CHANGED));
        assert_eq!(app.banner, None, "said once, in the message");
        assert_eq!(column(&app, "Order lanyards"), 0);
    }

    /// The pointer leaving the window, the window losing the keyboard, a
    /// click in the view, and anything that takes the board from under the
    /// card each end the drag with nothing written.
    #[test]
    fn what_takes_the_pointer_or_the_board_ends_the_drag() {
        let (directory, mut app) = board();
        let before = on_disk(&directory, STANDUP);
        let doing = over(&app, PANE, 1);
        let lift = |app: &mut App| {
            press_card(app, "Order badges");
            move_to(app, PANE, doing);
            assert!(held(app).is_some_and(|held| held.drag.is_dragging()));
        };
        let down = |app: &mut App, end: End| {
            assert!(held(app).is_none(), "{end:?}");
            assert_eq!(ended(app), Some(end));
            release(app, PANE, Some(doing));
            assert_eq!(ended(app), Some(end), "the release is no one's");
        };
        lift(&mut app);
        pointer(&mut app, Pointer::Left);
        down(&mut app, End::PointerLeft);
        lift(&mut app);
        pointer(&mut app, Pointer::Blurred);
        down(&mut app, End::Blur);
        // A click on a control lets go of the card, and does no more.
        lift(&mut app);
        control(&mut app, Control::HideOld);
        assert!(app.task_filters(&Scope::Workspace).hide_old, "not pressed");
        down(&mut app, End::Taken);
        // A right-press on another card: no menu.
        lift(&mut app);
        let generation = app.task_list.generation;
        let other = entry(&app, "Fix the date");
        click(
            &mut app,
            Click::RowMenu {
                generation,
                entry: other,
            },
        );
        assert!(app.task_list.menu.is_none());
        assert_eq!(selected(&app), "Order badges");
        down(&mut app, End::Taken);
        // The palette, opened from the menu bar.
        lift(&mut app);
        let _ = app.dispatch(Command::Run(CommandId::CommandPalette));
        let _ = app.update(Message::Tick);
        assert!(app.palette.is_some());
        down(&mut app, End::Taken);
        let _ = app.update(Message::PaletteClose);
        assert!(app.palette.is_none() && app.task_view_has_keys());
        // The list shown, from the menu bar.
        lift(&mut app);
        let _ = app.dispatch(Command::Run(CommandId::ToggleTaskBoard));
        let _ = app.update(Message::Tick);
        assert_eq!(app.task_list.layout(), Layout::List);
        assert!(held(&app).is_none());
        assert_eq!(ended(&app), Some(End::Taken));
        let _ = app.dispatch(Command::Run(CommandId::ToggleTaskBoard));
        let _ = app.update(Message::Tick);
        // Back: the view leaves the pane.
        lift(&mut app);
        let roadmap = (app.model().unwrap().notes.iter())
            .find(|note| note.title == "Roadmap")
            .unwrap()
            .id;
        let _ = app.process_core(Op::OpenNote {
            note: Some(roadmap),
        });
        let _ = app.update(Message::Tick);
        assert_eq!(app.task_view(), None);
        assert!(held(&app).is_none());
        assert_eq!(on_disk(&directory, STANDUP), before);
        assert_eq!(notice(&app), None);
    }

    /// A second press with a card still held (its release never came)
    /// holds the card it is on, not the old one.
    #[test]
    fn a_press_lets_go_of_a_card_whose_release_never_came() {
        let (directory, mut app) = board();
        let before = on_disk(&directory, STANDUP);
        press_card(&mut app, "Order badges");
        let doing = over(&app, PANE, 1);
        move_to(&mut app, PANE, doing);
        // The next click comes with the card in the air: it lets go of it
        // and selects nothing.
        press_card(&mut app, "Fix the date");
        assert!(held(&app).is_none());
        assert_eq!(ended(&app), Some(End::Taken));
        assert_eq!(selected(&app), "Order badges");
        // The one after is a press like any other.
        press_card(&mut app, "Fix the date");
        assert_eq!(selected(&app), "Fix the date");
        assert!(held(&app).is_some_and(|held| held.drag.key.source.contains("Fix the date")));
        release(&mut app, PANE, Some(doing));
        assert_eq!(ended(&app), Some(End::Click));
        assert_eq!(on_disk(&directory, STANDUP), before);
    }

    /// Near a side of a pane the board is wider than, the board scrolls
    /// under the card, as far as it goes, and the target follows.
    #[test]
    fn the_board_scrolls_sideways_under_a_card_near_an_edge() {
        let (directory, mut app) = board_in(NARROW);
        let before = on_disk(&directory, STANDUP);
        let frame = Frame::of(NARROW.size());
        let reach = frame.reach();
        assert!(reach > 200.0, "{frame:?}");
        let tick = Duration::from_millis(25);
        let middle = NARROW.y + 200.0;
        // Held but not dragged, nothing scrolls.
        press_card_in(&mut app, NARROW, "Order badges");
        let _ = app.card_drag_scroll(tick);
        assert_eq!(app.task_list.board.x, 0.0);
        // In the middle of the pane, nothing scrolls.
        move_to(&mut app, NARROW, Point::new(NARROW.x + 300.0, middle));
        let _ = app.card_drag_scroll(tick);
        assert_eq!(app.task_list.board.x, 0.0);
        // At the right side it scrolls, and what is under the pointer
        // changes with it: the third column, then the last.
        let right = Point::new(NARROW.x + NARROW.width - 20.0, middle);
        move_to(&mut app, NARROW, right);
        assert_eq!(held(&app).unwrap().drag.target(), Some(2));
        let _ = app.card_drag_scroll(tick);
        let x = app.task_list.board.x;
        assert!(x > 10.0 && x <= 22.5, "{x}");
        for _ in 0..40 {
            let _ = app.card_drag_scroll(tick);
        }
        assert_eq!(app.task_list.board.x, reach, "as far as the board goes");
        assert_eq!(held(&app).unwrap().drag.target(), Some(3));
        // The app's tick scrolls by the time since the last: the first
        // only starts the clock.
        let left = Point::new(NARROW.x + 20.0, middle);
        move_to(&mut app, NARROW, left);
        let _ = app.card_drag_tick();
        assert_eq!(app.task_list.board.x, reach);
        std::thread::sleep(Duration::from_millis(5));
        let _ = app.card_drag_tick();
        assert!(app.task_list.board.x < reach);
        for _ in 0..40 {
            let _ = app.card_drag_scroll(tick);
        }
        assert_eq!(app.task_list.board.x, 0.0);
        assert_eq!(held(&app).unwrap().drag.target(), None, "its own column");
        // Dropped on the last column, scrolled to.
        move_to(&mut app, NARROW, right);
        for _ in 0..40 {
            let _ = app.card_drag_scroll(tick);
        }
        release(&mut app, NARROW, Some(right));
        assert_eq!(ended(&app), Some(End::Drop(3)));
        assert_eq!(
            on_disk(&directory, STANDUP),
            before.replace(BADGES, "- [-] Order badges \u{1f53a} \u{274c} 2026-11-19")
        );
        // With no card held the tick does nothing.
        let x = app.task_list.board.x;
        let _ = app.card_drag_tick();
        let _ = app.card_drag_scroll(tick);
        assert_eq!(app.task_list.board.x, x);
        // A pane that holds the four columns never scrolls.
        let size = Size::new(1000.0, 600.0);
        assert_eq!(Frame::of(size).reach(), 0.0);
    }

    /// Escape in the batch of the press itself, which the view's gate
    /// would drop as typed after a press, still puts the card down, held
    /// or already dragged, and its one credit is spent.
    #[test]
    fn escape_in_the_batch_of_the_press_puts_the_card_down() {
        let (directory, mut app) = board();
        let before = on_disk(&directory, STANDUP);
        let doing = over(&app, PANE, 1);
        for dragged in [true, false] {
            let serial = press_card_in(&mut app, PANE, "Order badges");
            if dragged {
                let moved = Pointer::Moved {
                    at: doing,
                    board: PANE,
                };
                pointer_in(&mut app, serial, moved);
            }
            let card = held(&app).expect("held");
            assert_eq!(card.drag.is_dragging(), dragged);
            key_after_press(&mut app, serial, named(Named::Escape));
            assert!(held(&app).is_none(), "dragged: {dragged}");
            assert_eq!(ended(&app), Some(End::Escape));
            assert!(app.task_list.copies.is_empty(), "one credit, spent");
            assert!(app.task_list.stopped, "the batch stays stopped");
            // What follows it in the batch is dropped, as after any press.
            key_after_press(&mut app, serial, named(Named::Space));
            // The pointer goes on and the button comes up over Doing.
            move_to(&mut app, PANE, doing);
            assert!(held(&app).is_none());
            release(&mut app, PANE, Some(doing));
            assert_eq!(ended(&app), Some(End::Escape));
            assert_eq!(on_disk(&directory, STANDUP), before);
            assert_eq!(notice(&app), None);
            assert_eq!(app.task_view(), Some(&Scope::Workspace));
        }
        // No credit is left to swallow an Escape of the app's own.
        batch(&mut app, &[letter("s")]);
        assert!(app.task_list.menu.is_some());
        batch(&mut app, &[named(Named::Escape)]);
        assert!(app.task_list.menu.is_none());
    }

    /// Whatever ends a card being dragged stops the rest of its batch: a
    /// key typed after the pointer left, the window blurred or the
    /// press's place was doubted does nothing, and the next batch's keys
    /// are the board's again. In the batch of the press too, and no tick
    /// scrolls the board after.
    #[test]
    fn a_cancel_of_a_dragged_card_stops_the_rest_of_its_batch() {
        let (directory, mut app) = board_in(NARROW);
        let before = on_disk(&directory, STANDUP);
        let edge = Point::new(NARROW.x + NARROW.width - 20.0, NARROW.y + 200.0);
        let tick = Duration::from_millis(25);
        for (gone, end) in [
            (Pointer::Left, End::PointerLeft),
            (Pointer::Blurred, End::Blur),
            (Pointer::Doubted, End::Taken),
            // Another button pressed with the first still down.
            (Pointer::Interrupted, End::Taken),
        ] {
            // In a batch after the press.
            press_card_in(&mut app, NARROW, "Order badges");
            move_to(&mut app, NARROW, edge);
            assert!(held(&app).is_some_and(|held| held.drag.is_dragging()));
            let serial = app.task_list.next_serial();
            pointer_in(&mut app, serial, gone);
            assert!(held(&app).is_none());
            assert_eq!(ended(&app), Some(end));
            in_batch(&mut app, serial, &[named(Named::Space), letter("b")]);
            assert_eq!(on_disk(&directory, STANDUP), before, "{end:?}");
            assert_eq!(app.task_list.layout(), Layout::Board);
            // In the batch of the press: the card is put down all the
            // same, the pointer's return takes nothing up, and the board
            // stays where it is.
            let serial = press_card_in(&mut app, NARROW, "Order badges");
            let moved = Pointer::Moved {
                at: edge,
                board: NARROW,
            };
            pointer_in(&mut app, serial, moved);
            assert!(held(&app).is_some_and(|held| held.drag.is_dragging()));
            pointer_in(&mut app, serial, gone);
            assert!(held(&app).is_none());
            assert_eq!(ended(&app), Some(end));
            key_after_press(&mut app, serial, named(Named::Space));
            move_to(&mut app, NARROW, edge);
            let _ = app.card_drag_scroll(tick);
            let _ = app.card_drag_tick();
            assert_eq!(app.task_list.board.x, 0.0, "{end:?}");
            release(&mut app, NARROW, Some(edge));
            assert_eq!(ended(&app), Some(end));
            assert_eq!(on_disk(&directory, STANDUP), before, "{end:?}");
        }
        // A card held but not yet dragged, let go: its batch goes on.
        press_card_in(&mut app, NARROW, "Order badges");
        let serial = app.task_list.next_serial();
        pointer_in(&mut app, serial, Pointer::Left);
        assert_eq!(ended(&app), Some(End::PointerLeft));
        assert!(!app.task_list.stopped);
        // The next batch's keys are the board's.
        batch(&mut app, &[named(Named::Space)]);
        assert_ne!(on_disk(&directory, STANDUP), before);
    }

    /// Another scope shown in the pane ends the drag before anything of
    /// its listing is looked at, though the task be in it too.
    #[test]
    fn another_scope_ends_the_drag_though_its_task_is_listed_there() {
        let (directory, mut app) = board();
        let before = on_disk(&directory, STANDUP);
        let group = Scope::Group(RelPath::new("Work/Meetings").unwrap());
        let _ = app.dispatch(Command::ShowTasks(group.clone()));
        let _ = app.update(Message::Tick);
        batch(&mut app, &[letter("b")]);
        assert_eq!(app.task_view(), Some(&group));
        assert_eq!(app.task_list.layout(), Layout::Board);
        press_card(&mut app, "Order badges");
        let doing = over(&app, PANE, 1);
        move_to(&mut app, PANE, doing);
        assert!(held(&app).is_some_and(|held| held.drag.target() == Some(1)));
        // The workspace's board, which lists Order badges too.
        let _ = app.dispatch(Command::ShowTasks(Scope::Workspace));
        let _ = app.update(Message::Tick);
        assert_eq!(app.task_view(), Some(&Scope::Workspace));
        assert_eq!(app.task_list.layout(), Layout::Board);
        assert_eq!(column(&app, "Order badges"), 0);
        assert!(held(&app).is_none());
        assert_eq!(ended(&app), Some(End::Taken));
        assert!(app.card_ghost().is_none());
        release(&mut app, PANE, Some(doing));
        assert_eq!(on_disk(&directory, STANDUP), before);
        assert_eq!(notice(&app), None);
        assert_eq!(column(&app, "Order badges"), 0);
        // Back to the group's board: a new press is a new gesture.
        let _ = app.dispatch(Command::ShowTasks(group));
        let _ = app.update(Message::Tick);
        assert!(held(&app).is_none());
    }

    /// The column lit is the column a release writes: the target is read
    /// again when the board is scrolled sideways under a still pointer
    /// and when the pane changes, and the margin outside the first and
    /// the last column is no column.
    #[test]
    fn the_target_follows_the_board_and_the_pane_under_a_still_pointer() {
        let (directory, mut app) = board_in(NARROW);
        let before = on_disk(&directory, STANDUP);
        press_card_in(&mut app, NARROW, "Order badges");
        let at = over(&app, NARROW, 1);
        move_to(&mut app, NARROW, at);
        assert_eq!(held(&app).unwrap().drag.target(), Some(1));
        // The wheel scrolls the board one column along: Done is under
        // the pointer, and lit, with no pointer report between.
        let _ = app.update(Message::TaskView(Event::BoardScrolled {
            column: None,
            offset: 210.0,
        }));
        assert_eq!(app.task_list.board.x, 210.0);
        assert_eq!(held(&app).unwrap().drag.target(), Some(2));
        // The pane moves under the pointer (a column of the browser
        // resized): told by the wrapper as motion to the same place.
        let shifted = Rectangle {
            x: NARROW.x + 210.0,
            ..NARROW
        };
        move_to(&mut app, shifted, at);
        assert_eq!(
            held(&app).unwrap().drag.target(),
            Some(1),
            "Doing, in the pane where it is now"
        );
        move_to(&mut app, NARROW, at);
        assert_eq!(held(&app).unwrap().drag.target(), Some(2));
        // Let go there: what was lit is what is written.
        release(&mut app, NARROW, Some(at));
        assert_eq!(ended(&app), Some(End::Drop(2)));
        assert_eq!(
            on_disk(&directory, STANDUP),
            before.replace(BADGES, "- [x] Order badges \u{1f53a} \u{2705} 2026-11-19")
        );
        let undo = undo_key(&app);
        batch(&mut app, &[undo]);
        assert_eq!(on_disk(&directory, STANDUP), before);
        // The margin left of Open, inside the pane, is no column: a card
        // of Doing let go there moves nowhere.
        let _ = app.update(Message::TaskView(Event::BoardScrolled {
            column: None,
            offset: 0.0,
        }));
        press_card_in(&mut app, NARROW, "Review the budget @sam");
        let open = app.lanes_in(NARROW).columns[0];
        let inside = Point::new(open.x + 2.0, open.y + 200.0);
        let margin = Point::new(open.x - 3.0, open.y + 200.0);
        assert!(NARROW.contains(margin));
        move_to(&mut app, NARROW, inside);
        assert_eq!(held(&app).unwrap().drag.target(), Some(0));
        move_to(&mut app, NARROW, margin);
        assert_eq!(held(&app).unwrap().drag.target(), None);
        release(&mut app, NARROW, Some(margin));
        assert_eq!(ended(&app), Some(End::Outside));
        assert_eq!(on_disk(&directory, STANDUP), before);
    }

    /// A task with a twin in its note is kept only while every line that
    /// reads as it does stands where it stood: when the first of two goes
    /// and its twin comes to stand on its line, the line proves nothing,
    /// and the drag ends with nothing written.
    #[test]
    fn a_twin_come_to_stand_on_the_held_tasks_line_ends_the_drag() {
        let (directory, mut app) = board();
        let before = on_disk(&directory, STANDUP);
        let twins = format!("{before}- [ ] Call the venue\n- [ ] Call the venue\n");
        write(&directory, STANDUP, &twins);
        refresh(&mut app);
        let doing = over(&app, PANE, 1);
        let first = entry(&app, "Call the venue");
        let line = app.task_list.listing.record(first).unwrap().line;
        press_card(&mut app, "Call the venue");
        move_to(&mut app, PANE, doing);
        assert_eq!(held(&app).unwrap().drag.key.line, line);
        assert!(held(&app).unwrap().target.twinned.is_some());
        // Another note written from outside: this one's tasks read as
        // they did, and the card is still its task's.
        let roadmap = on_disk(&directory, "Work/Planning/Roadmap.md");
        write(
            &directory,
            "Work/Planning/Roadmap.md",
            &format!("{roadmap}- [ ] Print the agenda\n"),
        );
        let was = app.task_list.generation;
        refresh(&mut app);
        assert_ne!(app.task_list.generation, was, "built again");
        let card = held(&app).expect("still held");
        assert_eq!((card.drag.key.line, card.drag.target()), (line, Some(1)));
        assert_eq!(card.entry, entry(&app, "Call the venue"));
        // A task written under the two from outside: both stand where
        // they stood, but their note's tasks no longer read as they did
        // at the pickup, and no line then proves which of the two is
        // which (ring 2's review, astra 1).
        let more = format!("{twins}- [ ] Print the agenda\n");
        write(&directory, STANDUP, &more);
        refresh(&mut app);
        assert!(held(&app).is_none());
        assert_eq!(ended(&app), Some(End::Gone));
        release(&mut app, PANE, Some(doing));
        assert_eq!(on_disk(&directory, STANDUP), more);
        assert_eq!(notice(&app), None);
        // Picked up again, and the first of the two deleted from outside:
        // the other stands on the held task's line now, reading as it did.
        press_card(&mut app, "Call the venue");
        move_to(&mut app, PANE, doing);
        assert_eq!(held(&app).unwrap().drag.key.line, line);
        let one = format!("{before}- [ ] Call the venue\n- [ ] Print the agenda\n");
        write(&directory, STANDUP, &one);
        refresh(&mut app);
        let listing = &app.task_list.listing;
        let left = entry(&app, "Call the venue");
        assert_eq!(listing.record(left).unwrap().line, line, "on its line");
        assert!(held(&app).is_none());
        assert_eq!(ended(&app), Some(End::Gone));
        release(&mut app, PANE, Some(doing));
        assert_eq!(on_disk(&directory, STANDUP), one);
        assert_eq!(notice(&app), None);
        assert_eq!(column(&app, "Call the venue"), 0);
        // A task that was alone and has a twin now cannot be told from
        // it either, though one stands on its line.
        press_card(&mut app, "Call the venue");
        move_to(&mut app, PANE, doing);
        assert_eq!(held(&app).unwrap().target.twinned, None);
        write(&directory, STANDUP, &more);
        refresh(&mut app);
        assert!(held(&app).is_none());
        assert_eq!(ended(&app), Some(End::Gone));
        release(&mut app, PANE, Some(doing));
        assert_eq!(on_disk(&directory, STANDUP), more);
    }

    /// Ring 2's review (astra 1, and the judge's 3): a card picked up
    /// beside a twin is the task listed at the press, to the release. The
    /// twins are told apart as the writer tells them, without the byte
    /// order mark of a first line, so the first of two deleted from
    /// outside, its twin left on line one behind the mark, ends the drag:
    /// the survivor is never taken for a task picked up alone, and never
    /// written.
    #[test]
    fn a_twin_behind_a_byte_order_mark_is_never_dropped_for_the_task_held() {
        let (directory, mut app) = board();
        let rest = on_disk(&directory, STANDUP);
        let twins = format!("\u{feff}- [ ] Call the venue\n- [ ] Call the venue\n{rest}");
        write(&directory, STANDUP, &twins);
        refresh(&mut app);
        let doing = over(&app, PANE, 1);
        let first = entry(&app, "Call the venue");
        assert_eq!(app.task_list.listing.record(first).unwrap().line, 0);
        press_card(&mut app, "Call the venue");
        move_to(&mut app, PANE, doing);
        let card = held(&app).expect("held");
        assert_eq!((card.drag.key.line, card.drag.target()), (0, Some(1)));
        assert_eq!(
            card.target.twinned,
            app.entry_task(first).unwrap().target.twinned
        );
        assert!(card.target.twinned.is_some(), "twins, mark or no mark");
        assert_eq!(app.twin_lines(&card.drag.key), [0, 1]);
        // The first deleted from outside, the mark kept: the survivor is
        // on line one now, and reads as the task held did, mark and all.
        let one = format!("\u{feff}- [ ] Call the venue\n{rest}");
        write(&directory, STANDUP, &one);
        refresh(&mut app);
        let left = entry(&app, "Call the venue");
        let record = app.task_list.listing.record(left).unwrap();
        assert_eq!((record.line, column(&app, "Call the venue")), (0, 0));
        assert!(held(&app).is_none(), "the survivor is another task");
        assert_eq!(ended(&app), Some(End::Gone));
        release(&mut app, PANE, Some(doing));
        assert_eq!(on_disk(&directory, STANDUP), one);
        assert_eq!(notice(&app), None);
    }

    /// Ring 2's review (astra 1): two twins that change places with what
    /// stands between them leave every line that reads as they do where
    /// it stood, and the note's task print changed. The drag ends; before,
    /// it went on, and the drop wrote whichever stood on the line.
    #[test]
    fn twins_that_changed_places_end_the_drag_though_their_lines_stand() {
        let (directory, mut app) = board();
        let rest = on_disk(&directory, STANDUP);
        let twins = format!(
            "{rest}- [ ] Call the venue\n- [ ] Print the agenda\n\
             - [ ] Call the venue\n- [ ] Book the caterer\n"
        );
        write(&directory, STANDUP, &twins);
        refresh(&mut app);
        let doing = over(&app, PANE, 1);
        let first = entry(&app, "Call the venue");
        let line = app.task_list.listing.record(first).unwrap().line;
        press_card(&mut app, "Call the venue");
        move_to(&mut app, PANE, doing);
        let card = held(&app).expect("held");
        assert_eq!(card.drag.key.line, line);
        let picked = card.target.clone();
        assert!(picked.twinned.is_some());
        assert_eq!(app.twin_lines(&card.drag.key), [line, line + 2]);
        // The two sections exchanged from outside: each twin with the
        // task under it.
        let swapped = format!(
            "{rest}- [ ] Call the venue\n- [ ] Book the caterer\n\
             - [ ] Call the venue\n- [ ] Print the agenda\n"
        );
        write(&directory, STANDUP, &swapped);
        refresh(&mut app);
        let key = RowKey {
            note: picked.note,
            line,
            source: picked.expect.clone(),
        };
        assert_eq!(app.twin_lines(&key), [line, line + 2], "where they stood");
        assert!(held(&app).is_none());
        assert_eq!(ended(&app), Some(End::Gone));
        release(&mut app, PANE, Some(doing));
        assert_eq!(on_disk(&directory, STANDUP), swapped);
        assert_eq!(notice(&app), None);

        // Picked up again and nothing changed: the drop writes the twin
        // held, on its own line, as the task it was listed as.
        press_card(&mut app, "Call the venue");
        move_to(&mut app, PANE, doing);
        let picked = held(&app).unwrap().target.clone();
        assert_eq!(picked.line, line);
        assert_ne!(picked.twinned, None);
        release(&mut app, PANE, Some(doing));
        assert_eq!(ended(&app), Some(End::Drop(1)));
        assert_eq!(
            on_disk(&directory, STANDUP),
            format!(
                "{rest}- [/] Call the venue\n- [ ] Book the caterer\n\
                 - [ ] Call the venue\n- [ ] Print the agenda\n"
            )
        );
    }

    /// The release writes the task as it was picked up, with the print of
    /// its note as listed then: a twin deleted from outside after the last
    /// rebuild is refused at the drop by that print, and the survivor on
    /// the held task's line is left as it is.
    #[test]
    fn the_drop_writes_the_target_taken_at_the_press() {
        let (directory, mut app) = board();
        let rest = on_disk(&directory, STANDUP);
        let twins = format!("{rest}- [ ] Call the venue\n- [ ] Call the venue\n");
        write(&directory, STANDUP, &twins);
        refresh(&mut app);
        let doing = over(&app, PANE, 1);
        let first = entry(&app, "Call the venue");
        let listed = app.entry_task(first).unwrap().target;
        press_card(&mut app, "Call the venue");
        move_to(&mut app, PANE, doing);
        assert_eq!(held(&app).unwrap().target, listed);
        // The first deleted on disk, and the list not yet built again.
        let one = format!("{rest}- [ ] Call the venue\n");
        write(&directory, STANDUP, &one);
        release(&mut app, PANE, Some(doing));
        assert_eq!(ended(&app), Some(End::Drop(1)));
        assert_eq!(on_disk(&directory, STANDUP), one);
        assert_eq!(notice(&app).as_deref(), Some(CHANGED));

        // It is the gesture's own target the release writes, not one read
        // from the listing then: holding a print no note has, a drop on a
        // listing that would write is refused.
        write(&directory, STANDUP, &twins);
        refresh(&mut app);
        press_card(&mut app, "Call the venue");
        move_to(&mut app, PANE, doing);
        let held = app.task_list.board.drag.as_mut().expect("held");
        assert_eq!(held.target, listed);
        held.target.twinned = Some(wren_core::task_write::TasksPrint::of_source(""));
        release(&mut app, PANE, Some(doing));
        assert_eq!(ended(&app), Some(End::Drop(1)));
        assert_eq!(on_disk(&directory, STANDUP), twins);
        assert_eq!(notice(&app).as_deref(), Some(CHANGED));
    }

    /// The card is taken only by the part of it that could be pressed:
    /// not by the part scrolled under its column's head, not past the
    /// pane's side, and not by its priority or its date, though the click
    /// was read on its face by the end of the batch. Its ghost is the
    /// whole card's size all the same.
    #[test]
    fn a_press_on_what_hides_a_card_or_on_its_cells_takes_no_card() {
        // Open's cards scrolled 40 up: the first is half under the head.
        let (directory, mut app) = board_in(SHORT);
        let before = on_disk(&directory, STANDUP);
        let view_top = SHORT.y + 46.0;
        let clipped = |app: &mut App| {
            app.task_list.board.scrolls[0] = 40.0;
            let card = draw(app, SHORT, "Draft the Q1 plan");
            assert!(card.y < view_top && card.y + card.height > view_top);
            card
        };
        // Down on the column's head, over the part of the card under it,
        // and on the card's face by the end of the batch: its click.
        let card = clipped(&mut app);
        let head = Point::new(card.center_x(), view_top - 10.0);
        assert!(card.contains(head));
        press_at(&mut app, SHORT, "Draft the Q1 plan", head);
        assert_eq!(selected(&app), "Draft the Q1 plan", "the click selects");
        assert!(held(&app).is_none());
        let doing = over(&app, SHORT, 1);
        move_to(&mut app, SHORT, doing);
        release(&mut app, SHORT, Some(doing));
        assert_eq!(ended(&app), None);
        assert_eq!(column(&app, "Draft the Q1 plan"), 0);
        // Down on what of it shows: taken, and its ghost is the whole
        // card's size.
        let card = clipped(&mut app);
        press_at(
            &mut app,
            SHORT,
            "Draft the Q1 plan",
            Point::new(card.center_x(), view_top + 10.0),
        );
        assert!(held(&app).is_some());
        move_to(&mut app, SHORT, doing);
        let (_, ghost) = app.card_ghost().expect("the ghost");
        assert_eq!(ghost.size(), card.size());
        batch(&mut app, &[named(Named::Escape)]);
        release(&mut app, SHORT, Some(doing));
        assert_eq!(on_disk(&directory, STANDUP), before);

        // Past the pane's side: Done stands half out of a narrow pane.
        let (_directory, mut app) = board_in(NARROW);
        let card = draw(&app, NARROW, "Close the sprint");
        let side = NARROW.x + NARROW.width;
        assert!(card.x < side && card.x + card.width > side + 10.0);
        let out = Point::new(side + 5.0, card.center_y());
        assert!(card.contains(out));
        press_at(&mut app, NARROW, "Close the sprint", out);
        assert!(held(&app).is_none());
        // (Its selection brought the column into sight: back it goes.)
        app.task_list.board.x = 0.0;
        let card = draw(&app, NARROW, "Close the sprint");
        press_at(
            &mut app,
            NARROW,
            "Close the sprint",
            Point::new(side - 10.0, card.center_y()),
        );
        assert!(held(&app).is_some());
        release(&mut app, NARROW, None);

        // Its priority and its date open things of their own: a press
        // that went down on one, and was on the card's face when the
        // click was read, is the card's click and takes up nothing.
        let (directory, mut app) = board();
        let before = on_disk(&directory, STANDUP);
        let legal = "Follow up with legal @priya";
        let card = draw(&app, PANE, legal);
        let entry = entry(&app, legal);
        let priority = Rectangle::new(
            Point::new(card.x + 9.0, card.y + 30.0),
            Size::new(60.0, 16.0),
        );
        let due = Rectangle::new(
            Point::new(card.x + 80.0, card.y + 30.0),
            Size::new(70.0, 16.0),
        );
        draw_cell(&app, entry, Cell::Priority, priority);
        draw_cell(&app, entry, Cell::Due, due);
        let doing = over(&app, PANE, 1);
        for cell in [priority, due] {
            press_at(&mut app, PANE, legal, cell.center());
            assert_eq!(selected(&app), legal);
            assert!(held(&app).is_none());
            assert!(app.task_list.menu.is_none() && app.calendar.is_none());
            move_to(&mut app, PANE, doing);
            release(&mut app, PANE, Some(doing));
            assert_eq!(column(&app, legal), 0);
        }
        assert_eq!(ended(&app), None);
        assert_eq!(on_disk(&directory, STANDUP), before);
        // Beside them, on its face: taken.
        press_at(
            &mut app,
            PANE,
            legal,
            Point::new(card.x + 9.0, card.y + 10.0),
        );
        assert!(held(&app).is_some());
    }

    /// A card pressed in a listing built again and not yet drawn was
    /// aimed at what the old frame showed: the press changes neither the
    /// selection nor the column with the keyboard nor any scroll, and
    /// takes up nothing. Once a frame shows the card, the same press
    /// selects it.
    #[test]
    fn a_press_before_the_first_frame_of_a_listing_changes_nothing() {
        let (directory, mut app) = board_in(SHORT);
        press_card_in(&mut app, SHORT, "Order badges");
        release(&mut app, SHORT, None);
        assert_eq!(selected(&app), "Order badges");
        // The watcher builds the listing again: no card of it is drawn.
        let theirs = format!("{}- [ ] Print the agenda\n", on_disk(&directory, STANDUP));
        write(&directory, STANDUP, &theirs);
        refresh(&mut app);
        let row = Control::Row(entry(&app, "Draft the Q1 plan"));
        assert!(app.task_list.drawn(row).is_none());
        assert!(app.task_list.drawn(Control::List).is_some());
        // The keyboard is in the Notes column, and Open is scrolled.
        app.column = Column::Notes;
        app.task_list.board.scrolls[0] = 30.0;
        let at = Point::new(SHORT.x + 60.0, SHORT.y + 200.0);
        let serial = press_at(&mut app, SHORT, "Draft the Q1 plan", at);
        assert_eq!(
            selected(&app),
            "Order badges",
            "another card stays selected"
        );
        assert_eq!(app.column, Column::Notes);
        assert_eq!(app.task_list.board.scrolls[0], 30.0);
        assert!(held(&app).is_none());
        assert!(app.task_list.selected_in_batch.is_none());
        // Nor does the second half of a double-click edit it.
        let generation = app.task_list.generation;
        let entry = entry(&app, "Draft the Q1 plan");
        let _ = app.update(Message::TaskView(Event::Click {
            serial,
            click: Click::Describe { generation, entry },
        }));
        assert!(app.task_list.describe.is_none());
        // Drawn, it is a card like any other.
        press_card_in(&mut app, SHORT, "Draft the Q1 plan");
        assert_eq!(selected(&app), "Draft the Q1 plan");
        assert_eq!(app.column, Column::Editor);
        assert!(held(&app).is_some());
    }

    /// Ring 2's review, finding 4: every click aimed at a card, on its
    /// priority, its date, its description or a right-press, is refused
    /// when no frame has drawn that part where it now stands (a listing
    /// built again, not yet shown): it changes neither the selection, nor
    /// the keyboard's column, nor an edit in place, and opens nothing.
    /// Drawn, each acts.
    #[test]
    fn a_cards_cell_or_right_click_before_its_frame_changes_nothing() {
        let (directory, mut app) = board();
        let legal = "Follow up with legal @priya";
        draw(&app, PANE, legal);
        // The watcher builds the listing again: no card of it is drawn.
        let theirs = format!("{}- [ ] Print the agenda\n", on_disk(&directory, STANDUP));
        write(&directory, STANDUP, &theirs);
        refresh(&mut app);
        assert!(app.task_list.drawn(Control::List).is_some());
        assert_eq!(selected(&app), "Order badges");
        // An edit in place of the selected card.
        batch(&mut app, &[press(Key::Named(Named::F2), None)]);
        assert!(app.task_list.describe.is_some());
        let generation = app.task_list.generation;
        let entry = entry(&app, legal);
        let cell = |cell| Click::Cell {
            generation,
            entry,
            cell,
        };
        let clicks = [
            vec![cell(Cell::Priority)],
            vec![cell(Cell::Due)],
            vec![Click::RowMenu { generation, entry }],
            vec![
                Click::Select { generation, entry },
                Click::Describe { generation, entry },
            ],
        ];
        for clicks in &clicks {
            let serial = app.task_list.next_serial();
            for click in clicks {
                let _ = app.update(Message::TaskView(Event::Click {
                    serial,
                    click: click.clone(),
                }));
            }
            assert_eq!(selected(&app), "Order badges", "{clicks:?}");
            assert!(app.task_list.menu.is_none(), "{clicks:?}");
            assert!(app.calendar.is_none(), "{clicks:?}");
            let describe = app.task_list.describe.as_ref();
            assert_eq!(
                describe.map(|describe| describe.text.as_str()),
                Some("Order badges"),
                "{clicks:?}"
            );
        }
        // Its card drawn, but not its priority: a press there is refused.
        let at = draw(&app, PANE, legal);
        click(&mut app, cell(Cell::Priority));
        assert!(app.task_list.menu.is_none());
        assert_eq!(selected(&app), "Order badges");
        // Its priority drawn: its menu, the card selected, the edit ended.
        draw_cell(&app, entry, Cell::Priority, at);
        click(&mut app, cell(Cell::Priority));
        assert!(app.task_list.menu.is_some());
        assert_eq!(selected(&app), legal);
        assert!(app.task_list.describe.is_none());
        assert_eq!(on_disk(&directory, STANDUP), theirs);
    }

    /// Ring 2's review, finding 5: a shortcut typed after the press that
    /// took the keyboard from a browser column, in that press's batch, is
    /// reported by the board's key wrapper (`crate::list_keys`) as typed
    /// after a press, so the gate drops it and its copy is spent: the
    /// palette does not open under the card, which stays held.
    #[test]
    fn a_shortcut_after_a_press_that_took_the_keyboard_is_dropped() {
        let (directory, mut app) = board();
        let before = on_disk(&directory, STANDUP);
        let doing = over(&app, PANE, 1);
        app.column = Column::Notes;
        let serial = press_card_in(&mut app, PANE, "Order badges");
        let moved = Pointer::Moved {
            at: doing,
            board: PANE,
        };
        pointer_in(&mut app, serial, moved);
        assert!(held(&app).is_some_and(|held| held.drag.is_dragging()));
        let palette = chord(&app, "palette.commands", "k");
        key_after_press(&mut app, serial, palette);
        assert!(app.palette.is_none());
        assert!(app.task_list.copies.is_empty(), "its copy spent");
        assert!(held(&app).is_some_and(|held| held.drag.is_dragging()));
        batch(&mut app, &[named(Named::Escape)]);
        release(&mut app, PANE, Some(doing));
        assert_eq!(on_disk(&directory, STANDUP), before);
    }

    /// The judge's finding 1 on ring 2: a card dropped after the board
    /// scrolled under it, so that where it was taken from is out of sight,
    /// is shown where it went, as ⇧← and ⇧→ show it.
    #[test]
    fn a_card_dropped_after_an_edge_scroll_is_shown_where_it_went() {
        let (directory, mut app) = board_in(NARROW);
        let badges = entry(&app, "Order badges");
        let right = Point::new(NARROW.x + NARROW.width - 10.0, NARROW.y + 200.0);
        press_card_in(&mut app, NARROW, "Order badges");
        move_to(&mut app, NARROW, right);
        assert_eq!(held(&app).unwrap().drag.target(), Some(2));
        let _ = app.card_drag_scroll(Duration::from_millis(25));
        assert!(app.task_list.board.x > 0.0);
        assert!(!app.card_in_sight(badges), "Open edged out of sight");
        assert_eq!(held(&app).unwrap().drag.target(), Some(2));
        release(&mut app, NARROW, Some(right));
        assert_eq!(ended(&app), Some(End::Drop(2)));
        assert!(on_disk(&directory, STANDUP).contains("- [x] Order badges"));
        let moved = app.task_list.selected.as_ref().unwrap().entry;
        assert_eq!(column(&app, "Order badges"), 2);
        assert_eq!(app.task_list.listing.spot(moved).unwrap().0, 2);
        assert!(app.card_in_sight(moved), "Done brought into sight");
    }

    /// The judge's finding 4 on ring 2: the pointer's motion enters no
    /// batch, so it never clears the copies still to come of the keys the
    /// view read: an app shortcut typed while a card is dragged, its motion
    /// reported before the app's copy of the shortcut, does nothing. (The
    /// undo chord the judge named is the editor's, which the app's own key
    /// handling never runs; the palette's is the app's.)
    #[test]
    fn motion_before_a_keys_copy_leaves_the_copy_to_be_dropped() {
        let (directory, mut app) = board();
        let before = on_disk(&directory, STANDUP);
        press_card(&mut app, "Order badges");
        let doing = over(&app, PANE, 1);
        move_to(&mut app, PANE, doing);
        assert!(held(&app).is_some_and(|held| held.drag.is_dragging()));
        // The chord's report, then motion, then the chord's copy.
        let palette = chord(&app, "palette.commands", "k");
        let serial = app.task_list.next_serial();
        let _ = app.update(Message::TaskView(Event::Key(ListKey {
            press: palette.clone(),
            serial,
            after_press: false,
        })));
        move_to(&mut app, PANE, Point::new(doing.x + 5.0, doing.y));
        copies(&mut app, &[palette]);
        assert!(app.task_list.copies.is_empty(), "the copy spent");
        assert!(app.palette.is_none());
        assert!(held(&app).is_some_and(|held| held.drag.is_dragging()));
        batch(&mut app, &[named(Named::Escape)]);
        release(&mut app, PANE, Some(doing));
        assert_eq!(on_disk(&directory, STANDUP), before);
    }

    /// The press that takes a card up may be the one that gives the view
    /// the keyboard, from a browser column: Escape in that batch, which
    /// the view's key wrapper reports though it was built without the
    /// keyboard, puts the card down with its one credit, and the motion
    /// and the release after it move nothing.
    #[test]
    fn escape_after_a_press_that_took_the_keyboard_puts_the_card_down() {
        let (directory, mut app) = board();
        let before = on_disk(&directory, STANDUP);
        let doing = over(&app, PANE, 1);
        app.column = Column::Notes;
        assert!(!app.task_view_has_keys());
        let serial = press_card_in(&mut app, PANE, "Order badges");
        assert!(app.task_view_has_keys(), "the press gave it the keyboard");
        assert!(held(&app).is_some());
        let moved = Pointer::Moved {
            at: doing,
            board: PANE,
        };
        pointer_in(&mut app, serial, moved);
        assert!(held(&app).is_some_and(|held| held.drag.target() == Some(1)));
        key_after_press(&mut app, serial, named(Named::Escape));
        assert!(held(&app).is_none());
        assert_eq!(ended(&app), Some(End::Escape));
        assert!(app.task_list.copies.is_empty(), "one credit, spent");
        move_to(&mut app, PANE, doing);
        assert!(held(&app).is_none());
        release(&mut app, PANE, Some(doing));
        assert_eq!(ended(&app), Some(End::Escape));
        assert_eq!(on_disk(&directory, STANDUP), before);
        assert_eq!(notice(&app), None);
        assert_eq!(column(&app, "Order badges"), 0);
        assert_eq!(app.task_view(), Some(&Scope::Workspace));
    }
}
