"""Runs ck3-save-updater's title rules on a 1.20 save, for CK3 Continuum.

titles.py <save in> <save out> <1.21 reference save> <CK3's game folder>

Prints one JSON object: {"source": the gamestate's SHA-256, "rules": [{"id", "name", "edited", "left", "notes"}]}.
The input is never changed. Stops when its standard input closes, so it never outlives the app.
"""
import hashlib
import json
import os
import sys
import threading
import traceback
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from ck3_save_migrator.discover import game_version  # noqa: E402
from ck3_save_migrator.patches.pack import rules_from_pack  # noqa: E402
from ck3_save_migrator.rule_types import RuleContext  # noqa: E402
from ck3_save_migrator.savefile import read_save, write_save  # noqa: E402

RULES = {"R54": "Titles 1.21 no longer has", "R50": "New duchies and counties", "R56": "County capitals"}


def loops(g: bytes) -> set[str]:
    """Titles that are, up the line, their own liege. CK3 freezes on one."""
    from ck3_save_migrator.transplant import TITLES, TitleView
    from ck3_save_migrator import translate as T
    titles = TitleView(g, dict(T.entries(g, TITLES)))
    found = set()
    for up in (titles.de_jure, titles.de_facto):
        clear: set[int] = set()
        for title in titles.ids():
            line: dict[int, None] = {}
            while title is not None and title not in line and title not in clear:
                line[title] = None
                title = up(title)
            if title in line:
                found.add(str(min(list(line)[list(line).index(title):])))
            clear.update(line)
    return found


def notes(rule: str, x: dict) -> list[str]:
    """The lines worth a player's time."""
    if x.get("skipped"):
        return [f"Skipped: {x['skipped']}"]
    if rule == "R54":
        out = [f"{old} is now {new}" for old, new in x.get("renamed", {}).items()]
        return out + [f"{t['key']} is gone; its land is now {', '.join(t['successors'])}" for t in x.get("table", [])
                      if t["holder"] is not None and t["class"] != "clean" and t["successors"]
                      and t["successors"] != [t["key"]]]
    if rule == "R50":
        new = [k for k in x.get("new_duchies") or [] if k.startswith("d_")]
        out = [f"New duchies: {', '.join(new)}"] if new else []
        return out + x.get("duchy_holders", []) + x.get("carved_counties", [])
    return x.get("capital_given_to_count", []) + x.get("capital_held_by_another", [])


def main(source: str, output: str, reference: str, game: str) -> None:
    folder = Path(game)
    rules = {r.id: r for r in rules_from_pack("to_1_21")}
    save = read_save(Path(source))
    digest = hashlib.sha256(save.gamestate).hexdigest()
    ctx = RuleContext(game_dir=folder, target_version=game_version(folder) or "1.21", reference=Path(reference))
    known = loops(save.gamestate)
    done = []
    for key, name in RULES.items():
        before = save.gamestate
        try:
            result = rules[key].run(save, ctx)
            if new := loops(save.gamestate) - known:
                raise ValueError(f"title {', '.join(sorted(new))} would be its own liege")
        except Exception as error:                  # an unusual save: leave this part to CK3, as without the rule
            traceback.print_exc()
            save.set_gamestate(before)
            done.append({"id": key, "name": name, "edited": 0, "left": 1, "notes": [f"Skipped: {error}"]})
            continue
        done.append({"id": key, "name": name, "edited": result.edited, "left": 0,
                     "notes": notes(key, result.extra or {})})
    write_save(save, Path(output))
    print(json.dumps({"source": digest, "rules": done}))


def stop_with_the_app() -> None:
    while os.read(0, 1):
        pass
    os._exit(1)


if __name__ == "__main__":
    threading.Thread(target=stop_with_the_app, daemon=True).start()
    main(*sys.argv[1:])
