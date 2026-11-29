"""File copies a workspace is built from: the learner's files are never overwritten, read-only
ones are rewritten only when their content changed."""

from __future__ import annotations

import hashlib
import shutil
from pathlib import Path
from typing import Optional


def copy_new(src: Path, dst: Path) -> None:
    """Copy src -> dst unless dst exists (keeps the learner's edits)."""
    if dst.exists():
        return
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(str(src), str(dst))


def touch_new(dst: Path) -> None:
    """An empty learner file, for one that ships without a starter (an existing one is kept as is)."""
    if dst.exists():
        return
    dst.parent.mkdir(parents=True, exist_ok=True)
    dst.touch()


def write_if_missing(path: Path, text: str) -> None:
    if not path.exists():
        path.write_text(text)


def refresh(src: Path, dst: Path) -> None:
    """Make dst a copy of src, writing only on change (an untouched mtime keeps language
    servers from reloading a project file on every `learn check`)."""
    data = src.read_bytes()
    if dst.is_file() and dst.read_bytes() == data:
        return
    dst.parent.mkdir(parents=True, exist_ok=True)
    dst.write_bytes(data)
    shutil.copymode(str(src), str(dst))  # a script stays executable


def digest(path: Path) -> Optional[str]:
    """sha256 of a file's bytes; None when it is missing or unreadable."""
    try:
        return hashlib.sha256(path.read_bytes()).hexdigest()
    except OSError:
        return None


def same_bytes(a: Path, b: Path) -> bool:
    try:
        return a.read_bytes() == b.read_bytes()
    except OSError:
        return False
