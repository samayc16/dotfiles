"""Project tracks (learn/PROJECT-TRACKS.md): one workspace per track, grown stage by stage.

Stage N's workspace holds every learner file of stages 1..N (copied once, never overwritten),
every support file of stages 1..N (the latest stage's copy, rewritten only when it changed),
README.md for stage N and docs/<stage>.md for each stage so far. `.learn/` is learn's own:
`started/<stage>.json`, the learner files as they were when the stage was first opened once
unlocked (so a check before any change isn't an attempt), and `backup/`, what `learn catchup`
replaced.

Every function takes the workspace path; workspace.py decides where it lives.
"""

from __future__ import annotations

import datetime as dt
import json
from pathlib import Path
from typing import Dict, List, Optional, Tuple

from .fileops import copy_new, digest, refresh, same_bytes, touch_new
from .model import Exercise

BOOKKEEPING = ".learn"
README = "README.md"
DOCS = "docs"
SOLUTION = "solution"


def stage_number(stage: Exercise) -> int:
    return int(stage.extra.get("stage", 1))


def chain(stage: Exercise) -> Tuple[Exercise, ...]:
    """Stages 1..N, ending with `stage`."""
    return (*stage.extra.get("earlier", ()), stage)


def _learner_sources(stage: Exercise) -> Dict[str, Path]:
    """Each learner file of stages 1..N and its starter: the first stage that lists it adds it."""
    sources: Dict[str, Path] = {}
    for each in chain(stage):
        for rel in each.files:
            sources.setdefault(rel, each.source_dir / rel)
    return sources


def _support_sources(stage: Exercise) -> Dict[str, Path]:
    """Each support file of stages 1..N: the latest stage that ships it has the current copy."""
    sources: Dict[str, Path] = {}
    for each in chain(stage):
        for rel in each.extra.get("support", ()):
            if (each.source_dir / rel).is_file():
                sources[rel] = each.source_dir / rel
    return sources


def learner_files(stage: Exercise) -> List[str]:
    """Every file the learner writes, as of this stage, in the order the stages add them."""
    return list(_learner_sources(stage))


def prepare(stage: Exercise, ws: Path, record_start: bool) -> None:
    """Bring the workspace up to `stage`. `record_start`: note the learner files as this stage's
    starting point, unless that was done before (False for a look at a locked stage)."""
    for rel, starter in _learner_sources(stage).items():
        if starter.is_file():
            copy_new(starter, ws / rel)
        else:
            touch_new(ws / rel)
    for rel, src in _support_sources(stage).items():
        refresh(src, ws / rel)
    for each in chain(stage):
        readme = each.source_dir / README
        if readme.is_file():
            refresh(readme, ws / DOCS / f"{each.slug}.md")
    if (stage.source_dir / README).is_file():
        refresh(stage.source_dir / README, ws / README)
    if record_start:
        _record_start(stage, ws)


# ── "did the learner change anything?" ───────────────────────────────────────


def _started_path(stage: Exercise, ws: Path) -> Path:
    return ws / BOOKKEEPING / "started" / f"{stage.slug}.json"


def _record_start(stage: Exercise, ws: Path) -> None:
    path = _started_path(stage, ws)
    if path.exists():  # once: coming back to a stage must not forget the edits made in it
        return
    path.parent.mkdir(parents=True, exist_ok=True)
    snapshot = {rel: digest(ws / rel) for rel in learner_files(stage)}
    path.write_text(json.dumps(snapshot, indent=2, sort_keys=True) + "\n")


def unchanged_since_start(stage: Exercise, ws: Path) -> bool:
    """True when no learner file differs from the stage's recorded starting point."""
    try:
        snapshot = json.loads(_started_path(stage, ws).read_text())
    except (OSError, ValueError):
        snapshot = None
    if not isinstance(snapshot, dict):  # no record: fall back to this stage's own starters
        return bool(stage.files) and all(same_bytes(ws / rel, stage.source_dir / rel) for rel in stage.files)
    return all(snapshot.get(rel) == digest(ws / rel) for rel in learner_files(stage))


# ── the reference ────────────────────────────────────────────────────────────


def solution_files(stage: Exercise) -> List[Tuple[str, Path]]:
    """This stage's part of its solution/: the learner files it adds, and the earlier ones it
    changes (those that differ from the previous stage's reference)."""
    solution = stage.source_dir / SOLUTION
    earlier = stage.extra.get("earlier", ())
    previous = earlier[-1].source_dir / SOLUTION if earlier else None
    shown = []
    for rel in learner_files(stage):
        ref = solution / rel
        if not ref.is_file():
            continue
        if rel in stage.files or previous is None or not same_bytes(ref, previous / rel):
            shown.append((rel, ref))
    return shown


def reference_files(stage: Exercise) -> List[Tuple[str, Path]]:
    """Everything in solution/: the whole project as of this stage."""
    solution = stage.source_dir / SOLUTION
    if not solution.is_dir():
        return []
    return [(p.relative_to(solution).as_posix(), p) for p in sorted(solution.rglob("*")) if p.is_file()]


def _backup_dir(stage: Exercise, ws: Path, now: dt.datetime) -> Path:
    base = ws / BOOKKEEPING / "backup" / f"{stage.slug}-{now.strftime('%Y%m%d-%H%M%S')}"
    candidate, n = base, 1
    while candidate.exists():
        n += 1
        candidate = base.with_name(f"{base.name}-{n}")
    return candidate


def catchup(stage: Exercise, ws: Path, now: Optional[dt.datetime] = None) -> Tuple[Optional[Path], List[str]]:
    """Copy the stage's solution/ into the workspace, saving the learner's differing files first.

    Returns (the backup dir, or None when nothing differed; the files saved). Raises
    FileNotFoundError when the stage ships no reference."""
    refs = reference_files(stage)
    if not refs:
        raise FileNotFoundError(f"{stage.key} has no {SOLUTION}/")
    changed = [rel for rel, ref in refs if (ws / rel).is_file() and not same_bytes(ws / rel, ref)]
    backup = _backup_dir(stage, ws, now or dt.datetime.now()) if changed else None
    for rel in changed:
        # Fresh writes (not copy2): a reference with the repo's old mtime would look older than
        # the learner's build output, and make/CMake would skip rebuilding it.
        refresh(ws / rel, backup / rel)  # type: ignore[operator]
    for rel, ref in refs:
        refresh(ref, ws / rel)
    return backup, changed
