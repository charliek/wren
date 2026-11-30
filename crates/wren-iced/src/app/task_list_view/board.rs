//! The task view's board layout (discovery/tasks.md §11; items 12.1 and
//! 12.2): a column for each status, Open, Doing, Done and Cancelled, all
//! four always shown, each headed with its name and the count of its cards
//! and scrolling on its own.
//!
//! - **What it shows** is [`task_list::Listing::build_board`]: the view's
//!   listing with the columns for its groups, so a card is an entry as a
//!   list's row is, and what selects, writes, holds and finds a row does
//!   the same for a card (`task_rows.rs`).
//! - **Width.** The columns share the pane, down to [`MIN_COLUMN`] each;
//!   in a narrower pane the board scrolls sideways.
//! - **Only the cards in view are built,** between spaces for the others,
//!   as the list builds its rows. A card's height follows its text and
//!   the column's width ([`super::card`]), so each column keeps where
//!   every card's top is ([`Tops`]), worked out once for a listing and a
//!   width.
//! - **The selected card** has the accent ring, and one that was in sight
//!   is still in sight after the board is built again, in whatever column
//!   and place it now stands. A board that has just come to show is placed
//!   before it is measured, so its first frame brings the selection into
//!   sight again ([`App::reveal_awaited`]).
//! - **An edit in place** follows its card through a rebuild, its field
//!   keeping the keyboard (its widgets where it can, [`Slot::Edited`];
//!   else it is focused again, `task_describe::refocus`), and ends
//!   when the settled board does not build it; the user scrolling its
//!   column, or the board until its column is cut off, ends it too.
//! - **Keys.** A row's keys act on the selected card: Space and the toggle
//!   chord, S, P, D, E, `+`, `-`, F2, Enter, R and the undo chord. The
//!   arrows, which move the selection, and ⇧← and ⇧→, which move the card,
//!   are the board's own ([`super::board_keys`]). A card records where it
//!   was drawn (`Control::Row`, `Control::Cell`).
//! - **The mouse** (item 12.4). A card takes a row's clicks
//!   ([`super::card`]), and is dragged to another column: the board is
//!   wrapped in its pointer's reporter (`crate::card_drag_view`), the
//!   gesture is [`super::card_drag`]'s and the app's side of it
//!   [`super::card_pointer`]'s. While a card is dragged the column a
//!   release would move it to has the accent's border, the card is dimmed
//!   where it stands, and its ghost follows the pointer.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use iced::keyboard::key::Named;
use iced::keyboard::Key;
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{column, container, responsive, row, scrollable, Space};
use iced::{Element, Fill, Padding, Size, Task};
use wren_core::tasks_file::TaskFilters;

use super::card::{self, Advances, Face};
use super::card_drag::Lanes;
use super::card_pointer::{Held, Pickup};
use super::{Control, UNDRAWN_HEIGHT};
use crate::app::task_list::{self, COLUMNS};
use crate::app::tasks_view::Event;
use crate::app::{App, Message};
use crate::card_drag_view::card_drag_area;
use crate::list_keys::{probe, Press};
use crate::{chrome, fonts, theme};

/// The board's sideways scroller, and each column's own.
const BOARD: &str = "task-board";
const LANES: [&str; 4] = [
    "task-board-open",
    "task-board-doing",
    "task-board-done",
    "task-board-cancelled",
];

/// The narrowest a column is drawn: in a pane too narrow for four of
/// them, the board scrolls sideways.
pub(in crate::app) const MIN_COLUMN: f32 = 200.0;
/// The space round the board, between its columns, and round a column's
/// head and cards.
const PAD: f32 = 12.0;
const GAP: f32 = 10.0;
const LANE_PAD: f32 = 8.0;
/// A column's head, with the space under it.
const HEAD: f32 = 26.0;
/// The space under each card.
const CARD_GAP: f32 = 6.0;
/// The width of a column's scrollbar, in the column's right padding.
const RAIL: f32 = 6.0;
/// The room the board is taken to have before it is first laid out.
const UNDRAWN: Size = Size::new(1000.0, UNDRAWN_HEIGHT);

/// The board's measures in a pane of some size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::app) struct Frame {
    /// The pane's width: what of the board shows at once.
    pub room: f32,
    /// A column's width, and the width of a card's text in it.
    pub column: f32,
    pub text: f32,
    /// All four columns, with the space between and round them.
    pub wide: f32,
    /// The height of a column's cards in view.
    pub tall: f32,
}

impl Frame {
    pub(in crate::app) fn of(size: Size) -> Self {
        let column = ((size.width - 2.0 * PAD - 3.0 * GAP) / 4.0)
            .floor()
            .max(MIN_COLUMN);
        Self {
            room: size.width,
            column,
            text: column - 2.0 * LANE_PAD - 2.0 * card::PAD_X,
            wide: 4.0 * column + 3.0 * GAP + 2.0 * PAD,
            tall: (size.height - 2.0 * PAD - 2.0 * LANE_PAD - HEAD).max(0.0),
        }
    }

    /// Where the column at `column` starts and ends across the board.
    fn lane(&self, column: usize) -> (f32, f32) {
        let left = PAD + column as f32 * (self.column + GAP);
        (left, left + self.column)
    }

    /// How far the board scrolls sideways.
    pub(super) fn reach(&self) -> f32 {
        (self.wide - self.room).max(0.0)
    }

    /// Where the cards of the column at `column` show in the pane `board`,
    /// with the board scrolled `x` sideways: its scroller's own rectangle,
    /// under its head, whatever of it the pane has in sight.
    pub(super) fn cards_view(
        &self,
        board: iced::Rectangle,
        column: usize,
        x: f32,
    ) -> iced::Rectangle {
        iced::Rectangle {
            x: board.x + self.lane(column).0 - x + LANE_PAD,
            y: board.y + PAD + LANE_PAD + HEAD,
            width: self.column - 2.0 * LANE_PAD + RAIL,
            height: self.tall,
        }
    }

    /// Where the pane `board` and the four columns show in the window,
    /// with the board scrolled `x` sideways: what a card dragged is over.
    pub(super) fn lanes(&self, board: iced::Rectangle, x: f32) -> Lanes {
        Lanes {
            board,
            columns: std::array::from_fn(|column| iced::Rectangle {
                x: board.x + self.lane(column).0 - x,
                y: board.y + PAD,
                width: self.column,
                height: (board.height - 2.0 * PAD).max(0.0),
            }),
            gap: GAP,
        }
    }
}

/// Where each card's top is in its column, and after the last, the
/// column's height: worked out for one listing and one width of text.
#[derive(Debug)]
pub(in crate::app) struct Tops {
    generation: u64,
    width: u32,
    pub columns: [Vec<f32>; 4],
}

impl Tops {
    /// The height of the column's cards.
    fn height(&self, column: usize) -> f32 {
        self.columns[column].last().copied().unwrap_or(0.0)
    }

    /// The card at `index`: its top and its bottom, without the space
    /// under it.
    fn card(&self, column: usize, index: usize) -> Option<(f32, f32)> {
        let tops = &self.columns[column];
        Some((*tops.get(index)?, *tops.get(index + 1)? - CARD_GAP))
    }

    /// The cards of the column that meet the band `top..top + height`.
    fn span(&self, column: usize, top: f32, height: f32) -> Range<usize> {
        let tops = &self.columns[column];
        let count = tops.len().saturating_sub(1);
        let first = tops[..count]
            .partition_point(|&start| start <= top)
            .saturating_sub(1);
        let last = tops[..count].partition_point(|&start| start < top + height);
        first.min(last)..last.max(first)
    }
}

/// The board's state beside the listing: where it is scrolled to, and
/// what its layout was last worked out for.
#[derive(Debug, Default)]
pub(in crate::app) struct BoardState {
    /// How far each column is scrolled, as it last said or the view last
    /// put it.
    pub scrolls: [f32; 4],
    /// How far the board is scrolled sideways.
    pub x: f32,
    /// Where the view itself last put each column and the board: a scroll
    /// away from there, however slowly it comes, is the user's.
    put: ([f32; 4], f32),
    /// The room the board was last laid out in, and how many times it has
    /// been laid out.
    size: Cell<Option<Size>>,
    frames: Cell<u64>,
    /// The selected card is to be brought into sight from the first frame
    /// laid out after this many: the board had just come to show, and was
    /// placed for a room it had not been measured in.
    awaited: Option<u64>,
    tops: RefCell<Option<Rc<Tops>>>,
    /// The heights of the cards measured at a width of text, by their
    /// tasks' lines: a board built again measures only what is new.
    heights: RefCell<(u32, HashMap<String, f32>)>,
    pub(super) advances: Advances,
    /// The card the pointer holds, and how the last one held was let go
    /// (for the tests and the harness).
    pub(super) drag: Option<Held>,
    #[cfg(any(test, feature = "smoke-test"))]
    pub(super) ended: Option<super::card_drag::End>,
    /// The card a click selected, which the wrapper's report of that
    /// press may take up.
    pub(super) pickup: Option<Pickup>,
    /// The harness's next click on a card is of no frame: it may select
    /// a card that is out of sight, as no pointer can.
    #[cfg(feature = "smoke-test")]
    pub(in crate::app) unseen_click: bool,
}

/// How many cards' heights are kept before they are all dropped.
const HEIGHTS_KEPT: usize = 50_000;

impl BoardState {
    /// The board is laid out in a pane of `size`.
    pub(in crate::app) fn laid_out(&self, size: Size) {
        self.size.set(Some(size));
        self.frames.set(self.frames.get() + 1);
    }

    /// Bring the selected card into sight from the board's next frame
    /// (`wait`), or from none.
    pub(in crate::app) fn await_frame(&mut self, wait: bool) {
        self.awaited = wait.then(|| self.frames.get());
    }
}

/// A card as a child of its column's keyed cards. A card's press area
/// keeps state (item 12.4), and the keyed column hands a child the widgets
/// that stood at its place, unasked, where its one splice cannot say
/// better: a card may get a space's (`Slot::Below`'s), which have no state,
/// and its first press would panic ("Downcast on stateless state"). So
/// each card stands in a column of one, which asks whether the widgets are
/// a card's before it uses them. The lesson for any keyed layout: a keyed
/// child whose widget keeps state is wrapped so.
fn card_slot<'a, M: 'a, T, R>(card: Element<'a, M, T, R>) -> Element<'a, M, T, R>
where
    T: container::Catalog + 'a,
    R: iced::advanced::Renderer + 'a,
{
    column![container(card).padding(Padding {
        right: RAIL,
        bottom: CARD_GAP,
        ..Padding::ZERO
    })]
    .width(Fill)
    .into()
}

/// What a child of a column's cards is, for its widgets to be found by
/// after a rebuild.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    /// The space for the cards above those built, and below them.
    Above,
    Below,
    /// The card of the task on this line of this note.
    Card(wren_core::model::NoteId, usize),
    /// The card whose description is being edited in place, wherever it
    /// stands.
    Edited,
}

fn scroll_to(id: &'static str, x: f32, y: f32) -> Task<Message> {
    iced::widget::operation::scroll_to(id, iced::widget::operation::AbsoluteOffset { x, y })
}

impl App {
    /// The board's measures in the room it was last laid out in.
    pub(in crate::app) fn board_frame(&self) -> Frame {
        Frame::of(self.task_list.board.size.get().unwrap_or(UNDRAWN))
    }

    /// Where every card stands in its column, for the listing shown and
    /// the frame's width: worked out when either changes, and kept.
    pub(in crate::app) fn column_tops(&self, frame: &Frame) -> Rc<Tops> {
        let list = &self.task_list;
        let key = (list.generation, frame.text.to_bits());
        if let Some(tops) =
            (list.board.tops.borrow().as_ref()).filter(|tops| (tops.generation, tops.width) == key)
        {
            return Rc::clone(tops);
        }
        let listing = &list.listing;
        let mut heights = list.board.heights.borrow_mut();
        if heights.0 != key.1 || heights.1.len() > HEIGHTS_KEPT {
            *heights = (key.1, HashMap::new());
        }
        let mut columns: [Vec<f32>; 4] = Default::default();
        for (group, tops) in listing.groups.iter().zip(&mut columns) {
            let mut top = 0.0;
            tops.reserve(group.rows.len() + 1);
            for &row in &group.rows {
                tops.push(top);
                let record = &listing.records[row];
                let height = match heights.1.get(record.source.as_str()) {
                    Some(height) => *height,
                    None => {
                        let height = card::height_of(record, frame.text, &list.board.advances);
                        heights.1.insert(record.source.clone(), height);
                        height
                    }
                };
                top += height + CARD_GAP;
            }
            tops.push(top);
        }
        drop(heights);
        for tops in &mut columns {
            if tops.is_empty() {
                tops.push(0.0);
            }
        }
        let tops = Rc::new(Tops {
            generation: key.0,
            width: key.1,
            columns,
        });
        *list.board.tops.borrow_mut() = Some(Rc::clone(&tops));
        tops
    }

    /// How far the column is scrolled: where it was last put, as far as
    /// its cards now go.
    fn column_scroll(&self, column: usize, frame: &Frame, tops: &Tops) -> f32 {
        let reach = (tops.height(column) - frame.tall).max(0.0);
        self.task_list.board.scrolls[column].clamp(0.0, reach)
    }

    /// The cards of the column that are built: those in view, and a
    /// screen's worth on each side, so a scroll shows built cards.
    fn built_cards(&self, column: usize, frame: &Frame, tops: &Tops) -> Range<usize> {
        let scroll = self.column_scroll(column, frame, tops);
        tops.span(column, (scroll - frame.tall).max(0.0), 3.0 * frame.tall)
    }

    /// Whether the card at `entry` is one of those built.
    pub(in crate::app) fn card_built(&self, entry: usize) -> bool {
        let Some((column, index)) = self.task_list.listing.spot(entry) else {
            return false;
        };
        let frame = self.board_frame();
        let tops = self.column_tops(&frame);
        column < 4 && self.built_cards(column, &frame, &tops).contains(&index)
    }

    /// Whether the card at `entry` is in sight, whole: within its column's
    /// cards in view, in a column the board shows the whole width of.
    pub(in crate::app) fn card_in_sight(&self, entry: usize) -> bool {
        let Some((column, index)) = self.task_list.listing.spot(entry) else {
            return false;
        };
        let frame = self.board_frame();
        let tops = self.column_tops(&frame);
        let Some((top, bottom)) = (column < 4).then(|| tops.card(column, index)).flatten() else {
            return false;
        };
        let scroll = self.column_scroll(column, &frame, &tops);
        let x = self.task_list.board.x.clamp(0.0, frame.reach());
        let (left, right) = frame.lane(column);
        top >= scroll && bottom <= scroll + frame.tall && left >= x && right <= x + frame.room
    }

    /// Whether the column of the card at `entry` shows its whole width.
    fn lane_in_sight(&self, entry: usize) -> bool {
        let frame = self.board_frame();
        let x = self.task_list.board.x.clamp(0.0, frame.reach());
        (self.task_list.listing.spot(entry)).is_some_and(|(column, _)| {
            let (left, right) = frame.lane(column);
            left >= x && right <= x + frame.room
        })
    }

    /// Scroll the card at `entry` into sight: its column to it, and the
    /// board sideways to its column.
    pub(in crate::app) fn reveal_card(&mut self, entry: usize) -> Task<Message> {
        let Some((column, index)) = self.task_list.listing.spot(entry) else {
            return Task::none();
        };
        let frame = self.board_frame();
        let tops = self.column_tops(&frame);
        let Some((top, bottom)) = (column < 4).then(|| tops.card(column, index)).flatten() else {
            return Task::none();
        };
        let mut tasks = Vec::new();
        let scroll = self.column_scroll(column, &frame, &tops);
        // A card taller than the column shows from its top.
        let wanted = if top < scroll || bottom - top > frame.tall {
            top
        } else if bottom > scroll + frame.tall {
            bottom - frame.tall
        } else {
            scroll
        };
        if wanted != self.task_list.board.scrolls[column] {
            self.task_list.board.scrolls[column] = wanted;
            tasks.push(scroll_to(LANES[column], 0.0, wanted));
        }
        self.task_list.board.put.0[column] = wanted;
        let x = self.task_list.board.x.clamp(0.0, frame.reach());
        let (left, right) = frame.lane(column);
        // The space either side only when it fits too: a pane with room
        // for the column alone shows it whole, and a second reveal keeps it.
        let fits = |pad: f32| right - left + 2.0 * pad <= frame.room;
        let pad = if fits(0.0) && !fits(PAD) { 0.0 } else { PAD };
        let wanted = if left - pad < x {
            left - pad
        } else if right + pad > x + frame.room {
            right + pad - frame.room
        } else {
            x
        }
        .clamp(0.0, frame.reach());
        if wanted != self.task_list.board.x {
            self.task_list.board.x = wanted;
            tasks.push(scroll_to(BOARD, wanted, 0.0));
        }
        self.task_list.board.put.1 = wanted;
        Task::batch(tasks)
    }

    /// After the board was built again: each column stays where it was, as
    /// far as its cards now go, and the board sideways likewise. `fresh`
    /// (another scope, or the board just shown) starts them all at the
    /// top and the left. Returns the scrolls that put the widgets there.
    pub(in crate::app) fn settle_columns(&mut self, fresh: bool) -> Task<Message> {
        let frame = self.board_frame();
        let tops = self.column_tops(&frame);
        let mut tasks = Vec::new();
        for (column, id) in LANES.into_iter().enumerate() {
            let wanted = if fresh {
                0.0
            } else {
                self.column_scroll(column, &frame, &tops)
            };
            if fresh || wanted != self.task_list.board.scrolls[column] {
                self.task_list.board.scrolls[column] = wanted;
                tasks.push(scroll_to(id, 0.0, wanted));
            }
            self.task_list.board.put.0[column] = wanted;
        }
        let board = &mut self.task_list.board;
        let wanted = if fresh {
            0.0
        } else {
            board.x.clamp(0.0, frame.reach())
        };
        if fresh || wanted != board.x {
            board.x = wanted;
            tasks.push(scroll_to(BOARD, wanted, 0.0));
        }
        board.put.1 = wanted;
        Task::batch(tasks)
    }

    /// Put the board `x` along, as the view's own doing and no scroll of
    /// the user's: a card dragged near a side of the pane.
    pub(super) fn put_board(&mut self, x: f32) -> Task<Message> {
        let board = &mut self.task_list.board;
        board.x = x;
        board.put.1 = x;
        scroll_to(BOARD, x, 0.0)
    }

    /// A column scrolled to `offset`, or with no column the board sideways.
    pub(in crate::app) fn board_scrolled(&mut self, column: Option<usize>, offset: f32) {
        if column.is_some_and(|column| column >= 4) {
            return;
        }
        // Where the view itself last put the column, or the board, is no
        // scroll of the user's; anywhere else is, however small the steps
        // that led there.
        let board = &mut self.task_list.board;
        let put = match column {
            Some(column) => board.put.0[column],
            None => board.put.1,
        };
        let moved = (offset - put).abs() > 0.5;
        match column {
            Some(column) => board.scrolls[column] = offset,
            None => board.x = offset,
        }
        // The user has chosen what to look at: no reveal is still owed.
        if moved {
            board.awaited = None;
        }
        // The user scrolling ends an edit in place, writing nothing, as
        // scrolling the list does: a column's scroll when the card is in
        // it, the board's when it takes the card's column out of sight.
        let edited = (self.task_list.describe.as_ref()).map(|describe| describe.entry);
        let lost = edited.is_some_and(|entry| match column {
            Some(column) => {
                (self.task_list.listing.spot(entry)).is_some_and(|(at, _)| at == column)
            }
            None => !self.lane_in_sight(entry),
        });
        if moved && lost && self.cancel_describe() {
            self.task_list.stopped = true;
        }
        // An edit whose card is out of those built has no field.
        self.end_unbuilt_describe(0.0);
    }

    /// The first frame of a board that had just come to show has measured
    /// its room: the selected card is brought into sight in it. Nothing
    /// until that frame, and nothing after.
    pub(in crate::app) fn reveal_awaited(&mut self) -> Task<Message> {
        let board = &mut self.task_list.board;
        if !(board.awaited).is_some_and(|frames| board.frames.get() > frames) {
            return Task::none();
        }
        board.awaited = None;
        let selected = (self.task_list.selected.as_ref()).map(|selected| selected.entry);
        match selected.filter(|&entry| !self.card_in_sight(entry)) {
            Some(entry) => self.reveal_card(entry),
            None => Task::none(),
        }
    }

    /// The board under the view's controls, in the batch `serial`.
    pub(super) fn board_body(&self, filters: &TaskFilters, serial: u64) -> Element<'_, Message> {
        let hide_old = filters.hide_old;
        let board = responsive(move |size| self.board_columns(size, hide_old, serial));
        let held = self.task_list.board.drag.as_ref();
        let board = card_drag_area(
            board,
            self.card_ghost(),
            held.is_some(),
            held.is_some_and(|held| held.drag.is_dragging()),
            move |event| Message::TaskView(Event::Pointer { serial, event }),
        );
        probe(board, &self.task_list.drawn, Control::List).into()
    }

    /// The four columns in a pane of `size`.
    fn board_columns(&self, size: Size, hide_old: bool, serial: u64) -> Element<'_, Message> {
        let colors = self.definition.colors;
        let definition = self.definition;
        let list = &self.task_list;
        let listing = &list.listing;
        list.board.laid_out(size);
        let frame = Frame::of(size);
        let tops = self.column_tops(&frame);
        let built: Vec<Range<usize>> = (0..4)
            .map(|column| self.built_cards(column, &frame, &tops))
            .collect();
        // Only the cards built are drawn: forget where the others were. A
        // column's cards are entries in a row, after its head's.
        let entries: Vec<Range<usize>> = (built.iter().enumerate())
            .map(|(column, built)| match listing.entry_at(column, 0) {
                Some(first) => first + built.start..first + built.end,
                None => 0..0,
            })
            .collect();
        (list.drawn.borrow_mut()).retain(|(control, _)| match control {
            Control::Source(entry) | Control::Row(entry) | Control::Cell(entry, _) => {
                entries.iter().any(|built| built.contains(entry))
            }
            _ => true,
        });
        let edited = (list.describe.as_ref()).map(|describe| describe.entry);
        // A card dragged: where it would go, and which card it is.
        let target = (list.board.drag.as_ref()).and_then(|held| held.drag.target());
        let lifted = self.dragged_card();
        let mut lanes = row![].spacing(GAP).height(Fill);
        for (column, status) in COLUMNS.into_iter().enumerate() {
            let rows = (listing.groups.get(column)).map_or(&[][..], |group| &group.rows[..]);
            let mut head = row![chrome::label(
                task_list::column_name(status).to_uppercase(),
                11,
                colors.muted
            )
            .font(fonts::SEMIBOLD)]
            .spacing(6)
            .align_y(iced::Center);
            // Hide done leaves these two their last fortnight.
            if hide_old && status.is_finished() {
                head = head.push(chrome::label(
                    format!("\u{b7} {} days", task_list::OLD_DAYS),
                    11,
                    colors.faint,
                ));
            }
            head = head.push(iced::widget::space::horizontal()).push(
                chrome::label(rows.len().to_string(), 11, colors.muted).font(fonts::SEMIBOLD),
            );
            let head = container(head)
                .height(HEAD)
                .padding(Padding {
                    top: 2.0,
                    right: 4.0 + RAIL,
                    bottom: 0.0,
                    left: 4.0,
                })
                .clip(true);
            let shown = built[column].clone();
            let column_tops = &tops.columns[column];
            // A card is known by its task, and the one being edited by
            // that: where a rebuild adds or takes cards in one place, the
            // others keep their widgets, and the edited card its field's
            // caret and composition. Where it cannot (the toolkit matches
            // keys only across one such change), the field is given the
            // keyboard again (`task_describe::refocus`).
            let mut cards = iced::widget::keyed::Column::new()
                .width(Fill)
                .push(Slot::Above, Space::new().height(column_tops[shown.start]));
            for index in shown.clone() {
                let Some(entry) = listing.entry_at(column, index) else {
                    continue;
                };
                let record = &listing.records[rows[index]];
                let tall = column_tops[index + 1] - column_tops[index] - CARD_GAP;
                let slot = if edited == Some(entry) {
                    Slot::Edited
                } else {
                    Slot::Card(record.note, record.line)
                };
                let face = if lifted == Some(entry) {
                    Face::Lifted
                } else {
                    Face::Card
                };
                cards = cards.push(
                    slot,
                    card_slot(self.task_card(entry, record, frame.text, tall, serial, face)),
                );
            }
            cards = cards.push(
                Slot::Below,
                Space::new().height(tops.height(column) - column_tops[shown.end]),
            );
            let scroller = scrollable(cards)
                .id(LANES[column])
                .direction(Direction::Vertical(
                    Scrollbar::new().width(RAIL).scroller_width(RAIL),
                ))
                .height(Fill)
                .on_scroll(move |viewport| {
                    Message::TaskView(Event::BoardScrolled {
                        column: Some(column),
                        offset: viewport.absolute_offset().y,
                    })
                })
                .style(move |_, status| chrome::scrollbar(definition, status));
            let lane = container(column![head, scroller])
                .padding(Padding {
                    top: LANE_PAD,
                    right: LANE_PAD - RAIL,
                    bottom: LANE_PAD,
                    left: LANE_PAD,
                })
                .width(frame.column)
                .height(Fill)
                .clip(true)
                .style(move |_| container::Style {
                    background: Some(theme::color(colors.pane).into()),
                    // The column a release would move the card to.
                    border: iced::Border {
                        color: theme::color(if target == Some(column) {
                            colors.accent
                        } else {
                            colors.divider
                        }),
                        width: if target == Some(column) { 2.0 } else { 1.0 },
                        radius: 8.0.into(),
                    },
                    ..container::Style::default()
                });
            lanes = lanes.push(lane);
        }
        let content = container(lanes)
            .padding(PAD)
            .width(frame.wide)
            .height(size.height);
        scrollable(content)
            .id(BOARD)
            .direction(Direction::Horizontal(Scrollbar::default()))
            .width(Fill)
            .height(Fill)
            .on_scroll(|viewport| {
                Message::TaskView(Event::BoardScrolled {
                    column: None,
                    offset: viewport.absolute_offset().x,
                })
            })
            .style(move |_, status| chrome::scrollbar(definition, status))
            .into()
    }

    /// A key for the board itself, which has the keyboard: a row's keys
    /// act on the selected card, Enter opens its note, and the board's own
    /// keys move the selection or the card ([`App::task_board_key`]). Returns
    /// whether it stops its batch.
    pub(super) fn board_press(&mut self, press: &Press) -> (Task<Message>, bool) {
        if let Some(act) = crate::app::task_rows::RowAct::of(press) {
            return self.row_key(act);
        }
        if press.key == Key::Named(Named::Enter) {
            let entry = (self.task_list.selected.as_ref()).map(|selected| selected.entry);
            return match entry {
                Some(entry) => (self.open_task_at(entry), true),
                None => (Task::none(), false),
            };
        }
        self.task_board_key(press)
    }

    /// Scroll the column at `column` to `offset`, or with no column the
    /// board sideways, as far as each goes: the harness's scroll.
    #[cfg(feature = "smoke-test")]
    pub(in crate::app) fn scroll_board(
        &mut self,
        column: Option<usize>,
        offset: f32,
    ) -> Task<Message> {
        let frame = self.board_frame();
        let tops = self.column_tops(&frame);
        match column {
            Some(column) => {
                let reach = (tops.height(column) - frame.tall).max(0.0);
                let y = offset.clamp(0.0, reach);
                self.board_scrolled(Some(column), y);
                scroll_to(LANES[column], 0.0, y)
            }
            None => {
                let x = offset.clamp(0.0, frame.reach());
                self.board_scrolled(None, x);
                scroll_to(BOARD, x, 0.0)
            }
        }
    }

    /// Where the card at `entry`, or a part of it, shows in the window,
    /// given `at`, where it was laid out: a card is laid out in its column
    /// as if nothing were scrolled, and shows that far up its column and
    /// that far along the board.
    pub(in crate::app) fn card_shown_at(
        &self,
        entry: usize,
        at: iced::Rectangle,
    ) -> iced::Rectangle {
        let (scrolls, x) = self.board_offsets();
        let y = (self.task_list.listing.spot(entry))
            .and_then(|(column, _)| scrolls.get(column).copied())
            .unwrap_or(0.0);
        iced::Rectangle {
            x: at.x - x,
            y: at.y - y,
            ..at
        }
    }

    /// How far each column is scrolled, and the board sideways, as far
    /// as each now goes: what is drawn.
    pub(in crate::app) fn board_offsets(&self) -> ([f32; 4], f32) {
        let frame = self.board_frame();
        let tops = self.column_tops(&frame);
        let scrolls = std::array::from_fn(|column| self.column_scroll(column, &frame, &tops));
        (scrolls, self.task_list.board.x.clamp(0.0, frame.reach()))
    }

    /// The entries of the cards the board has built, column by column.
    #[cfg(any(test, feature = "smoke-test"))]
    pub(in crate::app) fn built_card_entries(&self) -> Vec<usize> {
        let frame = self.board_frame();
        let tops = self.column_tops(&frame);
        let listing = &self.task_list.listing;
        (0..4)
            .flat_map(|column| {
                self.built_cards(column, &frame, &tops)
                    .filter_map(move |index| listing.entry_at(column, index))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use wren_core::tasks_file::Layout;

    use super::super::keys::task_view_slots;
    use super::super::test_support::*;
    use crate::app::commands::{CommandId, Disposition};

    fn layout(app: &App) -> Layout {
        app.task_list.layout()
    }

    fn shift(press: Press) -> Press {
        Press {
            modifiers: Modifiers::SHIFT,
            ..press
        }
    }

    /// The switch, `B` and the palette command each flip the layout; the
    /// selection stays with its task, and only Board is written.
    #[test]
    fn the_switch_b_and_the_command_each_flip_the_layout() {
        let (directory, mut app) = fixture();
        batch(&mut app, &[letter("j"), letter("j")]);
        let chosen = selected(&app);
        assert_eq!(layout(&app), Layout::List);

        // A click on the Board segment.
        click(&mut app, Click::Layout(Layout::Board));
        assert_eq!(layout(&app), Layout::Board);
        assert_eq!(app.task_list.focus, None, "the body keeps the keyboard");
        assert_eq!(
            tasks_toml(&directory).unwrap(),
            "schema_version = 1\n\n[views.\".\"]\nlayout = \"board\"\n"
        );
        // A click on the segment pressed changes nothing.
        click(&mut app, Click::Layout(Layout::Board));
        assert_eq!(layout(&app), Layout::Board);
        // The board's hint names its own keys (item 12.3).
        assert_eq!(app.task_view_hint(), super::super::footer::BOARD_HINT);

        // `B`, and Shift+B, while the body has the keyboard.
        batch(&mut app, &[letter("b")]);
        assert_eq!(layout(&app), Layout::List);
        assert_eq!(selected(&app), chosen, "the selection kept its task");
        assert_eq!(tasks_toml(&directory).unwrap(), "schema_version = 1\n");
        batch(&mut app, &[shift(letter("B"))]);
        assert_eq!(layout(&app), Layout::Board);

        // The palette command, from the palette, which closes.
        let _ = app.dispatch(Command::Run(CommandId::CommandPalette));
        assert!(app.palette.is_some());
        let outcome = app.dispatch(Command::Run(CommandId::ToggleTaskBoard));
        assert!(outcome.processed.disposition.committed());
        let _ = app.update(Message::Tick);
        assert!(app.palette.is_none());
        assert_eq!(layout(&app), Layout::List);
        assert!(app.task_view_has_keys());
        assert_eq!(selected(&app), chosen);
        // Enter or Space on the switch flips it, and it keeps the keyboard.
        batch(&mut app, &[named(Named::Tab), named(Named::Tab)]);
        assert_eq!(app.task_list.focus, Some(Control::Layout));
        batch(&mut app, &[named(Named::Enter)]);
        assert_eq!(layout(&app), Layout::Board);
        assert_eq!(app.task_list.focus, Some(Control::Layout));
        batch(&mut app, &[named(Named::Space)]);
        assert_eq!(layout(&app), Layout::List);
        // The harness's control click presses it as Enter does.
        control(&mut app, Control::Layout);
        assert_eq!(layout(&app), Layout::Board);
        assert_eq!(app.task_list.focus, None);
    }

    /// `B` is the body's: on a control, under a menu or a held key's
    /// repeat it does nothing.
    #[test]
    fn b_is_read_only_while_the_body_has_the_keyboard() {
        let (directory, mut app) = fixture();
        // On a control the control's keys win.
        batch(&mut app, &[named(Named::Tab)]);
        assert_eq!(app.task_list.focus, Some(Control::Scope));
        batch(&mut app, &[letter("b")]);
        assert_eq!(layout(&app), Layout::List);
        // A menu over the view takes it: the owner menu has no B.
        batch(&mut app, &[named(Named::Escape)]);
        control(&mut app, Control::Owner);
        assert!(app.task_list.menu.is_some());
        batch(&mut app, &[letter("b")]);
        assert_eq!(layout(&app), Layout::List);
        assert!(app.task_list.menu.is_some());
        batch(&mut app, &[named(Named::Escape)]);
        assert!(app.task_list.menu.is_none());
        // A held B flips once.
        let held = Press {
            repeat: true,
            ..letter("b")
        };
        batch(&mut app, &[letter("b"), held.clone(), held]);
        assert_eq!(layout(&app), Layout::Board);
        // The description edited in place has its keys: B types there,
        // over the selected card (item 12.2) as over a row.
        for shown in [Layout::Board, Layout::List] {
            assert_eq!(layout(&app), shown);
            batch(&mut app, &[press(Key::Named(Named::F2), None)]);
            let instance = app.task_list.describe.as_ref().unwrap().instance;
            let serial = app.task_list.next_serial();
            let _ = app.update(Message::TaskView(Event::Field {
                serial,
                instance,
                event: crate::line_field::LineEvent::Typed("b".into()),
            }));
            assert_eq!(app.task_list.describe.as_ref().unwrap().text, "b");
            assert_eq!(layout(&app), shown);
            let _ = app.update(Message::TaskView(Event::Field {
                serial: app.task_list.next_serial(),
                instance,
                event: crate::line_field::LineEvent::Escape,
            }));
            let _ = app.update(Message::Key(Input::Nav(Nav::Escape)));
            assert!(app.task_list.describe.is_none());
            batch(&mut app, &[letter("b")]);
        }
        assert_eq!(layout(&app), Layout::Board);
        assert!(tasks_toml(&directory).is_some());
    }

    /// Switching is no stop in Back and Forward, and lets the held rows go.
    #[test]
    fn switching_is_no_history_stop_and_lets_held_rows_go() {
        let (_directory, mut app) = fixture();
        let roadmap = (app.model().unwrap().notes.iter())
            .find(|note| note.title == "Roadmap")
            .unwrap()
            .id;
        let _ = app.process_core(Op::OpenNote {
            note: Some(roadmap),
        });
        let _ = app.dispatch(Command::ShowTasks(Scope::Workspace));
        let _ = app.update(Message::Tick);
        let steps = |app: &App| (app.can_step(true), app.can_step(false));
        let before = steps(&app);
        assert_eq!(before, (true, false));
        // A row written is held where it stood.
        batch(&mut app, &[named(Named::Space)]);
        let _ = app.update(Message::Tick);
        assert!(!app.task_list.held.is_empty());
        batch(&mut app, &[letter("b")]);
        assert_eq!(layout(&app), Layout::Board);
        assert!(app.task_list.held.is_empty(), "the held rows let go");
        assert_eq!(steps(&app), before);
        batch(&mut app, &[letter("b")]);
        assert_eq!(steps(&app), before);
        let _ = app.dispatch(Command::Run(CommandId::ToggleTaskBoard));
        assert_eq!(steps(&app), before);
        // Back leaves the view at once, and Forward shows it on its board.
        let _ = app.dispatch(Command::Run(CommandId::Back));
        let _ = app.update(Message::Tick);
        assert_eq!(app.task_view(), None);
        assert_eq!(document(&app).as_deref(), Some("Work/Planning/Roadmap.md"));
        assert!(!app.command_enabled(CommandId::ToggleTaskBoard));
        let _ = app.dispatch(Command::Run(CommandId::Forward));
        let _ = app.update(Message::Tick);
        assert_eq!(app.task_view(), Some(&Scope::Workspace));
        assert_eq!(layout(&app), Layout::Board);
    }

    /// Each scope keeps its own layout across a restart; a filter change
    /// on the board writes its filter beside it.
    #[test]
    fn the_layout_survives_a_restart_for_each_scope() {
        let (directory, mut app) = fixture();
        batch(&mut app, &[letter("b")]);
        let group = Scope::Group(RelPath::new("Work/Planning").unwrap());
        let _ = app.dispatch(Command::ShowTasks(group.clone()));
        let _ = app.update(Message::Tick);
        assert_eq!(layout(&app), Layout::List);
        control(&mut app, Control::HideOld);
        assert_eq!(
            tasks_toml(&directory).unwrap(),
            "schema_version = 1\n\n[views.\".\"]\nlayout = \"board\"\n\n\
             [views.\"Work/Planning\"]\nhide_old = false\n"
        );
        drop(app);
        let mut app = launch(directory.path(), &root(&directory));
        let _ = app.dispatch(Command::ShowTasks(Scope::Workspace));
        let _ = app.update(Message::Tick);
        assert_eq!(layout(&app), Layout::Board);
        control(&mut app, Control::Owner);
        batch(&mut app, &[letter("m")]);
        assert_eq!(
            tasks_toml(&directory).unwrap(),
            "schema_version = 1\n\n[views.\".\"]\nlayout = \"board\"\nowner = \"me\"\n\n\
             [views.\"Work/Planning\"]\nhide_old = false\n"
        );
        let _ = app.dispatch(Command::ShowTasks(group));
        let _ = app.update(Message::Tick);
        assert_eq!(layout(&app), Layout::List);
        assert!(!app.task_list.listing.entries.is_empty());
    }

    /// The board hides the status chips, Show all and Group by, which are
    /// then no Tab stops; a control the switch hides gives the keyboard
    /// back to the body.
    #[test]
    fn the_board_hides_the_list_only_controls() {
        let (_directory, mut app) = fixture();
        control(&mut app, Control::Chip(1));
        let list = app.task_list.built.as_ref().unwrap().filters.clone();
        assert_eq!(
            task_view_slots(&list),
            [
                Some(Control::Scope),
                Some(Control::Layout),
                Some(Control::Chip(0)),
                Some(Control::Chip(1)),
                Some(Control::Chip(2)),
                Some(Control::Chip(3)),
                Some(Control::ShowAll),
                Some(Control::Owner),
                Some(Control::GroupBy),
                Some(Control::Due),
                Some(Control::Priority),
                Some(Control::HideOld),
                None,
            ]
        );
        // A chip has the keyboard when the command switches to the board.
        batch(
            &mut app,
            &[named(Named::Tab), named(Named::Tab), named(Named::Tab)],
        );
        assert_eq!(app.task_list.focus, Some(Control::Chip(0)));
        let _ = app.dispatch(Command::Run(CommandId::ToggleTaskBoard));
        let _ = app.update(Message::Tick);
        assert_eq!(layout(&app), Layout::Board);
        assert_eq!(app.task_list.focus, None);
        let board = app.task_list.built.as_ref().unwrap().filters.clone();
        assert_eq!(
            task_view_slots(&board),
            [
                Some(Control::Scope),
                Some(Control::Layout),
                Some(Control::Owner),
                Some(Control::Due),
                Some(Control::Priority),
                Some(Control::HideOld),
                None,
            ]
        );
        // Tab walks exactly those, and ← → keep to the controls.
        let mut walked = Vec::new();
        for _ in 0..7 {
            batch(&mut app, &[named(Named::Tab)]);
            walked.push(app.task_list.focus);
        }
        assert_eq!(walked, task_view_slots(&board));
        batch(&mut app, &[named(Named::Tab), named(Named::ArrowLeft)]);
        assert_eq!(app.task_list.focus, Some(Control::HideOld));
        // The status chips still remember their filter for the list.
        assert_eq!(board.statuses, list.statuses);
        // Where the chips and Group by were drawn is forgotten once the
        // board's bar is built: nothing hangs under them.
        let at = iced::Rectangle::new(iced::Point::ORIGIN, iced::Size::new(10.0, 10.0));
        (app.task_list.drawn.borrow_mut()).extend([
            (Control::Chip(0), at),
            (Control::ShowAll, at),
            (Control::GroupBy, at),
            (Control::Owner, at),
        ]);
        let _ = app.view();
        let drawn: Vec<Control> = (app.task_list.drawn.borrow().iter())
            .map(|(control, _)| *control)
            .collect();
        assert!(drawn.contains(&Control::Owner));
        assert!(!drawn.iter().any(|control| matches!(
            control,
            Control::Chip(_) | Control::ShowAll | Control::GroupBy
        )));
    }

    /// A switch, whatever makes it, closes the menu over the view; on the
    /// board a click on a control it does not draw does nothing.
    #[test]
    fn a_switch_closes_the_menu_and_hidden_controls_take_no_click() {
        let (directory, mut app) = fixture();
        control(&mut app, Control::GroupBy);
        assert!(app.task_list.menu.is_some());
        // The command as a configured shortcut runs it, the menu open.
        let _ = app.run_shortcut(CommandId::ToggleTaskBoard);
        let _ = app.update(Message::Tick);
        assert_eq!(layout(&app), Layout::Board);
        assert!(app.task_list.menu.is_none(), "Group by's menu closed");
        // The switch's own click closes a row's menu too.
        click(&mut app, Click::Layout(Layout::List));
        let row = Click::RowMenu {
            generation: app.task_list.generation,
            entry: app.task_list.selected.as_ref().unwrap().entry,
        };
        click(&mut app, row);
        assert!(app.task_list.menu.is_some());
        let _ = app.dispatch(Command::Run(CommandId::ToggleTaskBoard));
        assert!(app.task_list.menu.is_none(), "the row's menu closed");
        let _ = app.update(Message::Tick);
        let before = tasks_toml(&directory);
        for hidden in [Control::GroupBy, Control::Chip(1), Control::ShowAll] {
            control(&mut app, hidden);
            assert!(app.task_list.menu.is_none(), "{hidden:?}");
        }
        let filters = app.task_list.built.as_ref().unwrap().filters.clone();
        assert!(filters.statuses.is_empty());
        assert_eq!(tasks_toml(&directory), before);
        // What the board draws still takes its click.
        control(&mut app, Control::Owner);
        assert!(app.task_list.menu.is_some());
    }

    /// Ring 2's review, finding 3: a switch of layout stops the rest of its
    /// batch, whichever way it is made (`B`, the switch's Enter, a
    /// configured shortcut): what came after it was typed for the layout
    /// that showed, and the other may put another task under the
    /// selection. A shortcut's copy is still spent, and runs nothing.
    #[test]
    fn a_layout_switch_stops_the_rest_of_its_batch() {
        let (directory, mut app) = fixture_with("keybind = mod+j = tasks.toggle_board\n", None);
        let notes =
            |directory: &tempfile::TempDir| [STANDUP, ROADMAP].map(|note| on_disk(directory, note));
        let before = notes(&directory);
        // `B`, then Space: each way, the layout changes and nothing is
        // toggled.
        batch(&mut app, &[letter("b"), named(Named::Space)]);
        assert_eq!(layout(&app), Layout::Board);
        batch(&mut app, &[letter("b"), named(Named::Space)]);
        assert_eq!(layout(&app), Layout::List);
        // The shortcut, then Space.
        let toggle = chord(&app, "tasks.toggle_board", "j");
        batch(&mut app, &[toggle, named(Named::Space)]);
        assert_eq!(layout(&app), Layout::Board, "switched once");
        assert!(app.task_list.copies.is_empty(), "its copy spent");
        // The switch's Enter, then Space, which would press it again.
        batch(&mut app, &[named(Named::Tab), named(Named::Tab)]);
        assert_eq!(app.task_list.focus, Some(Control::Layout));
        batch(&mut app, &[named(Named::Enter), named(Named::Space)]);
        assert_eq!(layout(&app), Layout::List, "switched once");
        assert_eq!(notes(&directory), before);
        assert_eq!(notice(&app), "");
        // The next batch acts.
        batch(&mut app, &[named(Named::Space)]);
        assert_eq!(layout(&app), Layout::Board);
    }

    /// A held shortcut for `tasks.toggle_board` switches once, as a held
    /// `B` does: its repeats, each in a batch of its own, do nothing.
    #[test]
    fn a_held_board_shortcut_switches_once() {
        let (_directory, mut app) = fixture_with("keybind = mod+j = tasks.toggle_board\n", None);
        let toggle = chord(&app, "tasks.toggle_board", "j");
        batch(&mut app, std::slice::from_ref(&toggle));
        assert_eq!(layout(&app), Layout::Board);
        let held = Press {
            repeat: true,
            ..toggle
        };
        for _ in 0..3 {
            batch(&mut app, std::slice::from_ref(&held));
            assert_eq!(layout(&app), Layout::Board);
        }
        assert!(app.task_list.copies.is_empty(), "the repeats' copies spent");
    }

    /// Ring 2's review, finding 7: a switch refused (a `tasks.toml` of a
    /// later schema is read-only) changes nothing of the view: the rows
    /// held stay where they stood, and an edit in place goes on.
    #[test]
    fn a_refused_switch_keeps_the_held_rows_and_the_edit() {
        let (directory, mut app) = fixture_with("", Some("schema_version = 2\n"));
        let file = tasks_toml(&directory);
        // A priority lowered: the row is held where it stood.
        batch(&mut app, &[letter("-")]);
        let _ = app.update(Message::Tick);
        assert!(!app.task_list.held.is_empty());
        batch(&mut app, &[letter("b")]);
        assert_eq!(layout(&app), Layout::List, "refused");
        assert!(!app.task_list.held.is_empty(), "still held");
        // The command, from the field of an edit in place.
        batch(&mut app, &[press(Key::Named(Named::F2), None)]);
        assert!(app.task_list.describe.is_some());
        let _ = app.dispatch(Command::Run(CommandId::ToggleTaskBoard));
        let _ = app.update(Message::Tick);
        assert_eq!(layout(&app), Layout::List);
        assert!(app.task_list.describe.is_some(), "the edit goes on");
        assert!(!app.task_list.held.is_empty());
        // A click on the Board segment, refused, and on the List segment
        // pressed, keep the edit too.
        for layout_clicked in [Layout::Board, Layout::List] {
            click(&mut app, Click::Layout(layout_clicked));
            assert_eq!(layout(&app), Layout::List);
            assert!(app.task_list.describe.is_some(), "{layout_clicked:?}");
        }
        assert!(!app.task_list.held.is_empty());
        assert_eq!(tasks_toml(&directory), file);
    }

    /// The macOS View menu's Toggle Task Board follows the command: enabled
    /// while a view shows, greyed otherwise.
    #[test]
    fn the_menu_item_follows_the_view() {
        let (_directory, mut app) = fixture();
        let item = |app: &App| {
            (app.menu_synced.iter())
                .find(|(key, _)| *key == "tasks.toggle_board")
                .map(|(_, enabled)| *enabled)
        };
        let _ = app.update(Message::Tick);
        assert_eq!(item(&app), Some(true));
        let roadmap = (app.model().unwrap().notes.iter())
            .find(|note| note.title == "Roadmap")
            .unwrap()
            .id;
        let _ = app.process_core(Op::OpenNote {
            note: Some(roadmap),
        });
        let _ = app.update(Message::Tick);
        assert_eq!(app.task_view(), None);
        assert_eq!(item(&app), Some(false));
        let _ = app.dispatch(Command::ShowTasks(Scope::Workspace));
        let _ = app.update(Message::Tick);
        assert_eq!(item(&app), Some(true));
        let mut enabled = app.menu_enabled();
        assert!(enabled("tasks.toggle_board"));
    }

    /// The command lives only while a view shows, and not at all with
    /// tasks off.
    #[test]
    fn the_command_needs_a_view_and_tasks_on() {
        let (directory, mut app) = fixture();
        assert!(app.command_enabled(CommandId::ToggleTaskBoard));
        let roadmap = (app.model().unwrap().notes.iter())
            .find(|note| note.title == "Roadmap")
            .unwrap()
            .id;
        let _ = app.process_core(Op::OpenNote {
            note: Some(roadmap),
        });
        assert_eq!(app.task_view(), None);
        assert!(!app.command_enabled(CommandId::ToggleTaskBoard));
        let outcome = app.dispatch(Command::Run(CommandId::ToggleTaskBoard));
        assert_eq!(outcome.processed.disposition, Disposition::Blocked);
        assert_eq!(tasks_toml(&directory), None);
        drop(app);

        // Tasks off: no command, no key, no file.
        let config = directory.path().join("config.conf");
        std::fs::write(&config, "tasks = off\n").unwrap();
        let (mut app, _) = App::with_config(
            Options {
                editor: true,
                ..Options::default()
            },
            None,
            Some(config),
        );
        app.workspace_mode = true;
        app.session = Some(Session::open_with(&root(&directory), app.session_options()).unwrap());
        app.sync_editor(true);
        app.hydrate_navigation();
        assert!(CommandId::ToggleTaskBoard.tasks());
        assert!(!app.command_enabled(CommandId::ToggleTaskBoard));
        let outcome = app.dispatch(Command::Run(CommandId::ToggleTaskBoard));
        assert_eq!(outcome.processed.disposition, Disposition::Blocked);
        assert_eq!(app.preferences.keymap.accel("tasks.toggle_board"), None);
        assert_eq!(tasks_toml(&directory), None);
    }

    // ---- item 12.2: columns and cards ----

    use iced::Size;
    use wren_markdown::status::StatusType;

    use super::{Frame, CARD_GAP, MIN_COLUMN};
    use crate::app::task_list::{GroupKey, COLUMNS};

    /// The fixture's view of the workspace, on its board.
    fn board() -> (tempfile::TempDir, App) {
        let (directory, mut app) = fixture();
        batch(&mut app, &[letter("b")]);
        assert_eq!(layout(&app), Layout::Board);
        (directory, app)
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

    fn counts(app: &App) -> [usize; 4] {
        COLUMNS.map(|status| cards(app, status).len())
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

    fn on_disk(directory: &tempfile::TempDir, note: &str) -> String {
        std::fs::read_to_string(root(directory).join(note)).unwrap()
    }

    fn notice(app: &App) -> String {
        app.notice()
            .map(|shown| shown.notice.text())
            .unwrap_or_default()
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

    /// The undo chord, in a batch of its own.
    fn undo(app: &mut App) {
        let undo = chord(app, "edit.undo", "z");
        batch(app, &[undo]);
    }

    /// Lay the board out in a pane of this size, as a frame does.
    fn room(app: &mut App, width: f32, height: f32) {
        app.task_list.board.laid_out(Size::new(width, height));
    }

    const STANDUP: &str = "Work/Meetings/Standup.md";
    const ROADMAP: &str = "Work/Planning/Roadmap.md";
    const OPEN: [&str; 7] = [
        "Draft the Q1 plan",
        "Order badges",
        "Book the offsite @priya @Sam.Lee",
        "Ping finance @SAM",
        "Fix the date",
        "Write the retro",
        "Follow up with legal @priya",
    ];

    /// The board is built for itself: every status in its column, each
    /// task once, whatever chips and grouping the list keeps, which stay
    /// as they were for the list (12.1's review, finding 2).
    #[test]
    fn the_board_shows_every_status_whatever_the_lists_chips_and_grouping() {
        let (directory, mut app) = fixture();
        control(&mut app, Control::Chip(2));
        control(&mut app, Control::GroupBy);
        batch(&mut app, &[letter("o")]);
        let narrowed = descriptions(&app);
        assert_eq!(app.task_list.listing.shown, 3, "{narrowed:?}");
        batch(&mut app, &[letter("b")]);
        assert_eq!(layout(&app), Layout::Board);
        assert_eq!(cards(&app, StatusType::Open), OPEN);
        assert_eq!(cards(&app, StatusType::Doing), ["Review the budget @sam"]);
        assert_eq!(
            cards(&app, StatusType::Done),
            ["Close the sprint", "Send the minutes", "Tidy the wiki"]
        );
        assert_eq!(
            cards(&app, StatusType::Cancelled),
            ["Cancel the vendor call"]
        );
        assert_eq!(app.task_list.listing.shown, 12);
        assert_eq!(app.task_list.listing.rows().count(), 12, "each task once");
        // The selection, the harness's rows and the holds read that
        // listing: a card under the chip's and the grouping's reach.
        pick(&mut app, "Order badges");
        // The list's settings are kept beside the layout, untouched.
        let filters = app.task_list.built.as_ref().unwrap().filters.clone();
        assert_eq!(filters.statuses, [StatusType::Done]);
        assert_eq!(filters.group_by, wren_core::tasks_file::GroupBy::Owner);
        assert_eq!(
            tasks_toml(&directory).unwrap(),
            "schema_version = 1\n\n[views.\".\"]\ngroup = \"owner\"\nlayout = \"board\"\n\
             statuses = [\"done\"]\n"
        );
        // Back on the list they apply again, and the selection, on a task
        // they hide, goes to a row they show.
        batch(&mut app, &[letter("b")]);
        assert_eq!(descriptions(&app), narrowed);
        assert!(narrowed.contains(&selected(&app)));
        // The owner filter is the board's too.
        batch(&mut app, &[letter("b")]);
        control(&mut app, Control::Owner);
        batch(&mut app, &[letter("m")]);
        assert_eq!(counts(&app), [6, 1, 3, 1]);
        control(&mut app, Control::HideOld);
        assert_eq!(counts(&app), [6, 1, 4, 1]);
        assert!(cards(&app, StatusType::Done).contains(&"Archive old docs".to_owned()));
    }

    /// The row's keys act on the selected card through the row's own
    /// functions, each write with its message and its undo.
    #[test]
    fn a_rows_keys_act_on_the_selected_card() {
        let (directory, mut app) = board();
        assert_eq!(selected(&app), "Order badges", "kept from the list");
        // Space: done, in Done at once, at its sorted place, still selected.
        batch(&mut app, &[named(Named::Space)]);
        assert!(on_disk(&directory, STANDUP).contains("- [x] Order badges 🔺 ✅ 2026-11-19"));
        assert_eq!(cards(&app, StatusType::Open).len(), 6);
        assert_eq!(cards(&app, StatusType::Done)[0], "Order badges");
        assert_eq!(selected(&app), "Order badges");
        assert_eq!(
            notice(&app),
            format!("Done \u{b7} wrote line 5 of {STANDUP}")
        );
        // The undo chord puts the line back, and the card where it stood.
        undo(&mut app);
        assert!(on_disk(&directory, STANDUP).contains("- [ ] Order badges 🔺\n"));
        assert_eq!(cards(&app, StatusType::Open), OPEN);
        assert_eq!(selected(&app), "Order badges");
        assert!(notice(&app).starts_with("Undone: Done"), "{}", notice(&app));
        // The toggle chord is Space's.
        let toggle = enter_chord(&app, "markdown.toggle_task");
        batch(&mut app, &[toggle]);
        assert_eq!(cards(&app, StatusType::Done)[0], "Order badges");
        undo(&mut app);
        assert_eq!(cards(&app, StatusType::Open), OPEN);
        // - and +: the priority, the card held where it stands.
        batch(&mut app, &[letter("-")]);
        assert!(on_disk(&directory, STANDUP).contains("- [ ] Order badges ⏫\n"));
        batch(&mut app, &[letter("+")]);
        assert!(on_disk(&directory, STANDUP).contains("- [ ] Order badges 🔺\n"));
        assert_eq!(cards(&app, StatusType::Open), OPEN);
        // S, P: the menus, over the card; a choice writes it.
        batch(&mut app, &[letter("s")]);
        let menu = app.task_list.menu.as_ref().expect("the status menu");
        assert!(matches!(menu.purpose, MenuFor::Row { .. }));
        let doing = (menu.rows().iter())
            .position(|row| row.label.starts_with("Doing"))
            .unwrap();
        batch(&mut app, &vec![named(Named::ArrowDown); doing]);
        batch(&mut app, &[named(Named::Enter)]);
        assert!(app.task_list.menu.is_none());
        assert!(on_disk(&directory, STANDUP).contains("- [/] Order badges 🔺\n"));
        assert_eq!(
            cards(&app, StatusType::Doing),
            ["Order badges", "Review the budget @sam"]
        );
        assert_eq!(selected(&app), "Order badges");
        batch(&mut app, &[letter("p")]);
        assert!(app.task_list.menu.is_some(), "the priority menu");
        batch(&mut app, &[named(Named::Escape)]);
        assert!(app.task_list.menu.is_none());
        // D: the calendar; E: the form. Each over the card's task.
        batch(&mut app, &[letter("d")]);
        assert!(app.calendar.is_some());
        let _ = app.update(Message::Calendar(crate::app::calendar::Event::Field(
            crate::date_field::FieldEvent::Escape,
        )));
        let _ = app.update(Message::Key(Input::Nav(Nav::Escape)));
        assert!(app.calendar.is_none() && app.task_view_has_keys());
        batch(&mut app, &[letter("e")]);
        assert!(app.task_form.is_some());
        let _ = app.update(Message::TaskForm(
            crate::app::task_form::Event::Description("Order the badges".into()),
        ));
        let _ = app.update(Message::TaskForm(crate::app::task_form::Event::Save));
        assert!(app.task_form.is_none() && app.task_view_has_keys());
        assert!(on_disk(&directory, STANDUP).contains("- [/] Order the badges 🔺\n"));
        assert_eq!(selected(&app), "Order the badges");
        // F2: the description in place, on the card.
        batch(&mut app, &[press(Key::Named(Named::F2), None)]);
        let describe = app.task_list.describe.as_ref().expect("the field");
        assert_eq!(describe.text, "Order the badges");
        assert_eq!(describe.group, GroupKey::Column(StatusType::Doing));
        let instance = describe.instance;
        for event in [
            crate::line_field::LineEvent::Typed("Order badges".into()),
            crate::line_field::LineEvent::Enter,
        ] {
            let _ = app.update(Message::TaskView(Event::Field {
                serial: app.task_list.next_serial(),
                instance,
                event,
            }));
        }
        assert!(app.task_list.describe.is_none());
        assert!(on_disk(&directory, STANDUP).contains("- [/] Order badges 🔺\n"));
        // R lets the cards written go where they belong; here they are.
        assert!(!app.task_list.held.is_empty());
        batch(&mut app, &[letter("r")]);
        assert!(app.task_list.held.is_empty());
        assert_eq!(selected(&app), "Order badges");
        // Enter opens the note at the card's line; what follows it in its
        // batch is dropped.
        batch(&mut app, &[named(Named::Enter), named(Named::Space)]);
        assert!(app.task_view().is_none());
        assert_eq!(document(&app).as_deref(), Some(STANDUP));
        assert_eq!(app.editor.cursor().position.line, 4);
        assert!(app.editor.text().contains("- [/] Order badges 🔺\n"));
    }

    /// §11's order rule through real writes: a status change moves the
    /// card at once and keeps it shown, another write holds it in place,
    /// and R, a filter, the layout, another scope and leaving the view
    /// each let it go.
    #[test]
    fn a_status_write_moves_the_card_and_other_writes_hold_it_until_let_go() {
        let (directory, mut app) = board();
        // Under Overdue alone, the one overdue card.
        control(&mut app, Control::Due);
        batch(&mut app, &[letter("o")]);
        assert_eq!(counts(&app), [1, 0, 0, 0]);
        assert_eq!(selected(&app), "Draft the Q1 plan");
        // Done, it is no longer overdue: it moves to Done and stays shown.
        batch(&mut app, &[named(Named::Space)]);
        assert!(on_disk(&directory, ROADMAP).contains("- [x] Draft the Q1 plan"));
        assert_eq!(counts(&app), [0, 0, 1, 0]);
        assert_eq!(selected(&app), "Draft the Q1 plan");
        assert_eq!(app.task_list.held.len(), 1);
        // R lets it go: the filter hides it.
        batch(&mut app, &[letter("r")]);
        assert_eq!(counts(&app), [0; 4]);
        assert!(app.task_list.selected.is_none());
        control(&mut app, Control::Due);
        batch(&mut app, &[letter("a")]);
        assert_eq!(
            cards(&app, StatusType::Done)[0],
            "Draft the Q1 plan",
            "High, the first of Done"
        );

        // Another write: the last card of Open raised to Highest would
        // stand second, and stays last.
        let last = "Follow up with legal @priya";
        let raised = |app: &App| {
            let open = cards(app, StatusType::Open);
            open.iter().position(|card| card == last)
        };
        let raise = |app: &mut App| {
            pick(app, last);
            for _ in 0..5 {
                batch(app, &[letter("+")]);
            }
        };
        let lower = |app: &mut App| {
            pick(app, last);
            for _ in 0..5 {
                batch(app, &[letter("-")]);
            }
            batch(app, &[letter("r")]);
        };
        raise(&mut app);
        assert!(on_disk(&directory, STANDUP).contains("@priya 🔺 📅 2026-11-20"));
        assert_eq!(raised(&app), Some(5), "held, the last of the six");
        // R.
        batch(&mut app, &[letter("R")]);
        assert_eq!(raised(&app), Some(0));
        assert_eq!(selected(&app), last);
        // A second filter change.
        lower(&mut app);
        assert_eq!(raised(&app), Some(5));
        raise(&mut app);
        assert_eq!(raised(&app), Some(5));
        control(&mut app, Control::HideOld);
        assert_eq!(raised(&app), Some(0));
        control(&mut app, Control::HideOld);
        // The layout: 12.1's rule.
        lower(&mut app);
        raise(&mut app);
        assert_eq!(raised(&app), Some(5));
        // A switch stops its batch (ring 2's review, finding 3): one each.
        batch(&mut app, &[letter("b")]);
        batch(&mut app, &[letter("b")]);
        assert_eq!(layout(&app), Layout::Board);
        assert_eq!(raised(&app), Some(0));
        // Another scope.
        lower(&mut app);
        raise(&mut app);
        assert_eq!(raised(&app), Some(5));
        let meetings = Scope::Group(RelPath::new("Work/Meetings").unwrap());
        let _ = app.dispatch(Command::ShowTasks(meetings.clone()));
        let _ = app.update(Message::Tick);
        assert!(app.task_list.held.is_empty());
        batch(&mut app, &[letter("b")]);
        assert_eq!(layout(&app), Layout::Board);
        assert_eq!(raised(&app), Some(0));
        // Leaving the view, for the card's note, and coming back to it.
        lower(&mut app);
        raise(&mut app);
        assert_eq!(raised(&app), Some(2), "held, the last of Meetings' three");
        batch(&mut app, &[named(Named::Enter)]);
        let _ = app.update(Message::Tick);
        assert!(app.task_view().is_none());
        assert!(app.task_list.held.is_empty());
        let _ = app.dispatch(Command::Run(CommandId::Back));
        let _ = app.update(Message::Tick);
        assert_eq!(app.task_view(), Some(&meetings));
        assert_eq!(layout(&app), Layout::Board);
        assert_eq!(raised(&app), Some(0));
    }

    /// A card moved by a status write and then written again is held
    /// where the move put it, and an undone move puts it back where it
    /// stood (the orchestrator's decision, discovery/tasks-build.md §10).
    #[test]
    fn a_moved_card_is_held_where_it_went_and_undo_puts_it_back() {
        let (_directory, mut app) = board();
        let at = |app: &App, status: StatusType| {
            (cards(app, status).iter()).position(|card| card == "Write the retro")
        };
        pick(&mut app, "Write the retro");
        assert_eq!(at(&app, StatusType::Open), Some(5));
        // Low to Highest: held sixth, where Highest would stand second.
        for _ in 0..4 {
            batch(&mut app, &[letter("+")]);
        }
        assert_eq!(at(&app, StatusType::Open), Some(5));
        // Done: the first of Done, at once.
        batch(&mut app, &[named(Named::Space)]);
        assert_eq!(at(&app, StatusType::Done), Some(0));
        // Undone, it is back where it stood, not where Highest sorts.
        undo(&mut app);
        assert_eq!(at(&app, StatusType::Open), Some(5));
        batch(&mut app, &[named(Named::Space)]);
        assert_eq!(at(&app, StatusType::Done), Some(0));
        // Lowered to Lowest it would stand last in Done: held first.
        for _ in 0..5 {
            batch(&mut app, &[letter("-")]);
        }
        assert_eq!(at(&app, StatusType::Done), Some(0));
        assert_eq!(app.task_list.held.len(), 1);
        assert_eq!(
            app.task_list.held[0].places[0].group,
            GroupKey::Column(StatusType::Done)
        );
        // Open again: at its sorted place, the last, its old place forgotten.
        batch(&mut app, &[named(Named::Space)]);
        assert_eq!(at(&app, StatusType::Open), Some(6));
        assert_eq!(selected(&app), "Write the retro");
    }

    /// The selected card is kept in sight: when it is selected, when a
    /// write moves it to another column, and across a switch of layout.
    #[test]
    fn the_selected_card_is_kept_in_sight() {
        let (_directory, mut app) = board();
        // Room for about two cards a column.
        room(&mut app, 900.0, 240.0);
        let frame = app.board_frame();
        assert!(frame.tall < 200.0 && frame.column > MIN_COLUMN);
        let sight = |app: &App| app.card_in_sight(app.task_list.selected.as_ref().unwrap().entry);
        assert!(sight(&app), "Order badges, the second of Open");
        assert_eq!(app.task_list.board.scrolls, [0.0; 4]);
        // Selecting a card out of sight scrolls its column to it.
        let last = "Follow up with legal @priya";
        assert!(!app.card_in_sight(entry(&app, last)));
        pick(&mut app, last);
        assert!(sight(&app));
        let scrolled = app.task_list.board.scrolls[0];
        assert!(scrolled > 0.0);
        // Its bottom at the bottom of the cards in view.
        let tops = app.column_tops(&frame);
        let bottom = tops.columns[0][7] - CARD_GAP;
        assert_eq!(scrolled, bottom - frame.tall);
        // Where it shows is where it was laid out, less its column's scroll.
        let laid = iced::Rectangle::new(iced::Point::new(40.0, 600.0), Size::new(184.0, 60.0));
        let card = Control::Row(entry(&app, last));
        (app.task_list.drawn.borrow_mut()).push((card, laid));
        assert_eq!(app.task_control_at(card).unwrap().y, 600.0 - scrolled);
        // Done, it goes to the end of Done (Lowest), which scrolls to it;
        // Open, with a card fewer, stays as far down as it goes.
        batch(&mut app, &[named(Named::Space)]);
        assert_eq!(cards(&app, StatusType::Done).last().unwrap(), last);
        assert!(sight(&app), "{:?}", app.task_list.board.scrolls);
        assert!(app.task_list.board.scrolls[2] > 0.0);
        let tops = app.column_tops(&app.board_frame());
        assert_eq!(
            app.task_list.board.scrolls[0],
            tops.columns[0][6] - frame.tall
        );
        // A rebuild that is not the user's (the index's own) keeps it in
        // sight too; one scrolled out of sight by the user is left there.
        undo(&mut app);
        assert!(sight(&app));
        let serial = app.task_list.next_serial();
        let _ = serial;
        let _ = app.update(Message::TaskView(Event::BoardScrolled {
            column: Some(0),
            offset: 0.0,
        }));
        assert!(!sight(&app));
        pick(&mut app, "Draft the Q1 plan");
        batch(&mut app, &[letter("+")]);
        assert_eq!(app.task_list.board.scrolls[0], 0.0);

        // To the list and back: the task stays selected, and in sight.
        pick(&mut app, last);
        batch(&mut app, &[letter("b")]);
        assert_eq!(layout(&app), Layout::List);
        assert_eq!(selected(&app), last);
        batch(&mut app, &[letter("b")]);
        assert_eq!(selected(&app), last);
        assert!(sight(&app), "{:?}", app.task_list.board.scrolls);
        assert!(app.task_list.board.scrolls[0] > 0.0);
        // Another scope starts every column at its top.
        let planning = Scope::Group(RelPath::new("Work/Planning").unwrap());
        let _ = app.dispatch(Command::ShowTasks(planning));
        let _ = app.update(Message::Tick);
        batch(&mut app, &[letter("b")]);
        assert_eq!(app.task_list.board.scrolls, [0.0; 4]);
        assert_eq!(app.task_list.board.x, 0.0);
    }

    /// Below four columns of the least width the board scrolls sideways,
    /// and a card selected in a column out of sight brings it in.
    #[test]
    fn a_narrow_board_keeps_its_columns_width_and_scrolls_sideways() {
        let (_directory, mut app) = board();
        let wide = Frame::of(Size::new(1300.0, 600.0));
        assert!(wide.column > MIN_COLUMN && wide.wide <= 1300.0);
        assert_eq!(wide.reach(), 0.0);
        room(&mut app, 520.0, 600.0);
        let frame = app.board_frame();
        assert_eq!(frame.column, MIN_COLUMN);
        assert_eq!(frame.wide, 4.0 * MIN_COLUMN + 54.0);
        assert_eq!(frame.reach(), frame.wide - 520.0);
        // Open and Doing are in sight; Cancelled is not.
        assert!(app.card_in_sight(entry(&app, "Review the budget @sam")));
        let call = "Cancel the vendor call";
        assert!(!app.card_in_sight(entry(&app, call)));
        pick(&mut app, call);
        assert_eq!(app.task_list.board.x, frame.reach(), "as far as it goes");
        assert!(app.card_in_sight(entry(&app, call)));
        assert!(!app.card_in_sight(entry(&app, "Order badges")));
        // A card is laid out as if nothing were scrolled: where it shows,
        // and so where its menus hang, is that far to the left.
        let laid = iced::Rectangle::new(iced::Point::new(700.0, 90.0), Size::new(184.0, 60.0));
        let card = Control::Row(entry(&app, call));
        (app.task_list.drawn.borrow_mut()).push((card, laid));
        let shown = app.task_control_at(card).unwrap();
        assert_eq!((shown.x, shown.y), (700.0 - frame.reach(), 90.0));
        assert_eq!(shown.size(), laid.size());
        assert_eq!(
            app.task_control_at(Control::List),
            app.task_list.drawn(Control::List)
        );
        // Back to the first column.
        pick(&mut app, "Order badges");
        assert_eq!(app.task_list.board.x, 0.0);
        // The user's scroll is the board's; a wider pane has nowhere to
        // scroll to, and the next build says so.
        let _ = app.update(Message::TaskView(Event::BoardScrolled {
            column: None,
            offset: 120.0,
        }));
        assert_eq!(app.task_list.board.x, 120.0);
        room(&mut app, 1300.0, 600.0);
        assert!(app.card_in_sight(entry(&app, call)));
        batch(&mut app, &[letter("r")]);
        let _ = app.update(Message::Tick);
        control(&mut app, Control::HideOld);
        assert_eq!(app.task_list.board.x, 0.0);
    }

    /// In a pane with room for a column but not the space either side of
    /// it, a reveal shows the whole column, and a second keeps it there.
    #[test]
    fn a_column_that_fits_without_its_margins_shows_whole() {
        let (_directory, mut app) = board();
        room(&mut app, 210.0, 600.0);
        let doing = "Review the budget @sam";
        let card = entry(&app, doing);
        assert!(!app.card_in_sight(card));
        pick(&mut app, doing);
        assert!(app.card_in_sight(card));
        let x = app.task_list.board.x;
        assert_eq!(
            x,
            super::PAD + 2.0 * MIN_COLUMN + super::GAP - 210.0,
            "to its right edge"
        );
        let _ = app.reveal_card(card);
        assert_eq!(app.task_list.board.x, x, "a second reveal keeps it");
        assert!(app.card_in_sight(card));
    }

    /// An empty column is still a column, and the view of a board with
    /// none, some or all of its columns empty is built.
    #[test]
    fn empty_columns_stand_with_the_others() {
        let (_directory, mut app) = board();
        control(&mut app, Control::Owner);
        let priya = (app.task_list.menu.as_ref().unwrap().rows().iter())
            .position(|row| row.label == "@priya")
            .unwrap();
        batch(&mut app, &vec![named(Named::ArrowDown); priya]);
        batch(&mut app, &[named(Named::Enter)]);
        assert_eq!(counts(&app), [2, 0, 0, 0]);
        assert_eq!(app.task_list.listing.groups.len(), 4);
        let _ = app.view();
        let frame = Frame::of(Size::new(900.0, 500.0));
        let tops = app.column_tops(&frame);
        assert_eq!(tops.columns[1], [0.0], "no card, no height");
        let _ = app.board_columns(Size::new(900.0, 500.0), true, 1);
        // Its one card done, Open is empty in its turn and Done is not.
        pick(&mut app, "Follow up with legal @priya");
        batch(&mut app, &[named(Named::Space)]);
        pick(&mut app, "Book the offsite @priya @Sam.Lee");
        batch(&mut app, &[named(Named::Space)]);
        assert_eq!(counts(&app), [0, 0, 2, 0]);
        let _ = app.board_columns(Size::new(900.0, 500.0), true, 2);
        // With no task at all, four empty columns.
        control(&mut app, Control::Due);
        batch(&mut app, &[letter("o")]);
        batch(&mut app, &[letter("r")]);
        assert_eq!(counts(&app), [0; 4]);
        assert!(app.task_list.selected.is_none());
        let _ = app.board_columns(Size::new(900.0, 500.0), true, 3);
        // No card: the row's keys do nothing.
        batch(&mut app, &[named(Named::Space), named(Named::Enter)]);
        assert!(app.task_view().is_some());
    }

    /// A workspace whose one group holds the note `B`, reading `text`,
    /// beside an empty `A`, with the view of the workspace on its board.
    fn board_of(text: &str) -> (tempfile::TempDir, App) {
        let directory = crate::test_support::tempdir();
        let root = directory.path().join("workspace");
        std::fs::create_dir_all(root.join("Work/Tasks")).unwrap();
        std::fs::write(root.join("Work/Tasks/A.md"), "# A\n").unwrap();
        std::fs::write(root.join("Work/Tasks/B.md"), text).unwrap();
        let mut app = launch(directory.path(), &root);
        let _ = app.dispatch(Command::ShowTasks(Scope::Workspace));
        let _ = app.update(Message::Tick);
        batch(&mut app, &[letter("b")]);
        assert_eq!(layout(&app), Layout::Board);
        (directory, app)
    }

    /// `B` changed outside Wren, and the scan that finds it.
    fn rescan(directory: &tempfile::TempDir, app: &mut App, text: &str) {
        std::fs::write(root(directory).join("Work/Tasks/B.md"), text).unwrap();
        let _ = app.process_core(Op::Reconcile);
        let _ = app.update(Message::Tick);
    }

    fn selected_line(app: &App) -> usize {
        app.task_list.selected.as_ref().unwrap().key.line
    }

    /// The selection follows its task through a rebuild, and never goes
    /// to another that reads the same: once its task is gone, or cannot be
    /// told from a twin, it is the card at its place (ring 1's rule for a
    /// row, whose keys act on what the ring shows). On both layouts, which
    /// share the rule.
    #[test]
    fn the_selection_never_goes_to_a_twin_and_a_gone_card_s_stays_at_its_place() {
        const TWINS: &str = "- [ ] Alpha\n- [ ] Twin\n- [ ] Beta\n- [ ] Gamma\n- [ ] Twin\n";
        for shown in [Layout::Board, Layout::List] {
            let (directory, mut app) = board_of(TWINS);
            if shown == Layout::List {
                batch(&mut app, &[letter("b")]);
            }
            assert_eq!(layout(&app), shown);
            let pick_line = |app: &mut App, line: usize| {
                let listing = &app.task_list.listing;
                let entry = (listing.rows())
                    .find(|&row| listing.record(row).unwrap().line == line)
                    .unwrap();
                let select = Click::Select {
                    generation: app.task_list.generation,
                    entry,
                };
                click(app, select);
            };
            // The first Twin, deleted outside Wren: the Twin left, three
            // lines on, is another task. The selection goes to the card
            // at its place, Beta, not to the task that reads the same.
            pick_line(&mut app, 1);
            assert_eq!((selected(&app).as_str(), selected_line(&app)), ("Twin", 1));
            rescan(
                &directory,
                &mut app,
                "- [ ] Alpha\n- [ ] Beta\n- [ ] Gamma\n- [ ] Twin\n",
            );
            assert_eq!(selected(&app), "Beta", "{shown:?}");
            // A card deleted, with no twin: the card at its place.
            rescan(
                &directory,
                &mut app,
                "- [ ] Alpha\n- [ ] Gamma\n- [ ] Twin\n",
            );
            assert_eq!(selected(&app), "Gamma", "{shown:?}");
            // A task that only moved in its note is followed there.
            rescan(
                &directory,
                &mut app,
                "# B\n\n- [ ] Alpha\n- [ ] Gamma\n- [ ] Twin\n",
            );
            assert_eq!((selected(&app).as_str(), selected_line(&app)), ("Gamma", 3));
            // Two that read the same, both moved: neither can be told from
            // the other, so the selection stays at its place.
            rescan(&directory, &mut app, TWINS);
            pick_line(&mut app, 4);
            rescan(
                &directory,
                &mut app,
                "- [ ] Twin\n- [ ] Alpha\n- [ ] Beta\n- [ ] Twin\n- [ ] Gamma\n",
            );
            assert_eq!(selected(&app), "Gamma", "{shown:?}: the last, at its place");
            // The last card deleted: the one now last.
            rescan(&directory, &mut app, "- [ ] Twin\n- [ ] Alpha\n");
            assert_eq!(selected(&app), "Alpha", "{shown:?}");
        }
    }

    /// Undo puts a moved card back where its move took it from, even
    /// after a write in its new column, itself undone first (Codex review
    /// of 12.2, finding 2).
    #[test]
    fn undoing_a_write_in_the_new_column_and_then_the_move_puts_the_card_back() {
        let (directory, mut app) = board();
        let at = |app: &App, status: StatusType| {
            (cards(app, status).iter()).position(|card| card == "Write the retro")
        };
        pick(&mut app, "Write the retro");
        for _ in 0..4 {
            batch(&mut app, &[letter("+")]);
        }
        assert_eq!(at(&app, StatusType::Open), Some(5), "Highest, held sixth");
        batch(&mut app, &[named(Named::Space)]);
        assert_eq!(at(&app, StatusType::Done), Some(0));
        // A write in Done holds it there, and forgets Open.
        batch(&mut app, &[letter("-")]);
        assert!(on_disk(&directory, ROADMAP).contains("- [x] Write the retro ⏫"));
        assert_eq!(at(&app, StatusType::Done), Some(0));
        // The first undo restores the priority; the card stays in Done.
        undo(&mut app);
        assert!(on_disk(&directory, ROADMAP).contains("- [x] Write the retro 🔺"));
        assert_eq!(at(&app, StatusType::Done), Some(0));
        // The second undoes the move: back in Open, sixth, where it was
        // held, not second, where Highest sorts.
        undo(&mut app);
        assert!(on_disk(&directory, ROADMAP).contains("- [ ] Write the retro 🔺"));
        assert_eq!(at(&app, StatusType::Open), Some(5));
        assert_eq!(selected(&app), "Write the retro");
        // And the ones before it leave it there.
        undo(&mut app);
        assert_eq!(at(&app, StatusType::Open), Some(5));
        // Let go and held anew, an older write's undo moves nothing: the
        // hold is no longer where that write left it.
        batch(&mut app, &[letter("r")]);
        let sorted = at(&app, StatusType::Open).unwrap();
        batch(&mut app, &[letter("+")]);
        undo(&mut app);
        undo(&mut app);
        assert_eq!(at(&app, StatusType::Open), Some(sorted));
    }

    /// A hold has an identity: what an earlier write knew of a hold since
    /// let go is not put on the one made after (Codex's second review of
    /// 12.2).
    #[test]
    fn an_older_undo_leaves_a_hold_made_since_where_it_is() {
        let (directory, mut app) = board_of("- [ ] Card\n- [ ] Other\n");
        pick(&mut app, "Card");
        // Into Done, empty until now, and a priority there.
        batch(&mut app, &[named(Named::Space)]);
        batch(&mut app, &[letter("+")]);
        assert_eq!(cards(&app, StatusType::Done), ["Card"]);
        let first = app.task_list.held[0].id;
        // R lets it go; a description edited and undone holds it anew, at
        // the first place of Done.
        batch(&mut app, &[letter("r")]);
        assert!(app.task_list.held.is_empty());
        batch(&mut app, &[press(Key::Named(Named::F2), None)]);
        let instance = app.task_list.describe.as_ref().unwrap().instance;
        for event in [
            crate::line_field::LineEvent::Typed("Card two".into()),
            crate::line_field::LineEvent::Enter,
        ] {
            let _ = app.update(Message::TaskView(Event::Field {
                serial: app.task_list.next_serial(),
                instance,
                event,
            }));
        }
        undo(&mut app);
        assert_eq!(cards(&app, StatusType::Done), ["Card"]);
        assert_eq!(app.task_list.held.len(), 1);
        assert_ne!(app.task_list.held[0].id, first, "a hold of its own");
        // A task of a higher priority comes into Done: the card, held,
        // stays first.
        let text = std::fs::read_to_string(root(&directory).join("Work/Tasks/B.md")).unwrap();
        rescan(
            &directory,
            &mut app,
            &format!("{text}- [x] Newer 🔺 ✅ 2026-11-19\n"),
        );
        assert_eq!(cards(&app, StatusType::Done), ["Card", "Newer"]);
        // The older priority write undone: its hold is gone, and this one
        // keeps its place.
        undo(&mut app);
        assert!(notice(&app).starts_with("Undone:"), "{}", notice(&app));
        assert_eq!(cards(&app, StatusType::Done), ["Card", "Newer"]);
    }

    /// Undoing a move puts the card back where it left from, the column
    /// and place it stood at, not where an older hold of it stood (Codex's
    /// second review of 12.2).
    #[test]
    fn undoing_a_second_move_puts_the_card_back_where_the_first_left_it() {
        let (directory, mut app) = board_of("- [ ] Card\n- [ ] Other\n");
        pick(&mut app, "Card");
        // Open to Doing, by the status menu; then Doing to Done.
        batch(&mut app, &[letter("s")]);
        let doing = (app.task_list.menu.as_ref().unwrap().rows().iter())
            .position(|row| row.label.starts_with("Doing"))
            .unwrap();
        batch(&mut app, &vec![named(Named::ArrowDown); doing]);
        batch(&mut app, &[named(Named::Enter)]);
        assert_eq!(cards(&app, StatusType::Doing), ["Card"]);
        batch(&mut app, &[named(Named::Space)]);
        assert_eq!(cards(&app, StatusType::Done), ["Card"]);
        // A task of a higher priority comes into Doing.
        let text = std::fs::read_to_string(root(&directory).join("Work/Tasks/B.md")).unwrap();
        rescan(&directory, &mut app, &format!("{text}- [/] Hot 🔺\n"));
        assert_eq!(cards(&app, StatusType::Doing), ["Hot"]);
        // The second move undone: back in Doing, first, where it stood.
        undo(&mut app);
        assert_eq!(cards(&app, StatusType::Doing), ["Card", "Hot"]);
        // And the first: back in Open, where that one took it from.
        undo(&mut app);
        assert_eq!(cards(&app, StatusType::Open), ["Card", "Other"]);
    }

    /// The reveal a new board owes its first frame is the selection's as
    /// it then is, an edit opened meanwhile included, and is not owed once
    /// the user has scrolled (Codex's second review of 12.2).
    #[test]
    fn the_first_frame_s_reveal_follows_the_selection_and_yields_to_a_scroll() {
        let call = "Cancel the vendor call";
        let sideways = |app: &mut App, offset: f32| {
            let _ = app.update(Message::TaskView(Event::BoardScrolled {
                column: None,
                offset,
            }));
        };
        // F2 before the board is first measured: the same card is selected
        // again, in the room the board is taken to have. Its first frame
        // still brings it, and its field, into sight.
        let (_directory, mut app) = fixture();
        pick(&mut app, call);
        batch(&mut app, &[letter("b")]);
        batch(&mut app, &[press(Key::Named(Named::F2), None)]);
        assert!(app.task_list.describe.is_some());
        assert_eq!(app.task_list.board.x, 0.0);
        room(&mut app, 520.0, 600.0);
        let _ = app.update(Message::Tick);
        let reach = app.board_frame().reach();
        assert_eq!(app.task_list.board.x, reach);
        assert!(app.card_in_sight(entry(&app, call)));
        // The board's own scroll, as its scroller then reports it, ends
        // no edit.
        sideways(&mut app, reach);
        assert!(app.task_list.describe.is_some());

        // The user scrolling first, before any message after the first
        // frame: the scroll stands, and nothing is revealed over it.
        let (_directory, mut app) = fixture();
        pick(&mut app, "Order badges");
        batch(&mut app, &[letter("b")]);
        room(&mut app, 520.0, 600.0);
        sideways(&mut app, reach);
        assert_eq!(app.task_list.board.x, reach);
        assert!(!app.card_in_sight(entry(&app, "Order badges")));
        let _ = app.update(Message::Tick);
        assert_eq!(app.task_list.board.x, reach, "the user's scroll is kept");
        // The scroller's own first report, of where the view put it, is no
        // scroll of the user's: the reveal is still owed after it.
        let (_directory, mut app) = fixture();
        pick(&mut app, call);
        batch(&mut app, &[letter("b")]);
        room(&mut app, 520.0, 600.0);
        sideways(&mut app, 0.0);
        assert_eq!(app.task_list.board.x, reach);
    }

    /// A board that comes to show is placed before it is measured: its
    /// first frame brings the selection into sight in the room it has
    /// (Codex review of 12.2, finding 3).
    #[test]
    fn the_first_frame_of_a_board_brings_the_selection_into_sight() {
        let (_directory, mut app) = fixture();
        let call = "Cancel the vendor call";
        pick(&mut app, call);
        // Never laid out, the board is taken to have room for its columns.
        batch(&mut app, &[letter("b")]);
        assert_eq!(layout(&app), Layout::Board);
        assert_eq!(app.task_list.board.x, 0.0);
        let _ = app.update(Message::Tick);
        assert_eq!(app.task_list.board.x, 0.0, "nothing before its first frame");
        // Its first frame: a pane of 520 px, with Cancelled out of sight.
        room(&mut app, 520.0, 600.0);
        assert!(!app.card_in_sight(entry(&app, call)));
        let _ = app.update(Message::Tick);
        let frame = app.board_frame();
        assert_eq!(app.task_list.board.x, frame.reach());
        assert!(app.card_in_sight(entry(&app, call)));
        // Once: the user's scroll after it is the user's.
        let _ = app.update(Message::TaskView(Event::BoardScrolled {
            column: None,
            offset: 0.0,
        }));
        room(&mut app, 520.0, 600.0);
        let _ = app.update(Message::Tick);
        assert_eq!(app.task_list.board.x, 0.0);
        // Measured wide before, shown again in a narrower pane: the same.
        room(&mut app, 1300.0, 600.0);
        batch(&mut app, &[letter("b")]);
        pick(&mut app, call);
        batch(&mut app, &[letter("b")]);
        assert_eq!(app.task_list.board.x, 0.0);
        room(&mut app, 520.0, 600.0);
        let _ = app.update(Message::Tick);
        assert_eq!(app.task_list.board.x, frame.reach());
        // A card chosen before that frame is the one brought into sight.
        // A switch stops its batch (ring 2's review, finding 3): one each.
        batch(&mut app, &[letter("b")]);
        batch(&mut app, &[letter("b")]);
        pick(&mut app, "Order badges");
        room(&mut app, 520.0, 600.0);
        let _ = app.update(Message::Tick);
        assert_eq!(app.task_list.board.x, 0.0);
    }

    /// An edit in place survives a rebuild that moves its card, when the
    /// board then brings the card back into sight (Codex review of 12.2,
    /// finding 4).
    #[test]
    fn an_edit_stays_when_a_rebuild_moves_its_card_and_the_board_follows_it() {
        let mut text = String::new();
        for at in 0..30 {
            text.push_str(&format!("- [ ] Task {at:02}\n"));
        }
        let (directory, mut app) = board_of(&text);
        room(&mut app, 1000.0, 300.0);
        pick(&mut app, "Task 01");
        batch(&mut app, &[press(Key::Named(Named::F2), None)]);
        let instance = app.task_list.describe.as_ref().unwrap().instance;
        let field = |app: &mut App, event: crate::line_field::LineEvent| {
            let _ = app.update(Message::TaskView(Event::Field {
                serial: app.task_list.next_serial(),
                instance,
                event,
            }));
        };
        field(
            &mut app,
            crate::line_field::LineEvent::Typed("Renamed".into()),
        );
        // Forty tasks that sort before it: it is now the forty-second
        // card, far outside the cards that were built.
        for at in 0..40 {
            text.push_str(&format!("- [ ] Urgent {at:02} 🔺\n"));
        }
        rescan(&directory, &mut app, &text);
        let card = entry(&app, "Task 01");
        assert_eq!(app.task_list.listing.spot(card), Some((0, 41)));
        let describe = app.task_list.describe.as_ref().expect("the edit stays");
        assert_eq!((describe.text.as_str(), describe.entry), ("Renamed", card));
        assert!(app.card_in_sight(card) && app.card_built(card));
        field(&mut app, crate::line_field::LineEvent::Enter);
        assert!(
            std::fs::read_to_string(root(&directory).join("Work/Tasks/B.md"))
                .unwrap()
                .starts_with("- [ ] Task 00\n- [ ] Renamed\n")
        );
        // An edit on a card the board does not follow ends as before: the
        // user scrolled the column away from it.
        pick(&mut app, "Task 02");
        batch(&mut app, &[press(Key::Named(Named::F2), None)]);
        assert!(app.task_list.describe.is_some());
        let _ = app.update(Message::TaskView(Event::BoardScrolled {
            column: Some(0),
            offset: 0.0,
        }));
        assert!(app.task_list.describe.is_none());
    }

    /// The user scrolling the board sideways until the edited card's
    /// column is out of sight ends the edit; the board's own scroll to a
    /// card does not (Codex review of 12.2, finding 5).
    #[test]
    fn scrolling_the_board_away_from_an_edited_card_ends_the_edit() {
        let (directory, mut app) = board();
        room(&mut app, 520.0, 600.0);
        let reach = app.board_frame().reach();
        let sideways = |app: &mut App, offset: f32| {
            let _ = app.update(Message::TaskView(Event::BoardScrolled {
                column: None,
                offset,
            }));
        };
        let before = on_disk(&directory, STANDUP);
        assert_eq!(selected(&app), "Order badges");
        batch(&mut app, &[press(Key::Named(Named::F2), None)]);
        assert!(app.task_list.describe.is_some());
        // A little, with Open still whole in sight: the edit stays.
        sideways(&mut app, 0.0);
        assert!(app.task_list.describe.is_some());
        // Until Open is cut off: it ends, and what follows in the batch,
        // typed for the field, is dropped.
        sideways(&mut app, reach);
        assert!(app.task_list.describe.is_none());
        assert!(app.task_list.stopped);
        assert_eq!(on_disk(&directory, STANDUP), before);
        // The board's own scroll, to a card selected in its last column,
        // is where the view put it: an edit opened there stays.
        sideways(&mut app, 0.0);
        pick(&mut app, "Cancel the vendor call");
        assert_eq!(app.task_list.board.x, reach);
        batch(&mut app, &[press(Key::Named(Named::F2), None)]);
        sideways(&mut app, reach);
        assert!(app.task_list.describe.is_some());
        sideways(&mut app, reach - 5.0);
        assert!(
            app.task_list.describe.is_some(),
            "its column still in sight"
        );
        sideways(&mut app, 0.0);
        assert!(app.task_list.describe.is_none());

        // Half a pixel at a time, as a trackpad scrolls: no step is a
        // scroll by itself, and together they take Open out of sight.
        pick(&mut app, "Order badges");
        assert_eq!(app.task_list.board.x, 0.0);
        batch(&mut app, &[press(Key::Named(Named::F2), None)]);
        let mut at = 0.0;
        let mut ended = None;
        while at < reach && ended.is_none() {
            at += 0.5;
            sideways(&mut app, at);
            if app.task_list.describe.is_none() {
                ended = Some(at);
            }
        }
        // As soon as the column's left edge is cut: past its 12 px margin.
        assert_eq!(ended, Some(12.5));
        // A column, likewise: its own scroll, in small steps, ends the
        // edit of a card in it.
        sideways(&mut app, 0.0);
        pick(&mut app, "Order badges");
        batch(&mut app, &[press(Key::Named(Named::F2), None)]);
        let put = app.task_list.board.scrolls[0];
        for step in 1..=2 {
            assert!(app.task_list.describe.is_some());
            let _ = app.update(Message::TaskView(Event::BoardScrolled {
                column: Some(0),
                offset: put + 0.4 * step as f32,
            }));
        }
        assert!(app.task_list.describe.is_none());
    }

    /// Only the cards in view are built, a screen's worth either side,
    /// and each records where it was drawn only while it is built.
    #[test]
    fn only_the_cards_in_view_are_built() {
        let directory = crate::test_support::tempdir();
        let root = directory.path().join("workspace");
        std::fs::create_dir_all(root.join("Work/Big")).unwrap();
        let mut text = String::new();
        for line in 0..400 {
            let symbol = [' ', '/', 'x', '-'][line % 4];
            text.push_str(&format!("- [{symbol}] Task {line}\n"));
        }
        std::fs::write(root.join("Work/Big/Note.md"), text).unwrap();
        let mut app = launch(directory.path(), &root);
        let _ = app.dispatch(Command::ShowTasks(Scope::Workspace));
        let _ = app.update(Message::Tick);
        batch(&mut app, &[letter("b")]);
        assert_eq!(counts(&app), [100; 4]);
        room(&mut app, 1000.0, 500.0);
        let frame = app.board_frame();
        let tops = app.column_tops(&frame);
        let card = tops.columns[0][1];
        // In view, and two screens below: about three screens of a hundred.
        let built = app.built_card_entries();
        let screen = (frame.tall / card).ceil() as usize;
        assert!(built.len() <= 4 * (3 * screen + 1), "{}", built.len());
        assert!(built.len() >= 4 * 2 * (screen - 1), "{}", built.len());
        assert!(app.card_built(app.task_list.listing.entry_at(0, 0).unwrap()));
        let far = app.task_list.listing.entry_at(0, 99).unwrap();
        assert!(!app.card_built(far));
        // A column scrolled to its end builds its last cards, alone.
        let end = tops.columns[1].last().unwrap() - frame.tall;
        let _ = app.update(Message::TaskView(Event::BoardScrolled {
            column: Some(1),
            offset: end,
        }));
        assert!(app.card_built(app.task_list.listing.entry_at(1, 99).unwrap()));
        assert!(!app.card_built(app.task_list.listing.entry_at(1, 0).unwrap()));
        assert!(!app.card_built(far), "Open has not moved");
        // What was drawn of a card no longer built is forgotten.
        let at = iced::Rectangle::new(iced::Point::ORIGIN, Size::new(10.0, 10.0));
        (app.task_list.drawn.borrow_mut()).extend([
            (Control::Row(far), at),
            (
                Control::Row(app.task_list.listing.entry_at(0, 0).unwrap()),
                at,
            ),
        ]);
        let _ = app.board_columns(Size::new(1000.0, 500.0), true, 9);
        let drawn: Vec<Control> = (app.task_list.drawn.borrow().iter())
            .map(|(control, _)| *control)
            .collect();
        assert!(!drawn.contains(&Control::Row(far)));
        assert_eq!(drawn.len(), 1);
    }

    /// `perf_task_list_view`'s workload on the board: 5,000 tasks in
    /// `notes` notes. Returns how long the list took to build, as that
    /// test times it; the board to build for the first time, from the
    /// switch to every card measured, with nothing measured before; a
    /// frame of it after that; and its rebuild after a write while 100
    /// cards written before it are held.
    fn time_board(notes: usize) -> [std::time::Duration; 4] {
        let directory = crate::test_support::tempdir();
        let root = directory.path().join("workspace");
        std::fs::create_dir_all(root.join("Work/Big")).unwrap();
        let per_note = 5000 / notes;
        for note in 0..notes {
            let mut text = String::new();
            for line in 0..per_note {
                let day = 1 + (note + line) % 28;
                text.push_str(&format!(
                    "- [ ] Task {note}.{line} @sam 📅 2026-11-{day:02}\n"
                ));
            }
            std::fs::write(root.join(format!("Work/Big/Note {note}.md")), text).unwrap();
        }
        let mut app = launch(directory.path(), &root);
        let start = std::time::Instant::now();
        let _ = app.dispatch(Command::ShowTasks(Scope::Workspace));
        let _ = app.update(Message::Tick);
        let list = start.elapsed();
        let size = Size::new(1100.0, 700.0);
        room(&mut app, size.width, size.height);
        // Cold: no card and no character has been measured.
        assert!(app.task_list.board.heights.borrow().1.is_empty());
        let start = std::time::Instant::now();
        batch(&mut app, &[letter("b")]);
        let frame = app.board_frame();
        let tops = app.column_tops(&frame);
        let built = start.elapsed();
        assert_eq!(layout(&app), Layout::Board);
        assert_eq!(counts(&app), [5000, 0, 0, 0]);
        assert_eq!(tops.columns[0].len(), 5001);
        let start = std::time::Instant::now();
        let frames = 50;
        for _ in 0..frames {
            let view = app.view();
            std::hint::black_box(&view);
            let columns = app.board_columns(size, true, 1);
            std::hint::black_box(&columns);
        }
        let frame = start.elapsed() / frames;
        let write = |app: &mut App, row: usize| {
            let entry = app.task_list.listing.rows().nth(row).unwrap();
            let record = app.task_list.listing.record(entry).unwrap();
            let target = crate::app::task_target::RowTarget::of(record);
            let _ = app.write_view_row(
                &target,
                Some(record.box_at),
                wren_markdown::task::Change::RaisePriority,
                crate::app::task_rows::What::Raise,
            );
        };
        for row in 0..100 {
            write(&mut app, row * 7);
            let _ = app.update(Message::Tick);
        }
        assert_eq!(app.task_list.held.len(), 100);
        write(&mut app, 4000);
        let start = std::time::Instant::now();
        let _ = app.sync_task_list();
        let _ = app.column_tops(&app.board_frame());
        [list, built, frame, start.elapsed()]
    }

    /// The judge's finding 5 on ring 2: a keyed column hands a child the
    /// widgets that stood at its place where its splice cannot say better
    /// (no card built, then one: the card gets `Slot::Below`'s space). A
    /// card in its column of one ([`super::card_slot`]) makes its own, and
    /// its press is its click; bare, the press area would read the space's
    /// stateless widgets and panic ("Downcast on stateless state").
    #[test]
    fn a_card_handed_a_spaces_widgets_by_its_column_takes_its_press() {
        use iced::advanced::widget::Tree;
        use iced::advanced::{layout, mouse, Layout as Laid, Shell};
        use iced::widget::{keyed, mouse_area, Space};
        use iced::{Point, Rectangle};
        use wren_core::model::NoteId;

        use super::{card_slot, Slot};

        type Built = iced::Element<'static, usize, iced::Theme, ()>;
        let column = |lines: &[usize]| -> Built {
            let mut cards = keyed::Column::new().push(Slot::Above, Space::new().height(0.0));
            for &line in lines {
                let card = mouse_area(Space::new().width(100.0).height(20.0)).on_press(line);
                cards = cards.push(Slot::Card(NoteId(1), line), card_slot(card.into()));
            }
            cards.push(Slot::Below, Space::new().height(40.0)).into()
        };
        let mut tree = Tree::new(column(&[]));
        let mut cards = column(&[7]);
        cards.as_widget().diff(&mut tree);
        let room = Size::new(400.0, 400.0);
        let node =
            (cards.as_widget_mut()).layout(&mut tree, &(), &layout::Limits::new(Size::ZERO, room));
        let mut clicked = Vec::new();
        let mut shell = Shell::new(&mut clicked);
        cards.as_widget_mut().update(
            &mut tree,
            &iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Laid::new(&node),
            mouse::Cursor::Available(Point::new(10.0, 10.0)),
            &(),
            &mut iced::advanced::clipboard::Null,
            &mut shell,
            &Rectangle::new(Point::ORIGIN, room),
        );
        assert_eq!(clicked, [7]);
    }

    /// The board keeps to the list's budget (`perf_task_list_view`): a
    /// frame well under a frame, and a rebuild round 100 held cards within
    /// three builds of the list and 5 ms. Its first build, which measures
    /// every card once for the column's width, is said and not bounded.
    #[test]
    #[ignore = "a timing; run with --ignored on a quiet machine"]
    fn perf_task_board_view() {
        for notes in [1, 5000] {
            let [list, built, frame, held] = time_board(notes);
            eprintln!(
                "5,000 tasks in {notes} notes: list built in {list:?}; board first built, \
                 cold, in {built:?}; then view built in {frame:?} a frame, rebuilt round 100 \
                 held cards in {held:?}"
            );
            assert!(frame < std::time::Duration::from_millis(16), "{frame:?}");
            assert!(
                held < list * 3 + std::time::Duration::from_millis(5),
                "{held:?}"
            );
        }
    }
}
