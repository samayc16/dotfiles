"""Workspaces: ~/learn/workspace/<track>/<slug>, one per exercise, and
~/learn/workspace/<track>, one per project track (its stages share it: see project.py).

Preparing a workspace copies the learner-editable files (never overwriting edits),
refreshes read-only support files (exercise.json "support": a Cargo.toml, tests), writes
README.md, a `.learn.json` marker naming the exercise (or the current stage), and editor
support files so the language server understands the exercise (pyrightconfig.json,
compile_flags.txt). A project ships its own editor config as support files.
"""

from __future__ import annotations

import glob
import json
import os
import re
import shutil
from pathlib import Path
from typing import List, Optional, Tuple

from . import exercism, project
from .fileops import copy_new as _copy_new
from .fileops import refresh as _refresh
from .fileops import write_if_missing as _write_if_missing
from .model import Exercise

LEARN_HOME = Path(os.environ.get("LEARN_HOME", Path.home() / "learn"))
WORKSPACE_ROOT = LEARN_HOME / "workspace"
VENV_DIR = LEARN_HOME / ".venv"
MARKER = ".learn.json"


def default_swap_dirs() -> Tuple[Path, ...]:
    """Where Neovim keeps swap files ('directory' default: stdpath("state")/swap//)."""
    state = os.environ.get("XDG_STATE_HOME") or str(Path.home() / ".local" / "state")
    return (Path(state) / (os.environ.get("NVIM_APPNAME") or "nvim") / "swap",)


SWAP_DIRS = default_swap_dirs()
# Vim/Neovim swap file, block 0 (memline.c `struct block0`): b0_pid at bytes 24-27 (LSB first);
# b0_dirty, the last byte of the 900-byte b0_fname that starts at 108, is 0x55 while modified.
SWAP_PID = slice(24, 28)
SWAP_DIRTY_AT = 108 + 900 - 1
SWAP_DIRTY = 0x55

C_STD = "c23"
CXX_STD = "c++26"
IGNORE_DIRS = {".meta", ".docs", ".build", "build", ".git"}


def path_for(exercise: Exercise) -> Path:
    if exercise.kind == "project":
        return WORKSPACE_ROOT / exercise.track
    return WORKSPACE_ROOT / exercise.track / exercise.slug


def find_marker(start: Path) -> Path | None:
    """Walk up from `start` to the nearest workspace marker."""
    for directory in (start, *start.parents):
        candidate = directory / MARKER
        if candidate.is_file():
            return candidate
    return None


def _marker_key(marker: Path) -> Optional[str]:
    try:
        data = json.loads(marker.read_text())
        return f"{data['track']}/{data['slug']}"
    except (OSError, ValueError, KeyError, TypeError):
        return None


def read_marker(start: Path) -> str | None:
    marker = find_marker(start)
    return None if marker is None else _marker_key(marker)


def current_stage(track: str) -> Optional[str]:
    """The slug of the stage a project track's workspace is on, if it has one."""
    key = _marker_key(WORKSPACE_ROOT / track / MARKER)
    return key.split("/", 1)[1] if key and key.startswith(track + "/") else None


def _ide_files(exercise: Exercise, ws: Path) -> None:
    language = exercise.language
    if language == "python":
        config = {"venvPath": str(LEARN_HOME), "venv": ".venv", "typeCheckingMode": "standard"}
        _write_if_missing(ws / "pyrightconfig.json", json.dumps(config, indent=2) + "\n")
    elif language == "c":
        flags = [f"-std={C_STD}", "-Wall", "-Wextra", "-I.", "-Itest-framework"]
        _write_if_missing(ws / "compile_flags.txt", "\n".join(flags) + "\n")
    elif language == "cpp":
        flags = [f"-std={CXX_STD}", "-Wall", "-Wextra", "-I.", "-Itest"]
        _write_if_missing(ws / "compile_flags.txt", "\n".join(flags) + "\n")


def _patch_exercism_tests(exercise: Exercise, ws: Path) -> None:
    """Run every test (Exercism ships most of them disabled) and use modern standards."""
    if exercise.track == "c":
        for test in exercise.extra.get("tests", ()):
            path = ws / test
            if path.is_file():
                path.write_text(re.sub(r"^\s*TEST_IGNORE\(\);.*\n", "", path.read_text(), flags=re.MULTILINE))
        makefile = ws / "makefile"
        if makefile.is_file():
            makefile.write_text(makefile.read_text().replace("-std=c99", f"-std={C_STD}"))
    elif exercise.track == "cpp":
        cmake = ws / "CMakeLists.txt"
        if cmake.is_file():
            cmake.write_text(re.sub(r"CXX_STANDARD\s+\d+", "CXX_STANDARD 26", cmake.read_text()))


def _prepare_exercism(exercise: Exercise, ws: Path, fresh: bool) -> None:
    for src in exercise.source_dir.rglob("*"):
        rel = src.relative_to(exercise.source_dir)
        if src.is_dir() or rel.parts[0] in IGNORE_DIRS:
            continue
        _copy_new(src, ws / rel)
    (ws / "README.md").write_text(exercism.readme_text(exercise))  # instructions, not learner code: keep current
    if fresh:
        _patch_exercism_tests(exercise, ws)


def _prepare_format(exercise: Exercise, ws: Path) -> None:
    for rel in exercise.files:
        src = exercise.source_dir / rel
        if src.is_file():
            _copy_new(src, ws / rel)
        else:
            (ws / rel).parent.mkdir(parents=True, exist_ok=True)
            (ws / rel).touch(exist_ok=True)
    # Read-only project files (a Cargo.toml, the tests): kept current, never opened for editing.
    for rel in exercise.extra.get("support", ()):
        src = exercise.source_dir / rel
        if src.is_file():
            _refresh(src, ws / rel)
    readme = exercise.source_dir / "README.md"
    if readme.is_file():
        shutil.copyfile(readme, ws / "README.md")  # instructions, not learner code: keep current


def prepare(exercise: Exercise, record_start: bool = True) -> Path:
    """Make the workspace ready; for a project stage, also make it the track's current stage
    (`record_start`: see project.prepare)."""
    ws = path_for(exercise)
    fresh = not ws.exists()  # patch Exercism tests once; never touch the learner's later edits
    ws.mkdir(parents=True, exist_ok=True)
    marker = {"track": exercise.track, "slug": exercise.slug}
    if exercise.kind == "exercism":
        _prepare_exercism(exercise, ws, fresh)
    elif exercise.kind == "project":
        project.prepare(exercise, ws, record_start)
        marker["stage"] = project.stage_number(exercise)
    else:
        _prepare_format(exercise, ws)
    if exercise.kind != "project":
        _ide_files(exercise, ws)
    (ws / MARKER).write_text(json.dumps(marker) + "\n")
    return ws


def learner_files(exercise: Exercise) -> List[str]:
    """The files the learner edits: an exercise's own, or every stage's so far in a project."""
    return project.learner_files(exercise) if exercise.kind == "project" else list(exercise.files)


def _swap_files(path: Path) -> List[Path]:
    """Swap files an editor may hold for `path`: Neovim's %-named ones, and Vim's .name.swp beside it."""
    found = list(path.parent.glob(glob.escape(f".{path.name}") + ".sw?"))
    for name in {str(path), str(path.resolve())}:
        encoded = glob.escape(name.replace(os.sep, "%"))
        for directory in SWAP_DIRS:
            found.extend(directory.glob(encoded + ".sw?"))
    return found


def _alive(pid: int) -> bool:
    try:
        os.kill(pid, 0)
    except PermissionError:
        return True
    except OSError:
        return False
    return True


def _modified_in_running_editor(swap: Path) -> bool:
    try:
        with swap.open("rb") as fh:
            block = fh.read(SWAP_DIRTY_AT + 1)
    except OSError:
        return False
    if len(block) <= SWAP_DIRTY_AT or block[:2] != b"b0" or block[SWAP_DIRTY_AT] != SWAP_DIRTY:
        return False
    pid = int.from_bytes(block[SWAP_PID], "little")
    return pid > 0 and _alive(pid)  # a dead pid is a crashed session: `nvim -r` territory, not ours


def unsaved_files(exercise: Exercise, ws: Path) -> List[str]:
    """Learner files that a running Vim/Neovim has modified but not saved: `learn check` can't see those."""
    return [rel for rel in learner_files(exercise) if any(_modified_in_running_editor(s) for s in _swap_files(ws / rel))]


def untouched_files(exercise: Exercise, ws: Path) -> List[str]:
    """Learner files still exactly as the starter was copied in."""
    untouched = []
    for rel in exercise.files:
        mine, starter = ws / rel, exercise.source_dir / rel
        try:
            if starter.is_file():
                same = mine.read_bytes() == starter.read_bytes()
            else:
                same = not mine.exists() or mine.stat().st_size == 0
        except OSError:
            same = False
        if same:
            untouched.append(rel)
    return untouched


def _remove_dir(ws: Path) -> bool:
    if not ws.exists():
        return False
    if WORKSPACE_ROOT.resolve() not in ws.resolve().parents:
        raise RuntimeError(f"refusing to delete outside {WORKSPACE_ROOT}: {ws}")
    shutil.rmtree(str(ws))
    return True


def remove(exercise: Exercise) -> bool:
    """Delete an exercise's workspace (a project stage's is the whole project's: see remove_track)."""
    if exercise.kind == "project":
        raise ValueError(f"{exercise.key} shares its workspace with every stage of {exercise.track}")
    return _remove_dir(path_for(exercise))


def remove_track(track: str) -> bool:
    """Delete a project track's workspace: every stage's code, docs and backups."""
    return _remove_dir(WORKSPACE_ROOT / track)
