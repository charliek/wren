//! The task view's list as data (discovery/tasks.md §9; item 10.3): which
//! of a scope's tasks a view's filters keep, how they are grouped, and in
//! what order. Pure functions of the task index's records, the filters,
//! the `tasks-me` names and today, so the view and its tests read the same
//! answer.
//!
//! - **Filters.** Status chips narrow (none pressed shows every status);
//!   the owner is anyone, Me (no owner, or a `tasks-me` name) or one
//!   person; a due bucket; a priority; and finished work whose `✅`/`❌`
//!   stamp is more than [`OLD_DAYS`] days old is hidden while `hide_old`
//!   is on. Finished work with no stamp counts as recent.
//! - **Groups.** By note (the tree's order), due bucket ([`bucket`]),
//!   priority (rank order) or owner (Me first, then each person by name).
//!   A task with several owners is listed under each.
//! - **Order within a group.** Open and doing before done and cancelled,
//!   overdue first, then priority rank (none between Medium and Low, §5.7),
//!   then due date (none last), then the tree's order.
//! - **The board** (§11; item 12.2) is the same listing with the four
//!   status columns for its groups ([`Listing::build_board`]): all four
//!   always, each task one card in its status's column (a box with no
//!   status of its own is open), in the order above. The status chips and
//!   the grouping are left out; the owner, due and priority filters and
//!   `hide_old` apply, so Done and Cancelled hide their old work.
//! - **Holds** ([`Hold`]). A task the view wrote stays shown whatever the
//!   filters now say, at the place it stood in each group that showed it,
//!   until the view lets go of it. A place belongs to its group: a card
//!   whose status changed is in its new column at once, at its sorted
//!   place, because its hold has no place there. Written again, it is held
//!   where it stands then ([`hold_written`]).

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use wren_core::fs_store::RelPath;
use wren_core::model::NoteId;
use wren_core::task_write::{self, TasksPrint};
use wren_core::tasks::TaskRecord;
use wren_core::tasks_file::{DueBucket, GroupBy, OwnerFilter, PriorityFilter, TaskFilters};
use wren_markdown::date::{Date, Parsed};
use wren_markdown::status::StatusType;
use wren_markdown::task::{fold_name, Priority};

/// Finished work stamped more than this many days before today is hidden
/// while a view hides old work.
pub(super) const OLD_DAYS: i32 = 14;

/// The status chips, in the order they stand.
pub(super) const CHIPS: [StatusType; 4] = [
    StatusType::Open,
    StatusType::Doing,
    StatusType::Done,
    StatusType::Cancelled,
];

/// The board's columns, in the order they stand: one for each status.
pub(super) const COLUMNS: [StatusType; 4] = CHIPS;

/// A column's name, in its head.
pub(super) const fn column_name(status: StatusType) -> &'static str {
    match status {
        StatusType::Open => "Open",
        StatusType::Doing => "Doing",
        StatusType::Done => "Done",
        StatusType::Cancelled => "Cancelled",
    }
}

/// A group header's height in the list.
pub(super) const HEADER_HEIGHT: f32 = 30.0;
/// A row's height in the list: the description over its source.
pub(super) const ROW_HEIGHT: f32 = 44.0;

/// The bucket `record`'s due date falls in on `today`. Weeks run Monday to
/// Sunday; a date that is no real day has no date.
pub(super) fn bucket(record: &TaskRecord, today: Date) -> DueBucket {
    let Some(due) = record.due_date() else {
        return DueBucket::NoDate;
    };
    let days = today.days_until(due);
    let to_sunday = 6 - i32::from(today.weekday().days_from_monday());
    match days {
        ..0 if record.is_unfinished() => DueBucket::Overdue,
        ..0 => DueBucket::Earlier,
        0 => DueBucket::Today,
        days if days <= to_sunday => DueBucket::ThisWeek,
        days if days <= to_sunday + 7 => DueBucket::NextWeek,
        _ => DueBucket::Later,
    }
}

/// A priority's sort rank (§5.7): Highest 1, High 2, Medium 3, none 4,
/// Low 5, Lowest 6.
pub(super) const fn rank(priority: Option<Priority>) -> u8 {
    match priority {
        Some(Priority::Highest) => 1,
        Some(Priority::High) => 2,
        Some(Priority::Medium) => 3,
        None => 4,
        Some(Priority::Low) => 5,
        Some(Priority::Lowest) => 6,
    }
}

/// The finished work's stamp: the `✅` date of a done task, the `❌` date
/// of a cancelled one, either when only the other is written.
fn stamp(record: &TaskRecord) -> Option<Date> {
    let date = |parsed: Option<Parsed>| match parsed {
        Some(Parsed::Date(date)) => Some(date),
        _ => None,
    };
    let (first, second) = match record.status {
        StatusType::Cancelled => (record.cancelled, record.done),
        _ => (record.done, record.cancelled),
    };
    date(first).or_else(|| date(second))
}

/// Whether `record` is finished work stamped more than [`OLD_DAYS`] days
/// before `today`. Unstamped work is never old.
pub(super) fn is_old(record: &TaskRecord, today: Date) -> bool {
    record.status.is_finished()
        && stamp(record).is_some_and(|stamped| stamped.days_until(today) > OLD_DAYS)
}

/// Whether `record` is the user's: it has no owner, or one of its owners
/// is a `tasks-me` name (`me`, case folded).
pub(super) fn is_mine(record: &TaskRecord, me: &[String]) -> bool {
    record.owners.is_empty()
        || record
            .owners
            .iter()
            .any(|owner| me.contains(&fold_name(owner)))
}

/// Whether `filters` keep `record`, leaving the status chips out when
/// `any_status`: what a chip's count counts.
pub(super) fn keeps(
    record: &TaskRecord,
    filters: &TaskFilters,
    me: &[String],
    today: Date,
    any_status: bool,
) -> bool {
    if !any_status && !filters.statuses.is_empty() && !filters.statuses.contains(&record.status) {
        return false;
    }
    let owner = match &filters.owner {
        OwnerFilter::Anyone => true,
        OwnerFilter::Me => is_mine(record, me),
        OwnerFilter::Name(name) => {
            let name = fold_name(name);
            record.owners.iter().any(|owner| fold_name(owner) == name)
        }
    };
    let due = filters.due.is_none_or(|due| bucket(record, today) == due);
    let priority = match filters.priority {
        None => true,
        Some(PriorityFilter::Level(level)) => record.priority == Some(level),
        Some(PriorityFilter::Unset) => record.priority.is_none(),
    };
    owner && due && priority && !(filters.hide_old && is_old(record, today))
}

/// Whether any of `filters` narrows beyond the defaults' every task: what
/// the empty list's hint names.
pub(super) fn narrowed(filters: &TaskFilters) -> bool {
    !filters.statuses.is_empty()
        || filters.owner != OwnerFilter::Anyone
        || filters.due.is_some()
        || filters.priority.is_some()
}

/// Order within a group; `a` and `b` are indices into the records, which
/// are in the tree's order.
fn order(records: &[TaskRecord], today: Date, a: usize, b: usize) -> Ordering {
    let (x, y) = (&records[a], &records[b]);
    let due = |record: &TaskRecord| record.due_date().map_or((1, None), |due| (0, Some(due)));
    (y.is_unfinished().cmp(&x.is_unfinished()))
        .then_with(|| y.is_overdue(today).cmp(&x.is_overdue(today)))
        .then_with(|| rank(x.priority).cmp(&rank(y.priority)))
        .then_with(|| due(x).cmp(&due(y)))
        .then_with(|| a.cmp(&b))
}

/// What a group gathers.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum GroupKey {
    Note(NoteId),
    Due(DueBucket),
    Priority(Option<Priority>),
    /// No owner, or a `tasks-me` name.
    Me,
    /// One person, by their case-folded name.
    Owner(String),
    /// A column of the board: the tasks of one status.
    Column(StatusType),
}

/// One group of the list, or one column of the board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Group {
    pub key: GroupKey,
    pub label: String,
    /// A quieter note after the label: where a note lies, what Me means.
    pub detail: String,
    /// Its rows, as indices into [`Listing::records`], in order.
    pub rows: Vec<usize>,
}

/// One line of the list as it is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Entry {
    /// The header of the group at this index.
    Header(usize),
    /// A task row: its group and its record.
    Row { group: usize, record: usize },
}

/// Names a task row across refreshes: its note, its line and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RowKey {
    pub note: NoteId,
    pub line: usize,
    pub source: String,
}

impl RowKey {
    pub fn of(record: &TaskRecord) -> Self {
        Self {
            note: record.note,
            line: record.line,
            source: record.source.clone(),
        }
    }

    /// What this task reads as ([`reading`]).
    pub fn reading(&self) -> Reading<'_> {
        reading(self.note, self.line, &self.source)
    }

    /// Whether `record` reads as this task does: it is this task, or a
    /// twin of it.
    pub fn reads(&self, record: &TaskRecord) -> bool {
        reads(record, self.reading())
    }

    /// Whether `record` is this task as named: on its line, reading as it
    /// does.
    pub fn names(&self, record: &TaskRecord) -> bool {
        record.line == self.line && self.reads(record)
    }
}

/// What a task line reads as: its note, and its text as the writer
/// compares two task lines ([`task_write::compared`]: without the byte
/// order mark a file's first line may begin with). Two task lines of one
/// reading read the same, so each may be the other's twin, and only their
/// places tell them apart. This is the view's one rule for "reads the
/// same", and the writer's: a text is read with the line it was read on,
/// so whatever follows a task to another line takes the text found there.
pub(super) type Reading<'a> = (NoteId, &'a str);

/// The [`Reading`] of the task line `source`, read on `line` of `note`.
pub(super) fn reading(note: NoteId, line: usize, source: &str) -> Reading<'_> {
    (note, task_write::compared(line, source))
}

/// Whether the task `record` reads as `like`: it is that task, or a twin
/// of it.
pub(super) fn reads(record: &TaskRecord, like: Reading<'_>) -> bool {
    reading(record.note, record.line, &record.source) == like
}

/// A task the view wrote, held where its rows stood when it was first
/// written until the list is refreshed (R): in each group that showed it,
/// at its place there, and shown whatever the filters now say of it
/// (discovery/tasks-build.md item 10.4, the prototype's sticky rows).
///
/// A place holds only in its own group, so a card is held in one column
/// alone: once a write changes its status it is in its new column, where
/// its hold has no place, at its sorted place and still shown (item 12.2).
/// The same goes for a hold made in the view's other layout.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Hold {
    /// Which hold this is, of those the view has made: a task let go and
    /// held again is held anew, and what an earlier write knew of its old
    /// hold is not this one's.
    pub id: u64,
    pub note: NoteId,
    /// The line it is on, and the line as the view's last write left it:
    /// a task that no longer reads so is no longer held
    /// ([`relocate_holds`]).
    pub line: usize,
    pub source: String,
    /// The print of its note's task lines when the view last knew them:
    /// as its last write to the note left them ([`holds_follow`]), or as
    /// the list last found them ([`relocate_holds`]). `None` for a write
    /// that told none.
    pub print: Option<TasksPrint>,
    /// Another task line of its note read as it does then. Such a hold is
    /// its task's only while the note's task lines all read as `print`
    /// has them ([`relocate_holds`]).
    pub twinned: bool,
    /// Where each of its rows stood.
    pub places: Vec<Place>,
}

/// Where one row of a held task stood.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Place {
    pub group: GroupKey,
    /// The group's label and detail, for a group the row alone now keeps.
    pub label: (String, String),
    /// Its place among the group's rows.
    pub index: usize,
}

impl Hold {
    /// What the task held reads as ([`reading`]).
    pub fn reading(&self) -> Reading<'_> {
        reading(self.note, self.line, &self.source)
    }

    /// Whether this is the hold of the task on `line` that reads as
    /// `like`.
    pub fn is_of(&self, line: usize, like: Reading<'_>) -> bool {
        self.line == line && self.reading() == like
    }

    /// Whether `record` is the task held.
    #[cfg(feature = "smoke-test")]
    pub fn holds(&self, record: &TaskRecord) -> bool {
        self.is_of(
            record.line,
            reading(record.note, record.line, &record.source),
        )
    }
}

/// Hold the task the view wrote: on `line` of `note` it read `was`, and
/// its rows stood at `stood` in the listing shown ([`Listing::places`]);
/// it is on `moved` now and reads `source`.
///
/// First written since the view let go of its holds, it is held where it
/// stood. Written again, its hold expects the new line and keeps its
/// places while the task still stands in one of them, as a list's row
/// always does. A card that a status write moved stands in a column its
/// hold has no place in: it is held where it stands there from now on, so
/// this write does not move it again, and its old column's place is
/// forgotten. A task that stood nowhere is not held. `made` counts the
/// holds made, and numbers a new one. `print` is the print of the note as
/// written, and `twinned` whether the task has a twin there.
pub(super) fn hold_written(
    held: &mut Vec<Hold>,
    made: &mut u64,
    note: NoteId,
    (line, was): (usize, &str),
    stood: Vec<Place>,
    (moved, source): (usize, &str),
    (print, twinned): (Option<TasksPrint>, bool),
) {
    let like = reading(note, line, was);
    let kept = (held.iter_mut()).find(|hold| hold.is_of(line, like));
    match kept {
        Some(hold) => {
            hold.line = moved;
            source.clone_into(&mut hold.source);
            (hold.print, hold.twinned) = (print, twinned);
            let stands =
                (stood.iter()).any(|now| hold.places.iter().any(|place| place.group == now.group));
            if !stands && !stood.is_empty() {
                hold.places = stood;
            }
        }
        None if !stood.is_empty() => {
            *made += 1;
            held.push(Hold {
                id: *made,
                note,
                line: moved,
                source: source.to_owned(),
                print,
                twinned,
                places: stood,
            });
        }
        None => {}
    }
}

/// The view wrote a task line of `note`, whose task lines read `found`
/// before the write and `left` after it: each hold of the note that knew
/// them as `found` knows them as `left` now, so a hold's print follows the
/// view's own writes, and only a change from outside leaves it behind
/// ([`relocate_holds`], which then says anew which of them have a twin).
/// A hold whose print is another's was already behind when the write was
/// made (the note changed outside, and the list not yet built again): it
/// stays behind.
pub(super) fn holds_follow(
    held: &mut [Hold],
    note: NoteId,
    (found, left): (TasksPrint, TasksPrint),
) {
    for hold in held {
        if hold.note == note && hold.print == Some(found) {
            hold.print = Some(left);
        }
    }
}

/// Where the task on `line` of `note`, reading `source` and standing at
/// `stood` as shown, would go back to were the write about to be made
/// undone: the places of its hold while it stands in one of them (a held
/// row, a card held in its column), else where it stands (a task not yet
/// held, and a card a status write moved, which stands at its sorted
/// place in a column its hold does not name).
pub(super) fn stands(
    held: &[Hold],
    note: NoteId,
    (line, source): (usize, &str),
    stood: &[Place],
) -> Vec<Place> {
    let like = reading(note, line, source);
    let hold = (held.iter()).find(|hold| hold.is_of(line, like));
    match hold {
        Some(hold)
            if (stood.iter())
                .any(|now| hold.places.iter().any(|place| place.group == now.group)) =>
        {
            hold.places.clone()
        }
        _ => stood.to_vec(),
    }
}

/// The tasks among `records` that read as `like`: a task and its twins,
/// in the records' order. The one answer to "which lines of this note
/// read as this task", for whatever follows a task through a listing
/// built again: the selection and the description field ([`trace`]), the
/// held rows ([`relocate_holds`], which gathers the same readings for
/// many holds in one pass), a write's place in the list shown, and a card
/// dragged.
pub(super) fn alike<'a>(
    records: impl IntoIterator<Item = &'a TaskRecord>,
    like: Reading<'_>,
) -> Vec<&'a TaskRecord> {
    (records.into_iter())
        .filter(|record| reads(record, like))
        .collect()
}

/// The task `key` named among `previous` (the scope's tasks when it was
/// named), found among `current`: on its own line while it reads there as
/// it did; else on the one line of its note that reads so, when no other
/// task read so before (that one is a twin, a task of its own, which this
/// one cannot be told from). `None` once it is gone, or lost among twins:
/// a task is never taken for another that happens to read the same.
pub(super) fn trace<'a>(
    key: &RowKey,
    previous: &[TaskRecord],
    current: &'a [TaskRecord],
) -> Option<&'a TaskRecord> {
    let like = key.reading();
    let now = alike(current, like);
    if let Some(own) = now.iter().copied().find(|record| record.line == key.line) {
        return Some(own);
    }
    let others = (previous.iter()).any(|record| reads(record, like) && record.line != key.line);
    match now.as_slice() {
        &[one] if !others => Some(one),
        _ => None,
    }
}

/// Find each task `held` among `current` (the scope's tasks now), with
/// `previous` those the list was built from: on its line, or else the one
/// line of its note that reads as it does, when no other task read so
/// before (that one is another task, which the held one cannot be told
/// from). A task that cannot be traced is let go. One pass over each list,
/// whatever the number held.
///
/// A hold knows its note's task lines by their print, which the view's
/// own writes carry forward ([`holds_follow`]). While the note reads as
/// the hold knows it, nothing but the view has written it: the task is on
/// its line, and whether it has a twin is read afresh. Once the note reads
/// otherwise, another program changed it, and beside a twin a line proves
/// nothing, its own included: a hold whose task had a twin is let go (the
/// first of two deleted, the second stands on its line), and so is one
/// that has a twin now. Any other is traced as above, and knows the note
/// as it reads now.
pub(super) fn relocate_holds<'a>(
    held: &mut Vec<Hold>,
    previous: &'a [TaskRecord],
    current: impl Iterator<Item = &'a TaskRecord>,
) {
    if held.is_empty() {
        return;
    }
    // Each held task's reading, with the tasks that read so: [`alike`],
    // for every hold at once.
    type Alike<'a> = HashMap<Reading<'a>, Vec<&'a TaskRecord>>;
    let (now, before, prints) = {
        let wanted: HashSet<Reading<'_>> = held.iter().map(Hold::reading).collect();
        // The task lines of the held tasks' notes, for their prints now.
        let mut lines: HashMap<NoteId, Vec<(usize, &'a str)>> =
            (held.iter()).map(|hold| (hold.note, Vec::new())).collect();
        let mut gather = |records: &mut dyn Iterator<Item = &'a TaskRecord>, now: bool| {
            let mut alike: Alike<'a> = HashMap::new();
            for record in records {
                let like = reading(record.note, record.line, &record.source);
                if wanted.contains(&like) {
                    alike.entry(like).or_default().push(record);
                }
                if let Some(lines) = lines.get_mut(&record.note).filter(|_| now) {
                    lines.push((record.line, &record.source));
                }
            }
            alike
        };
        let mut current = current;
        let now = gather(&mut current, true);
        let before = gather(&mut previous.iter(), false);
        let prints: HashMap<NoteId, TasksPrint> = (lines.into_iter())
            .map(|(note, lines)| (note, TasksPrint::of(lines)))
            .collect();
        (now, before, prints)
    };
    held.retain_mut(|hold| {
        let print = prints.get(&hold.note).copied();
        // Where it is now: its own line, or the one line it is traced to,
        // with the text read there.
        let traced = {
            let like = hold.reading();
            let found = now.get(&like).map_or(&[][..], Vec::as_slice);
            let twinned = found.len() > 1;
            let own = found.iter().any(|record| record.line == hold.line);
            if hold.print.is_some() && hold.print == print && own {
                // As the view left the note: the task, where it is.
                hold.twinned = twinned;
                return true;
            }
            if hold.twinned || twinned {
                return false;
            }
            if own {
                hold.print = print;
                return true;
            }
            let others =
                (before.get(&like).into_iter().flatten()).any(|record| record.line != hold.line);
            match found {
                [one] if !others => Some((one.line, one.source.as_str())),
                _ => None,
            }
        };
        let Some((line, source)) = traced else {
            return false;
        };
        hold.line = line;
        source.clone_into(&mut hold.source);
        hold.print = print;
        true
    });
}

/// What a listing's groups are.
#[derive(Clone, Copy)]
enum Shape<'a> {
    /// The list's, as the filters group it. The function names a note's
    /// group header: its title, and where it is.
    List(&'a dyn Fn(&TaskRecord) -> (String, String)),
    /// The board's columns.
    Board,
}

/// A scope's tasks as a view lists them.
#[derive(Debug, Clone, Default)]
pub(super) struct Listing {
    /// Every task of the scope, filtered or not, in the tree's order.
    pub records: Vec<TaskRecord>,
    pub groups: Vec<Group>,
    /// The groups' headers and rows in the order they are drawn.
    pub entries: Vec<Entry>,
    /// Where each entry's top is in the list, and after the last, its
    /// height.
    pub tops: Vec<f32>,
    /// What each status chip counts: the tasks every filter but the
    /// chips keeps, in [`CHIPS`] order.
    pub chip_counts: [usize; 4],
    /// The scope's owners, each once as first written, by folded name.
    pub owners: Vec<String>,
    /// How many tasks the filters keep, each once.
    #[cfg_attr(not(any(test, feature = "smoke-test")), allow(dead_code))]
    pub shown: usize,
    /// How many tasks every filter keeps but "Hide done after 14 days":
    /// what the empty list's hint names.
    pub old_hidden: usize,
}

impl Listing {
    /// The list of `records` (a scope's tasks in the tree's order) under
    /// `filters`, with `me` the `tasks-me` names and `today` the day.
    /// `place` names a note's group header: its title, and where it is.
    #[cfg(test)]
    pub fn build(
        records: Vec<TaskRecord>,
        filters: &TaskFilters,
        me: &[String],
        today: Date,
        place: &dyn Fn(&TaskRecord) -> (String, String),
    ) -> Self {
        Self::build_holding(records, filters, me, today, place, &[])
    }

    /// [`Listing::build`], with the rows `held` kept where they stood. The
    /// chips count as if nothing were held.
    pub fn build_holding(
        records: Vec<TaskRecord>,
        filters: &TaskFilters,
        me: &[String],
        today: Date,
        place: &dyn Fn(&TaskRecord) -> (String, String),
        held: &[Hold],
    ) -> Self {
        Self::build_as(Shape::List(place), records, filters, me, today, held)
    }

    /// The board of `records` (discovery/tasks.md §11): the listing whose
    /// groups are the four columns of [`COLUMNS`], all of them always, in
    /// that order, each task one row (a card) in the column of its status.
    ///
    /// Of `filters`, the owner, the due bucket, the priority and
    /// `hide_old` apply; the status chips and the grouping do not. The
    /// cards `held` stay shown: one still in the column it was held in
    /// stands at its place there, and one whose status changed since
    /// stands at its sorted place in its new column.
    ///
    /// A card is an entry, as a list's row is, so what finds, selects and
    /// writes a row does the same for a card; a column's count is its
    /// group's rows. `tops` are the list's and mean nothing on a board,
    /// whose layout places its own cards.
    pub fn build_board(
        records: Vec<TaskRecord>,
        filters: &TaskFilters,
        me: &[String],
        today: Date,
        held: &[Hold],
    ) -> Self {
        Self::build_as(Shape::Board, records, filters, me, today, held)
    }

    fn build_as(
        shape: Shape<'_>,
        records: Vec<TaskRecord>,
        filters: &TaskFilters,
        me: &[String],
        today: Date,
        held: &[Hold],
    ) -> Self {
        // A board shows every status: its chips are hidden, and unread.
        let any_status = matches!(shape, Shape::Board);
        let mut holds: HashMap<(usize, Reading<'_>), &Hold> = HashMap::new();
        for hold in held {
            holds.entry((hold.line, hold.reading())).or_insert(hold);
        }
        let hold_of = |record: &TaskRecord| {
            if holds.is_empty() {
                return None;
            }
            let like = reading(record.note, record.line, &record.source);
            holds.get(&(record.line, like)).copied()
        };
        let mut chip_counts = [0; 4];
        let mut owners: Vec<(String, String)> = Vec::new();
        let mut kept = Vec::new();
        let mut old_hidden = 0;
        let with_old = filters.hide_old.then(|| TaskFilters {
            hide_old: false,
            ..filters.clone()
        });
        for (index, record) in records.iter().enumerate() {
            for owner in &record.owners {
                let folded = fold_name(owner);
                if !owners.iter().any(|(key, _)| *key == folded) {
                    owners.push((folded, owner.clone()));
                }
            }
            let wide = keeps(record, filters, me, today, true);
            if wide {
                if let Some(chip) = CHIPS.iter().position(|status| *status == record.status) {
                    chip_counts[chip] += 1;
                }
            }
            if hold_of(record).is_some()
                || (wide && (any_status || keeps(record, filters, me, today, false)))
            {
                kept.push(index);
            } else if with_old.as_ref().is_some_and(|with_old| {
                is_old(record, today) && keeps(record, with_old, me, today, any_status)
            }) {
                old_hidden += 1;
            }
        }
        owners.sort();
        let column = |status: StatusType| (column_name(status).to_owned(), String::new());
        let mut groups: Vec<Group> = Vec::new();
        let mut found: HashMap<GroupKey, usize> = HashMap::new();
        if matches!(shape, Shape::Board) {
            for status in COLUMNS {
                let (label, detail) = column(status);
                found.insert(GroupKey::Column(status), groups.len());
                groups.push(Group {
                    key: GroupKey::Column(status),
                    label,
                    detail,
                    rows: Vec::new(),
                });
            }
        }
        let mut add =
            |key: GroupKey, record: usize, label: &dyn Fn() -> (String, String)| match found
                .get(&key)
            {
                Some(&group) => groups[group].rows.push(record),
                None => {
                    let (label, detail) = label();
                    found.insert(key.clone(), groups.len());
                    groups.push(Group {
                        key,
                        label,
                        detail,
                        rows: vec![record],
                    });
                }
            };
        for &index in &kept {
            let record = &records[index];
            let place = match shape {
                Shape::List(place) => place,
                // A card's column is its status's, whatever held it.
                Shape::Board => {
                    let status = record.status;
                    add(GroupKey::Column(status), index, &|| column(status));
                    continue;
                }
            };
            // A list's row stands where it was held. A column is no group
            // of a list: a task held only as a card goes where it belongs.
            let mut stood = (hold_of(record).into_iter())
                .flat_map(|hold| &hold.places)
                .filter(|held| !matches!(held.group, GroupKey::Column(_)))
                .peekable();
            if stood.peek().is_some() {
                for held in stood {
                    // A note's header is the note's as it is now (renamed
                    // or moved inside Wren); the others say what they
                    // gathered when the row was held.
                    match &held.group {
                        GroupKey::Note(_) => add(held.group.clone(), index, &|| place(record)),
                        _ => add(held.group.clone(), index, &|| held.label.clone()),
                    }
                }
                continue;
            }
            match filters.group_by {
                GroupBy::Note => add(GroupKey::Note(record.note), index, &|| place(record)),
                GroupBy::Due => {
                    let due = bucket(record, today);
                    add(GroupKey::Due(due), index, &|| {
                        (due.label().to_owned(), String::new())
                    });
                }
                GroupBy::Priority => {
                    let level = record.priority;
                    add(GroupKey::Priority(level), index, &|| {
                        let label = level.map_or_else(
                            || "No priority".to_owned(),
                            |level| format!("{} {}", level.glyph(), level.name()),
                        );
                        (label, String::new())
                    });
                }
                GroupBy::Owner => {
                    let mut keys: Vec<(GroupKey, &str)> = Vec::new();
                    if record.owners.is_empty() {
                        keys.push((GroupKey::Me, ""));
                    }
                    for owner in &record.owners {
                        let folded = fold_name(owner);
                        let key = if me.contains(&folded) {
                            GroupKey::Me
                        } else {
                            GroupKey::Owner(folded)
                        };
                        if !keys.iter().any(|(known, _)| *known == key) {
                            keys.push((key, owner));
                        }
                    }
                    for (key, owner) in keys {
                        let label = match &key {
                            GroupKey::Me => ("Me".to_owned(), "no owner, or tasks-me".to_owned()),
                            _ => (format!("@{owner}"), String::new()),
                        };
                        add(key, index, &|| label.clone());
                    }
                }
            }
        }
        // By note the groups stand in the tree's order, which is the order
        // they were met in, and a board's columns in the order they were
        // made in; the others in their own order.
        let place_of = |key: &GroupKey| match key {
            GroupKey::Note(_) | GroupKey::Column(_) => (0, 0, String::new()),
            GroupKey::Due(due) => (0, *due as u8, String::new()),
            GroupKey::Priority(level) => (0, rank(*level), String::new()),
            GroupKey::Me => (0, 0, String::new()),
            GroupKey::Owner(name) => (1, 0, name.clone()),
        };
        groups.sort_by_key(|group| place_of(&group.key));
        let mut entries = Vec::new();
        let mut tops = Vec::new();
        let mut top = 0.0;
        for (index, group) in groups.iter_mut().enumerate() {
            group.rows.sort_by(|&a, &b| order(&records, today, a, b));
            // A held row goes back to its place, the others round it.
            let mut pinned: Vec<(usize, usize)> = (group.rows.iter())
                .filter_map(|&row| {
                    let hold = hold_of(&records[row])?;
                    let place = hold.places.iter().find(|place| place.group == group.key)?;
                    Some((place.index, row))
                })
                .collect();
            if !pinned.is_empty() {
                group
                    .rows
                    .retain(|row| !pinned.iter().any(|(_, held)| held == row));
                pinned.sort_unstable();
                for (at, row) in pinned {
                    let at = at.min(group.rows.len());
                    group.rows.insert(at, row);
                }
            }
            entries.push(Entry::Header(index));
            tops.push(top);
            top += HEADER_HEIGHT;
            for &record in &group.rows {
                entries.push(Entry::Row {
                    group: index,
                    record,
                });
                tops.push(top);
                top += ROW_HEIGHT;
            }
        }
        tops.push(top);
        Self {
            records,
            groups,
            entries,
            tops,
            chip_counts,
            owners: owners.into_iter().map(|(_, name)| name).collect(),
            shown: kept.len(),
            old_hidden,
        }
    }

    /// The whole list's height.
    pub fn height(&self) -> f32 {
        self.tops.last().copied().unwrap_or(0.0)
    }

    /// The record of the entry at `index`, when it is a row.
    pub fn record(&self, index: usize) -> Option<&TaskRecord> {
        match self.entries.get(index)? {
            Entry::Row { record, .. } => self.records.get(*record),
            Entry::Header(_) => None,
        }
    }

    /// The entries whose rows meet the band `top..top + height`.
    pub fn visible(&self, top: f32, height: f32) -> std::ops::Range<usize> {
        let count = self.entries.len();
        let first = self.tops[..count]
            .partition_point(|&start| start <= top)
            .saturating_sub(1);
        let last = self.tops[..count].partition_point(|&start| start < top + height);
        first.min(last)..last.max(first)
    }

    /// The row entries in the order the list draws them.
    pub fn rows(&self) -> impl Iterator<Item = usize> + '_ {
        (self.entries.iter().enumerate())
            .filter(|(_, entry)| matches!(entry, Entry::Row { .. }))
            .map(|(index, _)| index)
    }

    /// The entry of the row at `index` in the group at `group`: the card
    /// at a place in a column of a board.
    pub fn entry_at(&self, group: usize, index: usize) -> Option<usize> {
        self.groups.get(group)?.rows.get(index)?;
        let before: usize = (self.groups[..group].iter())
            .map(|group| 1 + group.rows.len())
            .sum();
        Some(before + 1 + index)
    }

    /// The group of the row at `entry` and its place among the group's
    /// rows: a card's column and where it stands in it.
    pub fn spot(&self, entry: usize) -> Option<(usize, usize)> {
        let Entry::Row { group, .. } = *self.entries.get(entry)? else {
            return None;
        };
        let header =
            (self.entries[..entry].iter()).rposition(|entry| matches!(entry, Entry::Header(_)))?;
        Some((group, entry - header - 1))
    }

    /// Where each row of the task on `line` of `note` stands as listed:
    /// what holds them there once the task is written ([`hold_written`]).
    /// A card stands in one place, its column's.
    pub fn places(&self, note: NoteId, line: usize) -> Vec<Place> {
        (self.groups.iter())
            .flat_map(|group| {
                (group.rows.iter().enumerate())
                    .filter(|(_, &row)| {
                        let record = &self.records[row];
                        record.note == note && record.line == line
                    })
                    .map(|(index, _)| Place {
                        group: group.key.clone(),
                        label: (group.label.clone(), group.detail.clone()),
                        index,
                    })
            })
            .collect()
    }

    /// The entry of the task on the line `key` names, reading as it says:
    /// under the group `near` when that group shows it, else the first
    /// that does. Never another task that reads the same.
    pub fn locate(&self, key: &RowKey, near: Option<&GroupKey>) -> Option<usize> {
        let mut first = None;
        for (index, entry) in self.entries.iter().enumerate() {
            let Entry::Row { group, record } = *entry else {
                continue;
            };
            if !key.names(&self.records[record]) {
                continue;
            }
            if near.is_some_and(|near| self.groups[group].key == *near) {
                return Some(index);
            }
            first.get_or_insert(index);
        }
        first
    }

    /// Where the row `key` names is now: the entry with the same note,
    /// line and text; else the same note and text, nearest the line; else
    /// none. Within the group `near` when that group holds it.
    pub fn find(&self, key: &RowKey, near: Option<&GroupKey>) -> Option<usize> {
        let like = key.reading();
        let matches = |exact: bool| {
            self.rows().filter(move |&index| {
                let record = self.record(index).expect("a row");
                reads(record, like) && (!exact || record.line == key.line)
            })
        };
        let in_group = |index: &usize| match (near, self.entries[*index]) {
            (Some(near), Entry::Row { group, .. }) => self.groups[group].key == *near,
            _ => false,
        };
        let best = |found: Vec<usize>| {
            found
                .iter()
                .copied()
                .find(in_group)
                .or_else(|| found.first().copied())
        };
        let exact: Vec<usize> = matches(true).collect();
        if !exact.is_empty() {
            return best(exact);
        }
        let moved: Vec<usize> = matches(false).collect();
        let nearest = moved.iter().map(|&index| {
            let line = self.record(index).expect("a row").line;
            line.abs_diff(key.line)
        });
        let distance = nearest.clone().min()?;
        best(
            moved
                .iter()
                .zip(nearest)
                .filter(|(_, gap)| *gap == distance)
                .map(|(&index, _)| index)
                .collect(),
        )
    }
}

/// A due date as written, when it is in a date's shape but no real day:
/// what a row shows, marked, in place of a date. The date the line's
/// tokens read as its due date, whatever else the line holds.
pub(super) fn invalid_due(record: &TaskRecord) -> Option<&str> {
    match record.due {
        Some(Parsed::Invalid) => record.source.get(record.due_at.clone()?),
        _ => None,
    }
}

/// A piece of a row's description.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Piece<'a> {
    Text(&'a str),
    /// An `@owner`, with its `@`.
    Owner(&'a str),
}

/// `record`'s description in pieces, its `@owner`s apart, followed by any
/// owner written among the tokens after it; `(no description)` when it has
/// none and no owner.
pub(super) fn pieces(record: &TaskRecord) -> Vec<Piece<'_>> {
    let text = record.description.as_str();
    let mut pieces = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    let mut plain = 0;
    let mut at = 0;
    while let Some(found) = text[at..].find('@') {
        let start = at + found;
        let after = &text[start + 1..];
        let length = after.find(char::is_whitespace).unwrap_or(after.len());
        let word = &after[..length];
        let owner = (record.owners.iter())
            .filter(|owner| word.starts_with(owner.as_str()))
            .max_by_key(|owner| owner.len());
        let opens = text[..start]
            .chars()
            .next_back()
            .is_none_or(char::is_whitespace);
        match owner.filter(|_| opens) {
            Some(owner) => {
                if plain < start {
                    pieces.push(Piece::Text(&text[plain..start]));
                }
                let end = start + 1 + owner.len();
                pieces.push(Piece::Owner(&text[start..end]));
                seen.push(owner);
                plain = end;
                at = end;
            }
            None => at = start + 1,
        }
    }
    if plain < text.len() {
        pieces.push(Piece::Text(&text[plain..]));
    }
    for owner in &record.owners {
        if !seen.contains(&owner.as_str()) {
            seen.push(owner);
            pieces.push(Piece::Owner(owner));
        }
    }
    pieces
}

/// The pieces' text as one string, each token owner with its `@`.
#[cfg(any(test, feature = "smoke-test"))]
pub(super) fn plain(record: &TaskRecord) -> String {
    let mut out = String::new();
    for piece in pieces(record) {
        match piece {
            Piece::Text(text) => out.push_str(text),
            Piece::Owner(owner) if owner.starts_with('@') => out.push_str(owner),
            Piece::Owner(owner) => {
                if !out.is_empty() && !out.ends_with(' ') {
                    out.push(' ');
                }
                out.push('@');
                out.push_str(owner);
            }
        }
    }
    out
}

/// The group header's text for the note `record` is in: its title, and
/// "Section › Group".
pub(super) fn note_place(path: &RelPath, title: &str) -> (String, String) {
    let parts: Vec<String> = path
        .as_path()
        .parent()
        .into_iter()
        .flat_map(|parent| parent.iter())
        .map(|part| part.to_string_lossy().into_owned())
        .collect();
    (title.to_owned(), parts.join(" \u{203a} "))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Thursday 19 November 2026, the design page's day.
    fn today() -> Date {
        Date::parse_iso("2026-11-19").unwrap()
    }

    // The M11 fixture (`tools/wrentest/fixtures/tasks/list/`): two
    // groups, owners that `tasks-me` names (`sam`, `Sam.Lee`), a task with
    // two owners, finished work with and without a stamp, stamps 14 and 15
    // days old, and a date that is no real day.
    const ROADMAP: &str =
        include_str!("../../../../tools/wrentest/fixtures/tasks/list/Work/Planning/Roadmap.md");
    const STANDUP: &str =
        include_str!("../../../../tools/wrentest/fixtures/tasks/list/Work/Meetings/Standup.md");

    fn records() -> Vec<TaskRecord> {
        scope(ROADMAP, STANDUP)
    }

    /// The fixture's two notes, reading `roadmap` and `standup`.
    fn scope(roadmap: &str, standup: &str) -> Vec<TaskRecord> {
        let mut all = Vec::new();
        for (id, path, text) in [
            (1, "Work/Planning/Roadmap.md", roadmap),
            (2, "Work/Meetings/Standup.md", standup),
        ] {
            let (records, hidden) =
                wren_core::tasks::read_note(NoteId(id), &RelPath::new(path).unwrap(), text);
            assert!(!hidden);
            all.extend(records);
        }
        all
    }

    fn me() -> Vec<String> {
        vec!["sam".into(), "sam.lee".into()]
    }

    fn place(record: &TaskRecord) -> (String, String) {
        let title = record
            .path
            .as_path()
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        note_place(&record.path, &title)
    }

    fn list(filters: &TaskFilters) -> Listing {
        Listing::build(records(), filters, &me(), today(), &place)
    }

    /// Each group's label and its rows' descriptions, in order.
    fn shape(listing: &Listing) -> Vec<(String, Vec<String>)> {
        listing
            .groups
            .iter()
            .map(|group| {
                let rows = group
                    .rows
                    .iter()
                    .map(|&row| listing.records[row].description.clone())
                    .collect();
                (group.label.clone(), rows)
            })
            .collect()
    }

    fn by(group_by: GroupBy) -> TaskFilters {
        TaskFilters {
            group_by,
            ..TaskFilters::default()
        }
    }

    #[test]
    fn the_buckets_follow_the_week_from_today() {
        let records = records();
        let of = |description: &str| {
            let record = records
                .iter()
                .find(|record| record.description == description)
                .unwrap();
            bucket(record, today())
        };
        assert_eq!(of("Draft the Q1 plan"), DueBucket::Overdue);
        assert_eq!(of("Close the sprint"), DueBucket::Earlier);
        assert_eq!(of("Review the budget @sam"), DueBucket::Today);
        // Friday to Sunday is this week; Monday 23 to Sunday 29 the next.
        assert_eq!(of("Follow up with legal @priya"), DueBucket::ThisWeek);
        assert_eq!(of("Book the offsite @priya @Sam.Lee"), DueBucket::NextWeek);
        assert_eq!(of("Write the retro"), DueBucket::Later);
        assert_eq!(of("Order badges"), DueBucket::NoDate);
        // A date that is no real day has none.
        assert_eq!(of("Fix the date"), DueBucket::NoDate);
        let sunday = Date::parse_iso("2026-11-22").unwrap();
        let record = records
            .iter()
            .find(|record| record.description == "Book the offsite @priya @Sam.Lee")
            .unwrap();
        // From a Sunday, this week is today alone.
        assert_eq!(bucket(record, sunday), DueBucket::NextWeek);
    }

    #[test]
    fn hide_old_keeps_fourteen_days_and_unstamped_work() {
        let records = records();
        let old = |description: &str| {
            is_old(
                records
                    .iter()
                    .find(|record| record.description == description)
                    .unwrap(),
                today(),
            )
        };
        assert!(!old("Send the minutes"), "14 days");
        assert!(old("Archive old docs"), "15 days");
        assert!(!old("Tidy the wiki"), "no stamp");
        assert!(!old("Cancel the vendor call"));
        // Open work is never old.
        assert!(!old("Draft the Q1 plan"));

        let all = list(&TaskFilters::default());
        assert_eq!(all.records.len(), 13);
        assert_eq!(all.shown, 12);
        let shown = list(&TaskFilters {
            hide_old: false,
            ..TaskFilters::default()
        });
        assert_eq!(shown.shown, 13);
        assert_eq!((all.old_hidden, shown.old_hidden), (1, 0));
        // Only what the other filters keep counts: done work alone here.
        let done = list(&TaskFilters {
            statuses: vec![StatusType::Done],
            ..TaskFilters::default()
        });
        let open = list(&TaskFilters {
            statuses: vec![StatusType::Open],
            ..TaskFilters::default()
        });
        assert_eq!((done.old_hidden, open.old_hidden), (1, 0));
    }

    #[test]
    fn by_note_open_work_comes_first_overdue_then_priority_then_due() {
        let listing = list(&TaskFilters::default());
        assert_eq!(
            shape(&listing),
            [
                (
                    "Roadmap".to_owned(),
                    vec![
                        "Draft the Q1 plan".to_owned(),
                        "Book the offsite @priya @Sam.Lee".to_owned(),
                        "Review the budget @sam".to_owned(),
                        "Fix the date".to_owned(),
                        "Write the retro".to_owned(),
                        "Send the minutes".to_owned(),
                        "Tidy the wiki".to_owned(),
                    ]
                ),
                (
                    "Standup".to_owned(),
                    vec![
                        "Order badges".to_owned(),
                        "Ping finance @SAM".to_owned(),
                        "Follow up with legal @priya".to_owned(),
                        "Close the sprint".to_owned(),
                        "Cancel the vendor call".to_owned(),
                    ]
                ),
            ]
        );
        assert_eq!(listing.groups[0].detail, "Work \u{203a} Planning");
        assert_eq!(listing.entries.len(), 2 + 12);
        assert_eq!(listing.entries[0], Entry::Header(0));
        assert_eq!(listing.height(), 2.0 * HEADER_HEIGHT + 12.0 * ROW_HEIGHT);
    }

    #[test]
    fn no_priority_sorts_between_medium_and_low() {
        let mut ranks: Vec<u8> = Priority::ALL
            .iter()
            .map(|level| rank(Some(*level)))
            .collect();
        ranks.push(rank(None));
        assert_eq!(ranks, [1, 2, 3, 5, 6, 4]);
        let listing = list(&by(GroupBy::Priority));
        let labels: Vec<&str> = listing.groups.iter().map(|g| g.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "🔺 Highest",
                "⏫ High",
                "🔼 Medium",
                "No priority",
                "🔽 Low",
                "⏬ Lowest"
            ]
        );
    }

    #[test]
    fn by_due_the_buckets_stand_in_order() {
        let listing = list(&by(GroupBy::Due));
        let labels: Vec<&str> = listing.groups.iter().map(|g| g.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Overdue",
                "Earlier",
                "Today",
                "This week",
                "Next week",
                "Later",
                "No date"
            ]
        );
        let no_date = &shape(&listing)[6].1;
        // Open before finished, then the tree's order.
        assert_eq!(
            no_date,
            &[
                "Order badges",
                "Fix the date",
                "Ping finance @SAM",
                "Send the minutes",
                "Tidy the wiki",
                "Cancel the vendor call",
            ]
        );
    }

    #[test]
    fn by_owner_me_comes_first_and_a_task_stands_under_each_owner() {
        let listing = list(&by(GroupBy::Owner));
        let shape = shape(&listing);
        let labels: Vec<&str> = shape.iter().map(|(label, _)| label.as_str()).collect();
        assert_eq!(labels, ["Me", "@priya"]);
        let offsite = "Book the offsite @priya @Sam.Lee".to_owned();
        assert!(shape[0].1.contains(&offsite));
        assert!(shape[1].1.contains(&offsite));
        // `@sam`, `@SAM` and `@Sam.Lee` are all Me, and no group of their
        // own; the unowned tasks are Me too.
        assert!(shape[0].1.contains(&"Ping finance @SAM".to_owned()));
        assert!(shape[0].1.contains(&"Order badges".to_owned()));
        assert_eq!(shape[1].1.len(), 2);
        // Each task is counted once.
        assert_eq!(listing.shown, 12);
        assert_eq!(listing.rows().count(), 12 + 1);

        // With no `tasks-me`, Sam is a person of their own, after Me.
        let listing = Listing::build(records(), &by(GroupBy::Owner), &[], today(), &place);
        let labels: Vec<String> = listing.groups.iter().map(|g| g.label.clone()).collect();
        assert_eq!(labels, ["Me", "@priya", "@sam", "@Sam.Lee"]);
    }

    #[test]
    fn the_owner_filter_reads_me_and_a_person_case_folded() {
        let names = |filters: &TaskFilters| -> Vec<String> {
            let listing = list(filters);
            listing
                .rows()
                .map(|row| listing.record(row).unwrap().description.clone())
                .collect()
        };
        let mine = names(&TaskFilters {
            owner: OwnerFilter::Me,
            ..TaskFilters::default()
        });
        assert!(mine.contains(&"Review the budget @sam".to_owned()));
        assert!(mine.contains(&"Ping finance @SAM".to_owned()));
        assert!(mine.contains(&"Book the offsite @priya @Sam.Lee".to_owned()));
        assert!(mine.contains(&"Order badges".to_owned()));
        assert!(!mine.contains(&"Follow up with legal @priya".to_owned()));
        let priya = names(&TaskFilters {
            owner: OwnerFilter::Name("PRIYA".into()),
            ..TaskFilters::default()
        });
        assert_eq!(
            priya,
            [
                "Book the offsite @priya @Sam.Lee",
                "Follow up with legal @priya"
            ]
        );
        // With no `tasks-me`, Me is the tasks with no owner.
        let listing = Listing::build(
            records(),
            &TaskFilters {
                owner: OwnerFilter::Me,
                ..TaskFilters::default()
            },
            &[],
            today(),
            &place,
        );
        assert!(listing
            .rows()
            .all(|row| listing.record(row).unwrap().owners.is_empty()));
        assert_eq!(
            list(&TaskFilters::default()).owners,
            ["priya", "sam", "Sam.Lee"]
        );
    }

    #[test]
    fn chips_narrow_and_count_what_the_other_filters_keep() {
        let all = list(&TaskFilters::default());
        // Open, doing, done (one 15 days old hidden), cancelled.
        assert_eq!(all.chip_counts, [7, 1, 3, 1]);
        let done = list(&TaskFilters {
            statuses: vec![StatusType::Done],
            ..TaskFilters::default()
        });
        assert_eq!(done.shown, 3);
        assert_eq!(done.chip_counts, all.chip_counts);
        let two = list(&TaskFilters {
            statuses: vec![StatusType::Doing, StatusType::Cancelled],
            ..TaskFilters::default()
        });
        assert_eq!(two.shown, 2);
        let mine = list(&TaskFilters {
            owner: OwnerFilter::Me,
            ..TaskFilters::default()
        });
        assert_eq!(mine.chip_counts, [6, 1, 3, 1]);
        assert!(narrowed(&TaskFilters {
            statuses: vec![StatusType::Doing],
            ..TaskFilters::default()
        }));
        assert!(!narrowed(&TaskFilters {
            hide_old: false,
            group_by: GroupBy::Owner,
            ..TaskFilters::default()
        }));
    }

    #[test]
    fn due_and_priority_filters_narrow() {
        let due = list(&TaskFilters {
            due: Some(DueBucket::Overdue),
            ..TaskFilters::default()
        });
        assert_eq!(due.shown, 1);
        let none = list(&TaskFilters {
            due: Some(DueBucket::NoDate),
            ..TaskFilters::default()
        });
        assert_eq!(none.shown, 6);
        let high = list(&TaskFilters {
            priority: Some(PriorityFilter::Level(Priority::High)),
            ..TaskFilters::default()
        });
        assert_eq!(high.shown, 1);
        let unset = list(&TaskFilters {
            priority: Some(PriorityFilter::Unset),
            ..TaskFilters::default()
        });
        assert_eq!(unset.shown, 7);
    }

    #[test]
    fn an_invalid_date_is_kept_as_written() {
        let read = |line: &str| {
            let (records, _) =
                wren_core::tasks::read_note(NoteId(9), &RelPath::new("a.md").unwrap(), line);
            records.into_iter().next().unwrap()
        };
        let due = |line: &str| invalid_due(&read(line)).map(str::to_owned);
        assert_eq!(
            due("- [ ] Fix the date 📅 2026-02-30"),
            Some("2026-02-30".into())
        );
        assert_eq!(
            due("- [ ] Fix 📅\u{fe0f} 2026-13-01 ⏫"),
            Some("2026-13-01".into())
        );
        assert_eq!(
            due("- [ ] Fix [due:: 2026-02-31]"),
            Some("2026-02-31".into())
        );
        assert_eq!(due("- [ ] Fine 📅 2026-02-28"), None);
        assert_eq!(due("- [ ] None"), None);
        // The due date the tokens read, not a glyph in a field after it.
        assert_eq!(
            due("- [ ] Repair 📅 2026-02-30 [meta:: 📅 2026-04-31]"),
            Some("2026-02-30".into())
        );
        let records = records();
        let record = records
            .iter()
            .find(|record| record.description == "Fix the date")
            .unwrap();
        assert_eq!(record.due, Some(Parsed::Invalid));
        assert!(!record.is_overdue(today()));
    }

    #[test]
    fn a_description_shows_its_owners_apart() {
        let records = records();
        let find = |description: &str| {
            records
                .iter()
                .find(|record| record.description == description)
                .unwrap()
        };
        assert_eq!(
            pieces(find("Book the offsite @priya @Sam.Lee")),
            [
                Piece::Text("Book the offsite "),
                Piece::Owner("@priya"),
                Piece::Text(" "),
                Piece::Owner("@Sam.Lee"),
            ]
        );
        assert_eq!(pieces(find("Order badges")), [Piece::Text("Order badges")]);
        let (records, _) = wren_core::tasks::read_note(
            NoteId(9),
            &RelPath::new("a.md").unwrap(),
            "- [ ] Mail sam@example.com the deck 📅 2026-11-20 @priya\n",
        );
        let pieces = pieces(&records[0]);
        assert_eq!(pieces[0], Piece::Text("Mail sam@example.com the deck"));
        assert_eq!(pieces.last(), Some(&Piece::Owner("priya")));
        assert_eq!(plain(&records[0]), "Mail sam@example.com the deck @priya");
    }

    #[test]
    fn a_row_is_found_again_by_note_line_and_text() {
        let listing = list(&by(GroupBy::Owner));
        let offsite = listing
            .rows()
            .find(|&row| listing.record(row).unwrap().description.starts_with("Book"))
            .unwrap();
        let key = RowKey::of(listing.record(offsite).unwrap());
        // Under Me first, or under the group asked for.
        assert_eq!(listing.find(&key, None), Some(offsite));
        let priya = GroupKey::Owner("priya".into());
        let found = listing.find(&key, Some(&priya)).unwrap();
        assert_ne!(found, offsite);
        assert_eq!(listing.record(found).unwrap().source, key.source);
        // Moved two lines down, it is found by its text.
        let moved = RowKey {
            line: key.line + 2,
            ..key.clone()
        };
        assert_eq!(listing.find(&moved, None), Some(offsite));
        let gone = RowKey {
            source: "- [ ] gone".into(),
            ..key
        };
        assert_eq!(listing.find(&gone, None), None);
    }

    #[test]
    fn a_task_is_traced_to_its_line_and_never_to_a_twin() {
        let read = |text: &str| {
            wren_core::tasks::read_note(NoteId(9), &RelPath::new("a.md").unwrap(), text).0
        };
        let before = read("- [ ] Alpha\n- [ ] Twin\n- [ ] Beta\n- [ ] Twin\n");
        let key = |line: usize| RowKey::of(&before[line]);
        let trace = |key: &RowKey, previous: &[TaskRecord], current: &[TaskRecord]| {
            trace(key, previous, current).map(|record| record.line)
        };
        // On its line, whatever else reads the same.
        assert_eq!(trace(&key(1), &before, &before), Some(1));
        assert_eq!(trace(&key(3), &before, &before), Some(3));
        // Moved, with nothing that read the same: followed.
        let moved = read("# A\n\n- [ ] Alpha\n- [ ] Twin\n- [ ] Beta\n- [ ] Twin\n");
        assert_eq!(trace(&key(0), &before, &moved), Some(2));
        assert_eq!(trace(&key(2), &before, &moved), Some(4));
        // Its twin alone left: that is the twin, which read so before.
        let one = read("- [ ] Alpha\n- [ ] Beta\n- [ ] Twin\n");
        assert_eq!(trace(&key(1), &before, &one), None);
        assert_eq!(trace(&key(3), &before, &one), None);
        // Both moved: neither can be told from the other.
        assert_eq!(trace(&key(1), &before, &moved), None);
        // Gone.
        assert_eq!(trace(&key(2), &before, &read("- [ ] Alpha\n")), None);
        // A task the view itself rewrote is named by what it reads now.
        let written = read("- [ ] Alpha\n- [x] Twin\n- [ ] Beta\n- [ ] Twin\n");
        let rekeyed = RowKey::of(&written[1]);
        assert_eq!(trace(&rekeyed, &before, &written), Some(1));

        // `locate` finds that line's row, under the group asked for when
        // it is there, and no other row that reads the same.
        let listing = Listing::build(before.clone(), &by(GroupBy::Owner), &[], today(), &place);
        let twin = listing.locate(&key(3), None).unwrap();
        assert_eq!(listing.record(twin).unwrap().line, 3);
        assert_eq!(listing.locate(&key(3), Some(&GroupKey::Me)), Some(twin));
        let elsewhere = RowKey { line: 2, ..key(3) };
        assert_eq!(listing.locate(&elsewhere, None), None);
        assert!(
            listing.find(&elsewhere, None).is_some(),
            "the nearest that reads so"
        );
    }

    /// Ring 2's judge, finding 3: one rule for "reads the same", the
    /// writer's ([`task_write::compared`]): a task on a file's first line
    /// behind a byte order mark and one without it on another line are
    /// twins, for the selection and the field ([`trace`]), the held rows
    /// ([`relocate_holds`]) and a row found again ([`Listing::find`]).
    #[test]
    fn a_byte_order_mark_never_tells_twins_apart() {
        let read = |text: &str| {
            wren_core::tasks::read_note(NoteId(9), &RelPath::new("a.md").unwrap(), text).0
        };
        let traced = |key: &RowKey, previous: &[TaskRecord], current: &[TaskRecord]| {
            trace(key, previous, current).map(RowKey::of)
        };
        let twins = read("\u{feff}- [ ] Twin\n- [ ] Twin\n- [ ] Other\n");
        let (first, second) = (RowKey::of(&twins[0]), RowKey::of(&twins[1]));
        assert_eq!(first.source, "\u{feff}- [ ] Twin", "as the index reads it");
        assert_ne!(first.source, second.source);
        assert_eq!(first.reading(), second.reading());
        assert!(first.reads(&twins[1]) && second.reads(&twins[0]));
        assert!(first.names(&twins[0]) && !first.names(&twins[1]));
        let lines = |like: Reading<'_>, records: &[TaskRecord]| -> Vec<usize> {
            (alike(records, like).iter())
                .map(|record| record.line)
                .collect()
        };
        assert_eq!(lines(first.reading(), &twins), [0, 1]);
        assert_eq!(lines(second.reading(), &twins), [0, 1]);

        // The second moved down and the first reworded: the one line that
        // reads so may be either of the two that did, and is no one's.
        let one = read("\u{feff}- [ ] First\n\n- [ ] Twin\n- [ ] Other\n");
        assert_eq!(traced(&second, &twins, &one), None);
        assert_eq!(traced(&first, &twins, &one), None);
        // A task behind the mark that had no twin is followed off the
        // first line, and named there by the text read there, mark gone.
        let alone = read("\u{feff}- [ ] Twin\n- [ ] Other\n");
        let moved = read("\u{feff}# A\n- [ ] Twin\n- [ ] Other\n");
        let key = RowKey::of(&alone[0]);
        let found = traced(&key, &alone, &moved).expect("followed");
        assert_eq!((found.line, found.source.as_str()), (1, "- [ ] Twin"));
        // And back onto it.
        let back = traced(&found, &moved, &alone).expect("followed");
        assert_eq!((back.line, back.source.as_str()), (0, "\u{feff}- [ ] Twin"));

        // The held rows, by the same rule.
        let hold = |key: &RowKey| Hold {
            id: 1,
            note: key.note,
            line: key.line,
            source: key.source.clone(),
            print: None,
            twinned: false,
            places: Vec::new(),
        };
        let mut held = vec![hold(&second)];
        relocate_holds(&mut held, &twins, one.iter());
        assert!(held.is_empty(), "lost between the twins");
        let mut held = vec![hold(&key)];
        relocate_holds(&mut held, &alone, moved.iter());
        assert_eq!(held.len(), 1);
        assert_eq!((held[0].line, held[0].source.as_str()), (1, "- [ ] Twin"));
        assert!(held[0].is_of(1, found.reading()));
        // A listing holds it there: the hold is its record's.
        let listing = board_of(moved.clone(), &TaskFilters::default(), &held);
        assert_eq!(listing.find(&key, None), listing.locate(&found, None));
        assert!(listing.locate(&found, None).is_some());
    }

    /// The fix round's review, finding 4: beside a twin, a hold's own line
    /// proves nothing once another program has changed its note. A hold
    /// knows its note by the print the view's own writes carry forward:
    /// while the note reads so, the task is where it is; once it reads
    /// otherwise, a hold whose task had a twin, or has one now, is let go.
    #[test]
    fn a_hold_beside_a_twin_is_kept_only_while_the_view_alone_wrote_its_note() {
        let read = |text: &str| {
            wren_core::tasks::read_note(NoteId(9), &RelPath::new("a.md").unwrap(), text).0
        };
        let print = |text: &str| Some(TasksPrint::of_source(text));
        let hold = |record: &TaskRecord, print: Option<TasksPrint>, twinned: bool| Hold {
            id: 1,
            note: record.note,
            line: record.line,
            source: record.source.clone(),
            print,
            twinned,
            places: Vec::new(),
        };
        let kept = |hold: &Hold, previous: &[TaskRecord], current: &[TaskRecord]| {
            let mut held = vec![hold.clone()];
            relocate_holds(&mut held, previous, current.iter());
            held.pop()
        };
        let line = |hold: Option<Hold>| hold.map(|hold| hold.line);
        const TWINS: &str = "\u{feff}- [ ] Twin\n- [ ] Twin\n- [ ] Other\n";
        let twins = read(TWINS);
        let first = hold(&twins[0], print(TWINS), true);
        // As written, and with text that is no task changed under it.
        assert_eq!(line(kept(&first, &twins, &twins)), Some(0));
        let prose = read("\u{feff}- [ ] Twin\n- [ ] Twin\n- [ ] Other\nMore.\n");
        assert_eq!(line(kept(&first, &twins, &prose)), Some(0));
        // The review's case: the first line and the mark deleted, the twin
        // on line one now, reading as the hold expects.
        let survivor = read("- [ ] Twin\n- [ ] Other\n");
        assert!(first.is_of(0, RowKey::of(&survivor[0]).reading()));
        assert_eq!(kept(&first, &twins, &survivor), None);
        // Another task of the note reworded outside: the twins stand,
        // unproven.
        const BESIDE: &str = "\u{feff}- [ ] Twin\n- [ ] Twin\n- [ ] Another\n";
        let beside = read(BESIDE);
        assert_eq!(kept(&first, &twins, &beside), None);
        // The same line written by the view: the hold's print follows the
        // write, and the hold stays.
        let mut held = vec![first.clone()];
        holds_follow(
            &mut held,
            NoteId(9),
            (print(TWINS).unwrap(), print(BESIDE).unwrap()),
        );
        assert_eq!(held[0].print, print(BESIDE));
        relocate_holds(&mut held, &twins, beside.iter());
        assert_eq!((held.len(), held[0].line, held[0].twinned), (1, 0, true));
        // A write that found the note already changed outside leaves the
        // hold behind: it is let go.
        let mut held = vec![first.clone()];
        holds_follow(
            &mut held,
            NoteId(9),
            (print(BESIDE).unwrap(), print("- [ ] Twin\n").unwrap()),
        );
        assert_eq!(held[0].print, print(TWINS), "not this note as it knew it");
        holds_follow(
            &mut held,
            NoteId(8),
            (print(TWINS).unwrap(), print(BESIDE).unwrap()),
        );
        assert_eq!(held[0].print, print(TWINS), "another note's write");

        // Made alone. The view's write makes another task read as it does:
        // it stays, and is known to have a twin from then on.
        const ALONE: &str = "- [ ] Twin\n- [/] Twin\n";
        const BOTH: &str = "- [ ] Twin\n- [ ] Twin\n";
        let alone = read(ALONE);
        let lone = hold(&alone[0], print(ALONE), false);
        assert_eq!(
            kept(&lone, &alone, &alone).map(|hold| hold.twinned),
            Some(false)
        );
        let mut held = vec![lone.clone()];
        holds_follow(
            &mut held,
            NoteId(9),
            (print(ALONE).unwrap(), print(BOTH).unwrap()),
        );
        relocate_holds(&mut held, &alone, read(BOTH).iter());
        assert_eq!((held.len(), held[0].line, held[0].twinned), (1, 0, true));
        // Then the first deleted outside: the hold goes.
        assert_eq!(kept(&held[0], &read(BOTH), &read("- [ ] Twin\n")), None);
        // The same twin written in from outside: no line says which.
        assert_eq!(kept(&lone, &alone, &read(BOTH)), None);
        // Moved alone, from outside: followed as before, and the note is
        // known as it reads now.
        const MOVED: &str = "# A\n- [ ] Twin\n- [/] Twin\n";
        let moved = kept(&lone, &alone, &read(MOVED)).expect("followed");
        assert_eq!(
            (moved.line, moved.print, moved.twinned),
            (1, print(MOVED), false)
        );
        // A hold of no print (a write that told none) is traced so too.
        let unknown = hold(&alone[0], None, false);
        let found = kept(&unknown, &alone, &alone).expect("kept");
        assert_eq!((found.line, found.print), (0, print(ALONE)));
        // Another note's hold is none of this note's business.
        let mut elsewhere = first.clone();
        elsewhere.note = NoteId(10);
        assert_eq!(
            kept(&elsewhere, &twins, &survivor),
            None,
            "its note is gone"
        );
    }

    #[test]
    fn only_the_rows_in_view_are_visible() {
        let listing = list(&TaskFilters::default());
        assert_eq!(listing.visible(0.0, 1.0), 0..1);
        assert_eq!(listing.visible(0.0, HEADER_HEIGHT + 1.0), 0..2);
        let end = listing.entries.len();
        assert_eq!(listing.visible(listing.height() - 1.0, 100.0), end - 1..end);
        assert_eq!(listing.visible(0.0, 10_000.0), 0..end);
        let empty = Listing::build(Vec::new(), &TaskFilters::default(), &[], today(), &place);
        assert_eq!(empty.visible(0.0, 100.0), 0..0);
    }

    fn board(filters: &TaskFilters) -> Listing {
        board_of(records(), filters, &[])
    }

    fn board_of(records: Vec<TaskRecord>, filters: &TaskFilters, held: &[Hold]) -> Listing {
        Listing::build_board(records, filters, &me(), today(), held)
    }

    /// A column's cards, by their descriptions, in order.
    fn cards(listing: &Listing, status: StatusType) -> Vec<String> {
        let column = (listing.groups.iter())
            .find(|group| group.key == GroupKey::Column(status))
            .expect("every column, always");
        (column.rows.iter())
            .map(|&row| listing.records[row].description.clone())
            .collect()
    }

    /// How many cards each column shows, in [`COLUMNS`] order.
    fn counts(listing: &Listing) -> [usize; 4] {
        COLUMNS.map(|status| cards(listing, status).len())
    }

    /// The view writes the task described `description` in `shown`,
    /// leaving the scope's tasks as `after` (the task on its line still):
    /// it is held as the view's write path holds it.
    fn write(held: &mut Vec<Hold>, shown: &Listing, description: &str, after: &[TaskRecord]) {
        let was = (shown.records.iter())
            .find(|record| record.description == description)
            .expect(description);
        let now = (after.iter())
            .find(|record| record.note == was.note && record.line == was.line)
            .expect("the task, on its line");
        let mut made = held.iter().map(|hold| hold.id).max().unwrap_or(0);
        hold_written(
            held,
            &mut made,
            was.note,
            (was.line, &was.source),
            shown.places(was.note, was.line),
            (now.line, &now.source),
            (None, false),
        );
    }

    const OPEN: [&str; 7] = [
        "Draft the Q1 plan",
        "Order badges",
        "Book the offsite @priya @Sam.Lee",
        "Fix the date",
        "Ping finance @SAM",
        "Write the retro",
        "Follow up with legal @priya",
    ];

    #[test]
    fn the_board_has_its_four_columns_always_in_the_lists_order() {
        let listing = board(&TaskFilters::default());
        let labels: Vec<&str> = listing.groups.iter().map(|g| g.label.as_str()).collect();
        assert_eq!(labels, ["Open", "Doing", "Done", "Cancelled"]);
        let keys: Vec<GroupKey> = listing.groups.iter().map(|g| g.key.clone()).collect();
        assert_eq!(keys, COLUMNS.map(GroupKey::Column));
        // Overdue first, then priority (none between Medium and Low), then
        // the due date, then the tree's order: as a list's group.
        assert_eq!(cards(&listing, StatusType::Open), OPEN);
        assert_eq!(
            cards(&listing, StatusType::Doing),
            ["Review the budget @sam"]
        );
        assert_eq!(
            cards(&listing, StatusType::Done),
            ["Close the sprint", "Send the minutes", "Tidy the wiki"]
        );
        assert_eq!(
            cards(&listing, StatusType::Cancelled),
            ["Cancel the vendor call"]
        );
        // A column's count is its cards, and each task is one of them.
        assert_eq!(counts(&listing), [7, 1, 3, 1]);
        assert_eq!(listing.shown, 12);
        assert_eq!(listing.rows().count(), 12);
        assert_eq!(listing.entries.len(), 4 + 12);

        // The status chips and the grouping are not a board's: every
        // status shows in its column whatever they say.
        let narrowed = board(&TaskFilters {
            statuses: vec![StatusType::Done],
            group_by: GroupBy::Owner,
            ..TaskFilters::default()
        });
        assert_eq!(shape(&narrowed), shape(&listing));
        assert_eq!(narrowed.shown, 12);

        // With nothing to show, the four columns stand empty.
        let empty = board_of(Vec::new(), &TaskFilters::default(), &[]);
        assert_eq!(empty.groups.len(), 4);
        assert_eq!(counts(&empty), [0; 4]);
        assert_eq!(
            empty.entries,
            [0, 1, 2, 3].map(Entry::Header),
            "a head for each"
        );
        let only = board(&TaskFilters {
            due: Some(DueBucket::Today),
            ..TaskFilters::default()
        });
        assert_eq!(counts(&only), [0, 1, 0, 0]);
        assert_eq!(only.groups.len(), 4);
    }

    #[test]
    fn an_unknown_box_is_an_open_card() {
        let (records, _) = wren_core::tasks::read_note(
            NoteId(9),
            &RelPath::new("a.md").unwrap(),
            "- [?] Ask around\n- [/] Going\n- [>] Forwarded ⏫\n- [X] Shipped\n",
        );
        let listing = board_of(records, &TaskFilters::default(), &[]);
        assert_eq!(
            cards(&listing, StatusType::Open),
            ["Forwarded", "Ask around"]
        );
        assert_eq!(counts(&listing), [2, 1, 1, 0]);
        // It keeps the symbol its box shows.
        let symbols: Vec<char> = (listing.groups[0].rows.iter())
            .map(|&row| listing.records[row].symbol)
            .collect();
        assert_eq!(symbols, ['>', '?']);
    }

    #[test]
    fn a_task_with_several_owners_is_one_card() {
        let offsite = "Book the offsite @priya @Sam.Lee".to_owned();
        let times = |listing: &Listing| {
            (listing.rows())
                .filter(|&row| listing.record(row).unwrap().description == offsite)
                .count()
        };
        // The list by owner shows it under each; the board once, whatever
        // the grouping the scope remembers.
        assert_eq!(times(&list(&by(GroupBy::Owner))), 2);
        assert_eq!(times(&board(&by(GroupBy::Owner))), 1);
        for owner in [
            OwnerFilter::Anyone,
            OwnerFilter::Me,
            OwnerFilter::Name("priya".into()),
            OwnerFilter::Name("sam.lee".into()),
        ] {
            let listing = board(&TaskFilters {
                owner: owner.clone(),
                ..TaskFilters::default()
            });
            assert_eq!(times(&listing), 1, "{owner:?}");
            assert_eq!(listing.rows().count(), listing.shown, "{owner:?}");
        }
    }

    #[test]
    fn the_owner_due_and_priority_filters_narrow_every_column() {
        let with = |filters: TaskFilters| board(&filters);
        let mine = with(TaskFilters {
            owner: OwnerFilter::Me,
            ..TaskFilters::default()
        });
        // No owner, or a `tasks-me` name: all but priya's own.
        assert_eq!(counts(&mine), [6, 1, 3, 1]);
        assert!(!cards(&mine, StatusType::Open).contains(&OPEN[6].to_owned()));
        let priya = with(TaskFilters {
            owner: OwnerFilter::Name("PRIYA".into()),
            ..TaskFilters::default()
        });
        assert_eq!(cards(&priya, StatusType::Open), [OPEN[2], OPEN[6]]);
        assert_eq!(counts(&priya), [2, 0, 0, 0]);

        let today = with(TaskFilters {
            due: Some(DueBucket::Today),
            ..TaskFilters::default()
        });
        assert_eq!(cards(&today, StatusType::Doing), ["Review the budget @sam"]);
        assert_eq!(today.shown, 1);
        let undated = with(TaskFilters {
            due: Some(DueBucket::NoDate),
            ..TaskFilters::default()
        });
        assert_eq!(
            cards(&undated, StatusType::Open),
            ["Order badges", "Fix the date", "Ping finance @SAM"]
        );
        assert_eq!(counts(&undated), [3, 0, 2, 1]);
        // Finished work whose date has passed is Earlier, not Overdue.
        let earlier = with(TaskFilters {
            due: Some(DueBucket::Earlier),
            ..TaskFilters::default()
        });
        assert_eq!(cards(&earlier, StatusType::Done), ["Close the sprint"]);
        assert_eq!(earlier.shown, 1);

        let high = with(TaskFilters {
            priority: Some(PriorityFilter::Level(Priority::High)),
            ..TaskFilters::default()
        });
        assert_eq!(cards(&high, StatusType::Open), ["Draft the Q1 plan"]);
        assert_eq!(high.shown, 1);
        let unset = with(TaskFilters {
            priority: Some(PriorityFilter::Unset),
            ..TaskFilters::default()
        });
        assert_eq!(counts(&unset), [2, 1, 3, 1]);

        // Together they narrow together.
        let both = with(TaskFilters {
            owner: OwnerFilter::Me,
            priority: Some(PriorityFilter::Unset),
            due: Some(DueBucket::NoDate),
            ..TaskFilters::default()
        });
        assert_eq!(
            cards(&both, StatusType::Open),
            ["Fix the date", "Ping finance @SAM"]
        );
    }

    #[test]
    fn hide_done_hides_old_work_in_done_and_cancelled() {
        // Cancelled 14 and 15 days ago, beside the fixture's done work of
        // the same ages.
        let standup = format!(
            "{STANDUP}- [-] Drop the old plan ❌ 2026-11-04\n- [-] Skip the review ❌ 2026-11-05\n"
        );
        let hidden = board_of(scope(ROADMAP, &standup), &TaskFilters::default(), &[]);
        assert_eq!(
            cards(&hidden, StatusType::Done),
            ["Close the sprint", "Send the minutes", "Tidy the wiki"]
        );
        assert_eq!(
            cards(&hidden, StatusType::Cancelled),
            ["Cancel the vendor call", "Skip the review"]
        );
        assert_eq!(hidden.old_hidden, 2);
        let all = TaskFilters {
            hide_old: false,
            ..TaskFilters::default()
        };
        let shown = board_of(scope(ROADMAP, &standup), &all, &[]);
        assert!(cards(&shown, StatusType::Done).contains(&"Archive old docs".to_owned()));
        assert!(cards(&shown, StatusType::Cancelled).contains(&"Drop the old plan".to_owned()));
        assert_eq!(counts(&shown), [7, 1, 4, 3]);
        assert_eq!(shown.old_hidden, 0);
        // Open and doing work is never old, and the chips, which a board
        // does not read, take nothing from what Hide done is said to hide.
        assert_eq!(counts(&hidden)[..2], counts(&shown)[..2]);
        let chipped = TaskFilters {
            statuses: vec![StatusType::Open],
            ..TaskFilters::default()
        };
        assert_eq!(
            board_of(scope(ROADMAP, &standup), &chipped, &[]).old_hidden,
            2
        );
    }

    #[test]
    fn a_status_change_moves_the_card_to_its_new_column_at_once() {
        let filters = TaskFilters::default();
        let shown = board(&filters);
        let done = ROADMAP.replace(
            "- [ ] Draft the Q1 plan ⏫ 📅 2026-11-17",
            "- [x] Draft the Q1 plan ⏫ 📅 2026-11-17 ✅ 2026-11-19",
        );
        let mut held = Vec::new();
        write(
            &mut held,
            &shown,
            "Draft the Q1 plan",
            &scope(&done, STANDUP),
        );
        assert_eq!(held.len(), 1);
        let moved = board_of(scope(&done, STANDUP), &filters, &held);
        assert_eq!(cards(&moved, StatusType::Open), OPEN[1..]);
        // In its sorted place there, High before the rest: where it would
        // stand with nothing held.
        assert_eq!(
            cards(&moved, StatusType::Done),
            [
                "Draft the Q1 plan",
                "Close the sprint",
                "Send the minutes",
                "Tidy the wiki"
            ]
        );
        assert_eq!(
            shape(&moved),
            shape(&board_of(scope(&done, STANDUP), &filters, &[]))
        );
        assert_eq!(counts(&moved), [6, 1, 4, 1]);

        // Under a filter that no longer keeps it (done, its date passed,
        // it is Earlier), the card moved is still shown, in its column.
        let overdue = TaskFilters {
            due: Some(DueBucket::Overdue),
            ..TaskFilters::default()
        };
        let shown = board(&overdue);
        assert_eq!(counts(&shown), [1, 0, 0, 0]);
        let mut held = Vec::new();
        write(
            &mut held,
            &shown,
            "Draft the Q1 plan",
            &scope(&done, STANDUP),
        );
        let moved = board_of(scope(&done, STANDUP), &overdue, &held);
        assert_eq!(counts(&moved), [0, 0, 1, 0]);
        assert_eq!(cards(&moved, StatusType::Done), ["Draft the Q1 plan"]);
        assert_eq!(moved.shown, 1);
        // Let go (R, another filter or scope, leaving the view), it is
        // filtered as any other.
        let released = board_of(scope(&done, STANDUP), &overdue, &[]);
        assert_eq!(counts(&released), [0; 4]);

        // A status changed outside the view moves its card too.
        let doing = STANDUP.replace("- [ ] Order badges", "- [/] Order badges");
        let outside = board_of(scope(ROADMAP, &doing), &filters, &[]);
        assert_eq!(
            cards(&outside, StatusType::Doing),
            ["Order badges", "Review the budget @sam"]
        );
    }

    #[test]
    fn another_write_holds_the_card_in_its_place_until_it_is_let_go() {
        let filters = TaskFilters::default();
        let shown = board(&filters);
        // Lowest to Highest, and a due date that has passed: each would
        // move its card towards the top of Open.
        let standup = STANDUP
            .replace("@priya ⏬ 📅 2026-11-20", "@priya 🔺 📅 2026-11-20")
            .replace(
                "- [ ] Ping finance @SAM",
                "- [ ] Ping finance @SAM 📅 2026-11-10",
            );
        let after = scope(ROADMAP, &standup);
        let mut held = Vec::new();
        write(&mut held, &shown, OPEN[6], &after);
        write(&mut held, &shown, OPEN[4], &after);
        let kept = board_of(after.clone(), &filters, &held);
        assert_eq!(cards(&kept, StatusType::Open), OPEN);
        assert_eq!(shape(&kept), shape(&shown));
        // R, another filter, another scope or leaving the view lets go of
        // every hold: the cards go where they belong.
        let released = board_of(after.clone(), &filters, &[]);
        assert_eq!(
            cards(&released, StatusType::Open),
            [OPEN[0], OPEN[4], OPEN[6], OPEN[1], OPEN[2], OPEN[3], OPEN[5]]
        );

        // A write that takes the card out of the filters keeps it too.
        let lowest = TaskFilters {
            priority: Some(PriorityFilter::Level(Priority::Lowest)),
            ..TaskFilters::default()
        };
        let shown = board(&lowest);
        assert_eq!(cards(&shown, StatusType::Open), [OPEN[6]]);
        let mut held = Vec::new();
        write(&mut held, &shown, OPEN[6], &after);
        let kept = board_of(after.clone(), &lowest, &held);
        assert_eq!(cards(&kept, StatusType::Open), [OPEN[6]]);
        assert_eq!(board_of(after, &lowest, &[]).shown, 0);
    }

    /// The retro's line through four writes: its priority, its status, its
    /// priority again, and its status back.
    const RETRO: [&str; 5] = [
        "- [ ] Write the retro 🔽 📅 2026-12-10",
        "- [ ] Write the retro 🔺 📅 2026-12-10",
        "- [x] Write the retro 🔺 📅 2026-12-10 ✅ 2026-11-19",
        "- [x] Write the retro ⏬ 📅 2026-12-10 ✅ 2026-11-19",
        "- [ ] Write the retro ⏬ 📅 2026-12-10",
    ];

    fn retro(step: usize) -> Vec<TaskRecord> {
        scope(&ROADMAP.replace(RETRO[0], RETRO[step]), STANDUP)
    }

    #[test]
    fn a_card_moved_and_written_again_is_held_where_the_move_put_it() {
        let filters = TaskFilters::default();
        let retro_at = |listing: &Listing, status: StatusType| {
            (cards(listing, status).iter()).position(|card| card == "Write the retro")
        };
        let mut held = Vec::new();
        let mut shown = board(&filters);
        assert_eq!(retro_at(&shown, StatusType::Open), Some(5));
        // Highest would stand second; it is held where it stood.
        write(&mut held, &shown, "Write the retro", &retro(1));
        shown = board_of(retro(1), &filters, &held);
        assert_eq!(retro_at(&shown, StatusType::Open), Some(5));
        assert_eq!(
            retro_at(&board_of(retro(1), &filters, &[]), StatusType::Open),
            Some(1)
        );
        // Done: at once in Done, at its sorted place, the first.
        write(&mut held, &shown, "Write the retro", &retro(2));
        shown = board_of(retro(2), &filters, &held);
        assert_eq!(retro_at(&shown, StatusType::Open), None);
        assert_eq!(retro_at(&shown, StatusType::Done), Some(0));
        assert_eq!(counts(&shown), [6, 1, 4, 1]);
        // Lowest would stand last in Done; it is held where the move put
        // it, and its place in Open is forgotten.
        write(&mut held, &shown, "Write the retro", &retro(3));
        shown = board_of(retro(3), &filters, &held);
        assert_eq!(retro_at(&shown, StatusType::Done), Some(0));
        assert_eq!(
            retro_at(&board_of(retro(3), &filters, &[]), StatusType::Done),
            Some(3)
        );
        assert_eq!(held.len(), 1, "one hold follows the task");
        assert_eq!(
            held[0].places,
            [Place {
                group: GroupKey::Column(StatusType::Done),
                label: ("Done".into(), String::new()),
                index: 0,
            }]
        );
        // Open again: at its sorted place in Open, the last, not the
        // sixth place it was first held at.
        write(&mut held, &shown, "Write the retro", &retro(4));
        shown = board_of(retro(4), &filters, &held);
        assert_eq!(retro_at(&shown, StatusType::Done), None);
        assert_eq!(retro_at(&shown, StatusType::Open), Some(6));
        assert_eq!(
            shape(&shown),
            shape(&board_of(retro(4), &filters, &[])),
            "nothing is out of its sorted place"
        );
    }

    #[test]
    fn a_move_undone_puts_the_card_back_where_it_stood() {
        let filters = TaskFilters::default();
        let mut held = Vec::new();
        let mut shown = board(&filters);
        write(&mut held, &shown, "Write the retro", &retro(1));
        shown = board_of(retro(1), &filters, &held);
        write(&mut held, &shown, "Write the retro", &retro(2));
        shown = board_of(retro(2), &filters, &held);
        assert_eq!(cards(&shown, StatusType::Done)[0], "Write the retro");
        // The view's undo writes the line back and has the hold expect it
        // (`undo_and_report`): the place the card left is still its own.
        RETRO[1].clone_into(&mut held[0].source);
        shown = board_of(retro(1), &filters, &held);
        assert_eq!(cards(&shown, StatusType::Open), OPEN);
        assert_eq!(counts(&shown), [7, 1, 3, 1]);
    }

    #[test]
    fn a_hold_of_the_other_layout_keeps_its_task_shown_where_it_belongs() {
        let overdue = TaskFilters {
            due: Some(DueBucket::Overdue),
            ..TaskFilters::default()
        };
        let done = ROADMAP.replace(
            "- [ ] Draft the Q1 plan ⏫ 📅 2026-11-17",
            "- [x] Draft the Q1 plan ⏫ 📅 2026-11-17 ✅ 2026-11-19",
        );
        // Held as a list's row, under its note.
        let mut rows = Vec::new();
        write(
            &mut rows,
            &list(&overdue),
            "Draft the Q1 plan",
            &scope(&done, STANDUP),
        );
        assert_eq!(rows[0].places[0].group, GroupKey::Note(NoteId(1)));
        let as_board = board_of(scope(&done, STANDUP), &overdue, &rows);
        assert_eq!(cards(&as_board, StatusType::Done), ["Draft the Q1 plan"]);
        assert_eq!(as_board.groups.len(), 4);
        // Held as a card, in Open.
        let mut columns = Vec::new();
        write(
            &mut columns,
            &board(&overdue),
            "Draft the Q1 plan",
            &scope(&done, STANDUP),
        );
        assert_eq!(
            columns[0].places[0].group,
            GroupKey::Column(StatusType::Open)
        );
        let as_list = Listing::build_holding(
            scope(&done, STANDUP),
            &overdue,
            &me(),
            today(),
            &place,
            &columns,
        );
        assert_eq!(
            shape(&as_list),
            [("Roadmap".to_owned(), vec!["Draft the Q1 plan".to_owned()])]
        );
        // Written again there, it is held where it stands in that layout.
        let cleared = done.replace(" ⏫", "");
        write(
            &mut columns,
            &as_list,
            "Draft the Q1 plan",
            &scope(&cleared, STANDUP),
        );
        assert_eq!(columns.len(), 1);
        assert_eq!(columns[0].places[0].group, GroupKey::Note(NoteId(1)));
    }

    #[test]
    fn a_card_is_found_by_its_column_and_place_and_by_its_task() {
        let listing = board(&TaskFilters::default());
        for (column, group) in listing.groups.iter().enumerate() {
            for (index, &row) in group.rows.iter().enumerate() {
                let entry = listing.entry_at(column, index).unwrap();
                assert_eq!(
                    listing.entries[entry],
                    Entry::Row {
                        group: column,
                        record: row
                    }
                );
                assert_eq!(listing.spot(entry), Some((column, index)));
                // As a list's row is, across refreshes and layouts.
                let key = RowKey::of(&listing.records[row]);
                assert_eq!(listing.find(&key, None), Some(entry));
                assert_eq!(listing.find(&key, Some(&group.key)), Some(entry));
                let in_list = GroupKey::Note(key.note);
                assert_eq!(listing.find(&key, Some(&in_list)), Some(entry));
                let places = listing.places(key.note, key.line);
                assert_eq!(places.len(), 1);
                assert_eq!((&places[0].group, places[0].index), (&group.key, index));
            }
            assert_eq!(listing.entry_at(column, group.rows.len()), None);
        }
        assert_eq!(listing.entry_at(4, 0), None);
        assert_eq!(listing.spot(0), None, "a column's head is no card");
        assert_eq!(listing.spot(listing.entries.len()), None);
        // An empty column has no card to find.
        let only = board(&TaskFilters {
            due: Some(DueBucket::Today),
            ..TaskFilters::default()
        });
        assert_eq!(only.entry_at(0, 0), None);
        let entry = only.entry_at(1, 0).unwrap();
        assert_eq!(only.spot(entry), Some((1, 0)));
        assert_eq!(
            only.record(entry).unwrap().description,
            "Review the budget @sam"
        );
        // The same holds for a list's groups; a row under two owners
        // stands in two places.
        let by_owner = list(&by(GroupBy::Owner));
        let offsite = (by_owner.records.iter())
            .find(|record| record.description.starts_with("Book"))
            .unwrap();
        let places = by_owner.places(offsite.note, offsite.line);
        let groups: Vec<&GroupKey> = places.iter().map(|place| &place.group).collect();
        assert_eq!(groups, [&GroupKey::Me, &GroupKey::Owner("priya".into())]);
        for (group, place) in [(0, &places[0]), (1, &places[1])] {
            let entry = by_owner.entry_at(group, place.index).unwrap();
            assert_eq!(by_owner.record(entry), Some(offsite));
            assert_eq!(by_owner.spot(entry), Some((group, place.index)));
        }
    }

    /// `perf_task_list_view`'s workload: 5,000 open tasks in `notes` notes.
    fn workload(notes: usize) -> Vec<TaskRecord> {
        let per_note = 5000 / notes;
        let mut all = Vec::new();
        for note in 0..notes {
            let mut text = String::new();
            for line in 0..per_note {
                let day = 1 + (note + line) % 28;
                text.push_str(&format!(
                    "- [ ] Task {note}.{line} @sam 📅 2026-11-{day:02}\n"
                ));
            }
            let path = RelPath::new(format!("Work/Big/Note {note}.md")).unwrap();
            let id = NoteId(u64::try_from(note).unwrap());
            all.extend(wren_core::tasks::read_note(id, &path, &text).0);
        }
        all
    }

    /// The board is built from the list's records in the list's time:
    /// 5,000 tasks, all in one column, alone and round 100 held cards.
    #[test]
    #[ignore = "a timing; run with --ignored on a quiet machine"]
    fn perf_task_board() {
        let filters = TaskFilters::default();
        let time = |build: &dyn Fn(Vec<TaskRecord>) -> Listing, records: &[TaskRecord]| {
            let runs = 20;
            let mut total = std::time::Duration::ZERO;
            let mut last = Listing::default();
            for _ in 0..runs {
                let records = records.to_vec();
                let start = std::time::Instant::now();
                last = build(records);
                total += start.elapsed();
            }
            (total / runs, last)
        };
        for notes in [1, 5000] {
            let records = workload(notes);
            let me = me();
            let as_list = |held: &[Hold]| {
                let build =
                    |records| Listing::build_holding(records, &filters, &me, today(), &place, held);
                time(&build, &records)
            };
            let as_board = |held: &[Hold]| {
                let build = |records| Listing::build_board(records, &filters, &me, today(), held);
                time(&build, &records)
            };
            let (list, listing) = as_list(&[]);
            let (board, columns) = as_board(&[]);
            assert_eq!((listing.shown, columns.shown), (5000, 5000));
            assert_eq!(counts(&columns), [5000, 0, 0, 0]);
            // Every seventh task of the first 700, held where it stands.
            let hold = |shown: &Listing| -> Vec<Hold> {
                (0..100)
                    .map(|row| {
                        let record = &shown.records[row * 7];
                        Hold {
                            id: row as u64 + 1,
                            note: record.note,
                            line: record.line,
                            source: record.source.clone(),
                            print: None,
                            twinned: false,
                            places: shown.places(record.note, record.line),
                        }
                    })
                    .collect()
            };
            let (list_held, _) = as_list(&hold(&listing));
            let (board_held, _) = as_board(&hold(&columns));
            eprintln!(
                "5,000 tasks in {notes} notes: list built in {list:?}, board in {board:?}; \
                 round 100 held, list in {list_held:?}, board in {board_held:?}"
            );
            let slack = std::time::Duration::from_millis(5);
            assert!(board < list * 3 + slack, "{board:?} against {list:?}");
            assert!(
                board_held < list_held * 3 + slack,
                "{board_held:?} against {list_held:?}"
            );
        }
    }
}
