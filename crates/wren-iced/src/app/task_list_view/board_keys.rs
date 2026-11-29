//! The board's own keys (discovery/tasks.md §11; item 12.3): the arrows,
//! which move the selection across and within the columns, and ⇧← and ⇧→,
//! which move the selected card to the next column. A row's keys and Enter,
//! which act on the selected card, are [`super::board`]'s; what any layout
//! reads first (the batch, held keys, Tab and the controls, `B`) is
//! [`super::keys`]'s.
//!
//! - **← and →** select the card nearest the selected one by where it
//!   shows, in the next column that has cards: empty columns are passed
//!   over, and past the first or the last column nothing happens.
//! - **↑ and ↓** (and j and k) move within the column and stop at its
//!   ends; Home and End go to its first and last card, Page Up and Page
//!   Down a column's height of cards.
//! - **⇧← and ⇧→** set the status of the column to the left or the right
//!   (Open, Doing, Done, Cancelled) as one line edit through the row's
//!   write path, so the done and cancelled stamps follow as with the
//!   toggle, and say "Moved to <column>" in the message with Undo. The card
//!   goes to its new column at once and stays selected; past the first or
//!   the last column nothing is written. A card whose line changed is
//!   refused as any row's write is, and the rest of its batch is dropped.
//!   Held, either moves once.

use iced::keyboard::key::Named;
use iced::keyboard::Key;
use iced::Task;
use wren_markdown::status::STATUSES;
use wren_markdown::task::Change;

use crate::app::task_list::COLUMNS;
use crate::app::task_rows::{RowTask, What};
use crate::app::{App, Message};
use crate::list_keys::Press;

/// Where ↑, ↓ and their kin go within a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Within {
    /// This many cards down (up when negative), as far as the column goes.
    Step(isize),
    /// A column's height of cards down (1) or up (-1).
    Page(isize),
    First,
    Last,
}

/// The column ⇧← (-1) or ⇧→ (1) moves the card by, for `press`.
pub(super) fn card_move(press: &Press) -> Option<isize> {
    let held = press.modifiers;
    if !held.shift() || held.control() || held.alt() || held.logo() {
        return None;
    }
    match press.key {
        Key::Named(Named::ArrowLeft) => Some(-1),
        Key::Named(Named::ArrowRight) => Some(1),
        _ => None,
    }
}

impl App {
    /// A key of the board's own, which no row's key took: the arrows and
    /// their kin, and ⇧← and ⇧→. Returns whether it stops its batch, which
    /// none does: a move refused stops it through the write path.
    pub(super) fn task_board_key(&mut self, press: &Press) -> (Task<Message>, bool) {
        if let Some(step) = card_move(press) {
            return (self.move_selected_card(step), false);
        }
        let shift = press.modifiers.shift();
        let latin = press.key.to_latin(press.physical);
        let task = match (&press.key, latin) {
            (Key::Named(Named::ArrowLeft), _) => self.step_card_column(-1),
            (Key::Named(Named::ArrowRight), _) => self.step_card_column(1),
            (Key::Named(Named::ArrowDown), _) => self.step_card_within(Within::Step(1)),
            (Key::Named(Named::ArrowUp), _) => self.step_card_within(Within::Step(-1)),
            (Key::Named(Named::PageDown), _) => self.step_card_within(Within::Page(1)),
            (Key::Named(Named::PageUp), _) => self.step_card_within(Within::Page(-1)),
            (Key::Named(Named::Home), _) => self.step_card_within(Within::First),
            (Key::Named(Named::End), _) => self.step_card_within(Within::Last),
            (_, Some('j')) if !shift => self.step_card_within(Within::Step(1)),
            (_, Some('k')) if !shift => self.step_card_within(Within::Step(-1)),
            _ => Task::none(),
        };
        (task, false)
    }

    /// The selected card's entry, its column and its place there, while it
    /// is a card.
    fn selected_card(&self) -> Option<(usize, usize, usize)> {
        let entry = self.task_list.selected.as_ref()?.entry;
        self.task_list.listing.record(entry)?;
        let (column, index) = self.task_list.listing.spot(entry)?;
        Some((entry, column, index))
    }

    /// With no card selected, an arrow selects the first card of the
    /// first column that has one.
    fn select_first_card(&mut self) -> Task<Message> {
        let listing = &self.task_list.listing;
        let first = (0..listing.groups.len()).find_map(|column| listing.entry_at(column, 0));
        first.map_or_else(Task::none, |entry| self.select_entry(entry))
    }

    /// ↑, ↓ and their kin: another card of the selected one's column.
    fn step_card_within(&mut self, within: Within) -> Task<Message> {
        let Some((_, column, index)) = self.selected_card() else {
            return self.select_first_card();
        };
        let count = self.task_list.listing.groups[column].rows.len();
        let last = count.saturating_sub(1);
        let next = match within {
            Within::Step(step) => index.saturating_add_signed(step).min(last),
            Within::First => 0,
            Within::Last => last,
            Within::Page(direction) => {
                let frame = self.board_frame();
                let tops = self.column_tops(&frame);
                let tops = &tops.columns[column][..count];
                let here = tops[index];
                if direction > 0 {
                    // The last card that starts within a column's height
                    // below this one, and at least the next.
                    (tops.partition_point(|&top| top <= here + frame.tall))
                        .saturating_sub(1)
                        .max(index + 1)
                        .min(last)
                } else {
                    // The first card that starts within a column's height
                    // above this one, and at least the one before.
                    (tops.partition_point(|&top| top < here - frame.tall))
                        .min(index.saturating_sub(1))
                }
            }
        };
        match self.task_list.listing.entry_at(column, next) {
            Some(entry) if next != index => self.select_entry(entry),
            _ => Task::none(),
        }
    }

    /// ← (-1) or → (1): the card nearest the selected one by where each
    /// shows, in the next column that has cards. The upper of two as near
    /// is taken.
    fn step_card_column(&mut self, step: isize) -> Task<Message> {
        let Some((_, column, index)) = self.selected_card() else {
            return self.select_first_card();
        };
        let frame = self.board_frame();
        let tops = self.column_tops(&frame);
        let (scrolls, _) = self.board_offsets();
        // A card's middle, as far down the board as it shows.
        let middle = |column: usize, index: usize| {
            let tops = &tops.columns[column];
            (tops[index] + tops[index + 1]) / 2.0 - scrolls[column]
        };
        let here = middle(column, index);
        let listing = &self.task_list.listing;
        let mut next = column.checked_add_signed(step);
        while let Some(to) = next.filter(|&to| to < listing.groups.len()) {
            let count = listing.groups[to].rows.len();
            let nearest = (0..count).min_by(|&a, &b| {
                let off = |index| (middle(to, index) - here).abs();
                off(a).total_cmp(&off(b))
            });
            if let Some(entry) = nearest.and_then(|index| listing.entry_at(to, index)) {
                return self.select_entry(entry);
            }
            next = to.checked_add_signed(step);
        }
        Task::none()
    }

    /// ⇧← (-1) or ⇧→ (1): the selected card to the next column.
    fn move_selected_card(&mut self, step: isize) -> Task<Message> {
        let Some((entry, column, _)) = self.selected_card() else {
            return Task::none();
        };
        let Some(to) = column.checked_add_signed(step) else {
            return Task::none();
        };
        self.move_card_to(entry, to).0
    }

    /// The card at `entry` moved to the column at `column`: its task given
    /// that column's status, with the message "Moved to <column>" and Undo.
    /// Once moved, the board is built again at once and the card shown
    /// where it went, wherever the card stood in sight before (its column
    /// scrolled, the board edge-scrolled under a drag): the next key is for
    /// the card the user can see. ⇧←, ⇧→ and a drop all move through here.
    /// Returns whether its line was written. Nothing is written past the
    /// last column; a move to the card's own column is the caller's to
    /// refuse (an unknown box would become open).
    pub(in crate::app) fn move_card_to(
        &mut self,
        entry: usize,
        column: usize,
    ) -> (Task<Message>, bool) {
        match self.entry_task(entry) {
            Some(task) => self.move_task_to(&task, column),
            None => (Task::none(), false),
        }
    }

    /// [`App::move_card_to`] for the task `task` as it was listed when it
    /// was taken up, which may be before the listing shown: what a drop
    /// writes, so a card dragged is written as the task picked up, never
    /// as whatever the listing has at its place by the release. Moved, the
    /// card is built again and shown where it went.
    pub(in crate::app) fn move_task_to(
        &mut self,
        task: &RowTask,
        column: usize,
    ) -> (Task<Message>, bool) {
        let (moved, written) = self.write_task_column(task, column);
        if !written {
            return (moved, false);
        }
        let rebuilt = self.sync_task_list();
        let shown = match self.selected_card() {
            Some((entry, ..)) => self.reveal_card(entry),
            None => Task::none(),
        };
        (Task::batch([moved, rebuilt, shown]), true)
    }

    /// [`App::move_task_to`]'s write: the task's line, and nothing shown.
    fn write_task_column(&mut self, task: &RowTask, column: usize) -> (Task<Message>, bool) {
        let Some(status) = COLUMNS.get(column).copied() else {
            return (Task::none(), false);
        };
        let Some(symbol) = (STATUSES.iter())
            .find(|known| known.kind == status)
            .map(|known| known.symbol)
        else {
            return (Task::none(), false);
        };
        let written = self.write_view_row(
            &task.target,
            Some(task.boxed),
            Change::SetStatus(symbol),
            What::Moved(status),
        );
        let changed = matches!(&written.result, Ok(write) if write.changed);
        (written.gateway.task, changed)
    }
}

#[cfg(test)]
mod tests {
    use iced::Size;
    use wren_core::tasks_file::Layout;
    use wren_markdown::status::StatusType;

    use super::super::test_support::*;
    use super::*;
    use crate::app::task_list::GroupKey;

    const STANDUP: &str = "Work/Meetings/Standup.md";
    const BADGES: &str = "- [ ] Order badges 🔺\n";
    const CHANGED: &str = "This task changed; the list was refreshed";
    const OPEN: [&str; 7] = [
        "Draft the Q1 plan",
        "Order badges",
        "Book the offsite @priya @Sam.Lee",
        "Ping finance @SAM",
        "Fix the date",
        "Write the retro",
        "Follow up with legal @priya",
    ];

    /// The view of the workspace on its board, `Order badges` selected.
    fn board_of(directory: tempfile::TempDir, mut app: App) -> (tempfile::TempDir, App) {
        batch(&mut app, &[letter("b")]);
        assert_eq!(app.task_list.layout(), Layout::Board);
        assert_eq!(selected(&app), "Order badges");
        (directory, app)
    }

    fn board() -> (tempfile::TempDir, App) {
        let (directory, app) = fixture();
        board_of(directory, app)
    }

    /// A column's cards, by their descriptions, in order.
    fn cards(app: &App, status: StatusType) -> Vec<String> {
        let listing = &app.task_list.listing;
        let column = (listing.groups.iter())
            .find(|group| group.key == GroupKey::Column(status))
            .expect("a board's listing has every column");
        (column.rows.iter())
            .map(|&row| listing.records[row].description.clone())
            .collect()
    }

    fn entry(app: &App, description: &str) -> usize {
        let listing = &app.task_list.listing;
        (listing.rows())
            .find(|&row| listing.record(row).unwrap().description == description)
            .unwrap_or_else(|| panic!("no card {description:?}"))
    }

    /// Select the card `description`, as a click on it does.
    fn pick(app: &mut App, description: &str) {
        let select = Click::Select {
            generation: app.task_list.generation,
            entry: entry(app, description),
        };
        click(app, select);
        assert_eq!(selected(app), description);
    }

    fn standup(directory: &tempfile::TempDir) -> String {
        std::fs::read_to_string(root(directory).join(STANDUP)).unwrap()
    }

    fn notice(app: &App) -> String {
        app.notice()
            .map(|shown| shown.notice.text())
            .unwrap_or_default()
    }

    fn shifted(key: Named) -> Press {
        Press {
            modifiers: Modifiers::SHIFT,
            ..named(key)
        }
    }

    fn held(press: Press) -> Press {
        Press {
            repeat: true,
            ..press
        }
    }

    fn undo_key(app: &App) -> Press {
        chord(app, "edit.undo", "z")
    }

    /// The chord of `action` on Enter, as the keymap binds it.
    fn enter_chord(app: &App, action: &str) -> Press {
        [Modifiers::CTRL, Modifiers::ALT, Modifiers::LOGO]
            .into_iter()
            .map(|modifiers| Press {
                modifiers,
                ..named(Named::Enter)
            })
            .find(|press| {
                crate::keys::shortcut(&press.key, press.physical, press.modifiers)
                    .is_some_and(|accel| app.preferences.keymap.action(&accel) == Some(action))
            })
            .unwrap_or_else(|| panic!("{action} is bound to no chord of Enter"))
    }

    /// The line `line` of Standup, as written now, as the whole note.
    fn with(line: &str) -> String {
        STANDUP_TEXT.replace(BADGES, line)
    }

    const STANDUP_TEXT: &str = "# Standup\n\n\
        - [ ] Follow up with legal @priya ⏬ 📅 2026-11-20\n\
        - [-] Cancel the vendor call ❌ 2026-11-12\n\
        - [ ] Order badges 🔺\n\
        - [ ] Ping finance @SAM\n\
        - [x] Close the sprint 📅 2026-11-16 ✅ 2026-11-16\n";

    #[test]
    fn up_and_down_move_within_a_column_and_stop_at_its_ends() {
        let (_directory, mut app) = board();
        batch(&mut app, &[named(Named::ArrowDown)]);
        assert_eq!(selected(&app), OPEN[2]);
        batch(&mut app, &[letter("j")]);
        assert_eq!(selected(&app), OPEN[3]);
        batch(&mut app, &[letter("k"), named(Named::ArrowUp)]);
        assert_eq!(selected(&app), OPEN[1]);
        batch(&mut app, &[named(Named::ArrowUp), named(Named::ArrowUp)]);
        assert_eq!(selected(&app), OPEN[0], "the column's top stops it");
        batch(&mut app, &[named(Named::End)]);
        assert_eq!(selected(&app), OPEN[6]);
        batch(&mut app, &[named(Named::ArrowDown), letter("j")]);
        assert_eq!(selected(&app), OPEN[6], "and its bottom");
        batch(&mut app, &[named(Named::Home)]);
        assert_eq!(selected(&app), OPEN[0]);
        // A page is a column's height of cards: in a short pane, more
        // than one card and less than the column.
        app.task_list.board.laid_out(Size::new(1000.0, 260.0));
        batch(&mut app, &[named(Named::PageDown)]);
        let paged = OPEN
            .iter()
            .position(|card| *card == selected(&app))
            .unwrap();
        assert!((2..6).contains(&paged), "{paged}");
        assert!(app.card_in_sight(app.task_list.selected.as_ref().unwrap().entry));
        batch(&mut app, &[named(Named::PageUp)]);
        assert_eq!(selected(&app), OPEN[0]);
        batch(&mut app, &[named(Named::PageUp)]);
        assert_eq!(selected(&app), OPEN[0]);
        // Within the Doing column's one card, nothing moves.
        pick(&mut app, "Review the budget @sam");
        batch(&mut app, &[named(Named::ArrowDown), named(Named::ArrowUp)]);
        assert_eq!(selected(&app), "Review the budget @sam");
        assert!(app.task_list.copies.is_empty());
    }

    #[test]
    fn left_and_right_go_to_the_nearest_card_of_the_next_column_with_cards() {
        let (_directory, mut app) = board();
        batch(&mut app, &[named(Named::ArrowRight)]);
        assert_eq!(selected(&app), "Review the budget @sam");
        batch(&mut app, &[named(Named::ArrowRight)]);
        assert_eq!(selected(&app), "Close the sprint");
        batch(&mut app, &[named(Named::ArrowRight)]);
        assert_eq!(selected(&app), "Cancel the vendor call");
        // Nothing past the last column, or the first.
        batch(&mut app, &[named(Named::ArrowRight)]);
        assert_eq!(selected(&app), "Cancel the vendor call");
        pick(&mut app, OPEN[4]);
        batch(&mut app, &[named(Named::ArrowLeft)]);
        assert_eq!(selected(&app), OPEN[4]);
        // The nearest by where the cards show, not by their places: with
        // Open scrolled to its fourth card, ← from Doing's one card goes
        // to the card at Open's top in sight.
        app.task_list.board.laid_out(Size::new(1000.0, 240.0));
        let frame = app.board_frame();
        let top = app.column_tops(&frame).columns[0][3];
        app.board_scrolled(Some(0), top);
        assert_eq!(app.board_offsets().0[0], top, "Open scrolls that far");
        pick(&mut app, "Review the budget @sam");
        batch(&mut app, &[named(Named::ArrowLeft)]);
        assert_eq!(selected(&app), OPEN[3]);
        // Two columns along, Done's last card to Doing's one.
        pick(&mut app, "Tidy the wiki");
        batch(&mut app, &[named(Named::ArrowLeft)]);
        assert_eq!(selected(&app), "Review the budget @sam");
        // An empty column is passed over: with Doing emptied, → from Open
        // goes to Done, and ← from Done comes back.
        pick(&mut app, "Review the budget @sam");
        batch(&mut app, &[shifted(Named::ArrowRight)]);
        assert!(cards(&app, StatusType::Doing).is_empty());
        pick(&mut app, OPEN[0]);
        batch(&mut app, &[named(Named::ArrowRight)]);
        let done = cards(&app, StatusType::Done);
        assert!(done.contains(&"Review the budget @sam".to_owned()));
        assert_eq!(selected(&app), done[0], "Done's top card");
        batch(&mut app, &[named(Named::ArrowLeft)]);
        assert_eq!(selected(&app), OPEN[0]);
    }

    /// ⇧→ walks the card through every column and ⇧← back, the stamps
    /// following, each move with its message; past either end nothing is
    /// written, and the undo chord undoes each move in turn.
    #[test]
    fn shift_arrows_move_the_card_and_each_move_undoes() {
        let (directory, mut app) = board();
        assert_eq!(standup(&directory), STANDUP_TEXT);
        batch(&mut app, &[shifted(Named::ArrowLeft)]);
        assert_eq!(
            standup(&directory),
            STANDUP_TEXT,
            "Open is the first column"
        );
        assert_eq!(notice(&app), "");
        assert!(!app.can_undo_task_write());
        let moves = [
            ("Doing", "- [/] Order badges 🔺\n", StatusType::Doing),
            (
                "Done",
                "- [x] Order badges 🔺 ✅ 2026-11-19\n",
                StatusType::Done,
            ),
            (
                "Cancelled",
                "- [-] Order badges 🔺 ❌ 2026-11-19\n",
                StatusType::Cancelled,
            ),
        ];
        for (column, line, status) in moves {
            batch(&mut app, &[shifted(Named::ArrowRight)]);
            assert_eq!(standup(&directory), with(line), "{column}");
            assert_eq!(
                notice(&app),
                format!("Moved to {column} \u{b7} wrote line 5 of {STANDUP}")
            );
            assert!(cards(&app, status).contains(&"Order badges".to_owned()));
            assert_eq!(selected(&app), "Order badges", "it stays selected");
            assert!(app.card_in_sight(app.task_list.selected.as_ref().unwrap().entry));
        }
        // Cancelled is the last column.
        batch(&mut app, &[shifted(Named::ArrowRight)]);
        assert_eq!(standup(&directory), with(moves[2].1));
        assert!(notice(&app).starts_with("Moved to Cancelled"));
        // ⇧← to Done: the cancelled stamp goes, a done one comes.
        batch(&mut app, &[shifted(Named::ArrowLeft)]);
        assert_eq!(standup(&directory), with(moves[1].1));
        assert!(notice(&app).starts_with("Moved to Done"));
        // The undo chord undoes each move, newest first, and says so.
        let undo = undo_key(&app);
        for (undone, line) in [
            ("Done", moves[2].1),
            ("Cancelled", moves[1].1),
            ("Done", moves[0].1),
            ("Doing", BADGES),
        ] {
            batch(&mut app, std::slice::from_ref(&undo));
            assert_eq!(standup(&directory), with(line), "{undone}");
            assert_eq!(
                notice(&app),
                format!("Undone: Moved to {undone} \u{b7} wrote line 5 of {STANDUP}")
            );
            assert_eq!(selected(&app), "Order badges");
        }
        assert_eq!(standup(&directory), STANDUP_TEXT);
        assert_eq!(cards(&app, StatusType::Open), OPEN, "back where it stood");
        // The message's Undo undoes a move as the chord does.
        batch(&mut app, &[shifted(Named::ArrowRight)]);
        assert_eq!(standup(&directory), with(moves[0].1));
        let serial = app.notice().expect("the message").serial;
        let _ = app.undo_notice(serial);
        let _ = app.update(Message::Tick);
        assert_eq!(standup(&directory), STANDUP_TEXT);
        assert!(notice(&app).starts_with("Undone: Moved to Doing"));
        assert!(app.task_list.copies.is_empty());
    }

    /// Review of item 12.3, finding 3, on 12.2's hold rules: a card held
    /// out of its sorted place (raised to Highest at the end of Open),
    /// moved two columns along and both moves undone, stands where it was
    /// held, not where it would now sort.
    #[test]
    fn two_moves_and_two_undos_put_a_held_card_back_where_it_stood() {
        let (directory, mut app) = board();
        pick(&mut app, OPEN[6]);
        let raise = vec![letter("+"); 5];
        for press in raise {
            batch(&mut app, &[press]);
        }
        let raised = "- [ ] Follow up with legal @priya 🔺 📅 2026-11-20";
        assert!(standup(&directory).contains(raised));
        assert_eq!(cards(&app, StatusType::Open), OPEN, "held at the end");
        batch(&mut app, &[shifted(Named::ArrowRight)]);
        batch(&mut app, &[shifted(Named::ArrowRight)]);
        assert!(cards(&app, StatusType::Done).contains(&OPEN[6].to_owned()));
        assert!(standup(&directory).contains("- [x] Follow up with legal @priya"));
        let undo = undo_key(&app);
        batch(&mut app, std::slice::from_ref(&undo));
        assert!(cards(&app, StatusType::Doing).contains(&OPEN[6].to_owned()));
        batch(&mut app, std::slice::from_ref(&undo));
        assert!(standup(&directory).contains(&format!("{raised}\n")));
        assert_eq!(cards(&app, StatusType::Open), OPEN, "back where it stood");
        assert_eq!(selected(&app), OPEN[6]);
        // R lets it go to where it sorts: after the overdue card, first of
        // the rest at Highest.
        batch(&mut app, &[letter("r")]);
        assert_eq!(cards(&app, StatusType::Open)[..2], [OPEN[0], OPEN[6]]);
    }

    /// Every write a card's keys make has its message and is undone by the
    /// undo chord, the card back where it stood.
    #[test]
    fn each_cards_write_undoes() {
        let (directory, mut app) = board();
        let undo = undo_key(&app);
        let toggle = enter_chord(&app, "markdown.toggle_task");
        let check = |app: &mut App, label: &str, line: &str| {
            assert_eq!(standup(&directory), with(line), "{label}");
            assert_eq!(
                notice(app),
                format!("{label} \u{b7} wrote line 5 of {STANDUP}")
            );
            batch(app, std::slice::from_ref(&undo));
            assert_eq!(standup(&directory), STANDUP_TEXT, "{label} undone");
            assert_eq!(
                notice(app),
                format!("Undone: {label} \u{b7} wrote line 5 of {STANDUP}")
            );
            assert_eq!(cards(app, StatusType::Open), OPEN, "{label} undone");
            assert_eq!(selected(app), "Order badges");
        };
        let done = "- [x] Order badges 🔺 ✅ 2026-11-19\n";
        batch(&mut app, &[named(Named::Space)]);
        check(&mut app, "Done", done);
        batch(&mut app, &[toggle]);
        check(&mut app, "Done", done);
        batch(&mut app, &[letter("-")]);
        check(&mut app, "Priority lowered", "- [ ] Order badges ⏫\n");
        batch(&mut app, &[letter("=")]);
        assert_eq!(standup(&directory), STANDUP_TEXT, "Highest is the top");
        // S, then Doing: a status menu's choice.
        batch(&mut app, &[letter("s")]);
        let rows = app.task_list.menu.as_ref().expect("the status menu").rows();
        let doing = rows
            .iter()
            .position(|row| row.label.starts_with("Doing"))
            .unwrap();
        batch(&mut app, &vec![named(Named::ArrowDown); doing]);
        batch(&mut app, &[named(Named::Enter)]);
        check(&mut app, "Marked doing", "- [/] Order badges 🔺\n");
        // P, then None: a priority menu's choice.
        batch(&mut app, &[letter("p")]);
        let rows = app
            .task_list
            .menu
            .as_ref()
            .expect("the priority menu")
            .rows();
        let none = rows
            .iter()
            .position(|row| row.label.starts_with("None"))
            .unwrap();
        let at = app.task_list.menu.as_ref().unwrap().selected().unwrap_or(0);
        let steps: Vec<Press> = if none >= at {
            vec![named(Named::ArrowDown); none - at]
        } else {
            vec![named(Named::ArrowUp); at - none]
        };
        batch(&mut app, &steps);
        batch(&mut app, &[named(Named::Enter)]);
        check(&mut app, "Priority cleared", "- [ ] Order badges\n");
        // D: a date typed in the calendar.
        batch(&mut app, &[letter("d")]);
        let _ = app.update(Message::Calendar(crate::app::calendar::Event::Field(
            crate::date_field::FieldEvent::Typed("fri".into()),
        )));
        let _ = app.update(Message::Calendar(crate::app::calendar::Event::Field(
            crate::date_field::FieldEvent::Enter,
        )));
        check(
            &mut app,
            "Due Fri 20 Nov",
            "- [ ] Order badges 🔺 📅 2026-11-20\n",
        );
        // E: the form saved.
        batch(&mut app, &[letter("e")]);
        let _ = app.update(Message::TaskForm(
            crate::app::task_form::Event::Description("Order the badges".into()),
        ));
        let _ = app.update(Message::TaskForm(crate::app::task_form::Event::Save));
        check(&mut app, "Saved", "- [ ] Order the badges 🔺\n");
        // F2: the description edited in place.
        batch(&mut app, &[press(Key::Named(Named::F2), None)]);
        let instance = app.task_list.describe.as_ref().expect("the field").instance;
        for event in [
            crate::line_field::LineEvent::Typed("Order more badges".into()),
            crate::line_field::LineEvent::Enter,
        ] {
            let _ = app.update(Message::TaskView(Event::Field {
                serial: app.task_list.next_serial(),
                instance,
                event,
            }));
        }
        check(
            &mut app,
            "Description changed",
            "- [ ] Order more badges 🔺\n",
        );
    }

    /// The fixture's board with `more` at the end of Standup, and Standup
    /// the note open under the view when `open`.
    fn board_with(more: &str, open: bool) -> (tempfile::TempDir, App) {
        let directory = crate::test_support::tempdir();
        let workspace = directory.path().join("workspace");
        copy(Path::new(FIXTURE), &workspace);
        let note = workspace.join(STANDUP);
        let text = std::fs::read_to_string(&note).unwrap();
        std::fs::write(&note, format!("{text}{more}")).unwrap();
        let mut app = launch(directory.path(), &workspace);
        if open {
            let standup = (app.model().unwrap().notes.iter())
                .find(|note| note.title == "Standup")
                .unwrap()
                .id;
            let target = app.note_target(standup);
            let _ = app.dispatch(Command::OpenNote(target));
            assert_eq!(document(&app).as_deref(), Some(STANDUP));
        }
        let _ = app.dispatch(Command::ShowTasks(Scope::Workspace));
        let _ = app.update(Message::Tick);
        board_of(directory, app)
    }

    /// An unknown box stands in Open and moves as an open task does.
    #[test]
    fn an_unknown_box_moves_as_an_open_task_does() {
        let (directory, mut app) = board_with("- [?] Ask about the box\n", false);
        pick(&mut app, "Ask about the box");
        assert!(cards(&app, StatusType::Open).contains(&"Ask about the box".to_owned()));
        batch(&mut app, &[shifted(Named::ArrowLeft)]);
        assert!(standup(&directory).ends_with("- [?] Ask about the box\n"));
        batch(&mut app, &[shifted(Named::ArrowRight)]);
        assert!(standup(&directory).ends_with("- [/] Ask about the box\n"));
        assert_eq!(
            notice(&app),
            format!("Moved to Doing \u{b7} wrote line 8 of {STANDUP}")
        );
        assert!(cards(&app, StatusType::Doing).contains(&"Ask about the box".to_owned()));
        let undo = undo_key(&app);
        batch(&mut app, &[undo]);
        assert!(standup(&directory).ends_with("- [?] Ask about the box\n"));
    }

    /// A card whose line changed on disk is not moved: the list's message
    /// says so, the board shows the note as it is, and the rest of the
    /// batch, typed for the card refused, is dropped.
    #[test]
    fn a_stale_cards_move_is_refused_and_drops_the_rest_of_its_batch() {
        let (directory, mut app) = board();
        let theirs = STANDUP_TEXT.replace("Order badges", "Order the badges");
        std::fs::write(root(&directory).join(STANDUP), &theirs).unwrap();
        assert_eq!(selected(&app), "Order badges", "not yet read");
        batch(&mut app, &[shifted(Named::ArrowRight), named(Named::Space)]);
        assert_eq!(standup(&directory), theirs);
        assert_eq!(notice(&app), CHANGED);
        assert_eq!(app.banner, None, "said once, in the message");
        assert!(cards(&app, StatusType::Open).contains(&"Order the badges".to_owned()));
        assert!(cards(&app, StatusType::Doing) == ["Review the budget @sam"]);
        assert!(!app.can_undo_task_write());
        assert!(app.task_list.copies.is_empty());
    }

    /// Review of item 12.3, finding 1, and of 12.4, finding 1: two cards
    /// of one text in a note; before the board is built again the first's
    /// line is renamed (the other card is now the one line of that text) or
    /// deleted (the other card shifts onto its line). ⇧→ on the first moves
    /// neither: the move is refused as stale and the rest of its batch
    /// dropped, in a closed note and in the note open under the view.
    #[test]
    fn a_twinned_cards_move_never_moves_its_twin() {
        const TWINS: &str = "- [ ] Twin\n- [ ] Twin\n";
        let changes = [
            format!("{STANDUP_TEXT}- [ ] Twin, renamed\n- [ ] Twin\n"),
            format!("{STANDUP_TEXT}- [ ] Twin\n"),
        ];
        for open in [false, true] {
            for changed in &changes {
                let (directory, mut app) = board_with(TWINS, open);
                let listing = &app.task_list.listing;
                let first = (listing.rows())
                    .find(|&row| listing.record(row).unwrap().line == 7)
                    .unwrap();
                let generation = app.task_list.generation;
                click(
                    &mut app,
                    Click::Select {
                        generation,
                        entry: first,
                    },
                );
                assert_eq!(selected(&app), "Twin");
                std::fs::write(root(&directory).join(STANDUP), changed).unwrap();
                if open {
                    // Read again into the editor, before the board is built.
                    let _ = app.apply_core(Op::Reconcile).unwrap();
                    assert_eq!(app.editor.text(), *changed);
                }
                batch(
                    &mut app,
                    &[shifted(Named::ArrowRight), shifted(Named::ArrowRight)],
                );
                assert_eq!(standup(&directory), *changed, "open: {open}");
                if open {
                    assert_eq!(app.editor.text(), *changed);
                }
                assert_eq!(notice(&app), CHANGED, "open: {open}");
                assert_eq!(cards(&app, StatusType::Doing), ["Review the budget @sam"]);
                assert!(!app.can_undo_task_write());
            }
        }
    }

    /// Review of item 12.3, finding 2: a card partly out of sight, its
    /// column scrolled and the next column out of the pane, is shown where
    /// a move took it, so the next key is for a card the user can see.
    #[test]
    fn a_moved_card_is_shown_where_it_went() {
        let (directory, mut app) = board();
        app.task_list.board.laid_out(Size::new(300.0, 240.0));
        let frame = app.board_frame();
        assert!(frame.wide > frame.room, "the board scrolls sideways");
        let top = app.column_tops(&frame).columns[0][1];
        app.board_scrolled(Some(0), top + 10.0);
        app.board_scrolled(None, 0.0);
        let badges = app.task_list.selected.as_ref().unwrap().entry;
        assert!(!app.card_in_sight(badges), "partly clipped");
        batch(&mut app, &[shifted(Named::ArrowRight)]);
        assert_eq!(standup(&directory), with("- [/] Order badges 🔺\n"));
        let moved = app.task_list.selected.as_ref().unwrap().entry;
        assert_eq!(
            app.task_list.listing.spot(moved).map(|spot| spot.0),
            Some(1)
        );
        assert!(app.card_in_sight(moved), "shown in Doing");
        assert!(app.task_list.board.x > 0.0, "the board scrolled to Doing");
    }

    /// A held ⇧→ moves the card once; held arrows go on moving the
    /// selection.
    #[test]
    fn held_keys_never_repeat_a_move() {
        let (directory, mut app) = board();
        batch(
            &mut app,
            &[
                shifted(Named::ArrowRight),
                held(shifted(Named::ArrowRight)),
                held(shifted(Named::ArrowRight)),
            ],
        );
        assert_eq!(standup(&directory), with("- [/] Order badges 🔺\n"));
        batch(&mut app, &[held(shifted(Named::ArrowLeft))]);
        assert_eq!(standup(&directory), with("- [/] Order badges 🔺\n"));
        pick(&mut app, OPEN[0]);
        batch(
            &mut app,
            &[
                named(Named::ArrowDown),
                held(named(Named::ArrowDown)),
                held(named(Named::ArrowDown)),
            ],
        );
        assert_eq!(selected(&app), OPEN[4]);
        // Held → goes on too: to the nearer of Doing's two cards, the
        // fourth of Open being level with the second of Doing.
        assert_eq!(
            cards(&app, StatusType::Doing),
            ["Order badges", "Review the budget @sam"]
        );
        batch(&mut app, &[held(named(Named::ArrowRight))]);
        assert_eq!(selected(&app), "Review the budget @sam");
    }

    /// §10 (2026-11-28): the app's copies are paired with the keys' reports
    /// by order within their batch. A move rebuilds the board, and the view
    /// is built again, before the app hears its copies; neither touches
    /// the copies or the batch, so each copy is still dropped: the undo
    /// chord's copy undoes nothing more, and Escape's closes nothing.
    #[test]
    fn a_keys_copy_is_dropped_when_the_board_rebuilds_before_it() {
        let (directory, mut app) = board();
        pick(&mut app, "Ping finance @SAM");
        batch(&mut app, &[named(Named::Space)]);
        let done = "- [x] Ping finance @SAM ✅ 2026-11-19\n";
        assert!(standup(&directory).contains(done));
        pick(&mut app, "Order badges");
        let presses = [
            shifted(Named::ArrowRight),
            undo_key(&app),
            shifted(Named::ArrowRight),
            named(Named::Escape),
        ];
        let serial = app.task_list.next_serial();
        let generation = app.task_list.generation;
        for press in &presses {
            let _ = app.update(Message::TaskView(Event::Key(ListKey {
                press: press.clone(),
                serial,
                after_press: false,
            })));
        }
        assert!(
            app.task_list.generation > generation,
            "the board was built again"
        );
        assert_eq!(app.task_list.copies.len(), 2, "the chord's and Escape's");
        // The view built again (a new batch's serial) and the columns
        // scrolled where the rebuild put them, before the copies come.
        let _ = app.task_list_body();
        let _ = app.update(Message::TaskView(Event::BoardScrolled {
            column: Some(1),
            offset: 0.0,
        }));
        copies(&mut app, &presses);
        assert!(
            app.task_list.copies.is_empty(),
            "each copy found its report"
        );
        let now = standup(&directory);
        assert!(now.contains("- [/] Order badges 🔺\n"), "{now}");
        assert!(now.contains(done), "the chord's copy undid nothing more");
        assert_eq!(app.task_list.layout(), Layout::Board);
        assert!(app.task_view_has_keys());
        // The next batch's keys are read afresh.
        let undo = undo_key(&app);
        batch(&mut app, &[undo]);
        assert_eq!(
            standup(&directory),
            with(BADGES).replace("- [ ] Ping finance @SAM\n", done,)
        );
    }

    /// The board's own keys are the view's, never the keymap's: ⇧←, ⇧→ and
    /// B are no shortcut, so the view's key wrapper takes them before any
    /// widget or the app's key handling; no default App binding names
    /// them on either platform or Mod mode, and no text field's native
    /// chord is one of them.
    #[test]
    fn the_boards_keys_are_no_ones_shortcut() {
        let presses = [
            shifted(Named::ArrowLeft),
            shifted(Named::ArrowRight),
            letter("b"),
            Press {
                modifiers: Modifiers::SHIFT,
                ..letter("B")
            },
        ];
        for press in &presses {
            assert!(!press.is_shortcut(), "{press:?}");
        }
        for scheme in crate::app::preferences::SCHEMES {
            let (keymap, warnings) = crate::app::preferences::build_keymap(scheme, &[], true);
            assert!(warnings.is_empty());
            for trigger in ["shift+left", "shift+right", "b", "shift+b"] {
                let accel = scheme.parse(trigger).unwrap();
                let action = keymap.action(&accel);
                let app = action
                    .and_then(crate::app::commands::CommandId::parse)
                    .is_some_and(|id| id.scope() == crate::app::commands::Scope::App);
                assert!(!app, "{scheme:?} {trigger} is {action:?}");
                assert!(
                    !crate::field_keys::native_chords(scheme.platform).any(|chord| chord == accel),
                    "{scheme:?} {trigger}"
                );
            }
        }
    }
}
