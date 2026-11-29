//! The task board's pointer (item 12.4): a wrapper over the board, outside
//! its scrollers, that tells the host where the left button went down,
//! where the pointer goes while it stays down and where it comes up, and
//! draws the card being dragged as a ghost over the board.
//!
//! The gesture is the host's (`app/task_list_view/card_drag.rs`), not the
//! wrapper's: the host knows which card a press took (the card's own click
//! says so, earlier in the same batch), follows it through a listing built
//! again, and ends it for an Escape or a menu. The wrapper only reports,
//! as [`Pointer`]:
//!
//! - **A press** over the board, after the widgets inside heard it: every
//!   one, whatever it was on, so the host can pair it with the click a
//!   card published. Its place is where the button went down: where the
//!   pointer's own motion last put it, in event order. iced gives one
//!   cursor position for a whole batch of events (ring 0's limit), and
//!   the widgets inside tested their clicks against that one, so the host
//!   holds a card only when the press's place is on the card clicked.
//!   With no motion seen yet the batch's cursor is the place, which is
//!   right only while the pointer stays put for the rest of the batch: if
//!   it moves there, the wrapper says the place is [`Pointer::Doubted`]
//!   and lets go.
//! - **Motion and the release** while that button is down, wherever the
//!   pointer is: motion only while the host holds a card (`live`) or the
//!   press came in this batch, so a scrollbar dragged tells the host
//!   nothing; the release always, so a card held is always let go. While
//!   the host holds a card, a pane that moved or changed size is told as
//!   motion to the same place, so the host's geometry is never the old
//!   pane's.
//! - **The pointer leaving the window, the window losing the keyboard,
//!   or another button pressed,** with the button down: the wrapper lets
//!   go there and then, in the press's own batch too, so no later motion
//!   or release takes the gesture up again. With no button held, another
//!   button's press is the widgets' alone: a right-click's menu is as it
//!   was.
//!
//! The widgets inside hear everything as before: the wrapper takes no
//! event from them. iced's renderer has no rotation, so the ghost is
//! upright, as the tree drag's is (`crate::drag_view`).

use std::cell::Cell;

use iced::advanced::widget::{tree, Operation, Tree};
use iced::advanced::{layout, mouse, overlay, renderer, Clipboard, Layout, Shell, Widget};
use iced::{window, Element, Event, Length, Point, Rectangle, Size, Vector};

/// What the wrapper reports. `board` is the wrapper's own rectangle: the
/// board's pane, in the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pointer {
    Pressed {
        at: Point,
        board: Rectangle,
    },
    Moved {
        at: Point,
        board: Rectangle,
    },
    /// `at` is `None` when the pointer is nowhere iced knows.
    Released {
        at: Option<Point>,
        board: Rectangle,
    },
    /// The pointer left the window.
    Left,
    /// The window lost the keyboard.
    Blurred,
    /// The pointer moved in the batch of a press whose place was only the
    /// batch's: where the button went down is not known.
    Doubted,
    /// Another button went down with the first still held.
    Interrupted,
}

/// `content`, the board, with its pointer reported through `on_pointer`.
/// `ghost` is the card dragged and where it shows in the window; `live`
/// says the host holds a card, and `dragging` that it is past the
/// threshold.
pub fn card_drag_area<'a, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
    ghost: Option<(Element<'a, Message, Theme, Renderer>, Rectangle)>,
    live: bool,
    dragging: bool,
    on_pointer: impl Fn(Pointer) -> Message + 'a,
) -> CardDragArea<'a, Message, Theme, Renderer> {
    let (ghost, ghost_at) = match ghost {
        Some((ghost, at)) => (Some(ghost), at),
        None => (None, Rectangle::with_size(Size::ZERO)),
    };
    CardDragArea {
        content: content.into(),
        ghost,
        ghost_at,
        live,
        dragging,
        pressed: Cell::new(false),
        unplaced: Cell::new(false),
        on_pointer: Box::new(on_pointer),
    }
}

pub struct CardDragArea<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    ghost: Option<Element<'a, Message, Theme, Renderer>>,
    ghost_at: Rectangle,
    live: bool,
    dragging: bool,
    /// The press came in this batch: the host has not built a view since.
    pressed: Cell<bool>,
    /// That press had no motion before it to place it: its place was the
    /// batch's cursor.
    unplaced: Cell<bool>,
    on_pointer: Box<dyn Fn(Pointer) -> Message + 'a>,
}

#[derive(Debug, Default)]
struct State {
    /// The left button went down over the board and has not come up.
    held: bool,
    /// Where the pointer last was, by its own events, in their order.
    at: Option<Point>,
    /// The wrapper's rectangle as the host was last told it.
    told: Option<Rectangle>,
}

/// The layout of the board inside the wrapper's.
fn inner(layout: Layout<'_>) -> Layout<'_> {
    layout.children().next().expect("the board's layout")
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for CardDragArea<'_, Message, Theme, Renderer>
where
    Renderer: renderer::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        std::iter::once(&self.content)
            .chain(&self.ghost)
            .map(Tree::new)
            .collect()
    }

    fn diff(&self, tree: &mut Tree) {
        let children: Vec<&Element<'_, Message, Theme, Renderer>> =
            std::iter::once(&self.content).chain(&self.ghost).collect();
        tree.diff_children(&children);
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let content = self
            .content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        let size = content.size();
        let mut nodes = vec![content];
        if let Some(ghost) = &mut self.ghost {
            // The ghost is the card's own size wherever it is: it is laid
            // out at the wrapper's corner and moved to its place as it is
            // drawn, so no side of the pane squeezes it.
            let room = layout::Limits::new(self.ghost_at.size(), self.ghost_at.size());
            nodes.push(
                ghost
                    .as_widget_mut()
                    .layout(&mut tree.children[1], renderer, &room),
            );
        }
        layout::Node::with_children(size, nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content.as_widget_mut().operate(
            &mut tree.children[0],
            inner(layout),
            renderer,
            operation,
        );
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            inner(layout),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        let state = tree.state.downcast_mut::<State>();
        let board = layout.bounds();
        match event {
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                state.at = Some(*position);
                if state.held && self.unplaced.get() {
                    // The press was placed by the batch's cursor, which
                    // this motion made another place than the button's.
                    state.held = false;
                    self.unplaced.set(false);
                    shell.publish((self.on_pointer)(Pointer::Doubted));
                } else if state.held && (self.live || self.pressed.get()) {
                    state.told = Some(board);
                    shell.publish((self.on_pointer)(Pointer::Moved {
                        at: *position,
                        board,
                    }));
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                // Under an overlay the cursor is not the board's: a press
                // on a menu over the board is not one on the board.
                if let Some(cursor) = cursor.position_over(board) {
                    state.held = true;
                    state.told = Some(board);
                    self.pressed.set(true);
                    self.unplaced.set(state.at.is_none());
                    let at = state.at.unwrap_or(cursor);
                    shell.publish((self.on_pointer)(Pointer::Pressed { at, board }));
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if std::mem::take(&mut state.held) {
                    shell.publish((self.on_pointer)(Pointer::Released {
                        at: state.at,
                        board,
                    }));
                }
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                state.at = None;
                // Let go here, whatever the host holds: nothing after
                // this takes the gesture up again.
                if std::mem::take(&mut state.held) {
                    shell.publish((self.on_pointer)(Pointer::Left));
                }
            }
            Event::Window(window::Event::Unfocused) if state.held => {
                state.held = false;
                shell.publish((self.on_pointer)(Pointer::Blurred));
            }
            // A second button, wherever it lands: on a column's ground no
            // widget says anything of it.
            Event::Mouse(mouse::Event::ButtonPressed(_)) if state.held => {
                state.held = false;
                shell.publish((self.on_pointer)(Pointer::Interrupted));
            }
            _ => {}
        }
        // The pane moved or changed size under a card the host holds: the
        // pointer's place is told again, with the pane as it is.
        if state.held && self.live && state.told != Some(board) {
            state.told = Some(board);
            if let Some(at) = state.at {
                shell.publish((self.on_pointer)(Pointer::Moved { at, board }));
            }
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let mut layouts = layout.children();
        let Some(content) = layouts.next() else {
            return;
        };
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            content,
            cursor,
            viewport,
        );
        let (Some(ghost), Some(at), Some(state)) =
            (&self.ghost, layouts.next(), tree.children.get(1))
        else {
            return;
        };
        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        // Over everything the board drew, and never out of its pane.
        let offset = Vector::new(self.ghost_at.x - bounds.x, self.ghost_at.y - bounds.y);
        renderer.with_layer(clip, |renderer| {
            renderer.with_translation(offset, |renderer| {
                ghost.as_widget().draw(
                    state,
                    renderer,
                    theme,
                    style,
                    at,
                    mouse::Cursor::Unavailable,
                    &Rectangle {
                        x: clip.x - offset.x,
                        y: clip.y - offset.y,
                        ..clip
                    },
                );
            });
        });
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        if self.dragging {
            return mouse::Interaction::Grabbing;
        }
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            inner(layout),
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            inner(layout),
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<CardDragArea<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: renderer::Renderer + 'a,
{
    fn from(area: CardDragArea<'a, Message, Theme, Renderer>) -> Self {
        Element::new(area)
    }
}

#[cfg(test)]
mod tests {
    use iced::widget::{column, container, mouse_area, Space};
    use iced::Theme;

    use super::*;

    #[derive(Debug, Clone, PartialEq)]
    enum Out {
        Card,
        Pointer(Pointer),
    }

    const ROOM: Size = Size::new(400.0, 300.0);
    /// The wrapper's rectangle: the board, 200 by 100 at the corner.
    const BOARD: Rectangle = Rectangle {
        x: 0.0,
        y: 0.0,
        width: 200.0,
        height: 100.0,
    };

    /// A board `tall` high with one card in its top 40 pixels, and a
    /// ghost or none.
    fn board_of(
        live: bool,
        tall: f32,
        ghost: Option<Rectangle>,
    ) -> Element<'static, Out, Theme, ()> {
        let card = mouse_area(Space::new().width(200).height(40)).on_press(Out::Card);
        let ghost = ghost.map(|at| {
            let face: Element<'static, Out, Theme, ()> =
                container(Space::new().width(iced::Fill).height(iced::Fill)).into();
            (face, at)
        });
        card_drag_area(
            column![card, Space::new().width(200).height(tall - 40.0)],
            ghost,
            live,
            false,
            Out::Pointer,
        )
        .into()
    }

    fn board(live: bool, ghost: Option<Rectangle>) -> Element<'static, Out, Theme, ()> {
        board_of(live, BOARD.height, ghost)
    }

    fn press() -> Event {
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
    }

    fn release() -> Event {
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
    }

    fn moved(x: f32, y: f32) -> Event {
        Event::Mouse(mouse::Event::CursorMoved {
            position: Point::new(x, y),
        })
    }

    fn left() -> Event {
        Event::Mouse(mouse::Event::CursorLeft)
    }

    fn blurred() -> Event {
        Event::Window(window::Event::Unfocused)
    }

    /// One batch of `events` for the view `element`, the cursor at
    /// `cursor` for all of them as iced has it, over the widget state
    /// `tree` keeps between batches.
    fn batch_of(
        tree: &mut Option<Tree>,
        mut element: Element<'static, Out, Theme, ()>,
        cursor: mouse::Cursor,
        events: &[Event],
    ) -> Vec<Out> {
        let tree = match tree {
            Some(tree) => {
                tree.diff(&element);
                tree
            }
            None => tree.insert(Tree::new(&element)),
        };
        let node =
            element
                .as_widget_mut()
                .layout(tree, &(), &layout::Limits::new(Size::ZERO, ROOM));
        let mut messages = Vec::new();
        for event in events {
            let mut shell = Shell::new(&mut messages);
            element.as_widget_mut().update(
                tree,
                event,
                Layout::new(&node),
                cursor,
                &(),
                &mut iced::advanced::clipboard::Null,
                &mut shell,
                &Rectangle::with_size(ROOM),
            );
        }
        messages
    }

    /// A batch for a view built with `live`, the cursor at `cursor`.
    fn batch(tree: &mut Option<Tree>, live: bool, cursor: Point, events: &[Event]) -> Vec<Out> {
        let cursor = mouse::Cursor::Available(cursor);
        batch_of(tree, board(live, None), cursor, events)
    }

    fn pointer(event: Pointer) -> Out {
        Out::Pointer(event)
    }

    fn pressed(x: f32, y: f32) -> Out {
        pointer(Pointer::Pressed {
            at: Point::new(x, y),
            board: BOARD,
        })
    }

    fn moved_to(x: f32, y: f32) -> Out {
        pointer(Pointer::Moved {
            at: Point::new(x, y),
            board: BOARD,
        })
    }

    /// The card's own click comes first, then the press, placed where the
    /// pointer's own motion last put it and not where the batch's cursor
    /// ends; motion in the press's batch is reported before the host can
    /// say it holds a card, and after it only while the host does; the
    /// release is always reported, once.
    #[test]
    fn a_press_is_placed_by_the_motion_before_it_and_owns_what_follows() {
        let mut tree = None;
        // The pointer comes to (50, 20), the button goes down, and it is
        // at (60, 25) by the end of the batch: iced's cursor for all three.
        let out = batch(
            &mut tree,
            false,
            Point::new(60.0, 25.0),
            &[moved(50.0, 20.0), press(), moved(60.0, 25.0)],
        );
        assert_eq!(out, [Out::Card, pressed(50.0, 20.0), moved_to(60.0, 25.0)]);
        // The host holds the card: every move is its, wherever it goes.
        let out = batch(
            &mut tree,
            true,
            Point::new(350.0, 250.0),
            &[moved(120.0, 80.0), moved(350.0, 250.0)],
        );
        assert_eq!(out, [moved_to(120.0, 80.0), moved_to(350.0, 250.0)]);
        // The release, at the pointer's last place, off the board or not.
        let out = batch(&mut tree, true, Point::new(350.0, 250.0), &[release()]);
        assert_eq!(
            out,
            [pointer(Pointer::Released {
                at: Some(Point::new(350.0, 250.0)),
                board: BOARD
            })]
        );
        // Nothing is held now: no motion, and no second release.
        let out = batch(
            &mut tree,
            true,
            Point::new(60.0, 20.0),
            &[moved(60.0, 20.0), release()],
        );
        assert_eq!(out, []);
        // A press on one card that is over another place by the end of
        // its batch: the click is tested there, and the press is placed
        // where the button went down, so the host can tell them apart.
        let out = batch(
            &mut tree,
            false,
            Point::new(150.0, 30.0),
            &[moved(20.0, 10.0), press(), moved(150.0, 30.0)],
        );
        assert_eq!(out, [Out::Card, pressed(20.0, 10.0), moved_to(150.0, 30.0)]);
    }

    /// With no motion seen before it, a press is placed by the batch's
    /// cursor, which is the button's place only while the pointer stays
    /// put for the rest of the batch: if it moves there, the place is
    /// doubted and the wrapper lets go for good.
    #[test]
    fn a_press_with_no_motion_before_it_is_doubted_if_the_pointer_moves_in_its_batch() {
        // The pointer rests: the cursor is where the button went down.
        let mut tree = None;
        let at = Point::new(50.0, 20.0);
        let out = batch(&mut tree, false, at, &[press()]);
        assert_eq!(out, [Out::Card, pressed(50.0, 20.0)]);
        let out = batch(
            &mut tree,
            true,
            Point::new(90.0, 60.0),
            &[moved(90.0, 60.0)],
        );
        assert_eq!(out, [moved_to(90.0, 60.0)]);
        let _ = batch(&mut tree, true, at, &[release()]);

        // It moves in the press's batch: the cursor iced gave is where it
        // ended, and where the button went down is not known.
        let mut tree = None;
        let out = batch(
            &mut tree,
            false,
            Point::new(150.0, 30.0),
            &[press(), moved(150.0, 30.0), moved(160.0, 30.0)],
        );
        assert_eq!(
            out,
            [Out::Card, pressed(150.0, 30.0), pointer(Pointer::Doubted)]
        );
        // Nothing takes it up again, though the host say it holds a card.
        let out = batch(
            &mut tree,
            true,
            Point::new(170.0, 30.0),
            &[moved(170.0, 30.0), release()],
        );
        assert_eq!(out, []);
    }

    /// A press the host holds no card for (a scrollbar, a column's
    /// ground) tells it nothing of the motion after its batch, but its
    /// release is still reported.
    #[test]
    fn motion_after_a_press_that_held_no_card_is_not_reported() {
        let mut tree = None;
        let at = Point::new(50.0, 80.0);
        let out = batch(&mut tree, false, at, &[moved(50.0, 80.0), press()]);
        assert_eq!(out, [pressed(50.0, 80.0)]);
        let out = batch(
            &mut tree,
            false,
            at,
            &[moved(80.0, 90.0), moved(90.0, 95.0)],
        );
        assert_eq!(out, []);
        let out = batch(&mut tree, false, at, &[release()]);
        assert_eq!(
            out,
            [pointer(Pointer::Released {
                at: Some(Point::new(90.0, 95.0)),
                board: BOARD
            })]
        );
    }

    /// A press off the board is not the board's: neither it nor its
    /// release is reported.
    #[test]
    fn a_press_off_the_board_is_not_reported() {
        let mut tree = None;
        let out = batch(
            &mut tree,
            true,
            Point::new(300.0, 200.0),
            &[press(), moved(100.0, 20.0), release()],
        );
        assert_eq!(out, []);
        // Nor one the cursor is not over the board for: an overlay's.
        let mut tree = None;
        let cursor = mouse::Cursor::Available(Point::new(50.0, 20.0)).levitate();
        let out = batch_of(&mut tree, board(true, None), cursor, &[press(), release()]);
        assert_eq!(out, []);
    }

    /// The pointer leaving the window, and the window losing the
    /// keyboard, with the button down: told at once, in the press's own
    /// batch too, and nothing after takes the gesture up again.
    #[test]
    fn the_pointer_leaving_or_the_window_blurred_lets_go_for_good() {
        let at = Point::new(50.0, 20.0);
        // Nothing pressed: nothing to tell.
        let mut tree = None;
        let out = batch(&mut tree, true, at, &[left(), blurred()]);
        assert_eq!(out, []);
        for (gone, told) in [(left(), Pointer::Left), (blurred(), Pointer::Blurred)] {
            // In the batch of the press, before the host has built a view
            // that says it holds the card.
            let mut tree = None;
            let out = batch(
                &mut tree,
                false,
                Point::new(80.0, 30.0),
                &[
                    moved(50.0, 20.0),
                    press(),
                    moved(80.0, 30.0),
                    gone.clone(),
                    moved(90.0, 30.0),
                ],
            );
            assert_eq!(
                out,
                [
                    Out::Card,
                    pressed(50.0, 20.0),
                    moved_to(80.0, 30.0),
                    pointer(told)
                ]
            );
            // The pointer comes back and the button comes up, with the
            // host still holding the card as far as this view knows.
            let out = batch(
                &mut tree,
                true,
                Point::new(120.0, 60.0),
                &[moved(120.0, 60.0), release()],
            );
            assert_eq!(out, [], "{told:?}");
            // In a later batch, with the card held: once.
            let mut tree = None;
            let _ = batch(&mut tree, false, at, &[moved(50.0, 20.0), press()]);
            let out = batch(&mut tree, true, at, &[gone.clone(), gone, release()]);
            assert_eq!(out, [pointer(told)]);
        }
    }

    /// Another button pressed with the first still down lets go for good,
    /// wherever it lands; with no button held it is the widgets' alone.
    #[test]
    fn another_button_pressed_with_the_first_down_lets_go_for_good() {
        let secondary = |button| Event::Mouse(mouse::Event::ButtonPressed(button));
        let at = Point::new(50.0, 80.0);
        // Idle: a right press, or a middle one, tells the host nothing.
        let mut tree = None;
        let out = batch(
            &mut tree,
            true,
            at,
            &[
                moved(50.0, 80.0),
                secondary(mouse::Button::Right),
                secondary(mouse::Button::Middle),
            ],
        );
        assert_eq!(out, []);
        for button in [mouse::Button::Right, mouse::Button::Middle] {
            // Held, in a later batch, over the board's ground.
            let mut tree = None;
            let _ = batch(&mut tree, false, at, &[moved(50.0, 20.0), press()]);
            let out = batch(
                &mut tree,
                true,
                at,
                &[moved(50.0, 80.0), secondary(button), moved(60.0, 80.0)],
            );
            assert_eq!(
                out,
                [moved_to(50.0, 80.0), pointer(Pointer::Interrupted)],
                "{button:?}"
            );
            let out = batch(&mut tree, true, at, &[moved(70.0, 80.0), release()]);
            assert_eq!(out, [], "{button:?}");
            // In the batch of the press itself, and off the board.
            let mut tree = None;
            let out = batch(
                &mut tree,
                false,
                Point::new(300.0, 250.0),
                &[
                    moved(50.0, 80.0),
                    press(),
                    moved(300.0, 250.0),
                    secondary(button),
                    release(),
                ],
            );
            assert_eq!(out, [], "the press was off the board by the batch's cursor");
            let mut tree = None;
            let out = batch(
                &mut tree,
                false,
                at,
                &[moved(50.0, 80.0), press(), secondary(button), release()],
            );
            assert_eq!(
                out,
                [pressed(50.0, 80.0), pointer(Pointer::Interrupted)],
                "{button:?}"
            );
        }
    }

    /// While the host holds a card, a pane that changed under it is told
    /// as motion to the same place, once, so the host reads the target in
    /// the pane as it is.
    #[test]
    fn a_pane_that_changes_under_a_card_held_is_told() {
        let mut tree = None;
        let at = Point::new(50.0, 20.0);
        let _ = batch(&mut tree, false, at, &[moved(50.0, 20.0), press()]);
        let frame = Event::Window(window::Event::RedrawRequested(iced::time::Instant::now()));
        // The same pane: nothing to tell.
        let out = batch(&mut tree, true, at, std::slice::from_ref(&frame));
        assert_eq!(out, []);
        // Taller: told with the place the pointer has.
        let taller = Rectangle {
            height: 160.0,
            ..BOARD
        };
        let cursor = mouse::Cursor::Available(at);
        let out = batch_of(
            &mut tree,
            board_of(true, 160.0, None),
            cursor,
            &[frame.clone(), frame.clone()],
        );
        assert_eq!(out, [pointer(Pointer::Moved { at, board: taller })]);
        // With no card held by the host, a pane's change is no news.
        let out = batch_of(&mut tree, board_of(false, 120.0, None), cursor, &[frame]);
        assert_eq!(out, []);
    }

    /// The ghost is laid out the card's own size, beside the board and
    /// not in it, and comes and goes with no trace in the board's layout.
    #[test]
    fn the_ghost_is_its_cards_size_wherever_it_shows() {
        let limits = layout::Limits::new(Size::ZERO, ROOM);
        let mut plain = board(true, None);
        let mut tree = Tree::new(&plain);
        let node = plain.as_widget_mut().layout(&mut tree, &(), &limits);
        assert_eq!(node.size(), BOARD.size());
        assert_eq!(node.children().len(), 1);
        // Hanging off the pane's right side, it is no narrower.
        let at = Rectangle::new(Point::new(180.0, 90.0), Size::new(184.0, 56.0));
        let mut with = board(true, Some(at));
        tree.diff(&with);
        let node = with.as_widget_mut().layout(&mut tree, &(), &limits);
        assert_eq!(
            node.size(),
            BOARD.size(),
            "the board's size, not the ghost's"
        );
        assert_eq!(node.children().len(), 2);
        assert_eq!(node.children()[1].size(), at.size());
        with.as_widget().draw(
            &tree,
            &mut (),
            &Theme::Light,
            &renderer::Style {
                text_color: iced::Color::BLACK,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &Rectangle::with_size(ROOM),
        );
        // Gone again.
        let mut plain = board(false, None);
        tree.diff(&plain);
        let node = plain.as_widget_mut().layout(&mut tree, &(), &limits);
        assert_eq!(node.children().len(), 1);
        assert_eq!(tree.children.len(), 1);
    }
}
