# Keybindings

Wren has one command key, **Mod**. Mod is **⌘** on macOS and **Ctrl** on
Linux. The tables below write every Linux shortcut with Mod, so Mod+N is ⌘N
on macOS and Ctrl+N on Linux. Where a shortcut does not use Mod, the table
names its keys.

## The command key on Linux

Linux has two command keys to choose from. The default is Ctrl, as in most
Linux apps. If you prefer Alt, the way ⌘ works on a Mac, switch to it:

- run **Use Alt for commands** from the command palette, or
- set `linux-modifier = alt` in
  [`config.conf`](../reference/configuration.md#settings).

The switch applies at once, with no restart, and the palette saves it to
`config.conf`, creating the file if there is none yet. Only with no settings
location at all (no `HOME` or `WREN_CONFIG`) does it apply for this session
alone.
The palette command reads **Use Ctrl for commands** while Alt is in use, and
switches back. It is listed on Linux only, and macOS ignores the setting.

With `linux-modifier = alt`, Mod is Alt, so every Mod shortcut moves to Alt:
the app's commands, Markdown formatting, tasks, the board, undo and redo, and
copy, cut, paste, and select all. Alt+C, Alt+X, Alt+V, and Alt+A work in the
editor, on a board, and in the text fields: the palette, dialogs, the find
bars, the column filters, the calendar, the task form, and the board keys
sheet's filter. A text field has no undo, in either mode, so Alt+Z and Ctrl+Z
do nothing there. The Ctrl versions keep working too: Ctrl+Z, Ctrl+Shift+Z,
Ctrl+C, Ctrl+X, Ctrl+V, Ctrl+A, Ctrl+F (find), and Ctrl+Q (quit). Those
are the only Ctrl keys that do: other Ctrl shortcuts, such as Ctrl+N, do
nothing in Alt mode. In Ctrl mode, those are the only versions. AltGr is not Alt: it types its characters
as usual.

Alt mode is not the layout Wren had before this switch, where only the app's
commands were on Alt. In Alt mode the editor's and the board's commands move
to Alt too: Ctrl+B, Ctrl+I, Ctrl+E, Ctrl+Enter and Ctrl+D become Alt+B,
Alt+I, Alt+E, Alt+Enter and Alt+D. On a board, Alt+arrow now connects and
Ctrl+arrow moves, swapped from before. To keep one of the old Ctrl keys, bind
it with `ctrl`, which stays where you put it:

```conf
keybind = ctrl+b = markdown.bold
```

A few keys do not follow Mod. On Linux they are the same in both modes:

| Key | Linux | Why |
|---|---|---|
| Move line up / down | Alt+↑ / Alt+↓ | As in code editors; nothing else uses them. |
| Suggest spelling | Alt+. | Ctrl+. is the emoji key of IBus on GNOME, so the app never sees it. |
| Move by word, delete a word, start or end of the note | Ctrl+←/→, Ctrl+Backspace/Delete, Ctrl+Home/End (Alt+Backspace/Delete also delete a word in the editor) | Text editing keys that every desktop text field shares. |
| Board pointer modifiers: drag to copy, scroll to zoom | Ctrl | Window managers take Alt+drag. These are mouse gestures, not keybindings. |

Ctrl+Y no longer redoes. Redo is Mod+Shift+Z everywhere, and Mod+Y toggles
focus mode.

| Action | macOS | Linux | Action name |
|---|---|---|---|
| Command palette | ⇧⌘P or ⌘K | Mod+Shift+P or Mod+K | `palette.commands` |
| Jump to note | ⌘P | Mod+P | `navigation.jump` |
| Search workspace | ⇧⌘F | Mod+Shift+F | `navigation.search` |
| Find in note | ⌘F | Mod+F | `navigation.find` |
| Jump to heading | ⇧⌘O | Mod+Shift+O | `navigation.outline` |
| New note | ⌘N | Mod+N | `note.new` |
| New dated note | ⇧⌘N | Mod+Shift+N | `note.new_dated` |
| Back / Forward | ⌘[ / ⌘] | Mod+[ / Mod+] | `navigation.back` / `navigation.forward` |
| Column left / right | ⇧⌘[ / ⇧⌘] | Mod+Shift+[ / Mod+Shift+] | `navigation.column_left` / `navigation.column_right` |
| Rename note | ⌘R | Mod+R | `note.rename` |
| Show tasks (with `tasks = on`) | ⇧⌘T | Mod+Shift+T | `tasks.show` |
| Toggle task counts (with `tasks = on`) | ⇧⌘H | Mod+Shift+H | `view.toggle_task_counts` |
| Toggle task board (with `tasks = on`, in the task view) | none | none | `tasks.toggle_board` |
| Toggle focus mode | ⌘Y | Mod+Y | `view.focus` |
| Toggle collapsed columns | ⇧⌘Y | Mod+Shift+Y | `view.collapse_columns` |
| Increase text size | ⌘+ or ⌘= | Mod++ or Mod+= | `font.increase` |
| Decrease text size | ⌘- | Mod+- | `font.decrease` |
| Reset text size | ⌘0 | Mod+0 | `font.reset` |
| Open settings file | ⌘, | Mod+, | `settings.open` |
| Quit (saves first) | ⌘Q | Mod+Q | `app.quit` |

In the palette, use ↑ and ↓ to move, ↵ to run the highlighted row, and Esc
to close. While the palette or a dialog is open, other shortcuts are
ignored, except the palette shortcut itself (which closes the palette) and
Quit.

## Inside the editor

| Action | macOS | Linux |
|---|---|---|
| Undo | ⌘Z | Mod+Z |
| Redo | ⇧⌘Z | Mod+Shift+Z |
| Move by word | ⌥← / ⌥→ | Ctrl+← / Ctrl+→ |
| Delete the previous word | ⌥⌫ | Ctrl+Backspace or Alt+Backspace |
| Delete the next word | ⌥⌦ | Ctrl+Delete or Alt+Delete |
| Delete to the start of the line | ⌘⌫ | — |
| Start or end of the note | ⌘↑ / ⌘↓ | Ctrl+Home / Ctrl+End |
| Start of the line (smart, below) | Home, ⌘←, or ⌃A | Home |
| Cut, copy, paste | ⌘X, ⌘C, ⌘V | Mod+X, Mod+C, Mod+V |
| Select all | ⌘A | Mod+A |

Undo, redo, cut, copy, paste, and select all are the `edit.undo`,
`edit.redo`, `edit.cut`, `edit.copy`, `edit.paste`, and `edit.select_all`
actions, on macOS and Linux alike, so a `keybind` line can move them (see
[Custom keybindings](#custom-keybindings)).

Add Shift to Home and the motions to select as you go. Word deletes take
the spaces next to the cursor, then one word or one run of punctuation:
`foo bar  ` loses `bar  `, `foo!!` loses `!!`, and `**bold**` loses the
closing `**`. Words follow Unicode's rules, so `a.b`, `3.14`, and `can't`
go whole, and a run of Chinese or Japanese characters (Han, Hiragana, and
Katakana) goes together up to the next space or punctuation. At either end
of a line, a word delete joins the next or previous line. Backspace and
Delete always remove a whole character, so an emoji or an accented letter
goes in one press. Tab never moves the keyboard out of the editor.

With nothing selected, cut and copy take the whole line the cursor is on,
with its line break, as in VS Code. Cut removes the line, and the cursor
keeps its column on the line that moves up. Pasting a line copied or cut
that way puts it back as a whole line above the cursor's, wherever the
cursor is in its line; anything else on the clipboard pastes at the
cursor, and with a selection a paste replaces it as usual.

### Markdown assist

With `markdown-assist = on`, the default, the editing keys follow the
Markdown around the cursor. `‸` marks the cursor:

| Key | Before | After |
|---|---|---|
| Enter | `- item‸` | `- item`, then `- ‸` on a new line. Quotes (`> `), numbered lists (`9.` then `10.`), and task boxes (a new `- [ ] `) continue the same way. |
| Enter on an empty item | `- ‸` | A nested item moves out one level. At the top level the marker goes, and a blank line separates the list from what you type next. |
| Shift+Enter | `- [ ] a‸` | A new line inside the item, indented under its text, with no marker. |
| Tab | `- a`, `- b‸` | `- b` becomes a child of `- a`, with its own children. A numbered item restarts at 1, and both lists are renumbered. On other lines Tab inserts spaces to the next multiple of 4. |
| Shift+Tab | a nested item | The item moves out one level and takes that level's marker. |
| Backspace | `- [ ] ‸` | `- ‸`, then `‸`: the task box goes first, then the marker. A nested marker moves out a level instead, and `> > ‸` loses one `>`. In indentation, Backspace goes back to the previous indent stop. |
| Home | `- [ ] task‸` | `- [ ] ‸task`, then `‸- [ ] task`, then back. On a long line that wraps, the first press goes to the start of the wrapped row. |
| ⌘⌫ | `- [ ] foo‸` | `- [ ] ‸`, then `‸`. |

Enter in a numbered list renumbers the items after it while they count up
in order; a deliberate gap or a countdown is left alone. Inside code
blocks, front matter, and HTML, Enter only keeps the indentation and any
quote or list prefix, and Tab inserts a tab or spaces like the line above.

With `markdown-assist = off` in [`config.conf`](../reference/configuration.md),
or after the palette's **Toggle Markdown assist** (which saves the choice
there and shows whether assist is on), Enter, Shift+Enter, and Home are
plain again. Backspace still deletes a
whole character, and Tab still inserts spaces to the next multiple of 4.
Over a selection that spans lines, Tab indents each line by 4 spaces (a tab
on a line that starts with one) instead of replacing them, and Shift+Tab
takes one step off each line, or off the cursor's line. ⌘⌫ deletes to the
start of the line, and the word deletes and note motions work as above.

While an input method is composing text, Enter, Tab, Backspace, and Delete
belong to it, with or without modifiers, and the Markdown commands below
wait until it finishes. When you start composing with the cursor scrolled
out of view, the editor scrolls back to it, so the candidate window opens
beside the text you are writing.

### Markdown commands

| Action | macOS | Linux | Action name |
|---|---|---|---|
| Toggle a task | ⌘↵ | Mod+Enter | `markdown.toggle_task` |
| Bold | ⌘B | Mod+B | `markdown.bold` |
| Italic | ⌘I | Mod+I | `markdown.italic` |
| Inline code | ⌘E | Mod+E | `markdown.code` |
| Move line up / down | ⌥↑ / ⌥↓ | Alt+↑ / Alt+↓, in both modes | `edit.move_line_up` / `edit.move_line_down` |

- **Toggle a task** checks `- [ ] a` as `- [x] a` and back. A list item
  or a plain line becomes an open task (`- a` and `a` both become
  `- [ ] a`), and a numbered item keeps its number (`1. [ ] a`). Over a
  selection that holds a task, every task that is not done is checked if
  any is unfinished (open, doing, or a box with no status of its own), and
  a done task stays as it is; otherwise all are reopened, cancelled ones
  too. Lines that are not tasks get a box only when the selection holds no
  task. With `tasks = on`, checking a task also writes today's done date
  (`✅ 2026-11-19`) and reopening one removes it, and a cancelled task
  (`[-]`) reopens and loses its `❌` date. Typing `x` between the brackets
  yourself writes no date. See [Tasks](../reference/tasks.md#toggle-a-task).
- **Bold, Italic, and Inline code** wrap the selection, or the word at the
  cursor, in `**`, `*`, or `` ` ``; with no word there, they insert an empty
  pair around the cursor. Pressing the key again on wrapped text unwraps it.
  A selection over several lines wraps each line.
- **Move line** moves the lines the selection covers past the line above or
  below, keeping the selection, and renumbers a numbered list on both sides.

These keys belong to the editor: they work only while it has the keyboard,
so in the find bar, a filter box, or a browser column they do nothing. The
palette lists them under **Markdown**; run from there, they act at the
editor's cursor and give it the keyboard. They are unavailable while
`markdown-assist = off`, and their keys then do what they do in any text:
⌘↵ (Mod+Enter) starts a new line, and ⌥↑ / ⌥↓ (Alt+↑ / Alt+↓) move the
cursor. On macOS, ⌘ with a letter never types the letter, even when
nothing is bound to it.

### Spell check

| Action | macOS | Linux | Action name |
|---|---|---|---|
| Suggest spelling | ⌘. | Alt+. | `editor.spell_suggest` |

On the `advanced` engine, with the caret in or touching an underlined
word, **Suggest spelling** opens the corrections menu under it; a
right-click on the word does the same. ↑ and ↓ move through the
corrections, ↵ replaces the word, and Esc closes the menu. Like the
Markdown commands, the key belongs to the editor, and the palette lists
the command under **Markdown**; unlike them, it works whether or not
Markdown assist is on. See [Spell check](../reference/spell-check.md).

### Task menus

With `tasks = on`, on the `advanced` engine, a right-click on a task line,
or on a line of its text after the box, opens a menu of what can be done to
the task; on a misspelled word the
corrections menu comes first, as before. A right-click on the box opens
the status menu, on the priority glyph the priority menu, and on the due
date the calendar (below); anywhere else on the line it opens the task
menu, which holds the status rows, **Set due date…** (which opens the
calendar; it reads **Change due date…** when the task has one),
**Priority…** (which opens the priority menu) and **Edit task…** (which
opens the [task form](#the-task-form) for the task you clicked, whatever
line the caret is on).

Each menu marks the task's current status or priority and opens on it; an
unknown box has no status row to mark. ↑
and ↓ move, ↵ chooses, Esc closes it and writes nothing, and a single key
chooses a row directly:

| Menu | Keys |
|---|---|
| Status | Space Open, `/` Doing, `x` Done, `-` Cancelled: the characters that go in the box |
| Priority | ⇧H Highest, `h` High, `m` Medium, `l` Low, ⇧L Lowest, `n` None |
| Task | the status keys, then `d` Set or Change due date…, `p` Priority…, `e` Edit task… |

A choice rewrites the task's line as one undo step, with the done or
cancelled date the status asks for. A click on a task's box cycles its
status, open → doing → done → open; a cancelled task reopens. The caret
stays where it was. A box with a character that has no status (`[?]`,
`[>]`) is not cycled: the click places the caret, and the right-click menu
still sets its status. The status changes 300 ms after the press, once a
double click could no longer follow; a second click in that time cancels
it. While the button is held, a key, another button, a modifier or the
window losing focus cancels it too. A click with a modifier held, a drag
that starts on the box, and a press let go off the box select text or place
the caret as they would anywhere else.

**Set task due date** (⌘D / Mod+D) opens the calendar at the caret's
task, on the `advanced` engine: on the task's due date, or today, hung
under the date or the caret. Its field has the keyboard:

| Key | Does |
|---|---|
| Typing | a date: `today`, `tomorrow`, a weekday (`fri`, the next one), `next mon`, `+3d`, `+2w`, `+1m`, or `2026-12-01` |
| ↑ ↓ | a week earlier or later |
| ← → | a day earlier or later, while the field is empty |
| PgUp PgDn | a month earlier or later |
| ↵ | writes the date, or replaces the one there |
| Esc | closes it and writes nothing |

The line under the field says what ↵ would write, or that the field holds
no date, in which case ↵ writes nothing. A click on a day or on a quick
pick writes it at once, and **Clear** removes the due date. A new date is
written as `📅 2026-12-01`, before any done or cancelled date and the
`^block-id` that follow it; a date already there is changed where it
stands, keeping a `🗓`, a `📆` or a `[due:: …]` as written. Each is one undo
step. A click outside the
calendar, a scroll, or a change to the note closes it and writes nothing.
Keys typed in the same instant as ⌘D / Mod+D, before the calendar shows,
are dropped rather than typed into the note.

### The task form

**Create or edit task** (⇧⌘↵ / Mod+Shift+Enter, `task.edit`, or **Edit
task…** in the task menu) opens a form for the line at the caret, on either
engine: the description, the status, the due date, the priority and the
owners, with a **Writes** line that shows the Markdown saving will write as
you change them. It hangs near the top of the window, as the palette does,
so the calendar can open under its due field. On a task it edits the task.
On a blank line or an empty list item it makes a new task (`- [ ] `, inside
a quote when the line is in one). On a list item or a line of text that is
not a task it makes that text a task, with the text as the description, as
**Toggle task** would. A heading, a thematic break, a code block or front
matter has no form.

| Key | Does |
|---|---|
| Tab, ⇧Tab | the next or the previous field, round the ends: description, status, due, priority, owners, Save, Cancel |
| ← → | on the status or the priority, the previous or the next choice |
| Space `/` `x` `-` | on the status, Open, Doing, Done or Cancelled |
| ⇧H `h` `m` `l` ⇧L `n` | on the priority, Highest, High, Medium, Low, Lowest or None |
| ↓ | in the due field, opens the calendar under it; whatever closes it gives the due field the keyboard back |
| ↵ | saves, from any field but these: in the owners field with a name typed it adds that name as typed, or the owner chosen with ↑ ↓; on Save or Cancel it presses the button |
| Space | on Save or Cancel, presses the button |
| ↑ ↓ | in the owners field, choose among the owners already used in the workspace |
| Tab | in the owners field with a name typed, adds the owner chosen with ↑ ↓, or else the first offered, then moves on |
| ⌫ | in an empty owners field, removes the last owner |
| Esc | in the owners field with a name typed, empties it; otherwise closes the form and writes nothing |
| ⇧⌘↵ / Mod+Shift+Enter, ⌘↵ / Mod+Enter | save, from any field |

A click outside the form closes it and writes nothing. The due field takes
the same [date words](../reference/tasks.md#date-words) as the calendar; the
line under it says what it names. A name left typed in the owners field is
in the **Writes** line, and saved, as typed. Removing an owner and adding
the name back puts the mention back where it was written.

Saving writes only the fields you changed, as one undo step, so a line you
wrote in your own order keeps it, and saving a form you did not change on
a task writes nothing (on a line that is not a task yet, it makes the
task). A due date already on the task that names no real day is kept as
written when you change only other fields. A due field you typed that is
not a date, or not a real day, cannot be saved: the line under it says so
and the form stays open. If the note changed while the form was open (it
was reloaded from disk, say), saving says so and writes nothing; Cancel and
open the form again.

While the form is open, the app's shortcuts do nothing, except Quit. A key
that saves, cancels, presses a button or opens the calendar is the last
input the form takes from its batch: keys typed in the same instant after
it are dropped, not typed into the note. While an input method is
composing, Enter and Esc belong to it. Closing the form gives the editor
the keyboard back with its caret where it was.

### The task summary view

**Show tasks** (⇧⌘T / Mod+Shift+T, `tasks.show`) opens the
[summary view](../reference/tasks.md#the-summary-view) of where the keyboard
is: the selected section or group in the Sections and Groups columns, the
group listed in the Notes column, and the open note's group from the editor
or a board. A count in a column header opens the view of its scope too, and
**Toggle task counts** (⇧⌘H / Mod+Shift+H) hides and shows the counts. The
view takes the keyboard when it opens; Back returns to the previous view or
note, or the empty pane.

| Key | Does |
|---|---|
| ↑ ↓ or `k` `j` | the previous or next row; PgUp, PgDn, Home and End go further |
| ↵ | opens the note at the row's line; if the task is no longer there, the note opens and a message says so |
| Space, ⌘↵ / Mod+Enter | toggles the task done or open. The second is the key of `markdown.toggle_task`, so it follows a rebinding and the Mod switch |
| `s`, `p`, `d` | the status menu, the priority menu, the calendar |
| `+` `=`, `-` `_` | raises or lowers the priority one level |
| `e` | the [task form](#the-task-form) for the row |
| F2 | renames the row's description in a one-line field; ↵ writes it, Esc cancels. This is the view's own key, whatever the keymap gives F2 elsewhere |
| `r` | refreshes: rows and cards written move to where they now belong |
| `b` | while the list or the board has the keyboard, switches between the list and the [board](../reference/tasks.md#the-board) |
| ⌘Z / Mod+Z | undoes the last task write and says what it undid; this is `edit.undo`'s key, so it follows a rebinding |
| Tab, ⇧Tab | the next or previous control (the scope chip, the List \| Board switch, the status chips, the pickers and Hide done), and the list between them. On the board the status chips, Show all and Group by are not drawn and are skipped |
| ← → | between the controls, while one has the keyboard |
| ↵, Space | on a control, presses a chip, Hide done or the List \| Board switch (which flips it), or opens a picker's menu; ↓ opens a picker's menu |
| Esc | closes the menu, calendar or form over the list; on a control, gives the keyboard back to the list. It does not leave the view |

The row menus take the keys of [Task menus](#task-menus), and the row's task
menu adds `o` Open the note and `h` Hide tasks in the note. The filter menus
have their own keys, shown beside their rows; the scope menu takes `w` Workspace, `s` Section, `g` Group and `n` Note. A key
that opens a menu, the calendar or the form is the last input of its batch,
so keys typed in the same instant are dropped, as are those after an app
shortcut that takes the keyboard (the palette, a dialog) or a refused write.
Held keys do not repeat, except the arrows. While the description field
is open, the view's toggle and undo keys do nothing.

**Toggle task board** (`tasks.toggle_board`, in the palette and, on macOS,
the View menu) does what `b` does and has no default key.

#### The board

On the [board](../reference/tasks.md#the-board) the view's keys above act on
the selected card while the board has the keyboard, and these move about it:

| Key | Does |
|---|---|
| ← → | the nearest card, by where it shows, in the next column that has cards |
| ↑ ↓ or `k` `j` | the card above or below in the same column; PgUp, PgDn, Home and End go further |
| ⇧← ⇧→ | moves the selected card (one must be selected) to the column at the left or the right (Open, Doing, Done, Cancelled), written as the status menu writes it, with a message and Undo. Past the first or last column nothing happens. A held key moves once |

`b`, ⇧← and ⇧→ are plain keys, not Mod shortcuts, so they are the same on
macOS and Linux. Esc puts down a card being dragged.

**Toggle task counts** (⇧⌘H / Mod+Shift+H, `view.toggle_task_counts`)
hides or shows the header counts, saves `task-counts` to `config.conf` (or,
if that cannot be written, holds the change for this session and says so),
and leaves a message whose Undo flips it back. **Hide tasks in this note**
(`note.hide_tasks`) and **Hide tasks from this group** (`group.hide_tasks`)
have no default keys; they are in the palette and on a row's actions.

### Task suggestions

With `tasks = on` and `tasks-suggest = on`, on the `advanced` engine, a
task line offers a short list under the word you type. Two letters at the
start of a word open a due date or a priority, never in the description's
first word; `@` alone opens owners, in the first word too. See
[Tasks](../reference/tasks.md#suggestions) for what each word offers.

| Key | Does |
|---|---|
| Tab | picks the highlighted row |
| ↑ ↓ | move; ↵ then picks the row moved to |
| ↵ | with no ↑ or ↓ first, continues the list and keeps the word as typed. Only **Due date…** for `du`, `da` or `dat` opens the calendar |
| Esc | hides the list for the rest of the line |
| any other key | types, and the list follows the word |

An owner is picked by Tab, or by ↑ or ↓ and ↵; ↵ alone never completes a
name. A row that ↵ alone would not pick is drawn lightly, with "Tab picks
· ↑↓ ↵" under the list. With no list open, Tab indents and ↵ continues the
list as always. The list opens only with the caret at the end of a word,
and not while an input method is composing. Tab typed in the same instant
as the word, before the list shows, is dropped, and ↵ then continues the
list (only **Due date…** still opens the calendar).

## Jumping to a heading

**Jump to heading** (⇧⌘O / Mod+Shift+O) opens the open note's outline: its
headings in order, indented by level, each with the headings it sits under.
Headings inside code blocks and front matter are left out. Type to filter
the list, as in the other palettes. It opens on the section the cursor is
in.

Moving the highlight shows that heading in the editor, scrolled near the
top. ↵ keeps it and returns the keyboard to the editor; Esc, or closing the
palette any other way, puts the cursor, the selection, and the scroll back
where they were. The `classic` [editor engine](../reference/configuration.md)
places the heading and returns the scroll as nearly as it can; `advanced`
does both exactly. The outline also works in the in-memory editor
(`wren --editor`).

## Moving between columns

One of Sections, Groups, Notes, or the editor has the keyboard at a time.
Its header turns to the accent color with a small dot, and its selected
row gets the selection fill and an accent border. The selected rows in the
other columns keep a quieter fill, so the path to the open note stays
visible.

| Key | In Sections, Groups, or Notes |
|---|---|
| ↑ / ↓ | Select the previous or next row. Selection is live: the next column, and the note, follow right away. |
| ↵, →, or Tab | Move one column right. From Notes, this moves into the editor. Needs a selected row. Tab in a filter box stays there. |
| ← or Shift+Tab | Move one column left. |
| Esc | Return to the editor without changing the selection. |

Column left and right work everywhere, including from the editor, where
the arrow keys and ↵ keep their usual editing jobs. A single click on a row
selects it, the same as the arrow keys; a double-click selects it and moves
one column right.

Moving right (↵, →, Tab, ⇧⌘], or a double-click) folds the columns to the
left of the active one, so the editor gets their width. Groups folds
Sections; Notes and the editor fold Sections and Groups. Notes never folds;
focus mode (⌘Y / Mod+Y) hides it. ⇧⌘Y (Mod+Shift+Y) folds Sections and Groups and
leaves focus mode; press it again to unfold them. From the editor or Notes
the keyboard stays where it is, and the editor keeps its cursor; from
Sections or Groups, Notes takes the keyboard. Folded columns show as a path at the top of the
leftmost open column, `‹ Section › Group`: click a name, or `‹`, to open
that column again. Moving left only ever unfolds, and a single click never
changes what is folded. Every column is open again after a restart.

A few shortcuts act on the active column:

| Shortcut | Sections | Groups | Notes | Editor |
|---|---|---|---|---|
| ⌘P / Mod+P | Jump to section | Jump to group, this section's first | Jump to note | Jump to note |
| ⌘N / Mod+N | New section | New group | New note | New note |
| ⌘R / Mod+R | Rename section | Rename group | Rename note | Rename note |
| ⌘F / Mod+F | Filter sections | Filter groups | Search titles and text | Find in note |

A new section or group is selected, and its column opens and takes the
keyboard; a new note opens in the editor. Picking a section or group from
its jump list selects it and moves one column right, like ↵. Pressing ⌘P (Mod+P) again in that list widens it to every
note. Esc in a filter box leaves the filter and keeps the column. Commands
chosen from the palette always do what their label says, whichever column
is active.

## On a board

These keys work while a [board](../reference/boards.md) has the keyboard.
Their modifier is **Mod**, the same command key as everywhere else: ⌘ on
macOS, Ctrl on Linux, or Alt with `linux-modifier = alt`. The app's shortcuts
in the first table above keep working on a board.

A board also binds the arrow keys with a second key, **Opt**, to move and
resize. It is ⌥ on macOS, and on Linux whichever of Ctrl and Alt Mod is not:
Alt in Ctrl mode, Ctrl in Alt mode. So Mod+arrow and Opt+arrow never share a
key.

| Action | macOS | Linux | Action name |
|---|---|---|---|
| Select tool / Hand tool | V / H | V / H | `board.tool.select` / `board.tool.hand` |
| Rectangle, ellipse, diamond, pill, cylinder, parallelogram tool | R, O, D, U, Y, P | the same | `board.tool.rectangle`, `.ellipse`, `.diamond`, `.pill`, `.cylinder`, `.parallelogram` |
| Rounded rectangle, document tool | — | — | `board.tool.rounded`, `board.tool.document` |
| Text tool / Connector tool | T / C or A | the same | `board.tool.text` / `board.tool.connector` |
| Change shape | ⇧ + the tool letter | Shift + the tool letter | `board.shape.rectangle`, … (`rounded` and `document` have no key) |
| Edit label / Finish label | ↵ or F2 / ⌘↵ | Enter or F2 / Mod+Enter | `board.label.edit` / `board.label.commit` |
| Add next shape | Tab | Tab | `board.connect.next` |
| Connect left, right, up, down | ⌘ + arrow | Mod + arrow | `board.connect.left`, … |
| Select left, right, up, down | arrow | arrow | `board.select.left`, … |
| Extend selection | ⇧ + arrow | Shift + arrow | `board.select.extend_left`, … |
| Select the connector on that side | ⇧⌘ + arrow | Mod+Shift + arrow | `board.select.connector_left`, … |
| Select all / Select connected | ⌘A / ⇧⌘A | Mod+A / Mod+Shift+A | `board.select.all` / `board.select.connected` |
| Clear selection | — (Esc clears it too) | — (Esc clears it too) | `board.select.none` |
| Move one cell | ⌥ + arrow | Opt + arrow | `board.move.left`, … |
| Wider, narrower, taller, shorter | ⌥⇧ + → ← ↓ ↑ | Opt+Shift + → ← ↓ ↑ | `board.resize.wider`, `.narrower`, `.taller`, `.shorter` |
| Delete / Duplicate | ⌫ or ⌦ / ⌘D | Backspace or Delete / Mod+D | `board.delete` / `board.duplicate` |
| Copy / Cut / Paste | ⌘C / ⌘X / ⌘V | Mod+C / Mod+X / Mod+V | `board.copy` / `board.cut` / `board.paste` |
| Undo / Redo | ⌘Z / ⇧⌘Z | Mod+Z / Mod+Shift+Z | `board.undo` / `board.redo` |
| Zoom to fit / Zoom to selection | ⇧1 / ⇧2 | Shift+1 / Shift+2 | `board.zoom.fit` / `board.zoom.selection` |
| Zoom in / out / to 100 % | ⌘= / ⌘- / ⌘0 | Mod+= / Mod+- / Mod+0 | `font.increase` / `font.decrease` / `font.reset` |
| Bring to front / Send to back | ] / [ | the same | `board.arrange.front` / `board.arrange.back` |
| Bring forward / Send backward | ⇧] / ⇧[ | Shift+] / Shift+[ | `board.arrange.forward` / `board.arrange.backward` |
| Colour: neutral, red, orange, yellow, green, cyan, purple, blue | 0 to 7 | 0 to 7 | `board.color.neutral`, `.red`, `.orange`, `.yellow`, `.green`, `.cyan`, `.purple`, `.blue` |
| Board actions | / or ⇧F10 | / or Shift+F10 | `board.actions` |
| Jump to node | ⇧⌘O or ⌘F | Mod+Shift+O or Mod+F | `board.jump` (reached through `navigation.outline` and `navigation.find`) |
| Board keys (the keys sheet) | ? | ? | `board.keys` (bound as `shift+/`; a `?` typed with another key, as on AZERTY, works too) |

These have no default key; run them from the command palette or the
[actions palette](../reference/boards.md#the-actions-palette), or bind
them:

| Actions | Action names |
|---|---|
| Align left, centre, right, top, middle, bottom | `board.align.left`, `.center`, `.right`, `.top`, `.middle`, `.bottom` |
| Distribute horizontally, vertically | `board.distribute.horizontal`, `board.distribute.vertical` |
| Fill: none, tint, solid | `board.fill.none`, `board.fill.tint`, `board.fill.solid` |
| Text size: 12, 14, 20, 28 | `board.text_size.12`, `.14`, `.20`, `.28` |
| Connector: straight or elbow / start head / end head / reverse | `board.edge.routing`, `board.edge.start`, `board.edge.end`, `board.edge.reverse` |
| Solid or dashed | `board.stroke.dashed` |
| New board, Export board as SVG, PNG, draw.io | `note.new_board`, `note.export_svg`, `note.export_png`, `note.export_drawio` |

A tool's key pressed while that tool is armed locks it, so it stays armed
after each shape it makes; Esc, V, or another tool's key unlocks it. The
hand tool stays armed until another tool is picked. Holding Space shows
each key on the board's [tool dock](../reference/boards.md#the-tool-dock).

Esc steps back one thing at a time: it finishes an open label, ends a
connect, puts away an armed tool, then clears the selection. It never
leaves the board.

While a label is open, only Finish label (⌘↵ / Mod+Enter) and Add next
shape (Tab) act as board keys, and every other key edits the label's text,
so ⌘C / Mod+C, ⌘Z / Mod+Z, ⌘A / Mod+A, arrows, and Backspace are the
label's: the board's select all, copy, cut, paste, undo and redo keys act on
the label's text, on macOS as on Linux, so `keybind = super+z = board.unbind`
leaves ⌘Z undoing nothing in a label and `keybind = super+u = board.undo`
undoes there too. Typed text always wins over a binding, ⌥'s characters on
macOS included, and the caret and erase keys win over a bound text action.
While you connect from
the keyboard (C with one shape selected), letters type into the search for
a target. The app's own shortcuts, such as the command palette, work in
both.

The Board group of the command palette appears only while a board is open,
and the Markdown group is hidden then. With `boards = off` no board
command appears anywhere.

**The digit row.** The colour keys are the digits as typed. On a layout
that types a symbol there without Shift, such as AZERTY (`&` on the 1 key),
a digit-row key whose character nothing is bound to acts as its digit, so
0 to 7 still colour the selection. With nothing selected, 0 to 7 pick the
colour new shapes take and change nothing on the board.

**Alt+Shift on Linux.** Some Linux desktops use Alt+Shift to switch
keyboard layout, which can take the resize keys (Alt+Shift + arrow in Ctrl
mode) and, in Alt mode, every Mod+Shift shortcut before Wren sees them.
Change the desktop's layout switch, or bind the commands to other keys.
Alt mode suits a desktop that leaves Alt+letter to the app; if Alt is your
window manager's key, as it often is in i3 and sway, stay on Ctrl.

**Pointer modifiers.** Dragging with ⌥ (macOS) or Ctrl (Linux) held copies
instead of moves, and ⌘+scroll (macOS) or Ctrl+scroll (Linux) zooms. These
are mouse gestures, not keybindings, so they stay on Ctrl on Linux in both
modes; window managers often take Alt+drag.

**Board keybindings.** Board actions bind with the same `keybind` lines
(see below), and a bare key such as `x` is allowed for them:

```conf
# X deletes on a board
keybind = x = board.delete
# Tab no longer adds the next shape
keybind = tab = board.unbind
```

A `#` starts a comment only at the start of a line; after a binding it
would be read as part of the action.

`board.unbind` removes a board binding, and `unbind` removes only an app
binding. A board binding on a key the app already uses for one of its own
commands, or on Esc, is dropped with a warning, since the app's shortcut
would always win.

## Custom keybindings

Add `keybind` lines to [`config.conf`](../reference/configuration.md):

```conf
keybind = <trigger> = <action>
```

Lines apply in order on top of the defaults. A later line for the same
trigger replaces the earlier one, and the action `unbind` removes a
binding. A user binding also becomes the shortcut shown in the palette and
title bar for that action. A key bound to any command other than the
Markdown commands and Suggest spelling above is the app's even inside the
editor, so binding `mod+z` to something else takes it from Undo.

```conf
# F1 opens the command palette too
keybind = f1 = palette.commands
# Free Mod+K
keybind = mod+k = unbind
# Bind a palette-only command
keybind = mod+t = theme.choose
# A second Copy key
keybind = mod+shift+c = edit.copy
```

**Modifiers:** `shift`, `ctrl` (`control`), `alt` (`option`), `super`
(`cmd`, `command`), and the two that follow the platform:

- `mod` is the command key: ⌘ on macOS, Ctrl on Linux, or Alt with
  `linux-modifier = alt`.
- `opt` is the board's second key: ⌥ on macOS, and on Linux whichever of Ctrl
  and Alt `mod` is not.

A line written with `mod` or `opt` moves when you switch modes; a line
written with `ctrl` or `alt` stays where you put it. The default shortcuts
are written the same way. **Keys:** letters, digits, punctuation such as
`[`, `]`, `\`, `,`, written either literally or by name (`bracketleft`,
`backslash`, `comma`, `plus`), plus `enter`, `escape`, `space`, `tab`,
`backspace`, `delete`, arrows (`left`, `right`, `up`, `down`), `home`,
`end`, `pageup`, `pagedown`, and `f1`–`f24`. Keys match the physical key,
so bindings keep working on non-Latin layouts and with macOS Option
characters.

**Actions:** any palette command's name can be bound:

```
note.new  note.new_dated  note.rename  note.delete  note.reveal  note.move
note.open_conflict  group.new  group.rename  group.delete  group.reveal
group.move  group.reorder  section.new  section.rename  section.delete
section.reveal  section.reorder  navigation.jump  navigation.search
navigation.find  navigation.outline  navigation.back  navigation.forward
navigation.column_left  navigation.column_right  view.focus
view.collapse_columns  view.reset_widths  notes.sort_modified  notes.sort_title  theme.choose
font.choose  font.increase  font.decrease  font.reset  workspace.switch
workspace.add  workspace.remove  settings.open  settings.reload  app.quit
palette.commands  markdown.toggle_task  markdown.bold  markdown.italic
markdown.code  edit.move_line_up  edit.move_line_down
edit.undo  edit.redo  edit.copy  edit.cut  edit.paste  edit.select_all
editor.toggle_markdown_assist  editor.toggle_engine
editor.toggle_spell_check  editor.spell_suggest  settings.open_words
note.new_board  note.export_svg  note.export_png  note.export_drawio
```

With `tasks = on`, the task line commands can be bound too; they act on
the task at the caret, and only `task.set_due` (⌘D / Mod+D) and
`task.edit` (⇧⌘↵ / Mod+Shift+Enter) have default keys:

```
task.set_status  task.cycle_status  task.set_priority  task.priority.high
task.priority.medium  task.priority.low  task.priority.highest
task.priority.lowest  task.priority.none  task.priority.raise
task.priority.lower  task.set_due  task.clear_due  task.edit
```

The app's own task commands, also only with `tasks = on`, are `tasks.show`
(⇧⌘T / Mod+Shift+T), `note.hide_tasks`, `group.hide_tasks` and
`view.toggle_task_counts` (⇧⌘H / Mod+Shift+H) and `tasks.toggle_board`; the
hides and the board toggle have no default key. See
[The task summary view](#the-task-summary-view).

`task.set_status` and `task.set_priority` open the status and priority
menus, and `task.set_due` the calendar, described under
[Task menus](#task-menus), on the `advanced` engine. `task.edit` opens the
task form, on either engine.

The board actions are listed under [On a board](#on-a-board).

`edit.undo`, `edit.redo`, `edit.copy`, `edit.cut`, `edit.paste`, and
`edit.select_all` are the editor's own keys as actions, on both platforms.
Their defaults are ⌘Z, ⇧⌘Z, ⌘C, ⌘X, ⌘V, and ⌘A on macOS, and Mod+Z,
Mod+Shift+Z, Mod+C, Mod+X, Mod+V, and Mod+A on Linux (plus the Ctrl
versions in Alt mode). A binding of one works in the editor and in the text
fields (the palette, dialogs, the find bars, the column filters, the
calendar, the task form, and the board keys sheet's filter); a text field
has no undo, so undo and redo do nothing there. They are not in the
command palette, so they only run from their keys.
`keybind = mod+u = edit.undo` adds a second undo key, and
`keybind = mod+v = unbind` makes ⌘V (Ctrl+V on Linux) do nothing, in the
editor and in a focused text field; binding a key such as ⌘V to another
command makes it do only that command. On macOS ⌥ with a letter types its
character (⌥C types `ç`) unless a `keybind` line binds exactly that chord:
`keybind = alt+c = edit.copy` makes ⌥C copy in the editor and the text
fields, and type nothing there. In a board label typed text always wins,
so ⌥C still types `ç` there. Keys that belong to a single widget cannot be
rebound: ↵, Esc, Tab, and the arrows in menus, the calendar, and the form.

A few limits on macOS:

- **Bindings are exact.** A key acts only with exactly the modifiers bound,
  so ⌥⌘Z and ⌃⌘Z no longer undo, nor ⇧⌥⌘Z and ⇧⌃⌘Z redo, in the editor
  (and ⌃⌘ with Z, C, X, V or A in a board label), where older versions took
  them. Bind them yourself if you use them, for example
  `keybind = super+alt+z = edit.undo`, or `keybind = ctrl+super+z =
  board.undo` for labels.
- **The menu bar's keys.** ⌘H (Hide), ⌥⌘H (Hide Others), ⌘M (Minimize) and
  ⌃⌘F (Toggle Full Screen) belong to the macOS menu, which takes them before
  Wren sees them. A `keybind` line on one of them is refused with a warning
  that names the menu item.
- **Dead keys.** An ⌥ chord that starts an accent on your layout (on US
  layouts ⌥E, ⌥U, ⌥N, ⌥I and ⌥\`) cannot be bound: macOS turns it into the
  accent before Wren sees the key. Choose another chord.

`editor.toggle_markdown_assist`, `editor.toggle_engine`, and
`editor.toggle_spell_check` have no default key. They flip
`markdown-assist`, `editor-engine`, and `spell-check`, save the change to
`config.conf`, and apply it at once; switching engines keeps the note's
text and cursor but clears its undo history. `settings.open_words`, which
opens the spelling word list, has no default key either.

An unknown action or an invalid trigger is skipped, and the line is named
in the warning banner.
