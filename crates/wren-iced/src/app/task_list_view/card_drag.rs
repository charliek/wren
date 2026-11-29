//! A card dragged between the board's columns (discovery/tasks.md §11;
//! item 12.4): the gesture's arithmetic and state, with no window and no
//! write. The app's side of it is [`super::card_pointer`], and what reports
//! the pointer is `crate::card_drag_view`.
//!
//! - **A press holds a card;** it is dragged once the pointer has moved
//!   [`THRESHOLD`] from the press, the tree drag's own.
//! - **The target** is the column under the pointer while the pointer is
//!   over the board's pane, when it is not the card's own
//!   ([`Lanes::column_at`]). The space between two columns counts half to
//!   each, so no strip between them refuses a drop; the board's own margin
//!   outside the first and the last column is no column.
//! - **A release** moves the card to the target; with none (the card's own
//!   column, off the board, a place unknown) it does nothing. A release
//!   before the threshold was a click.
//! - **The task, not its place.** The gesture names its task by note, line
//!   and source line ([`RowKey`]), so a listing built again under it can
//!   never make it drop another task: a task that was the only one of its
//!   note to read as it does is found again as the only one, on its line
//!   or another; one picked up beside a twin only while its note's task
//!   lines all read as they did then; anything else ends the gesture
//!   ([`follow`]).
//! - **Near an edge** of the pane a wider board scrolls sideways under the
//!   card, faster the nearer ([`edge_speed`]).

use std::time::Duration;

use iced::{Point, Rectangle, Size, Vector};

use crate::app::task_list::RowKey;
use crate::drag::THRESHOLD;

/// How near a side of the board's pane the pointer scrolls the board, and
/// how fast at the very edge, in pixels a second.
pub(in crate::app) const EDGE: f32 = 48.0;
pub(in crate::app) const EDGE_SPEED: f32 = 900.0;
/// The slowest the board scrolls once the pointer is in an edge.
const EDGE_FLOOR: f32 = 0.15;
/// The longest step of time one scroll takes: a tick that came late does
/// not throw the board across.
const LONGEST_STEP: Duration = Duration::from_millis(50);

/// Where the board's pane and its four columns show in the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::app) struct Lanes {
    /// The pane: what of the board is in sight.
    pub board: Rectangle,
    /// Each column where it stands with the board scrolled as it is, in
    /// the pane or out of it.
    pub columns: [Rectangle; 4],
    /// The space between two columns.
    pub gap: f32,
}

impl Lanes {
    /// The column under `at`, a place over the board's pane.
    pub(in crate::app) fn column_at(&self, at: Point) -> Option<usize> {
        if !self.board.contains(at) {
            return None;
        }
        // The space between two columns is half each one's; the margin
        // outside the first and the last is no one's.
        let half = self.gap / 2.0;
        let last = self.columns.len() - 1;
        self.columns.iter().enumerate().position(|(index, column)| {
            let left = if index == 0 { 0.0 } else { half };
            let right = if index == last { 0.0 } else { half };
            at.x >= column.x - left
                && at.x < column.x + column.width + right
                && at.y >= column.y
                && at.y < column.y + column.height
        })
    }
}

/// How fast the board scrolls sideways with the pointer at `at`, in pixels
/// a second, negative to the left: nothing unless the pointer is over the
/// pane and within [`EDGE`] of its left or right side.
pub(in crate::app) fn edge_speed(at: Point, board: Rectangle) -> f32 {
    if !board.contains(at) {
        return 0.0;
    }
    let edge = EDGE.min(board.width / 2.0);
    if edge <= 0.0 {
        return 0.0;
    }
    let pace = |depth: f32| EDGE_SPEED * (depth / edge).clamp(EDGE_FLOOR, 1.0);
    let left = at.x - board.x;
    let right = board.x + board.width - at.x;
    if left < edge {
        -pace(edge - left)
    } else if right < edge {
        pace(edge - right)
    } else {
        0.0
    }
}

/// The line the task picked up on `line` is on now. `lines` are the lines
/// of the tasks of its note that read as it does now, its own among them.
/// `listed` is `None` for a task that was the only one to read so when it
/// was picked up; for one picked up beside a twin it says whether its
/// note's task lines all still read as they did then (the print its write
/// carries, `RowTarget::twinned`).
///
/// A task that was the only one is the only one now, wherever it stands:
/// with a second that reads so, neither can be told from the other. One
/// picked up beside a twin is itself only on its own line, in its note as
/// it was listed: a twin that goes may leave the other on this very line,
/// and two that change places with what stands between them leave every
/// such line where it stood, so the lines alone prove nothing. Anything
/// else is no answer.
pub(in crate::app) fn follow(line: usize, listed: Option<bool>, lines: &[usize]) -> Option<usize> {
    match (listed, lines) {
        (None, &[now]) => Some(now),
        (Some(true), lines) if lines.contains(&line) => Some(line),
        _ => None,
    }
}

/// How a gesture ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum End {
    /// Released before it was dragged: a click.
    Click,
    /// Dropped on another column, at this place among the columns.
    Drop(usize),
    /// Released over its own column.
    OwnColumn,
    /// Released off the board, or between its columns' ends.
    Outside,
    Escape,
    /// The pointer left the window.
    PointerLeft,
    /// The window lost the keyboard.
    Blur,
    /// Its task is no longer listed, or cannot be told from another.
    Gone,
    /// A press, a key or the app took the view from under it: a menu, a
    /// dialog, another layout or surface.
    Taken,
}

impl End {
    #[cfg(feature = "smoke-test")]
    pub(in crate::app) const fn name(self) -> &'static str {
        match self {
            Self::Click => "click",
            Self::Drop(_) => "drop",
            Self::OwnColumn => "own_column",
            Self::Outside => "outside",
            Self::Escape => "escape",
            Self::PointerLeft => "pointer_left",
            Self::Blur => "blur",
            Self::Gone => "gone",
            Self::Taken => "taken",
        }
    }
}

/// A card held by the pointer.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct CardDrag {
    /// The task: never its place in a listing.
    pub key: RowKey,
    /// The column its card stands in.
    pub from: usize,
    origin: Point,
    /// Where the pointer is.
    pub at: Point,
    /// From the card's top left corner to where the pointer took it, and
    /// the card's size: where its ghost is drawn.
    grab: Vector,
    size: Size,
    dragging: bool,
    /// The column under the pointer, its own or another.
    over: Option<usize>,
}

impl CardDrag {
    /// The pointer pressed at `at` on the card of `key` in the column
    /// `from`, drawn at `card`.
    pub(in crate::app) fn press(key: RowKey, from: usize, at: Point, card: Rectangle) -> Self {
        // A card that moved under the press (its column scrolled to show
        // it whole) is still taken inside its face.
        let grab = Vector::new(
            (at.x - card.x).clamp(0.0, card.width),
            (at.y - card.y).clamp(0.0, card.height),
        );
        Self {
            key,
            from,
            origin: at,
            at,
            grab,
            size: card.size(),
            dragging: false,
            over: None,
        }
    }

    /// Whether the pointer has carried the card past the threshold.
    pub(in crate::app) fn is_dragging(&self) -> bool {
        self.dragging
    }

    /// The pointer moved to `at`. Returns whether what the board shows of
    /// the gesture changed.
    pub(in crate::app) fn moved(&mut self, at: Point, lanes: &Lanes) -> bool {
        let was = (self.dragging, self.at, self.over);
        self.at = at;
        if !self.dragging && self.origin.distance(at) >= THRESHOLD {
            self.dragging = true;
        }
        self.over = self.dragging.then(|| lanes.column_at(at)).flatten();
        self.dragging && was != (self.dragging, self.at, self.over)
    }

    /// The columns moved under a pointer that did not: the board scrolled,
    /// or its pane changed.
    pub(in crate::app) fn refresh(&mut self, lanes: &Lanes) {
        self.over = self.dragging.then(|| lanes.column_at(self.at)).flatten();
    }

    /// The column a release now moves the card to: the one under the
    /// pointer, when it is not the card's own.
    pub(in crate::app) fn target(&self) -> Option<usize> {
        self.over.filter(|&column| column != self.from)
    }

    /// Where the card's ghost is drawn: under the pointer, held where the
    /// pointer took the card. `None` until it is dragged.
    pub(in crate::app) fn ghost(&self) -> Option<Rectangle> {
        self.dragging.then(|| {
            Rectangle::new(
                Point::new(self.at.x - self.grab.x, self.at.y - self.grab.y),
                self.size,
            )
        })
    }

    /// The button came up at `at`, `None` for a place unknown.
    pub(in crate::app) fn release(mut self, at: Option<Point>, lanes: &Lanes) -> End {
        if !self.dragging {
            return End::Click;
        }
        let Some(at) = at else {
            return End::Outside;
        };
        self.moved(at, lanes);
        match (self.target(), self.over) {
            (Some(column), _) => End::Drop(column),
            (None, Some(_)) => End::OwnColumn,
            (None, None) => End::Outside,
        }
    }

    /// The listing was built again and has the task as `key` names it
    /// there (its line, and the text read on it), in the column `column`:
    /// where it stands now is what a drop is measured against.
    pub(in crate::app) fn found(&mut self, key: RowKey, column: usize, lanes: &Lanes) {
        self.key = key;
        self.from = column;
        self.refresh(lanes);
    }

    /// How far the board scrolls sideways in `elapsed` with the card held
    /// where it is: nothing until it is dragged.
    pub(in crate::app) fn edge_step(&self, lanes: &Lanes, elapsed: Duration) -> f32 {
        if !self.dragging {
            return 0.0;
        }
        edge_speed(self.at, lanes.board) * elapsed.min(LONGEST_STEP).as_secs_f32()
    }
}

#[cfg(test)]
mod tests {
    use wren_core::model::NoteId;

    use super::*;

    /// A pane 600 wide at (100, 50) over a board of four columns of 200
    /// with 10 between, scrolled `x` sideways.
    fn lanes(x: f32) -> Lanes {
        let board = Rectangle::new(Point::new(100.0, 50.0), Size::new(600.0, 400.0));
        Lanes {
            board,
            columns: std::array::from_fn(|column| {
                Rectangle::new(
                    Point::new(board.x + 12.0 + column as f32 * 210.0 - x, board.y + 12.0),
                    Size::new(200.0, board.height - 24.0),
                )
            }),
            gap: 10.0,
        }
    }

    fn key() -> RowKey {
        RowKey {
            note: NoteId(7),
            line: 3,
            source: "- [ ] Order badges".into(),
        }
    }

    /// A card of the first column, pressed at (150, 120).
    fn held() -> CardDrag {
        let card = Rectangle::new(Point::new(120.0, 100.0), Size::new(184.0, 56.0));
        CardDrag::press(key(), 0, Point::new(150.0, 120.0), card)
    }

    #[test]
    fn a_press_drags_only_past_the_threshold() {
        let lanes = lanes(0.0);
        let mut drag = held();
        assert!(!drag.is_dragging());
        assert_eq!(drag.ghost(), None);
        // Under the threshold nothing shows, and a release is a click.
        assert!(!drag.moved(Point::new(152.0, 122.0), &lanes));
        assert!(!drag.is_dragging());
        assert_eq!(drag.target(), None);
        assert_eq!(
            drag.clone().release(Some(Point::new(152.0, 122.0)), &lanes),
            End::Click
        );
        // A release far away before any move was reported is still a
        // click: the press never became a drag.
        assert_eq!(
            drag.clone().release(Some(Point::new(500.0, 300.0)), &lanes),
            End::Click
        );
        // At the threshold it is dragged, and the ghost is held where the
        // pointer took the card.
        assert!(drag.moved(Point::new(150.0 + THRESHOLD, 120.0), &lanes));
        assert!(drag.is_dragging());
        let ghost = drag.ghost().unwrap();
        assert_eq!((ghost.x, ghost.y), (120.0 + THRESHOLD, 100.0));
        assert_eq!(ghost.size(), Size::new(184.0, 56.0));
        // Back at the press it stays dragged.
        assert!(drag.moved(Point::new(150.0, 120.0), &lanes));
        assert!(drag.is_dragging());
    }

    #[test]
    fn the_target_is_another_column_under_the_pointer() {
        let lanes = lanes(0.0);
        let mut drag = held();
        // Its own column is no target.
        drag.moved(Point::new(200.0, 300.0), &lanes);
        assert_eq!((drag.over, drag.target()), (Some(0), None));
        // The second column, and the space between counts half to each.
        drag.moved(Point::new(400.0, 300.0), &lanes);
        assert_eq!(drag.target(), Some(1));
        drag.moved(Point::new(316.0, 300.0), &lanes);
        assert_eq!(drag.over, Some(0), "the nearer half of the gap");
        drag.moved(Point::new(318.0, 300.0), &lanes);
        assert_eq!(drag.target(), Some(1));
        // The margin outside the first and the last column is no column:
        // only the space between two is shared.
        drag.moved(Point::new(110.0, 300.0), &lanes);
        assert_eq!(drag.over, None, "left of Open");
        drag.moved(Point::new(112.0, 300.0), &lanes);
        assert_eq!(drag.over, Some(0));
        let scrolled = self::lanes(254.0);
        drag.moved(Point::new(687.0, 300.0), &scrolled);
        assert_eq!(drag.target(), Some(3));
        drag.moved(Point::new(689.0, 300.0), &scrolled);
        assert_eq!(drag.over, None, "right of Cancelled");
        // The third column is in the pane only in part: its part counts.
        drag.moved(Point::new(690.0, 300.0), &lanes);
        assert_eq!(drag.target(), Some(2));
        // Past the pane's side is off the board, though a column goes on.
        drag.moved(Point::new(705.0, 300.0), &lanes);
        assert_eq!((drag.over, drag.target()), (None, None));
        // Over the board's own margin, above the columns, is no column.
        drag.moved(Point::new(400.0, 55.0), &lanes);
        assert_eq!(drag.over, None);
        // The same move changes nothing shown.
        assert!(!drag.moved(Point::new(400.0, 55.0), &lanes));
        assert!(
            drag.moved(Point::new(400.0, 56.0), &lanes),
            "the ghost moved"
        );
    }

    #[test]
    fn a_release_drops_on_another_column_and_nowhere_else() {
        let lanes = lanes(0.0);
        let dragged = || {
            let mut drag = held();
            drag.moved(Point::new(200.0, 200.0), &lanes);
            drag
        };
        assert_eq!(
            dragged().release(Some(Point::new(400.0, 300.0)), &lanes),
            End::Drop(1)
        );
        // The release's own place decides, not the last move's.
        let mut drag = dragged();
        drag.moved(Point::new(400.0, 300.0), &lanes);
        assert_eq!(
            drag.release(Some(Point::new(620.0, 300.0)), &lanes),
            End::Drop(2)
        );
        assert_eq!(
            dragged().release(Some(Point::new(250.0, 400.0)), &lanes),
            End::OwnColumn
        );
        assert_eq!(
            dragged().release(Some(Point::new(50.0, 300.0)), &lanes),
            End::Outside,
            "left of the pane"
        );
        assert_eq!(
            dragged().release(Some(Point::new(400.0, 500.0)), &lanes),
            End::Outside,
            "under the pane"
        );
        let mut drag = dragged();
        drag.moved(Point::new(400.0, 300.0), &lanes);
        assert_eq!(drag.release(None, &lanes), End::Outside, "a place unknown");
    }

    #[test]
    fn the_board_scrolled_under_a_still_pointer_changes_the_target() {
        let mut drag = held();
        drag.moved(Point::new(400.0, 300.0), &lanes(0.0));
        assert_eq!(drag.target(), Some(1));
        // Scrolled 210 along, the third column stands where the second did.
        drag.refresh(&lanes(210.0));
        assert_eq!(drag.target(), Some(2));
        // Scrolled so its own column is under the pointer: no target.
        let mut drag = held();
        drag.from = 2;
        drag.moved(Point::new(400.0, 300.0), &lanes(210.0));
        assert_eq!((drag.over, drag.target()), (Some(2), None));
    }

    #[test]
    fn the_edges_of_the_pane_scroll_the_board() {
        let board = lanes(0.0).board;
        let middle = board.y + 100.0;
        let at = |x: f32| edge_speed(Point::new(x, middle), board);
        assert_eq!(at(400.0), 0.0, "the middle");
        assert_eq!(at(board.x + EDGE), 0.0);
        assert_eq!(at(board.x + board.width - EDGE - 1.0), 0.0);
        // Nearer is faster, to the full speed at the very edge.
        assert!(at(board.x + 40.0) < 0.0 && at(board.x + 40.0) > at(board.x + 10.0));
        assert_eq!(at(board.x), -EDGE_SPEED);
        assert!(at(699.0) > at(660.0) && at(660.0) > 0.0);
        assert_eq!(at(board.x + EDGE - 0.5), -EDGE_SPEED * EDGE_FLOOR);
        // Off the pane, either way, nothing scrolls.
        assert_eq!(at(99.0), 0.0);
        assert_eq!(at(701.0), 0.0);
        assert_eq!(edge_speed(Point::new(110.0, 10.0), board), 0.0);
        // A pane narrower than two edges halves them.
        let narrow = Rectangle::new(Point::ORIGIN, Size::new(40.0, 100.0));
        assert!(edge_speed(Point::new(5.0, 50.0), narrow) < 0.0);
        assert!(edge_speed(Point::new(35.0, 50.0), narrow) > 0.0);

        // A held card scrolls nothing until it is dragged, and a late
        // tick's step is capped.
        let lanes = lanes(0.0);
        let mut drag = held();
        let tick = Duration::from_millis(25);
        assert_eq!(drag.edge_step(&lanes, tick), 0.0);
        drag.moved(Point::new(699.5, middle), &lanes);
        let step = drag.edge_step(&lanes, tick);
        assert!(step > 20.0 && step <= EDGE_SPEED * 0.025, "{step}");
        assert_eq!(
            drag.edge_step(&lanes, Duration::from_secs(3)),
            drag.edge_step(&lanes, LONGEST_STEP)
        );
        drag.moved(Point::new(100.5, middle), &lanes);
        assert!(drag.edge_step(&lanes, tick) < -20.0);
        drag.moved(Point::new(400.0, middle), &lanes);
        assert_eq!(drag.edge_step(&lanes, tick), 0.0);
    }

    #[test]
    fn a_rebuild_follows_the_task_or_lets_it_go() {
        // The only one to read so, on its line still or moved in its note.
        assert_eq!(follow(3, None, &[3]), Some(3));
        assert_eq!(follow(3, None, &[5]), Some(5));
        // Gone.
        assert_eq!(follow(3, None, &[]), None);
        // Two now read as it did: which is it cannot be told, though one
        // stands on its line.
        assert_eq!(follow(3, None, &[5, 9]), None);
        assert_eq!(follow(3, None, &[3, 4]), None);
        // Picked up beside a twin, it is itself only while its note's
        // task lines all read as they did.
        assert_eq!(follow(3, Some(true), &[3, 4]), Some(3));
        assert_eq!(follow(4, Some(true), &[3, 4]), Some(4));
        // Ring 2's review (astra 1): the twins stand where they stood, and
        // the note's tasks read otherwise (the two may have changed places
        // with what stands between them): the lines are no proof.
        assert_eq!(follow(3, Some(false), &[3, 4]), None);
        // The first of two went, and its twin stands on its line now, the
        // only one to read so: it is not taken for a task picked up alone.
        assert_eq!(follow(3, Some(false), &[3]), None);
        assert_eq!(follow(3, Some(false), &[3, 6]), None);
        assert_eq!(follow(3, Some(false), &[]), None);

        // The column the listing has the task in is its own, whatever it
        // was at the press: no target there, and its old one is a target.
        let lanes = lanes(0.0);
        let mut drag = held();
        drag.moved(Point::new(400.0, 300.0), &lanes);
        assert_eq!(drag.target(), Some(1));
        drag.found(RowKey { line: 5, ..key() }, 1, &lanes);
        assert_eq!((drag.key.line, drag.from, drag.target()), (5, 1, None));
        drag.moved(Point::new(200.0, 300.0), &lanes);
        assert_eq!(drag.target(), Some(0));
        assert_eq!(
            drag.release(Some(Point::new(200.0, 300.0)), &lanes),
            End::Drop(0)
        );
    }
}
