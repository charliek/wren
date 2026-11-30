"""The task view's layout switch (discovery/tasks-build.md item 12.1;
discovery/tasks.md §2 item 36, §11): List or Board, kept for each scope in
``.wren/tasks.toml`` beside its filters and written only for the board.

The List | Board switch in the view's header, ``B`` while the list or the
board has the keyboard, and the App command ``tasks.toggle_board`` (Toggle
task board, in the palette's View group and the macOS View menu) each flip
it. A switch is no stop in Back and Forward. On the board the status chips,
Show all and Group by are hidden.

The board's columns and cards (item 12.2; §11): Open, Doing, Done and
Cancelled, all four always, each task one card in its status's column in the
list's order, whatever status chips and grouping the list keeps. A row's
keys act on the selected card: a status change moves it to its new column
at once and keeps it shown, another write holds it where it stands, and R
lets the cards go where they belong. In a pane narrower than four columns
of the least width the board scrolls sideways.

The board's own keys (item 12.3; §11): ← and → select the nearest card of
the next column with cards, ↑ and ↓ move within a column, and ⇧← and ⇧→
move the selected card to the next column, as one line edit whose done and
cancelled stamps follow, with "Moved to <column>" and Undo. Past the first
or last column nothing is written; a stale card's move is refused.

The mouse on the board (item 12.4; §11): a card takes a row's clicks (a
press selects, on its priority or its date opens that menu or the calendar,
a right-click opens its task menu, a double-click on its description edits
it) and is dragged between columns. Past a threshold its ghost follows the
pointer and the column under it has the accent's border; a drop on another
column is one status write, "Moved to <Column>" with Undo, and a drop on its
own column or off the board, Escape, the pointer leaving the window and a
listing that loses its task each end it with nothing written. Near a side of
a pane narrower than the board, the board scrolls under the card.
``{"drag": …}`` sends what the board's pointer wrapper reports, and the
board answers with ``drag``, ``ended`` and each column's ``bounds``.

``tasks.view`` with ``"list": true`` reports ``layout`` (``"list"`` or
``"board"``) and ``board`` (``null`` on the list): its ``columns``, each
with its ``cards``, and how far it is scrolled sideways. ``rows`` are then
the cards, column by column, so a row's clicks and keys reach a card.
``{"click": {"layout": …}}`` clicks a segment of the switch.

The board is drawn by the view, not the editor, so every case runs on the
text engines ``WRENTEST_ENGINE`` names, and the tasks-off case on classic
too; each writes its own ``tasks`` line whatever the lane's
``WRENTEST_TASKS`` says, asserts the settings the app runs with, and pins
the design page's day.
"""

from __future__ import annotations

import time
from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path

import pytest

from tools.wrentest.client import RemoteError
from tools.wrentest.test_editor import engine, selected_engines, xdo  # noqa: F401  (fixture)
from tools.wrentest import test_gestures as native
from tools.wrentest.test_gestures import move, point_in
from tools.wrentest.test_navigation import activate, command, core, gateway, item, navigation, \
    palette, session
from tools.wrentest.test_setup import artifact_directory
from tools.wrentest.test_tasks_view_list import ROADMAP, STANDUP, TODAY, choose, click, press, \
    show, state, tasks_toml, workspace
from tools.wrentest.ui import WrenApp, native_mod, wait_for

SETTINGS = "tasks = {tasks}\nboards = on\ntasks-me = sam, sam.lee\neditor-engine = {engine}\n"
COLUMNS = [{"status": "open", "label": "Open"}, {"status": "doing", "label": "Doing"},
           {"status": "done", "label": "Done"}, {"status": "cancelled", "label": "Cancelled"}]
LIST_ONLY = {"chip:open", "chip:doing", "chip:done", "chip:cancelled", "show_all", "group"}
BOARD_FILE = 'schema_version = 1\n\n[views."."]\nlayout = "board"\n'
BOARD_HINT = "⇧←→ move · Space toggle · S D P · E edit · F2 rename · ↵ open · R refresh"


@contextmanager
def board_app(tmp_path: Path, case: str, engine: str, tasks: str = "on") -> Iterator[WrenApp]:
    """The M11 fixture on `engine`, with `tasks` as given, the settings
    asserted as the app runs with them."""
    with WrenApp(workspace=workspace(tmp_path), evaluation=False,
                 settings=SETTINGS.format(tasks=tasks, engine=engine), today=TODAY,
                 artifacts_dir=artifact_directory(f"tasks-board-{case}-{engine}")) as app:
        assert app.client.call("editor.get")["engine"] == engine
        if tasks == "on":
            got = app.client.call("tasks.get")
            assert got["tasks"] is True and got["today"] == TODAY, got
        else:
            assert app.client.call("tasks.get") == {"tasks": False}
        yield app


def state_file(root: Path) -> bytes | None:
    path = root / ".wren" / "workspace.toml"
    return path.read_bytes() if path.exists() else None


def open_note(app: WrenApp, path: str) -> None:
    core(app, "open_note", note=item(app, "notes", path)["id"])
    assert session(app)["document"]["path"] == path


def drawn(app: WrenApp, *present: str) -> set[str]:
    """The controls drawn, once a frame has drawn every one of *present*."""
    return wait_for(lambda: (lambda names: names if set(present) <= names else None)(
        set(state(app)["bounds"])), timeout=5, description=f"{present} drawn")


def view_menu_item(app: WrenApp) -> dict:
    """Toggle Task Board's item in the View menu, as the menu shows it."""
    menus = app.client.call("menu.get")["menus"]
    items = next(menu["items"] for menu in menus if menu["title"] == "View")
    return next(entry for entry in items if entry.get("key") == "tasks.toggle_board")


def steps(app: WrenApp) -> tuple[bool, bool]:
    nav = navigation(app)
    return nav["can_back"], nav["can_forward"]


def test_the_switch_shows_the_board_and_only_the_board_is_written(
        tmp_path: Path, engine: str) -> None:
    with board_app(tmp_path, "switch", engine) as app:
        root = workspace(tmp_path)
        listing = show(app)
        assert (listing["layout"], listing["board"]) == ("list", None)
        drawn(app, "layout", *(LIST_ONLY - {"show_all"}))
        assert tasks_toml(root) is None

        listing = click(app, layout="board")
        assert listing["layout"] == "board"
        assert [{"status": column["status"], "label": column["label"]}
                for column in listing["board"]["columns"]] == COLUMNS
        assert listing["focus"] == "list", "a click leaves the keyboard with the body"
        assert listing["hint"] == BOARD_HINT, "the board names its own keys (item 12.3)"
        assert tasks_toml(root) == BOARD_FILE
        # Only what the board draws is drawn: no chip, Show all or Group by.
        names = drawn(app, "scope", "layout", "owner", "due", "priority", "hide_old")
        assert not LIST_ONLY & names, names
        # Its filters stay, and still write as a filter change does.
        listing = click(app, control="hide_old")
        assert listing["filters"]["hide_old"] is False and listing["layout"] == "board"
        assert tasks_toml(root) == (
            'schema_version = 1\n\n[views."."]\nhide_old = false\nlayout = "board"\n')
        listing = click(app, control="hide_old")
        assert tasks_toml(root) == BOARD_FILE

        # The pressed segment changes nothing; the other one goes back.
        assert click(app, layout="board")["layout"] == "board"
        listing = click(app, layout="list")
        assert listing["layout"] == "list" and listing["board"] is None
        assert listing["hint"].startswith("Space toggle")
        assert tasks_toml(root) == "schema_version = 1\n", "the scope's layout is gone"
        assert listing["shown"] == 12 and listing["chips"][0]["count"] == 7


def test_b_and_the_switch_by_keys_flip_it_and_history_never_moves(
        tmp_path: Path, engine: str) -> None:
    with board_app(tmp_path, "keys", engine) as app:
        root = workspace(tmp_path)
        open_note(app, ROADMAP)
        listing = show(app)
        before = steps(app)
        assert before == (True, False)
        written = state_file(root)
        chosen = [row["description"] for row in listing["rows"] if row["selected"]]

        listing = press(app, "b")
        assert listing["layout"] == "board"
        assert steps(app) == before
        listing = press(app, "B", "shift")
        assert listing["layout"] == "list"
        assert [row["description"] for row in listing["rows"] if row["selected"]] == chosen
        assert steps(app) == before
        # Tab: the scope chip, then the switch, where Enter and Space flip it.
        assert press(app, "tab")["focus"] == "scope"
        listing = press(app, "tab")
        assert listing["focus"] == "layout"
        listing = press(app, "enter")
        assert (listing["layout"], listing["focus"]) == ("board", "layout")
        # On the board Tab walks no chip and no Group by.
        walked = [press(app, "tab")["focus"] for _ in range(5)]
        assert walked == ["owner", "due", "priority", "hide_old", "list"]
        # B on a control is the control's: nothing.
        assert press(app, "tab")["focus"] == "scope"
        assert press(app, "b")["layout"] == "board"
        assert press(app, "escape")["focus"] == "list"
        listing = press(app, "b")
        assert listing["layout"] == "list"
        assert steps(app) == before
        assert tasks_toml(root) == "schema_version = 1\n"
        assert state_file(root) == written, "the state file holds no layout"

        # Back leaves the view; Forward shows it in the layout it was left in.
        press(app, "b")
        command(app, "navigation.back")
        assert navigation(app)["surface"] == "text"
        assert session(app)["document"]["path"] == ROADMAP
        command(app, "navigation.forward")
        assert navigation(app)["surface"] == "tasks"
        assert state(app)["layout"] == "board"
        assert steps(app) == before


def test_the_palette_command_flips_it_only_while_a_view_shows(
        tmp_path: Path, engine: str) -> None:
    with board_app(tmp_path, "command", engine) as app:
        root = workspace(tmp_path)
        open_note(app, ROADMAP)
        rows = palette(app, "commands", "task board")["results"]
        row = next(row for row in rows if row["key"] == {"command": "tasks.toggle_board"})
        assert (row["title"], row["group"], row["enabled"]) == ("Toggle task board", "View", False)
        assert row["shortcut"] in (None, ""), row
        gateway(app, "palette.close")
        command(app, "tasks.toggle_board", disposition="blocked")
        assert tasks_toml(root) is None
        assert view_menu_item(app)["enabled"] is False, "greyed with no view"

        show(app)
        before = steps(app)
        rows = palette(app, "commands", "task board")["results"]
        row = next(row for row in rows if row["key"] == {"command": "tasks.toggle_board"})
        assert row["enabled"] is True
        activate(app, {"command": "tasks.toggle_board"})
        assert navigation(app)["modal"] is None
        view = app.client.call("tasks.view", {"list": True})
        assert view["keys"] and view["list"]["layout"] == "board"
        assert tasks_toml(root) == BOARD_FILE
        command(app, "tasks.toggle_board")
        assert state(app)["layout"] == "list"
        assert steps(app) == before
        # The macOS View menu lists it after Toggle task counts, enabled
        # while the view shows.
        menus = app.client.call("menu.get")["menus"]
        view_menu = next(menu for menu in menus if menu["title"] == "View")
        keys = [entry.get("key") for entry in view_menu["items"]]
        at = keys.index("view.toggle_task_counts")
        assert keys[at + 1] == "tasks.toggle_board", keys
        assert view_menu_item(app)["enabled"] is True
        # Chosen from the menu while a filter's menu is open over the view,
        # it switches and closes that menu; Group by, hidden, takes no click.
        assert click(app, control="group")["menu"]["for"] == "group"
        app.client.call("menu.run", {"key": "tasks.toggle_board"})
        listing = state(app)
        assert listing["layout"] == "board" and listing["menu"] is None, listing["menu"]
        listing = click(app, control="group")
        assert listing["menu"] is None and listing["filters"]["group"] == "note"
        command(app, "tasks.toggle_board")
        open_note(app, ROADMAP)
        assert view_menu_item(app)["enabled"] is False


def test_each_scope_keeps_its_layout_across_a_restart(tmp_path: Path, engine: str) -> None:
    with board_app(tmp_path, "restart", engine) as app:
        root = workspace(tmp_path)
        show(app)
        click(app, layout="board")
        listing = show(app, "group", "Work/Planning")
        assert listing["layout"] == "list"
        assert tasks_toml(root) == BOARD_FILE

        app.restart(hard=False)
        assert show(app)["layout"] == "board"
        assert show(app, "group", "Work/Planning")["layout"] == "list"
        assert show(app, "section", "Work")["layout"] == "list"
        assert tasks_toml(root) == BOARD_FILE


OPEN = ["Draft the Q1 plan", "Order badges", "Book the offsite @priya @Sam.Lee",
        "Ping finance @SAM", "Fix the date", "Write the retro", "Follow up with legal @priya"]
DONE = ["Close the sprint", "Send the minutes", "Tidy the wiki"]


def cards(listing: dict, status: str) -> list[str]:
    column = next(column for column in listing["board"]["columns"] if column["status"] == status)
    assert column["count"] == len(column["cards"]), column
    return [card["description"] for card in column["cards"]]


def counts(listing: dict) -> list[int]:
    return [column["count"] for column in listing["board"]["columns"]]


def card(listing: dict, description: str) -> dict:
    found = [card for column in listing["board"]["columns"] for card in column["cards"]
             if card["description"] == description]
    assert len(found) == 1, (description, found)
    return found[0]


def pick(app: WrenApp, description: str) -> dict:
    """Select the card *description*, as a click on it does."""
    listing = click(app, row=card(state(app), description)["row"])
    assert card(listing, description)["selected"], listing["board"]
    return listing


def saved(root: Path, note: str, line: str) -> None:
    """Wait until *note* holds *line* on disk: the note open under the view
    is written by its editor, and saved by autosave."""
    wait_for(lambda: line in (root / note).read_text(encoding="utf-8"), timeout=10,
             description=f"{line!r} in {note}")


def test_the_board_shows_each_status_in_its_column(tmp_path: Path, engine: str) -> None:
    with board_app(tmp_path, "columns", engine) as app:
        root = workspace(tmp_path)
        listing = show(app)
        # The list narrowed to Done and grouped by owner: neither is the
        # board's, and both are kept for the list.
        click(app, control="chip:done")
        choose(app, "group", "Owner")
        narrowed = state(app)
        assert narrowed["shown"] == 3 and narrowed["filters"]["group"] == "owner"
        listing = press(app, "b")
        assert listing["layout"] == "board"
        assert cards(listing, "open") == OPEN
        assert cards(listing, "doing") == ["Review the budget @sam"]
        assert cards(listing, "done") == DONE
        assert cards(listing, "cancelled") == ["Cancel the vendor call"]
        assert listing["shown"] == 12
        # The rows are the cards, each task once, column by column.
        assert [row["description"] for row in listing["rows"]] == (
            OPEN + ["Review the budget @sam"] + DONE + ["Cancel the vendor call"])
        assert [row["group"] for row in listing["rows"]] == [0] * 7 + [1] + [2] * 3 + [3]
        assert [card["row"] for column in listing["board"]["columns"]
                for card in column["cards"]] == list(range(12))
        # A card names the note it comes from, whatever the list groups by.
        sources = {row["description"]: row["source"] for row in listing["rows"]}
        assert sources["Draft the Q1 plan"] == "Planning › Roadmap"
        assert sources["Order badges"] == "Meetings › Standup"
        assert [column["note"] for column in listing["board"]["columns"]] == [
            None, None, "14 days", "14 days"]
        assert listing["filters"]["statuses"] == ["done"]
        assert listing["filters"]["group"] == "owner"
        assert tasks_toml(root) == (
            'schema_version = 1\n\n[views."."]\ngroup = "owner"\nlayout = "board"\n'
            'statuses = ["done"]\n')
        # Every card is drawn, in its column, left to right.
        drawn = wait_for(
            lambda: (lambda now: now if all(card["bounds"] for column in now["board"]["columns"]
                                            for card in column["cards"]) else None)(state(app)),
            timeout=5, description="every card drawn")
        lefts = [column["cards"][0]["bounds"]["x"] for column in drawn["board"]["columns"]]
        assert lefts == sorted(lefts) and len(set(lefts)) == 4, lefts
        tops = [card["bounds"]["y"] for card in drawn["board"]["columns"][0]["cards"]]
        assert tops == sorted(tops) and len(set(tops)) == 7, tops
        assert all(card["built"] for column in drawn["board"]["columns"]
                   for card in column["cards"])

        # Hide done off: the old work shows in Done, and its head says no more.
        listing = click(app, control="hide_old")
        assert cards(listing, "done") == ["Close the sprint", "Send the minutes",
                                          "Archive old docs", "Tidy the wiki"]
        assert [column["note"] for column in listing["board"]["columns"]] == [None] * 4
        click(app, control="hide_old")
        # The owner, due and priority filters narrow every column, and an
        # empty column stands with the others.
        listing = choose(app, "owner", "@priya")
        assert counts(listing) == [2, 0, 0, 0]
        assert cards(listing, "open") == [OPEN[2], OPEN[6]]
        listing = choose(app, "owner", "Me")
        assert counts(listing) == [6, 1, 3, 1]
        choose(app, "owner", "Anyone")
        listing = choose(app, "due", "No date")
        assert counts(listing) == [3, 0, 2, 1]
        choose(app, "due", "Any date")
        listing = choose(app, "priority", "High")
        assert counts(listing) == [1, 0, 0, 0] and cards(listing, "open") == [OPEN[0]]
        choose(app, "priority", "Any priority")
        # Back on the list its chip and its grouping apply as before.
        listing = press(app, "b")
        assert listing["layout"] == "list" and listing["shown"] == 3
        assert [group["label"] for group in listing["groups"]] == [
            group["label"] for group in narrowed["groups"]]
        # Grouped by note, a row's source is its heading; its card's is
        # still its note.
        listing = choose(app, "group", "Note")
        assert {row["source"] for row in listing["rows"]} == {"Roadmap", "Standup"}
        listing = press(app, "b")
        assert {row["description"]: row["source"] for row in listing["rows"]} == sources


def test_a_rows_keys_write_the_selected_card(tmp_path: Path, engine: str) -> None:
    with board_app(tmp_path, "keys-write", engine) as app:
        root = workspace(tmp_path)
        show(app)
        listing = press(app, "b")
        assert card(listing, "Order badges")["selected"], "the list's selection, kept"
        # Space: done, in Done at once at its sorted place, still selected.
        listing = press(app, "space")
        saved(root, STANDUP, "- [x] Order badges 🔺 ✅ 2026-11-19")
        assert cards(listing, "done") == ["Order badges", *DONE]
        assert cards(listing, "open") == [OPEN[0], *OPEN[2:]]
        moved = card(listing, "Order badges")
        assert moved["selected"] and moved["held"], moved
        shown = app.client.call("tasks.entry")["notice"]
        assert shown["text"] == f"Done · wrote line 5 of {STANDUP}" and shown["undo"], shown
        # The undo chord: back in Open, where it stood.
        listing = press(app, "z", "mod")
        saved(root, STANDUP, "- [ ] Order badges 🔺\n")
        assert cards(listing, "open") == OPEN and cards(listing, "done") == DONE
        assert card(listing, "Order badges")["selected"]
        # Another write holds the card where it stands: the last card of
        # Open, raised to Highest, would stand second.
        pick(app, OPEN[6])
        for _ in range(5):
            listing = press(app, "+")
        saved(root, STANDUP, "@priya 🔺 📅 2026-11-20")
        assert cards(listing, "open") == OPEN
        assert card(listing, OPEN[6])["held"]
        # R lets it go to where it belongs.
        listing = press(app, "r")
        assert cards(listing, "open") == [OPEN[0], OPEN[6], *OPEN[1:6]]
        assert card(listing, OPEN[6])["selected"] and not card(listing, OPEN[6])["held"]
        # S opens the status menu over the card; Doing moves it at once.
        listing = press(app, "s")
        assert listing["menu"]["for"] == "row_status", listing["menu"]
        listing = click(app, menu="Doing")
        assert cards(listing, "doing") == [OPEN[6], "Review the budget @sam"]
        saved(root, STANDUP, "- [/] Follow up with legal @priya")
        # F2 edits the card's description in place.
        listing = press(app, "f2")
        assert listing["describe"]["text"] == "Follow up with legal @priya", listing["describe"]
        app.client.call("tasks.view", {"type": "Chase legal @priya"})
        listing = press(app, "enter")
        assert listing["describe"] is None
        saved(root, STANDUP, "- [/] Chase legal @priya 🔺 📅 2026-11-20")
        assert card(listing, "Chase legal @priya")["selected"]
        # Enter opens the note at the card's line.
        press(app, "enter")
        wait_for(lambda: navigation(app)["surface"] == "text", timeout=5,
                 description="the card's note opens")
        assert session(app)["document"]["path"] == STANDUP


def test_a_card_moved_out_of_its_filter_stays_until_r(tmp_path: Path, engine: str) -> None:
    with board_app(tmp_path, "moved", engine) as app:
        root = workspace(tmp_path)
        show(app)
        press(app, "b")
        listing = choose(app, "due", "Overdue")
        assert counts(listing) == [1, 0, 0, 0]
        assert card(listing, OPEN[0])["selected"]
        # Done, it is overdue no longer: it moves to Done and stays shown.
        listing = press(app, "space")
        saved(root, ROADMAP, "- [x] Draft the Q1 plan")
        assert counts(listing) == [0, 0, 1, 0]
        moved = card(listing, OPEN[0])
        assert moved["selected"] and moved["held"], moved
        # Another filter change lets it go: Overdue hides it.
        listing = click(app, control="hide_old")
        assert counts(listing) == [0, 0, 0, 0]
        assert not [row for row in listing["rows"] if row["selected"]]
        click(app, control="hide_old")
        listing = choose(app, "due", "Any date")
        assert cards(listing, "done")[0] == OPEN[0], "High, the first of Done"


def test_a_narrow_board_scrolls_sideways(tmp_path: Path, engine: str) -> None:
    with board_app(tmp_path, "narrow", engine) as app:
        show(app)
        press(app, "b")
        # Beside the three browser columns the pane is narrower than four
        # columns of the least width.
        board = wait_for(
            lambda: (lambda board: board if board["room"] < board["width"] else None)(
                state(app)["board"]),
            timeout=5, description="the board laid out in its pane")
        assert board["column"] == board["min_column"] == 200, board
        assert board["x"] == 0
        reach = board["width"] - board["room"]
        # A card of the last column selected brings its column into sight.
        listing = pick(app, "Cancel the vendor call")
        assert listing["board"]["x"] == reach, listing["board"]

        def in_pane(description: str) -> bool:
            listing = state(app)
            # Bounds are recorded as the view is drawn: a poll between a
            # rebuild and its frame finds none yet, and waits for the frame.
            pane, at = listing["bounds"].get("list"), card(listing, description)["bounds"]
            return pane is not None and at is not None and at["x"] >= pane["x"] \
                and at["x"] + at["width"] <= pane["x"] + pane["width"]

        wait_for(lambda: in_pane("Cancel the vendor call"), timeout=5,
                 description="the last column in the pane")
        # The harness's scroll goes as far as the board does, and back.
        board = app.client.call("tasks.view", {"scroll": {"x": 10_000}, "list": True})[
            "list"]["board"]
        assert board["x"] == reach
        board = app.client.call("tasks.view", {"scroll": {"x": 0}, "list": True})["list"]["board"]
        assert board["x"] == 0
        wait_for(lambda: in_pane("Draft the Q1 plan"), timeout=5,
                 description="the first column in the pane")
        # With the browser columns collapsed the four columns share the
        # pane, and there is nowhere to scroll to.
        pick(app, "Cancel the vendor call")
        command(app, "view.collapse_columns")
        board = wait_for(
            lambda: (lambda board: board if board["room"] >= board["width"] else None)(
                state(app)["board"]),
            timeout=5, description="the board in the wider pane")
        assert board["column"] > board["min_column"] and board["x"] == 0, board
        for description in ("Draft the Q1 plan", "Cancel the vendor call"):
            wait_for(lambda: in_pane(description), timeout=5,
                     description=f"{description} in the pane")
        for column in (7, 1.9, -1, "1"):
            with pytest.raises(RemoteError, match="column must be 0, 1, 2 or 3"):
                app.client.call("tasks.view", {"scroll": {"column": column, "y": 0}})
        with pytest.raises(RemoteError, match="scroll needs"):
            app.client.call("tasks.view", {"scroll": {"column": 1}})
        # A field present is a number, or the request is refused before
        # either form is read.
        for scroll in ({"x": 10, "y": "typo"}, {"x": "10"}, {"column": 1, "y": None}):
            with pytest.raises(RemoteError, match="must be a number"):
                app.client.call("tasks.view", {"scroll": scroll})
        column = app.client.call("tasks.view", {"scroll": {"column": 1, "y": 500}, "list": True})[
            "list"]["board"]["columns"][1]
        assert column["scroll"] == 0, "Doing's one card fits: nowhere to scroll to"
        press(app, "b")
        with pytest.raises(RemoteError, match="board is not showing"):
            app.client.call("tasks.view", {"scroll": {"x": 0}})


def selected_card(listing: dict) -> str:
    chosen = [card["description"] for column in listing["board"]["columns"]
              for card in column["cards"] if card["selected"]]
    assert len(chosen) == 1, chosen
    return chosen[0]


def drag(app: WrenApp, **what) -> dict:
    """What the board's pointer wrapper reports of a card dragged."""
    return app.client.call("tasks.view", {"drag": what, "list": True})["list"]


def laid_out(app: WrenApp, wide: bool = True) -> dict:
    """The board once every card of it and its columns are drawn: with the
    browser columns collapsed (*wide*), so the pane holds all four."""
    press(app, "b")
    if wide:
        command(app, "view.collapse_columns")

    def drawn() -> dict | None:
        listing = state(app)
        board = listing["board"]
        fits = board["room"] >= board["width"]
        ready = fits == wide and all(column["bounds"] for column in board["columns"]) and all(
            card["bounds"] for column in board["columns"] for card in column["cards"]
            if card["built"])
        return listing if ready else None
    return wait_for(drawn, timeout=5, description="the board drawn")


def notice(app: WrenApp) -> dict | None:
    return app.client.call("tasks.entry")["notice"]


def test_the_arrows_move_the_selection_across_and_within_columns(
        tmp_path: Path, engine: str) -> None:
    with board_app(tmp_path, "arrows", engine) as app:
        show(app)
        listing = press(app, "b")
        assert selected_card(listing) == "Order badges"
        # Within a column, stopping at its ends.
        assert selected_card(press(app, "down")) == OPEN[2]
        assert selected_card(press(app, "j")) == OPEN[3]
        assert selected_card(press(app, "home")) == OPEN[0]
        assert selected_card(press(app, "up")) == OPEN[0]
        assert selected_card(press(app, "end")) == OPEN[6]
        assert selected_card(press(app, "down")) == OPEN[6]
        # Across, to the nearest card of the next column with cards.
        assert selected_card(press(app, "home")) == OPEN[0]
        assert selected_card(press(app, "right")) == "Review the budget @sam"
        assert selected_card(press(app, "right")) == DONE[0]
        assert selected_card(press(app, "right")) == "Cancel the vendor call"
        assert selected_card(press(app, "right")) == "Cancel the vendor call", "the last"
        assert selected_card(press(app, "left")) == DONE[0]
        # The footer names the board's keys, its move first.
        assert state(app)["hint"] == BOARD_HINT


def test_shift_arrows_move_the_card_and_undo_puts_it_back(tmp_path: Path, engine: str) -> None:
    with board_app(tmp_path, "move", engine) as app:
        root = workspace(tmp_path)
        show(app)
        press(app, "b")
        # Open is the first column: ⇧← writes nothing and says nothing.
        listing = press(app, "left", "shift")
        assert cards(listing, "open") == OPEN and notice(app) is None
        moves = [("doing", "Doing", "- [/] Order badges 🔺\n"),
                 ("done", "Done", "- [x] Order badges 🔺 ✅ 2026-11-19\n"),
                 ("cancelled", "Cancelled", "- [-] Order badges 🔺 ❌ 2026-11-19\n")]
        for status, label, line in moves:
            listing = press(app, "right", "shift")
            saved(root, STANDUP, line)
            assert "Order badges" in cards(listing, status), listing["board"]
            assert selected_card(listing) == "Order badges"
            shown = notice(app)
            assert shown["text"] == f"Moved to {label} · wrote line 5 of {STANDUP}", shown
            assert shown["undo"], shown
        # Cancelled is the last column.
        listing = press(app, "right", "shift")
        assert "Order badges" in cards(listing, "cancelled")
        assert notice(app)["text"].startswith("Moved to Cancelled")
        # The undo chord takes each move back, newest first.
        for undone, line in [("Cancelled", moves[1][2]), ("Done", moves[0][2]),
                             ("Doing", "- [ ] Order badges 🔺\n")]:
            listing = press(app, "z", "mod")
            saved(root, STANDUP, line)
            assert notice(app)["text"] == (
                f"Undone: Moved to {undone} · wrote line 5 of {STANDUP}")
        assert cards(listing, "open") == OPEN, "back where it stood"
        assert selected_card(listing) == "Order badges"
        # The message's Undo takes a move back too.
        press(app, "right", "shift")
        saved(root, STANDUP, moves[0][2])
        app.client.call("tasks.entry", {"undo": True})
        saved(root, STANDUP, "- [ ] Order badges 🔺\n")
        assert cards(state(app), "open") == OPEN


def test_a_stale_cards_move_is_refused(tmp_path: Path, engine: str) -> None:
    with board_app(tmp_path, "stale", engine) as app:
        root = workspace(tmp_path)
        show(app)
        press(app, "b")
        pick(app, "Draft the Q1 plan")
        path = root / ROADMAP
        theirs = path.read_text(encoding="utf-8").replace("Draft the Q1 plan", "Draft the plan")
        path.write_text(theirs, encoding="utf-8")
        press(app, "right", "shift")
        # ⇧→ is refused as stale, unless the watcher's rescan came first and
        # ⇧→ moved the card as the board then showed it. Their edit is
        # never lost either way.
        shown = notice(app)
        if shown and shown["text"] == "This task changed; the list was refreshed":
            assert path.read_text(encoding="utf-8") == theirs
            assert not shown["undo"], shown
        else:
            assert "- [/] Draft the plan" in path.read_text(encoding="utf-8")
        listing = wait_for(lambda: (lambda now: now if "Draft the plan" in [
            row["description"] for row in now["rows"]] else None)(state(app)),
            timeout=5, description="the board shows the note as it is")
        assert "Draft the Q1 plan" not in [row["description"] for row in listing["rows"]]


def standup(root: Path) -> str:
    return (root / STANDUP).read_text(encoding="utf-8")


def written(root: Path, text: str) -> None:
    """Wait until the Standup note holds exactly *text* on disk: a note open
    under the view is written by its editor and saved by autosave."""
    wait_for(lambda: standup(root) == text, timeout=10, description="Standup.md as written")


BADGES = "- [ ] Order badges 🔺"


def test_a_card_dragged_to_another_column_moves_with_a_message_and_undo(
        tmp_path: Path, engine: str) -> None:
    with board_app(tmp_path, "drag", engine) as app:
        root = workspace(tmp_path)
        show(app)
        listing = laid_out(app)
        before = standup(root)
        assert listing["board"]["drag"] is None and listing["board"]["ended"] is None
        # The press selects the card and holds it; nothing shows of a drag.
        listing = drag(app, press={"row": card(listing, "Order badges")["row"]})
        held = listing["board"]["drag"]
        assert card(listing, "Order badges")["selected"]
        assert (held["dragging"], held["from"], held["target"], held["ghost"]) == (
            False, 0, None, None), held
        assert held["row"] == card(listing, "Order badges")["row"]
        # Over Doing: dragged, its ghost under the pointer, Doing the target.
        listing = drag(app, move={"column": 1})
        held = listing["board"]["drag"]
        assert (held["dragging"], held["from"], held["target"]) == (True, 0, 1), held
        ghost, at = held["ghost"], held["at"]
        assert ghost["x"] <= at["x"] <= ghost["x"] + ghost["width"], held
        assert ghost["y"] <= at["y"] <= ghost["y"] + ghost["height"], held
        assert ghost["width"] == card(listing, "Order badges")["bounds"]["width"]
        lane = listing["board"]["columns"][1]["bounds"]
        assert lane["x"] <= at["x"] <= lane["x"] + lane["width"], (lane, at)
        # Over its own column there is no target, and nothing is written.
        assert drag(app, move={"column": 0})["board"]["drag"]["target"] is None
        assert standup(root) == before and notice(app) is None
        listing = drag(app, move={"column": 1})
        # A release that is neither true nor a place lets nothing go.
        for release in (False, 1, "yes"):
            with pytest.raises(RemoteError, match="release must be true or a place"):
                drag(app, release=release)
        assert state(app)["board"]["drag"]["target"] == 1
        assert standup(root) == before
        # Dropped: one write, the message with Undo, the card in Doing at
        # once and still selected.
        listing = drag(app, release=True)
        assert listing["board"]["drag"] is None and listing["board"]["ended"] == "drop"
        saved(root, STANDUP, "- [/] Order badges 🔺\n")
        assert cards(listing, "doing") == ["Order badges", "Review the budget @sam"]
        assert cards(listing, "open") == [OPEN[0], *OPEN[2:]]
        moved = card(listing, "Order badges")
        assert moved["selected"] and moved["held"], moved
        shown = notice(app)
        assert shown["text"] == f"Moved to Doing · wrote line 5 of {STANDUP}" and shown["undo"]
        # The undo chord puts it back where it stood.
        listing = press(app, "z", "mod")
        written(root, before)
        assert cards(listing, "open") == OPEN
        assert notice(app)["text"] == f"Undone: Moved to Doing · wrote line 5 of {STANDUP}"
        # A whole drag in one request: to Done, with its stamp, then to
        # Cancelled, then back to Open, each one write.
        row = card(listing, "Order badges")["row"]
        # A whole drag takes 1 to 64 steps, and is refused before its press
        # with any other count.
        for steps in (0, 65, 1_000_000_000, "6"):
            with pytest.raises(RemoteError, match="steps must be 1 to 64"):
                drag(app, **{"from": row, "to": 2, "steps": steps})
        assert state(app)["board"]["drag"] is None and standup(root) == before
        listing = drag(app, **{"from": row, "to": 2, "steps": 6})
        assert listing["board"]["ended"] == "drop"
        written(root, before.replace(BADGES, "- [x] Order badges 🔺 ✅ 2026-11-19"))
        assert cards(listing, "done")[0] == "Order badges"
        assert notice(app)["text"] == f"Moved to Done · wrote line 5 of {STANDUP}"
        listing = wait_for(lambda: (lambda now: now if card(now, "Order badges")["bounds"]
                                    else None)(state(app)),
                           timeout=5, description="the card drawn in Done")
        listing = drag(app, **{"from": card(listing, "Order badges")["row"], "to": 3})
        written(root, before.replace(BADGES, "- [-] Order badges 🔺 ❌ 2026-11-19"))
        assert cards(listing, "cancelled")[0] == "Order badges"
        listing = wait_for(lambda: (lambda now: now if card(now, "Order badges")["bounds"]
                                    else None)(state(app)),
                           timeout=5, description="the card drawn in Cancelled")
        listing = drag(app, **{"from": card(listing, "Order badges")["row"], "to": 0})
        written(root, before)
        assert notice(app)["text"] == f"Moved to Open · wrote line 5 of {STANDUP}"


def test_a_drop_that_moves_nothing_and_what_ends_a_drag(tmp_path: Path, engine: str) -> None:
    with board_app(tmp_path, "drag-ends", engine) as app:
        root = workspace(tmp_path)
        show(app)
        listing = laid_out(app)
        before = standup(root)
        row = card(listing, "Order badges")["row"]
        pane = listing["bounds"]["list"]

        def lift() -> dict:
            drag(app, press={"row": row})
            listing = drag(app, move={"column": 1})
            assert listing["board"]["drag"]["dragging"], listing["board"]
            return listing

        def down(listing: dict, ended: str) -> None:
            board = listing["board"]
            assert board["drag"] is None and board["ended"] == ended, board
            # The button comes up over Doing: no one's.
            board = drag(app, release={"column": 1})["board"]
            assert board["drag"] is None and board["ended"] == ended, board
            assert standup(root) == before and notice(app) is None
            assert card(state(app), "Order badges")["selected"]

        # Its own column, off the board, and a press let go where it was.
        listing = drag(app, **{"from": row, "to": 0})
        down(listing, "own_column")
        lift()
        listing = drag(app, release={"x": pane["x"] + 40, "y": pane["y"] + pane["height"] + 30})
        down(listing, "outside")
        # The margin outside the last column is no column, in the pane
        # though it is: three pixels right of Cancelled.
        last = lift()["board"]["columns"][3]["bounds"]
        beside = {"x": last["x"] + last["width"] + 3, "y": last["y"] + last["height"] / 2}
        assert beside["x"] < pane["x"] + pane["width"], (last, pane)
        listing = drag(app, move=beside)
        assert listing["board"]["drag"]["target"] is None, listing["board"]["drag"]
        down(drag(app, release=True), "outside")
        drag(app, press={"row": row})
        down(drag(app, release=True), "click")
        # Escape puts the card down and does nothing else: the board and
        # its selection are as they were.
        lift()
        listing = press(app, "escape")
        assert (listing["layout"], listing["focus"]) == ("board", "list")
        down(listing, "escape")
        # Held but not yet dragged, Escape puts it down all the same.
        drag(app, press={"row": row})
        assert drag(app, move={"column": 0})["board"]["drag"] is not None
        listing = press(app, "escape")
        assert (listing["layout"], listing["focus"]) == ("board", "list")
        down(listing, "escape")
        # The pointer out of the window, and the window without the keyboard.
        lift()
        down(drag(app, leave=True), "pointer_left")
        lift()
        down(drag(app, blur=True), "blur")
        # Another button pressed with the first still down.
        lift()
        down(drag(app, interrupt=True), "taken")
        # While it is dragged no other key acts: not Space, B, S or Enter.
        lift()
        for key in ("space", "b", "s", "enter", "right"):
            listing = press(app, key)
            board = listing["board"]
            assert listing["layout"] == "board" and listing["menu"] is None, key
            assert board["drag"]["dragging"] and board["drag"]["target"] == 1, (key, board)
        assert standup(root) == before
        # A click on a control lets go of it, and presses nothing.
        listing = click(app, control="hide_old")
        assert listing["filters"]["hide_old"] is True
        down(listing, "taken")
        # A key with the card held but not yet dragged lets go and acts.
        drag(app, press={"row": row})
        listing = press(app, "s")
        assert listing["menu"]["for"] == "row_status" and listing["board"]["drag"] is None
        press(app, "escape")
        down(state(app), "taken")


def test_a_card_takes_a_rows_clicks(tmp_path: Path, engine: str) -> None:
    with board_app(tmp_path, "card-clicks", engine) as app:
        root = workspace(tmp_path)
        show(app)
        listing = laid_out(app)
        before = standup(root)
        legal = card(listing, "Follow up with legal @priya")["row"]
        # Each part of a card that takes a click of its own is drawn.
        cells = listing["rows"][legal]["cells"]
        assert cells["priority"] and cells["due"] and cells["description"], cells
        assert cells["box"] is None, "a card draws no status box"
        # The priority: its menu, and its row writes.
        listing = click(app, cell={"row": legal, "cell": "priority"})
        assert listing["menu"]["for"] == "row_priority", listing["menu"]
        assert card(listing, "Follow up with legal @priya")["selected"]
        listing = click(app, menu="High")
        saved(root, STANDUP, "- [ ] Follow up with legal @priya ⏫ 📅 2026-11-20")
        press(app, "z", "mod")
        written(root, before)
        # The date: the calendar, over the card.
        click(app, cell={"row": legal, "cell": "due"})
        calendar = app.client.call("tasks.calendar")
        assert calendar["open"] is True and calendar["selected"] == "2026-11-20", calendar
        app.client.call("tasks.calendar_click", {"target": "outside"})
        assert app.client.call("tasks.calendar")["open"] is False
        # A right-click: the task menu.
        listing = click(app, right=legal)
        assert listing["menu"]["for"] == "row_task", listing["menu"]
        press(app, "escape")
        # A double-click on the description edits it in place.
        listing = click(app, describe=legal)
        assert listing["describe"]["text"] == "Follow up with legal @priya"
        assert listing["board"]["drag"] is None
        press(app, "escape")
        # No click cycles a card: one that names a box only selects.
        badges = card(state(app), "Order badges")["row"]
        listing = click(app, cell={"row": badges, "cell": "box"})
        assert card(listing, "Order badges")["selected"]
        assert standup(root) == before and cards(listing, "open") == OPEN


def test_the_board_scrolls_under_a_card_dragged_to_its_side(
        tmp_path: Path, engine: str) -> None:
    with board_app(tmp_path, "drag-scroll", engine) as app:
        root = workspace(tmp_path)
        show(app)
        listing = laid_out(app, wide=False)
        before = standup(root)
        board, pane = listing["board"], listing["bounds"]["list"]
        reach = board["width"] - board["room"]
        assert reach > 0 and board["x"] == 0, board
        middle = pane["y"] + pane["height"] / 2
        drag(app, press={"row": card(listing, "Order badges")["row"]})
        # Held near the right side, the board scrolls sideways. The app's
        # own 25 ms tick scrolls it too, by the time it measures, so a slow
        # frame may have stepped it before the harness's tick: only that it
        # moves is asserted here (the step itself is `edge_step`'s, pinned
        # by `card_drag`'s Rust tests).
        right = {"x": pane["x"] + pane["width"] - 20, "y": middle}
        listing = drag(app, move=right)
        listing = drag(app, tick=25)
        step = listing["board"]["x"]
        assert 0 < step <= reach, listing["board"]
        for _ in range(60):
            listing = drag(app, tick=25)
        assert listing["board"]["x"] == reach, listing["board"]
        assert listing["board"]["drag"]["target"] == 3, listing["board"]["drag"]
        # In the middle of the pane it stays put; at the left it goes back.
        listing = drag(app, move={"x": pane["x"] + pane["width"] / 2, "y": middle})
        assert drag(app, tick=25)["board"]["x"] == reach
        drag(app, move={"x": pane["x"] + 20, "y": middle})
        for _ in range(60):
            listing = drag(app, tick=25)
        assert listing["board"]["x"] == 0
        assert listing["board"]["drag"]["target"] is None, "its own column"
        # Scrolled to the last column again and dropped there.
        drag(app, move=right)
        for _ in range(60):
            drag(app, tick=25)
        listing = drag(app, release=True)
        assert listing["board"]["ended"] == "drop"
        written(root, before.replace(BADGES, "- [-] Order badges 🔺 ❌ 2026-11-19"))
        assert cards(listing, "cancelled")[0] == "Order badges"
        assert notice(app)["text"] == f"Moved to Cancelled · wrote line 5 of {STANDUP}"
        # With no card held a tick scrolls nothing.
        x = listing["board"]["x"]
        assert drag(app, tick=25)["board"]["x"] == x


def test_a_press_takes_only_the_card_the_button_went_down_on(
        tmp_path: Path, engine: str) -> None:
    with board_app(tmp_path, "drag-pickup", engine) as app:
        root = workspace(tmp_path)
        show(app)
        listing = laid_out(app)
        before = standup(root)
        badges, date = card(listing, "Order badges"), card(listing, "Fix the date")
        middle = {"x": badges["bounds"]["x"] + badges["bounds"]["width"] / 2,
                  "y": badges["bounds"]["y"] + badges["bounds"]["height"] / 2}
        # The button went down on Order badges, and the click was read with
        # the pointer over Fix the date: selected, and no card taken up.
        listing = drag(app, press={"row": date["row"], **middle})
        assert card(listing, "Fix the date")["selected"]
        assert listing["board"]["drag"] is None, listing["board"]
        listing = drag(app, move={"column": 2})
        assert listing["board"]["drag"] is None
        listing = drag(app, release=True)
        assert listing["board"]["ended"] is None, listing["board"]
        assert standup(root) == before and cards(listing, "open") == OPEN
        # Down on the card clicked: taken.
        listing = drag(app, press={"row": badges["row"], **middle})
        assert listing["board"]["drag"]["row"] == badges["row"], listing["board"]
        assert drag(app, release=True)["board"]["ended"] == "click"
        # Down on a card's priority or its date, which open things of
        # their own, and over the card's face when the click was read: the
        # card's click, and no card taken up.
        legal = card(state(app), "Follow up with legal @priya")
        cells = state(app)["rows"][legal["row"]]["cells"]
        for name in ("priority", "due"):
            at = cells[name]
            listing = drag(app, press={"row": legal["row"], "x": at["x"] + at["width"] / 2,
                                       "y": at["y"] + at["height"] / 2})
            assert card(listing, "Follow up with legal @priya")["selected"]
            assert listing["board"]["drag"] is None and listing["menu"] is None, name
            assert app.client.call("tasks.calendar")["open"] is False
            assert drag(app, release=True)["board"]["ended"] == "click", "the last card held"
        # A press no card's click came with (a second press in a batch,
        # its click refused; a scrollbar) takes up none, and what it
        # carries writes nothing.
        listing = drag(app, press=middle)
        assert listing["board"]["drag"] is None
        drag(app, move={"column": 1})
        listing = drag(app, release=True)
        assert listing["board"]["ended"] == "click", "the last card held"
        assert standup(root) == before and cards(listing, "open") == OPEN
        assert notice(app) is None


def test_the_column_lit_is_the_column_written_and_another_scope_ends_a_drag(
        tmp_path: Path, engine: str) -> None:
    with board_app(tmp_path, "drag-geometry", engine) as app:
        root = workspace(tmp_path)
        show(app)
        listing = laid_out(app, wide=False)
        before = standup(root)
        board = listing["board"]
        reach = board["width"] - board["room"]
        assert reach >= 120, board
        drag(app, press={"row": card(listing, "Order badges")["row"]})
        listing = drag(app, move={"column": 1})
        held = listing["board"]["drag"]
        assert held["target"] == 1, held
        # The board scrolled sideways as far as it goes under a pointer
        # that stays put: the target is the column under it now, with no
        # pointer report.
        listing = app.client.call("tasks.view", {"scroll": {"x": reach},
                                                 "list": True})["list"]
        under = [index for index, column in enumerate(listing["board"]["columns"])
                 if column["bounds"]["x"] <= held["at"]["x"]
                 < column["bounds"]["x"] + column["bounds"]["width"]]
        assert under and under != [1], (under, listing["board"])
        assert listing["board"]["drag"]["target"] == under[0], listing["board"]["drag"]
        assert listing["board"]["drag"]["at"] == held["at"]
        # Let go there: the column lit is the one written.
        listing = drag(app, release=True)
        assert listing["board"]["ended"] == "drop"
        status = listing["board"]["columns"][under[0]]
        assert "Order badges" in [entry["description"] for entry in status["cards"]], status
        assert notice(app)["text"] == f"Moved to {status['label']} · wrote line 5 of {STANDUP}"
        press(app, "z", "mod")
        written(root, before)
        press(app, "r")

        # A card dragged on a group's board, and the workspace's board
        # shown in its place, which lists the card too: the drag ends, and
        # the release moves nothing.
        listing = show(app, "group", "Work/Meetings")
        listing = laid_out(app, wide=False)
        drag(app, press={"row": card(listing, "Order badges")["row"]})
        assert drag(app, move={"column": 1})["board"]["drag"]["target"] == 1
        listing = show(app)
        assert listing["layout"] == "board"
        assert listing["board"]["drag"] is None and listing["board"]["ended"] == "taken"
        assert "Order badges" in cards(listing, "open")
        shown = notice(app)
        listing = drag(app, release={"column": 1})
        assert listing["board"]["ended"] == "taken"
        assert standup(root) == before and notice(app) == shown
        assert "Order badges" in cards(listing, "open")


def test_a_listing_built_again_under_a_card_keeps_it_or_lets_it_go(
        tmp_path: Path, engine: str) -> None:
    with board_app(tmp_path, "drag-rebuild", engine) as app:
        root = workspace(tmp_path)
        show(app)
        listing = laid_out(app)
        before = standup(root)
        drag(app, press={"row": card(listing, "Order badges")["row"]})
        held = drag(app, move={"column": 1})["board"]["drag"]
        # Two tasks written above it from outside: the watcher builds the
        # listing again, and the card held is still Order badges.
        theirs = before.replace("# Standup\n\n",
                                "# Standup\n\n- [ ] Aardvark first 🔺\n- [/] Bring the cables\n")
        (root / STANDUP).write_text(theirs, encoding="utf-8")

        def followed() -> dict | None:
            listing = state(app)
            return listing if "Aardvark first" in cards(listing, "open") else None
        listing = wait_for(followed, timeout=10, description="the watcher reads the note")
        now = listing["board"]["drag"]
        assert now is not None and now["dragging"] and now["target"] == 1, listing["board"]
        assert now["row"] == card(listing, "Order badges")["row"] != held["row"]
        listing = drag(app, release=True)
        assert listing["board"]["ended"] == "drop"
        written(root, theirs.replace(BADGES, "- [/] Order badges 🔺"))
        assert notice(app)["text"] == f"Moved to Doing · wrote line 7 of {STANDUP}"
        press(app, "z", "mod")
        written(root, theirs)
        # Deleted from outside while it is dragged: the drag ends, and the
        # release writes nothing.
        listing = wait_for(lambda: (lambda now: now if card(now, "Order badges")["bounds"]
                                    else None)(state(app)),
                           timeout=5, description="the card drawn in Open")
        drag(app, press={"row": card(listing, "Order badges")["row"]})
        assert drag(app, move={"column": 1})["board"]["drag"]["dragging"]
        gone = theirs.replace(BADGES + "\n", "")
        (root / STANDUP).write_text(gone, encoding="utf-8")
        listing = wait_for(
            lambda: (lambda now: now if now["board"]["drag"] is None else None)(state(app)),
            timeout=10, description="the watcher drops the task")
        assert listing["board"]["ended"] == "gone", listing["board"]
        assert "Order badges" not in cards(listing, "open")
        shown = notice(app)
        listing = drag(app, release={"column": 1})
        assert listing["board"]["ended"] == "gone"
        assert standup(root) == gone and notice(app) == shown

        # Two lines that read alike, the first held: deleted from outside,
        # its twin comes to stand on its very line, which proves nothing.
        # Highest, so both stand near the top of Open, in sight.
        twin = "- [ ] Call the venue 🔺\n"
        twins = gone + twin + twin
        (root / STANDUP).write_text(twins, encoding="utf-8")

        def both() -> dict | None:
            listing = state(app)
            found = [entry for entry in listing["board"]["columns"][0]["cards"]
                     if entry["description"] == "Call the venue"]
            return listing if len(found) == 2 and all(e["bounds"] for e in found) else None
        listing = wait_for(both, timeout=10, description="the twins listed and drawn")
        first = min((entry for entry in listing["board"]["columns"][0]["cards"]
                     if entry["description"] == "Call the venue"), key=lambda e: e["line"])
        drag(app, press={"row": first["row"]})
        assert drag(app, move={"column": 1})["board"]["drag"]["dragging"]
        (root / STANDUP).write_text(gone + twin, encoding="utf-8")
        listing = wait_for(
            lambda: (lambda now: now if now["board"]["drag"] is None else None)(state(app)),
            timeout=10, description="the watcher reads the note")
        assert listing["board"]["ended"] == "gone", listing["board"]
        left = [entry for entry in listing["board"]["columns"][0]["cards"]
                if entry["description"] == "Call the venue"]
        assert [entry["line"] for entry in left] == [first["line"]], "on the held one's line"
        listing = drag(app, release={"column": 1})
        assert standup(root) == gone + twin
        assert listing["board"]["ended"] == "gone"


@pytest.mark.parametrize("off_engine", sorted({"classic", *selected_engines()}))
def test_with_tasks_off_there_is_no_command_key_or_file(tmp_path: Path, off_engine: str) -> None:
    root = workspace(tmp_path)
    with board_app(tmp_path, "off", off_engine, tasks="off") as app:
        rows = palette(app, "commands", "")["results"]
        assert "tasks.toggle_board" not in {row["key"].get("command") for row in rows}
        gateway(app, "palette.close")
        command(app, "tasks.toggle_board", disposition="blocked")
        with pytest.raises(RemoteError):
            app.client.call("shortcut", {"id": "tasks.toggle_board"})
        with pytest.raises(RemoteError, match="Tasks are off"):
            app.client.call("tasks.view", {"click": {"layout": "board"}})
        with pytest.raises(RemoteError, match="Tasks are off"):
            app.client.call("tasks.view", {"drag": {"press": {"row": 0}}})
        menus = app.client.call("menu.get")["menus"]
        assert not [entry for menu in menus for entry in menu["items"]
                    if entry.get("key") == "tasks.toggle_board"]
        assert not (root / ".wren" / "tasks.toml").exists()


@pytest.mark.native_x11
def test_native_an_edit_keeps_the_keyboard_when_its_card_moves(
        tmp_path: Path, engine: str) -> None:
    """Real keys, so the field's own focus is what is tested: a card edited
    in place (F2) that a rebuild moves down its column keeps the keyboard,
    and what is typed next still reaches its field."""
    with board_app(tmp_path, "native-edit", engine) as app:
        root = workspace(tmp_path)
        windows = xdo("search", "--onlyvisible", "--pid", str(app.pid)).splitlines()
        assert len(windows) == 1, windows
        window = windows[0]
        xdo("windowfocus", "--sync", window)
        show(app)
        listing = press(app, "b")
        assert card(listing, "Order badges")["selected"]
        assert cards(listing, "open").index("Order badges") == 1

        def field() -> str | None:
            return (state(app)["describe"] or {}).get("text")

        native.keys(window, "F2")
        wait_for(lambda: field() == "Order badges", timeout=5, description="F2 opens the field")
        native.settle_focus()
        native.type_text(window, " now")
        wait_for(lambda: field() == "Order badges now", timeout=5,
                 description="typing reaches the field")
        # Three tasks written to another note outside Wren, overdue and of
        # the highest priority: they sort before the card, which moves
        # three places down its column.
        roadmap = root / ROADMAP
        roadmap.write_text(roadmap.read_text(encoding="utf-8") + "".join(
            f"- [ ] Urgent {at} 🔺 📅 2026-11-10\n" for at in range(3)), encoding="utf-8")
        listing = wait_for(
            lambda: (lambda now: now if counts(now)[0] == 10 else None)(state(app)),
            timeout=10, description="the scan finds the new tasks")
        assert cards(listing, "open").index("Order badges") == 4
        assert field() == "Order badges now", "the edit follows its card"
        # The keyboard is still in the field: typing goes on, and Enter
        # writes it.
        native.type_text(window, " too")
        wait_for(lambda: field() == "Order badges now too", timeout=5,
                 description="typing still reaches the field after the card moved")
        native.keys(window, "Return")
        wait_for(lambda: state(app)["describe"] is None, timeout=5,
                 description="Enter closes the field")
        saved(root, STANDUP, "- [ ] Order badges now too 🔺")
        assert card(state(app), "Order badges now too")["selected"]


@pytest.mark.native_x11
def test_native_b_and_a_click_on_each_segment(tmp_path: Path, engine: str) -> None:
    with board_app(tmp_path, "native", engine) as app:
        windows = xdo("search", "--onlyvisible", "--pid", str(app.pid)).splitlines()
        assert len(windows) == 1, windows
        window = windows[0]
        xdo("windowfocus", "--sync", window)
        show(app)
        xdo("key", "b")
        wait_for(lambda: state(app)["layout"] == "board", timeout=5,
                 description="B shows the board")
        xdo("key", "shift+b")
        wait_for(lambda: state(app)["layout"] == "list", timeout=5,
                 description="Shift+B shows the list")

        def segment(fraction: float) -> tuple[int, int]:
            drawn(app, "layout")
            at = state(app)["bounds"]["layout"]
            return round(at["x"] + at["width"] * fraction), round(at["y"] + at["height"] / 2)

        move(window, segment(0.8))
        xdo("click", "1")
        wait_for(lambda: state(app)["layout"] == "board", timeout=5,
                 description="a click on Board shows the board")
        move(window, segment(0.2))
        xdo("click", "1")
        wait_for(lambda: state(app)["layout"] == "list", timeout=5,
                 description="a click on List shows the list")
        assert tasks_toml(workspace(tmp_path)) == "schema_version = 1\n"


@pytest.mark.native_x11
def test_native_shift_right_moves_a_card_and_the_mod_chords(tmp_path: Path, engine: str) -> None:
    with board_app(tmp_path, "native-move", engine) as app:
        root = workspace(tmp_path)
        windows = xdo("search", "--onlyvisible", "--pid", str(app.pid)).splitlines()
        assert len(windows) == 1, windows
        window = windows[0]
        xdo("windowfocus", "--sync", window)
        show(app)
        xdo("key", "b")
        wait_for(lambda: state(app)["layout"] == "board", timeout=5,
                 description="B shows the board")
        pick(app, "Draft the Q1 plan")
        line = "- [ ] Draft the Q1 plan ⏫ 📅 2026-11-17"
        assert line in (root / ROADMAP).read_text(encoding="utf-8")
        # ⇧→: to Doing, one line edit.
        xdo("key", "--window", window, "--clearmodifiers", "shift+Right")
        saved(root, ROADMAP, "- [/] Draft the Q1 plan ⏫ 📅 2026-11-17")
        wait_for(lambda: "Draft the Q1 plan" in cards(state(app), "doing"), timeout=5,
                 description="the card in Doing")
        # Mod+Z undoes the move.
        xdo("key", "--window", window, "--clearmodifiers", native_mod("z"))
        saved(root, ROADMAP, line)
        wait_for(lambda: "Draft the Q1 plan" in cards(state(app), "open"), timeout=5,
                 description="the card back in Open")
        # Mod+Enter toggles it done, and Mod+Z takes that back too.
        xdo("key", "--window", window, "--clearmodifiers", native_mod("Return"))
        saved(root, ROADMAP, "- [x] Draft the Q1 plan ⏫ 📅 2026-11-17 ✅ 2026-11-19")
        xdo("key", "--window", window, "--clearmodifiers", native_mod("z"))
        saved(root, ROADMAP, line)
        assert selected_card(state(app)) == "Draft the Q1 plan"


@pytest.mark.native_x11
def test_native_a_card_dragged_from_open_to_doing_and_its_clicks(
        tmp_path: Path, engine: str) -> None:
    with board_app(tmp_path, "native-drag", engine) as app:
        root = workspace(tmp_path)
        windows = xdo("search", "--onlyvisible", "--pid", str(app.pid)).splitlines()
        assert len(windows) == 1, windows
        window = windows[0]
        xdo("windowfocus", "--sync", window)
        show(app)
        listing = laid_out(app)
        before = standup(root)

        def board() -> dict:
            return state(app)["board"]

        def glide(start: tuple[int, int], end: tuple[int, int], steps: int = 8) -> None:
            for step in range(1, steps + 1):
                move(window, (round(start[0] + (end[0] - start[0]) * step / steps),
                              round(start[1] + (end[1] - start[1]) * step / steps)))

        badges = point_in(card(listing, "Order badges")["bounds"], vertical=0.3)
        doing = point_in(listing["board"]["columns"][1]["bounds"], vertical=0.6)
        # Pressed and carried to Doing: the press selects and holds the
        # card, the motion drags it, and Doing is where it would go.
        move(window, badges)
        xdo("mousedown", "1")
        try:
            wait_for(lambda: board()["drag"] is not None, timeout=5,
                     description="the press holds the card")
            assert not board()["drag"]["dragging"]
            assert card(state(app), "Order badges")["selected"]
            glide(badges, doing)

            def carried() -> dict | None:
                held = board()["drag"]
                there = held and abs(held["at"]["x"] - doing[0]) <= 1 \
                    and abs(held["at"]["y"] - doing[1]) <= 1
                return held if there else None
            held = wait_for(carried, timeout=5, description="the card carried to Doing")
            assert held["dragging"] and (held["from"], held["target"]) == (0, 1), held
            ghost = held["ghost"]
            assert ghost["x"] <= doing[0] <= ghost["x"] + ghost["width"], held
            assert ghost["y"] <= doing[1] <= ghost["y"] + ghost["height"], held
            assert standup(root) == before
        finally:
            xdo("mouseup", "1")
        saved(root, STANDUP, "- [/] Order badges 🔺\n")
        wait_for(lambda: cards(state(app), "doing")[0] == "Order badges", timeout=5,
                 description="the card in Doing")
        assert board()["drag"] is None and board()["ended"] == "drop"
        assert notice(app)["text"] == f"Moved to Doing · wrote line 5 of {STANDUP}"
        assert card(state(app), "Order badges")["selected"]
        # The undo chord, as the board reads it after a drop.
        xdo("key", "--window", window, "--clearmodifiers", native_mod("z"))
        wait_for(lambda: standup(root) == before, timeout=5, description="the move undone")

        # Carried over Doing and put down with Escape: the release after
        # it is no drop.
        def drawn(description: str) -> dict:
            return wait_for(lambda: card(state(app), description)["bounds"], timeout=5,
                            description=f"{description} drawn")
        badges = point_in(drawn("Order badges"), vertical=0.3)
        move(window, badges)
        xdo("mousedown", "1")
        try:
            wait_for(lambda: board()["drag"] is not None, timeout=5,
                     description="the press holds the card")
            glide(badges, doing)
            wait_for(lambda: (board()["drag"] or {}).get("target") == 1, timeout=5,
                     description="the card dragged over Doing")
            xdo("key", "--window", window, "Escape")
            wait_for(lambda: board()["drag"] is None, timeout=5,
                     description="Escape puts the card down")
            assert board()["ended"] == "escape"
        finally:
            xdo("mouseup", "1")
        time.sleep(0.3)
        assert board()["ended"] == "escape" and standup(root) == before
        assert state(app)["layout"] == "board" and cards(state(app), "open") == OPEN

        # Carried over Doing's ground, and the right button clicked there
        # with the left still down: the card is put down, no menu opens,
        # and the left button's release moves nothing.
        badges = point_in(drawn("Order badges"), vertical=0.3)
        move(window, badges)
        xdo("mousedown", "1")
        try:
            wait_for(lambda: board()["drag"] is not None, timeout=5,
                     description="the press holds the card")
            glide(badges, doing)
            wait_for(lambda: (board()["drag"] or {}).get("target") == 1, timeout=5,
                     description="the card dragged over Doing")
            xdo("click", "3")
            wait_for(lambda: board()["drag"] is None, timeout=5,
                     description="a second button puts the card down")
            assert board()["ended"] == "taken"
        finally:
            xdo("mouseup", "1")
        time.sleep(0.3)
        assert board()["ended"] == "taken" and standup(root) == before
        assert state(app)["menu"] is None and cards(state(app), "open") == OPEN

        # A right-click on a card opens its task menu.
        move(window, point_in(drawn("Fix the date"), vertical=0.3))
        xdo("click", "3")
        menu = wait_for(lambda: state(app)["menu"], timeout=5,
                        description="a right-click opens the task menu")
        assert menu["for"] == "row_task", menu
        assert card(state(app), "Fix the date")["selected"]
        xdo("key", "--window", window, "Escape")
        wait_for(lambda: state(app)["menu"] is None, timeout=5, description="Escape closes it")
        # A click on a card's priority opens the priority menu, and holds
        # no card.
        legal = state(app)["rows"][card(state(app), "Follow up with legal @priya")["row"]]
        move(window, point_in(legal["cells"]["priority"]))
        xdo("click", "1")
        menu = wait_for(lambda: state(app)["menu"], timeout=5,
                        description="a click on the priority opens its menu")
        assert menu["for"] == "row_priority", menu
        assert board()["drag"] is None
        xdo("key", "--window", window, "Escape")
        wait_for(lambda: state(app)["menu"] is None, timeout=5, description="Escape closes it")
        # A double-click on a description edits it in place.
        move(window, point_in(legal["cells"]["description"]))
        xdo("click", "--repeat", "2", "--delay", "60", "1")
        field = wait_for(lambda: state(app)["describe"], timeout=5,
                         description="a double-click opens the field")
        assert field["text"] == "Follow up with legal @priya", field
        assert board()["drag"] is None
        xdo("key", "--window", window, "Escape")
        wait_for(lambda: state(app)["describe"] is None, timeout=5,
                 description="Escape closes the field")
        assert standup(root) == before
