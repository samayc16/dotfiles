"""Load tracks written in the shared format (learn/tracks/<track>/track.json), including
project tracks ("kind": "project", learn/PROJECT-TRACKS.md), whose exercises are its stages."""

from __future__ import annotations

import json
import os
from pathlib import Path, PurePosixPath
from typing import List, Optional

from . import exercism, ui
from .model import Exercise, Track

REPO_LEARN_DIR = Path(__file__).resolve().parent.parent
# LEARN_TRACKS_DIR swaps in another tracks folder: a track being written elsewhere, or a test fixture.
TRACKS_DIR = Path(os.environ.get("LEARN_TRACKS_DIR") or REPO_LEARN_DIR / "tracks")

# Display order: training tracks interleaved so each language's koans precede its Exercism set.
PREFERRED_ORDER = (
    "shell",
    "python-koans",
    "python",
    "c-koans",
    "c",
    "cpp-koans",
    "cpp",
    "rust-koans",
    "rust",
    "swift-koans",
    "swift",
    "systemverilog",
    "haskell-koans",
)


def _read_json(path: Path) -> dict | None:
    try:
        return json.loads(path.read_text())
    except (OSError, json.JSONDecodeError) as exc:
        ui.warn(f"skipping {path}: {exc}")
        return None


def _clamp(value: object, low: int, high: int, default: int) -> int:
    try:
        return max(low, min(high, int(value)))  # type: ignore[arg-type]
    except (TypeError, ValueError):
        return default


def _inside(rel: str) -> bool:
    """A relative path that stays inside the directory it's resolved against."""
    path = PurePosixPath(rel)
    return bool(rel) and not path.is_absolute() and ".." not in path.parts


# Paths in a project workspace that learn writes itself (the marker, its bookkeeping).
RESERVED = (".learn.json", ".learn")


def _safe_paths(meta: dict, field: str, ex_dir: Path, reserved: tuple = ()) -> tuple[str, ...]:
    paths = tuple(str(f) for f in meta.get(field, []))
    ok = [f for f in paths if _inside(f) and PurePosixPath(f).parts[0] not in reserved]
    unsafe = [f for f in paths if f not in ok]
    if unsafe:
        ui.warn(f"{ex_dir}: ignoring {field} paths outside the exercise or kept by learn: {', '.join(unsafe)}")
    return tuple(ok)


def _support_files(meta: dict, ex_dir: Path) -> tuple[str, ...]:
    return _safe_paths(meta, "support", ex_dir)


def _common_fields(track: str, language: str, meta: dict, ex_dir: Path) -> dict:
    """The Exercise fields an exercise and a project stage read the same way."""
    return {
        "track": track,
        "slug": ex_dir.name,
        "title": str(meta.get("title", ex_dir.name)),
        "difficulty": _clamp(meta.get("difficulty"), 1, 5, 1),
        "xp": _clamp(meta.get("xp"), 1, 1000, 10),
        "source_dir": ex_dir,
        "concepts": tuple(str(c) for c in meta.get("concepts", [])),
        "hints": tuple(str(h) for h in meta.get("hints", [])),
        "language": language,
    }


def load_exercise(track: str, language: str, ex_dir: Path) -> Exercise | None:
    meta = _read_json(ex_dir / "exercise.json")
    if meta is None:
        return None
    files = tuple(str(f) for f in meta.get("files", []))
    if not files:
        ui.warn(f"skipping {ex_dir}: exercise.json lists no files")
        return None
    par = meta.get("par")
    return Exercise(
        **_common_fields(track, language, meta, ex_dir),
        files=files,
        open=str(meta.get("open", files[0])),
        par=int(par) if isinstance(par, (int, float)) and par > 0 else None,
        kind="format",
        extra={"check": str(meta.get("check", "check.sh")), "support": _support_files(meta, ex_dir)},
    )


def load_stage(track: str, language: str, ex_dir: Path, number: int, earlier: List[Exercise]) -> Optional[Exercise]:
    """Stage `number` (1-based, its place in track.json "order") of a project track. Unlike an
    exercise it may add no files: a stage can extend files an earlier stage added."""
    meta = _read_json(ex_dir / "exercise.json")
    if meta is None:
        return None
    files = _safe_paths(meta, "files", ex_dir, RESERVED)
    opened = str(meta.get("open") or (files[0] if files else "README.md"))
    if not _inside(opened):
        ui.warn(f"{ex_dir}: ignoring open path outside the project: {opened}")
        opened = files[0] if files else "README.md"
    return Exercise(
        **_common_fields(track, language, meta, ex_dir),
        files=files,
        open=opened,
        kind="project",
        extra={
            "check": str(meta.get("check", "check.sh")),
            "support": _safe_paths(meta, "support", ex_dir, RESERVED),
            "stage": number,
            "track_dir": ex_dir.parent,
            "earlier": tuple(earlier),
        },
    )


def _load_stages(slug: str, language: str, track_dir: Path, order: list) -> tuple[Exercise, ...]:
    stages: List[Exercise] = []
    for number, name in enumerate(order, start=1):
        ex_dir = track_dir / name
        stage = load_stage(slug, language, ex_dir, number, stages) if ex_dir.is_dir() else None
        if stage is None:  # every later stage builds on it: a gap would break them all
            ui.warn(f"skipping track {slug}: stage {number} ({name}) is missing or broken")
            return ()
        stages.append(stage)
    return tuple(stages)


def load_format_track(track_dir: Path) -> Track | None:
    meta = _read_json(track_dir / "track.json")
    if meta is None:
        return None
    slug = str(meta.get("slug", track_dir.name))
    language = str(meta.get("language", ""))
    if meta.get("kind") == "project":
        return Track(
            slug=slug,
            name=str(meta.get("name", slug)),
            language=language,
            description=str(meta.get("description", "")),
            exercises=_load_stages(slug, language, track_dir, list(meta.get("order", []))),
            kind="project",
        )
    exercises = []
    for name in meta.get("order", []):
        ex_dir = track_dir / name
        if not ex_dir.is_dir():
            ui.warn(f"{slug}: missing exercise dir {name}")
            continue
        exercise = load_exercise(slug, language, ex_dir)
        if exercise:
            exercises.append(exercise)
    return Track(
        slug=slug,
        name=str(meta.get("name", slug)),
        language=language,
        description=str(meta.get("description", "")),
        exercises=tuple(exercises),
        kind="format",
    )


def _sort_key(track: Track) -> tuple[int, str]:
    try:
        return (PREFERRED_ORDER.index(track.slug), track.slug)
    except ValueError:
        return (len(PREFERRED_ORDER), track.slug)


def load_all() -> tuple[Track, ...]:
    found: list[Track] = []
    if TRACKS_DIR.is_dir():
        for track_dir in sorted(TRACKS_DIR.iterdir()):
            if track_dir.name.startswith(("_", ".")) or not (track_dir / "track.json").is_file():
                continue
            track = load_format_track(track_dir)
            if track and track.exercises:
                found.append(track)
    found.extend(exercism.load_all())
    return tuple(sorted(found, key=_sort_key))


def find_track(tracks: tuple[Track, ...], slug: str) -> Track | None:
    return next((t for t in tracks if t.slug == slug), None)


def resolve(tracks: tuple[Track, ...], key: str) -> Exercise | None:
    """`track/slug` -> Exercise."""
    if "/" not in key:
        return None
    track_slug, ex_slug = key.split("/", 1)
    track = find_track(tracks, track_slug)
    return track.find(ex_slug) if track else None
