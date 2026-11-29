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

from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path

import pytest

from tools.wrentest.client import RemoteError
from tools.wrentest.test_editor import engine, selected_engines, xdo  # noqa: F401  (fixture)
from tools.wrentest import test_gestures as native
from tools.wrentest.test_gestures import move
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
