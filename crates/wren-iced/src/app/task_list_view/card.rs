//! A card of the task board (discovery/tasks.md §11): what it shows of its
//! task, how tall that makes it, and how it is drawn.
//!
//! - **What it shows.** The description, wrapped to at most
//!   [`MAX_LINES`] lines, the last ending in "…" when there is more; the
//!   owners that "…" hides, on a line of their own, so a card always shows
//!   who it is for (as many as the line holds, then "+N" for the rest,
//!   which the task form lists); then the priority, the date as the
//!   list's row reads it (the due date, red and bold when overdue, or a
//!   finished task's stamp), and the note it comes from (group › note). A
//!   done or cancelled card is struck through and dimmed, its owners' line
//!   too; a box with no status of its own shows its symbol, as the list's
//!   row does.
//! - **Its height is known without drawing it.** A column builds only the
//!   cards in view, between spaces for the others, so it needs every
//!   card's height. The card therefore breaks its own lines ([`lines`]),
//!   from the widths of the text's characters ([`Advances`], each measured
//!   once), and draws exactly those lines, one widget a line: its height
//!   is what the lines add up to, never what a text widget's own wrapping
//!   would have made of it. A fixed height for the three-line most would
//!   leave most cards, whose descriptions take one line or two, half
//!   empty.
//! - **The line under the description.** In a column at least [`WIDE`]
//!   wide the priority, the date and the note share a line; in a narrower
//!   one the note has a line of its own, when there is a priority or a
//!   date to put before it.
//! - **Its clicks** are a row's (item 12.4), through the list's click path
//!   (`clicks.rs`): a press selects the card; on its priority or its date
//!   it opens the priority menu or the calendar; a right-press opens its
//!   task menu; a double-click on its description edits it in place. It
//!   draws no status box, so no click cycles it.
//! - **Its faces** ([`Face`]). Dragged, a card is dimmed where it stands,
//!   and drawn once more under the pointer, as a ghost that takes no click
//!   and records no place (`card_pointer.rs`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;

use iced::widget::{column, container, mouse_area, row, Space};
use iced::{Element, Fill, Shrink};
use unicode_segmentation::UnicodeSegmentation;
use wren_core::tasks::TaskRecord;
use wren_markdown::date::Parsed;
use wren_markdown::status::StatusType;

use super::list::{box_face, due_cell, note_source, row_box};
use super::{Cell, Click, Control};
use crate::app::task_list::{self, Piece};
use crate::app::tasks_view::Event;
use crate::app::{App, Message};
use crate::ellipsis::{ellipsis, ellipsis_runs};
use crate::list_keys::{keyed as keyed_widget, probe};
use crate::{fonts, theme};

/// The most lines of its description a card shows.
pub(super) const MAX_LINES: usize = 3;
/// The description's text size, the list's, and its line's height.
const TEXT: f32 = 13.5;
const LINE: f32 = 18.0;
/// The size of the line under the description, and a row of it.
const META_TEXT: f32 = 11.5;
const META: f32 = 16.0;
/// A card's padding, and the space between its description and what is
/// under it.
pub(super) const PAD_X: f32 = 9.0;
const PAD_Y: f32 = 7.0;
const SPACING: f32 = 5.0;
/// The text width from which the priority, the date and the note share a
/// line.
pub(super) const WIDE: f32 = 300.0;
/// What a line may measure short of what it is drawn as: the widths are
/// summed character by character, without the font's kerning.
const SLACK: f32 = 2.0;
/// What the last line shown ends in when the description goes on.
const DOTS: &str = "\u{2026}";

/// The widths of the description's characters, each measured once: what a
/// card breaks its lines by.
#[derive(Debug)]
pub(super) struct Advances {
    /// The ASCII characters' widths, by their codes; negative until
    /// measured.
    ascii: RefCell<[f32; 128]>,
    /// Every other cluster's.
    known: RefCell<HashMap<String, f32>>,
}

impl Default for Advances {
    fn default() -> Self {
        Self {
            ascii: RefCell::new([-1.0; 128]),
            known: RefCell::default(),
        }
    }
}

impl Advances {
    /// How many widths are kept before they are all dropped.
    const KEPT: usize = 4096;

    /// The width of `cluster`, one user-perceived character, at the
    /// description's size.
    pub(super) fn of(&self, cluster: &str) -> f32 {
        let measure = || crate::app::task_footer::label_width(cluster, TEXT, fonts::UI);
        if let &[code @ 0..128] = cluster.as_bytes() {
            let mut ascii = self.ascii.borrow_mut();
            let width = &mut ascii[usize::from(code)];
            if *width < 0.0 {
                *width = measure();
            }
            return *width;
        }
        let mut known = self.known.borrow_mut();
        if let Some(width) = known.get(cluster) {
            return *width;
        }
        if known.len() >= Self::KEPT {
            known.clear();
        }
        let width = measure();
        known.insert(cluster.to_owned(), width);
        width
    }
}

/// What a run of a card's description is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Run {
    Text,
    /// An `@owner`.
    Owner,
    /// The words that stand for no description.
    Missing,
}

/// A card's description as it reads: the text, and where each run of it
/// ends. The list's row reads the same pieces ([`task_list::pieces`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Words {
    pub text: String,
    pub runs: Vec<(usize, Run)>,
}

impl Words {
    pub(super) fn of(record: &TaskRecord) -> Self {
        let mut text = String::new();
        let mut runs = Vec::new();
        let pieces = task_list::pieces(record);
        if pieces.is_empty() {
            text.push_str("(no description)");
            runs.push((text.len(), Run::Missing));
        }
        for piece in pieces {
            let run = match piece {
                Piece::Text(words) => {
                    text.push_str(words);
                    Run::Text
                }
                Piece::Owner(owner) if owner.starts_with('@') => {
                    text.push_str(owner);
                    Run::Owner
                }
                Piece::Owner(owner) => {
                    text.push_str(" @");
                    text.push_str(owner);
                    Run::Owner
                }
            };
            runs.push((text.len(), run));
        }
        Self { text, runs }
    }

    /// The runs of the bytes `line` of the text, each with its text.
    fn runs_in(&self, line: &Range<usize>) -> Vec<(&str, Run)> {
        let mut start = 0;
        let mut found = Vec::new();
        for &(end, run) in &self.runs {
            let from = start.max(line.start);
            let to = end.min(line.end);
            if from < to {
                found.push((&self.text[from..to], run));
            }
            start = end;
        }
        found
    }
}

/// `text` broken into lines no wider than `width`, as byte ranges: at
/// white space, which a line neither starts nor ends with, or inside a
/// word too long for a line. `advance` is the width of one cluster. At
/// most [`MAX_LINES`] lines: with more to show, the last holds what fits
/// beside the "…" it is drawn with, and the answer says so.
pub(super) fn lines(
    text: &str,
    width: f32,
    advance: &dyn Fn(&str) -> f32,
) -> (Vec<Range<usize>>, bool) {
    let width = (width - SLACK).max(1.0);
    let mut lines: Vec<Range<usize>> = Vec::new();
    // The line being filled: where it starts, where its last word ends,
    // and its width through that word.
    let mut start = 0;
    let mut end = 0;
    let mut used = 0.0;
    // The last place it may break: where the words before a space end, and
    // where the next word starts, with the width taken since.
    let mut gap: Option<(usize, usize)> = None;
    let mut since = 0.0;
    for (index, cluster) in text.grapheme_indices(true) {
        let after = index + cluster.len();
        if cluster.chars().all(char::is_whitespace) {
            if end == start {
                // A line starts at its first word.
                start = after;
                end = after;
                continue;
            }
            let before = gap
                .filter(|(_, next)| *next == index)
                .map_or(end, |(at, _)| at);
            gap = Some((before, after));
            since = 0.0;
            used += advance(cluster);
            continue;
        }
        let wide = advance(cluster);
        // Once for the space before the word, and once more inside a word
        // that fills a line by itself.
        while used + wide > width && end > start {
            match gap.take() {
                Some((before, next)) if before > start => {
                    lines.push(start..before);
                    start = next;
                    used = since;
                }
                _ => {
                    lines.push(start..index);
                    start = index;
                    used = 0.0;
                }
            }
            since = 0.0;
        }
        used += wide;
        since += wide;
        end = after;
    }
    if end > start {
        lines.push(start..end);
    }
    let more = lines.len() > MAX_LINES;
    if more {
        lines.truncate(MAX_LINES);
        let start = lines[MAX_LINES - 1].start;
        let room = width - advance(DOTS);
        let (mut used, mut end) = (0.0, start);
        for (index, cluster) in text[start..].grapheme_indices(true) {
            let wide = advance(cluster);
            // With no room for even one cluster beside the "…", the line
            // is the "…" alone.
            if used + wide > room {
                break;
            }
            used += wide;
            end = start + index + cluster.len();
        }
        lines[MAX_LINES - 1].end = start + text[start..end].trim_end().len();
    }
    if lines.is_empty() {
        lines.push(0..0);
    }
    (lines, more)
}

/// Whether the card of `record` shows a date: the list's due cell, without
/// writing it out ([`due_cell`]).
fn dated(record: &TaskRecord) -> bool {
    let stamp = match record.status {
        StatusType::Cancelled => record.cancelled,
        StatusType::Done => record.done,
        StatusType::Open | StatusType::Doing => None,
    };
    matches!(stamp, Some(Parsed::Date(_))) || record.due.is_some()
}

/// How many rows the line under a card's description takes, its text
/// `width` wide: the priority, the date and a box's own symbol stand
/// before the note, or over it in a narrow card.
pub(super) fn meta_rows(record: &TaskRecord, width: f32) -> usize {
    let leads = record.priority.is_some() || dated(record) || box_face(record).is_err();
    if leads && width < WIDE {
        2
    } else {
        1
    }
}

/// A card's height, with `lines` lines of description over `meta` rows.
pub(super) fn height(lines: usize, meta: usize) -> f32 {
    2.0 * PAD_Y + lines as f32 * LINE + SPACING + meta as f32 * META
}

/// How a card's text is laid out at a width: what its height follows
/// from, and what it draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Shape {
    /// The description's lines, as ranges of its words' text.
    pub lines: Vec<Range<usize>>,
    /// The description goes on after its last line, which ends in "…".
    pub more: bool,
    /// The owners that "…" hides, whole or in part, as ranges of the
    /// words' text: they are shown on a row of their own.
    pub hidden: Vec<Range<usize>>,
    /// The rows under the description: the hidden owners', then
    /// [`meta_rows`].
    pub meta: usize,
}

impl Shape {
    pub(super) fn of(
        words: &Words,
        record: &TaskRecord,
        width: f32,
        advance: &dyn Fn(&str) -> f32,
    ) -> Self {
        let (lines, more) = lines(&words.text, width, advance);
        let shown = lines.last().map_or(0, |line| line.end);
        let mut hidden = Vec::new();
        let mut start = 0;
        for &(end, run) in &words.runs {
            if more && run == Run::Owner && end > shown {
                hidden.push(start..end);
            }
            start = end;
        }
        let meta = meta_rows(record, width) + usize::from(!hidden.is_empty());
        Self {
            lines,
            more,
            hidden,
            meta,
        }
    }

    pub(super) fn height(&self) -> f32 {
        height(self.lines.len(), self.meta)
    }
}

/// How many of `names`, the owners a card's description hides, their row
/// shows, `width` wide: all of them when they fit, else as many, from the
/// first, as fit before the "+N" that counts the rest, and never fewer
/// than one. `measure` is the width of a piece of the row, the sum of its
/// characters' as the card's is, so each name is measured once: a card
/// with hundreds of owners costs no more per frame than their count.
pub(super) fn owners_shown(names: &[&str], width: f32, measure: &dyn Fn(&str) -> f32) -> usize {
    let width = width - SLACK;
    let space = measure(" ");
    // The width of the first `shown` names with the spaces between them.
    let mut prefix = Vec::with_capacity(names.len() + 1);
    prefix.push(0.0);
    for (at, name) in names.iter().enumerate() {
        let gap = if at == 0 { 0.0 } else { space };
        prefix.push(prefix[at] + gap + measure(name));
    }
    (1..=names.len())
        .rev()
        .find(|&shown| {
            let rest = names.len() - shown;
            let count = if rest > 0 {
                measure(&format!(" +{rest}"))
            } else {
                0.0
            };
            prefix[shown] + count <= width
        })
        .unwrap_or(names.len().min(1))
}

/// The height of the card of `record`, its text `width` wide: what its
/// line as written makes it, whatever note it is in.
pub(super) fn height_of(record: &TaskRecord, width: f32, advances: &Advances) -> f32 {
    let words = Words::of(record);
    Shape::of(&words, record, width, &|cluster| advances.of(cluster)).height()
}

/// How a card is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Face {
    /// In its column.
    Card,
    /// In its column while the pointer drags it: dimmed.
    Lifted,
    /// Under the pointer: the card's face, its ink dimmed on a ground
    /// that hides what is under it, which takes no click and records no
    /// place.
    Ghost,
}

impl Face {
    /// How opaque its ink is.
    const fn alpha(self) -> f32 {
        match self {
            Self::Card => 1.0,
            Self::Lifted => 0.4,
            Self::Ghost => 0.75,
        }
    }

    /// How opaque its ground and its edge are: the ghost's are whole, so
    /// the card under it never reads through its text.
    const fn ground(self) -> f32 {
        match self {
            Self::Card | Self::Ghost => 1.0,
            Self::Lifted => 0.4,
        }
    }
}

impl App {
    /// The card of the task at `entry`, its text `width` wide and the
    /// whole `tall`, in the batch `serial`. It records where it, its
    /// description, its priority and its date were drawn, as a list's row
    /// does, and takes a row's clicks (item 12.4): a press selects it, on
    /// its priority or its date opens that menu or the calendar, a
    /// right-press opens its task menu, and a double-click on its
    /// description edits it. It draws no status box (its column says its
    /// status), so no click on it cycles. The press that selects it is
    /// also where the pointer takes it to drag (`card_pointer.rs`).
    pub(super) fn task_card<'a>(
        &'a self,
        entry: usize,
        record: &'a TaskRecord,
        width: f32,
        tall: f32,
        serial: u64,
        face: Face,
    ) -> Element<'a, Message> {
        let colors = self.definition.colors;
        let list = &self.task_list;
        let today = self.today();
        let generation = list.generation;
        let ghost = face == Face::Ghost;
        let finished = record.status.is_finished();
        let selected = (list.selected.as_ref()).is_some_and(|selected| selected.entry == entry);
        let keyed = selected && list.focus.is_none() && self.task_view_has_keys();
        let ink = move |rgb| theme::color(rgb).scale_alpha(face.alpha());
        let color = |run: Run| {
            ink(match run {
                _ if finished => colors.completed,
                Run::Text => colors.text,
                Run::Owner => colors.owner,
                Run::Missing => colors.faint,
            })
        };
        let click = move |click: Click| Message::TaskView(Event::Click { serial, click });
        // The ghost is no card of the board's: where it is drawn is not
        // where its card is.
        let placed = |content: Element<'a, Message>, control: Control| -> Element<'a, Message> {
            if ghost {
                content
            } else {
                probe(content, &list.drawn, control).into()
            }
        };
        let words = Words::of(record);
        let shape = Shape::of(&words, record, width, &|cluster| {
            list.board.advances.of(cluster)
        });
        let shown = shape.lines.len();
        let description: Element<'a, Message> = match (list.describe.as_ref())
            .filter(|describe| describe.entry == entry && !ghost)
        {
            // The field takes the description's room, whatever its lines.
            Some(describe) => container(self.describe_field(describe, serial, [0, 4]))
                .height(shown as f32 * LINE)
                .into(),
            None => {
                let mut block = column![].width(Fill);
                for (index, line) in shape.lines.iter().enumerate() {
                    let mut runs: Vec<(String, iced::Color)> = (words.runs_in(line).into_iter())
                        .map(|(text, run)| (text.to_owned(), color(run)))
                        .collect();
                    // The line the description is cut at says so, in the
                    // colour of what it cuts.
                    if shape.more && index + 1 == shown {
                        let ink = runs.last().map_or(color(Run::Text), |(_, ink)| *ink);
                        runs.push((DOTS.to_owned(), ink));
                    }
                    let text = ellipsis_runs(runs, TEXT, color(Run::Text)).strikethrough(finished);
                    block = block.push(container(text).height(LINE).clip(true));
                }
                if ghost {
                    block.into()
                } else {
                    // The click history behind a double-click is this
                    // card's in this listing, as a row's is.
                    keyed_widget(
                        mouse_area(block)
                            .on_press(click(Click::Select { generation, entry }))
                            .on_double_click(click(Click::Describe { generation, entry })),
                        (generation, entry),
                    )
                    .into()
                }
            }
        };
        let description = placed(description, Control::Cell(entry, Cell::Description));
        // A part of the card that opens something of its own.
        let cell = |content: Element<'a, Message>, cell: Cell| -> Element<'a, Message> {
            if ghost {
                return content;
            }
            let area = mouse_area(content)
                .on_press(click(Click::Cell {
                    generation,
                    entry,
                    cell,
                }))
                .interaction(iced::mouse::Interaction::Pointer);
            placed(area.into(), Control::Cell(entry, cell))
        };

        let mut leads = row![].spacing(8).align_y(iced::Center);
        let mut led = false;
        if box_face(record).is_err() {
            leads = leads.push(row_box(record, &colors));
            led = true;
        }
        if let Some(level) = record.priority {
            let label = ellipsis(
                format!("{} {}", level.glyph(), level.name()),
                META_TEXT,
                ink(colors.muted),
            )
            .width(Shrink);
            leads = leads.push(cell(label.into(), Cell::Priority));
            led = true;
        }
        if let Some(due) = due_cell(record, today) {
            let (tint, font) = match due.look {
                "overdue" => (colors.danger, fonts::SEMIBOLD),
                "invalid" => (colors.danger, fonts::UI),
                "finished" => (colors.faint, fonts::UI),
                _ => (colors.muted, fonts::UI),
            };
            let label = ellipsis(due.text, META_TEXT, ink(tint))
                .font(font)
                .width(Shrink);
            leads = leads.push(cell(label.into(), Cell::Due));
            led = true;
        }
        let source = ellipsis(
            note_source(record, self.note_title(record.note)),
            META_TEXT,
            ink(colors.faint),
        );
        let line = |content: Element<'a, Message>| {
            container(content)
                .height(META)
                .width(Fill)
                .align_y(iced::Center)
                .clip(true)
        };
        let mut body = column![description, Space::new().height(SPACING)].width(Fill);
        // The owners the description's "…" hides: a card shows who it is
        // for. As many as the row holds, then how many more there are.
        if !shape.hidden.is_empty() {
            let owners: Vec<&str> = (shape.hidden.iter())
                .map(|owner| words.text[owner.clone()].trim())
                .collect();
            // The row's text is smaller than the description's, whose
            // characters were measured.
            let measure = |text: &str| {
                let wide: f32 = (text.graphemes(true))
                    .map(|cluster| list.board.advances.of(cluster))
                    .sum();
                wide * META_TEXT / TEXT
            };
            let shown = owners_shown(&owners, width, &measure);
            let rest = owners.len() - shown;
            let count = format!("+{rest}");
            let room = if rest > 0 {
                (width - measure(&count) - 4.0).max(0.0)
            } else {
                width
            };
            let names = ellipsis(owners[..shown].join(" "), META_TEXT, color(Run::Owner))
                .strikethrough(finished)
                .width(Shrink);
            let mut row = row![container(names).max_width(room)]
                .spacing(4)
                .align_y(iced::Center);
            if rest > 0 {
                row = row.push(ellipsis(count, META_TEXT, color(Run::Owner)).width(Shrink));
            }
            body = body.push(line(row.into()));
        }
        if meta_rows(record, width) == 2 {
            body = body.push(line(leads.into())).push(line(source.into()));
        } else if led {
            body = body.push(line(leads.push(source).into()));
        } else {
            body = body.push(line(source.into()));
        }
        let card = container(body)
            .padding([PAD_Y, PAD_X])
            .width(Fill)
            .height(tall)
            .clip(true)
            .style(move |_| {
                // The ring is the selection's: the accent's while the board
                // has the keyboard, quieter while it is elsewhere. The
                // ghost is the card in the pointer's hand.
                let (edge, ring) = if keyed || ghost {
                    (colors.accent, 2.0)
                } else if selected {
                    (colors.selected_border, 2.0)
                } else {
                    (colors.control_border, 1.0)
                };
                let ground = |rgb| theme::color(rgb).scale_alpha(face.ground());
                container::Style {
                    background: Some(ground(colors.raised).into()),
                    border: iced::Border {
                        color: ground(edge),
                        width: ring,
                        radius: 7.0.into(),
                    },
                    ..container::Style::default()
                }
            });
        if ghost {
            return card.into();
        }
        // The hand says a card can be taken, as the prototype's does.
        let card = mouse_area(card)
            .on_press(click(Click::Select { generation, entry }))
            .on_right_press(click(Click::RowMenu { generation, entry }))
            .interaction(iced::mouse::Interaction::Grab);
        placed(card.into(), Control::Row(entry))
    }
}

#[cfg(test)]
mod tests {
    use wren_core::fs_store::RelPath;
    use wren_core::model::NoteId;
    use wren_markdown::date::Date;

    use super::*;

    /// Every character ten wide: a line of `width` holds `width / 10`.
    fn fixed(text: &str, width: f32) -> (Vec<String>, bool) {
        let (lines, more) = lines(text, width + SLACK, &|_| 10.0);
        let lines = lines
            .into_iter()
            .map(|line| text[line].to_owned())
            .collect();
        (lines, more)
    }

    fn read(line: &str) -> TaskRecord {
        let (records, _) =
            wren_core::tasks::read_note(NoteId(9), &RelPath::new("G/a.md").unwrap(), line);
        records.into_iter().next().unwrap()
    }

    #[test]
    fn a_description_breaks_at_spaces_into_lines_that_fit() {
        assert_eq!(
            fixed("Order badges", 200.0),
            (vec!["Order badges".into()], false)
        );
        // Twelve characters in room for ten: the space is where it breaks,
        // and no line starts or ends with it.
        assert_eq!(
            fixed("Order badges", 100.0),
            (vec!["Order".into(), "badges".into()], false)
        );
        assert_eq!(
            fixed("Book the offsite soon", 100.0),
            (
                vec!["Book the".into(), "offsite".into(), "soon".into()],
                false
            )
        );
        // A word that fits exactly stays on its line.
        assert_eq!(
            fixed("abcde fghij", 50.0),
            (vec!["abcde".into(), "fghij".into()], false)
        );
        // Several spaces are one break, and none is drawn at either end.
        assert_eq!(
            fixed("  Mail    the deck  ", 80.0),
            (vec!["Mail".into(), "the deck".into()], false)
        );
        assert_eq!(fixed("", 100.0), (vec![String::new()], false));
        assert_eq!(fixed("   ", 100.0), (vec![String::new()], false));
    }

    #[test]
    fn a_word_too_long_for_a_line_breaks_inside_itself() {
        assert_eq!(
            fixed("abcdefghijklmno", 50.0),
            (vec!["abcde".into(), "fghij".into(), "klmno".into()], false)
        );
        assert_eq!(
            fixed("see abcdefghij", 50.0),
            (vec!["see".into(), "abcde".into(), "fghij".into()], false)
        );
        // A cluster is never split: the flag is one character, of two
        // scalar values.
        let flags = "🇫🇷🇫🇷🇫🇷";
        let (lines, _) = fixed(flags, 10.0);
        assert_eq!(lines, ["🇫🇷", "🇫🇷", "🇫🇷"]);
        // Room for less than one character still takes one a line.
        assert_eq!(fixed("abc", 1.0).0, ["a", "b", "c"]);
    }

    #[test]
    fn a_description_shows_at_most_three_lines_and_the_last_keeps_the_rest() {
        let text = "one two three four five six";
        let (lines, more) = fixed(text, 50.0);
        assert!(more);
        // The third line holds what fits beside its "…": four characters
        // of the five.
        assert_eq!(lines, ["one", "two", "thre"]);
        let (lines, more) = fixed("one two three", 50.0);
        assert_eq!((lines.len(), more), (3, false));
        // It takes words after its own while they fit, and ends with no
        // space.
        let (lines, more) = fixed("one two a b c d e f", 50.0);
        assert_eq!((lines[2].as_str(), more), ("b c", true));
        // Room for no character beside the "…": the last line is the "…"
        // alone.
        let (lines, more) = fixed("a b c wxyz", 10.0);
        assert_eq!(
            (lines, more),
            (vec!["a".into(), "b".into(), String::new()], true)
        );
        let (lines, more) = fixed("a b c wxyz", 15.0);
        assert_eq!(
            (lines, more),
            (vec!["a".into(), "b".into(), String::new()], true)
        );
    }

    #[test]
    fn the_owners_the_ellipsis_hides_have_a_row_of_their_own() {
        let shape = |line: &str, width: f32| {
            let record = read(line);
            let words = Words::of(&record);
            let shape = Shape::of(&words, &record, width + SLACK, &|_| 10.0);
            let hidden: Vec<String> = (shape.hidden.iter())
                .map(|owner| words.text[owner.clone()].trim().to_owned())
                .collect();
            (shape, hidden)
        };
        // Four words in three lines of four characters: the owner after
        // them is cut, and stands under the description.
        let (cut, hidden) = shape("- [ ] aaaa bbbb cccc dddd @sam\n", 40.0);
        assert!(cut.more);
        assert_eq!(hidden, ["@sam"]);
        assert_eq!(cut.meta, 2, "the owners' row over the note's");
        assert_eq!(cut.height(), height(3, 2));
        // An owner among the tokens after the description is hidden too,
        // and one cut part way; with a date, three rows in a narrow card.
        let (cut, hidden) = shape(
            "- [ ] aaaa bbbb c @samantha dddd 📅 2026-11-27 @priya\n",
            40.0,
        );
        assert_eq!(&"aaaa bbbb c @samantha"[cut.lines[2].clone()], "c @");
        assert_eq!(hidden, ["@samantha", "@priya"]);
        assert_eq!(cut.meta, 3);
        // An owner the description shows whole has no row.
        let (cut, hidden) = shape("- [ ] @sam aaaa bbbb cccc dddd eeee\n", 40.0);
        assert!(cut.more && hidden.is_empty());
        assert_eq!(cut.meta, 1);
        // Nor has any when nothing is cut.
        let (whole, hidden) = shape("- [ ] aaaa bbbb @sam\n", 40.0);
        assert!(!whole.more && hidden.is_empty());
        assert_eq!(whole.height(), height(3, 1));
    }

    #[test]
    fn the_hidden_owners_row_counts_those_it_cannot_show() {
        let wide = |text: &str| text.chars().count() as f32 * 10.0;
        let names = ["@aaaa", "@bbbb", "@cccc"];
        let shown = |width: f32| owners_shown(&names, width + SLACK, &wide);
        // Seventeen characters with their spaces: all three.
        assert_eq!(shown(170.0), 3);
        // One short: two, and " +1" after them.
        assert_eq!(shown(169.0), 2);
        assert_eq!(shown(140.0), 2);
        assert_eq!(shown(139.0), 1);
        assert_eq!(shown(80.0), 1);
        // The first is shown however little room there is, cut where it is
        // drawn, with the count after it.
        assert_eq!(shown(10.0), 1);
        assert_eq!(owners_shown(&["@a"], 5.0, &wide), 1);
        assert_eq!(owners_shown(&[], 100.0, &wide), 0);
    }

    /// Ring 2's review, finding 9: the row is fitted from each name's
    /// width, measured once, not by measuring every prefix again, which
    /// cost the square of the owners on every frame of a drag.
    #[test]
    fn the_hidden_owners_row_measures_each_name_once() {
        let names: Vec<String> = (0..400).map(|at| format!("@owner{at:03}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let measured = std::cell::Cell::new(0_usize);
        let wide = |text: &str| {
            measured.set(measured.get() + text.chars().count());
            text.chars().count() as f32 * 10.0
        };
        // Room for one name and the count after it.
        assert_eq!(owners_shown(&names, 150.0 + SLACK, &wide), 1);
        let letters: usize = names.iter().map(|name| name.chars().count()).sum();
        let counts = names.len() * " +400".len();
        assert!(
            measured.get() <= letters + counts + 1,
            "{} characters measured for {letters} of names",
            measured.get()
        );
    }

    #[test]
    fn a_cards_height_follows_its_lines_and_what_is_under_them() {
        let advances = Advances::default();
        let plain = read("- [ ] Order badges\n");
        let dated = read("- [ ] Order badges 📅 2026-11-20\n");
        let ranked = read("- [ ] Order badges 🔺\n");
        let unknown = read("- [?] Order badges\n");
        let stamped = read("- [x] Order badges ✅ 2026-11-18\n");
        let done = read("- [x] Order badges\n");
        // With nothing before the note, one row whatever the width.
        assert_eq!((meta_rows(&plain, 150.0), meta_rows(&plain, 400.0)), (1, 1));
        assert_eq!(meta_rows(&done, 150.0), 1);
        // A priority, a date or a box's own symbol takes a row of its own
        // in a narrow card, and shares the note's in a wide one.
        for record in [&dated, &ranked, &unknown, &stamped] {
            assert_eq!((meta_rows(record, 150.0), meta_rows(record, WIDE)), (2, 1));
        }
        // What `dated` says is what the list's due cell shows.
        let today = Date::parse_iso("2026-11-19").unwrap();
        for record in [&plain, &dated, &ranked, &unknown, &stamped, &done] {
            assert_eq!(
                super::dated(record),
                due_cell(record, today).is_some(),
                "{}",
                record.source
            );
        }
        assert_eq!(height(1, 1), 2.0 * PAD_Y + LINE + SPACING + META);
        assert_eq!(height(3, 2) - height(1, 1), 2.0 * LINE + META);
        // In any font, a wide card is no taller than a narrow one.
        let long = read("- [ ] Book the offsite for the whole planning group in March 🔼\n");
        let narrow = height_of(&long, 120.0, &advances);
        let wide = height_of(&long, 2000.0, &advances);
        assert_eq!(wide, height(1, 1));
        assert!(narrow > wide && narrow <= height(MAX_LINES, 2));
    }

    #[test]
    fn a_cards_words_are_the_rows_pieces() {
        let words = Words::of(&read("- [ ] Book the offsite @priya 📅 2026-11-27 @sam\n"));
        assert_eq!(words.text, "Book the offsite @priya @sam");
        assert_eq!(
            words.runs,
            [(17, Run::Text), (23, Run::Owner), (28, Run::Owner)]
        );
        assert_eq!(
            words.runs_in(&(5..20)),
            [("the offsite ", Run::Text), ("@pr", Run::Owner)]
        );
        assert_eq!(words.runs_in(&(23..28)), [(" @sam", Run::Owner)]);
        let none = Words::of(&read("- [ ] 📅 2026-11-27\n"));
        assert_eq!(none.text, "(no description)");
        assert_eq!(none.runs, [(16, Run::Missing)]);
    }
}
