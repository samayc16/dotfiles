"""Run the checks of rust-waves stages 1..N and print one ✓/✗ line per check.

The workspace is one Cargo project. Each stage adds an integration test, tests/stageK_<name>.rs,
and every check of stages 1..N runs, as CI would. Before building, the support files of stages
1..N (Cargo.toml, tests, fixtures) are refreshed from the track, so edited copies change nothing.

A stage's tests need its modules declared in the learner's src/lib.rs. A missing `pub mod` line
is reported as a failing check that says which line to add, rather than as a compile error.
Each #[test] is one check, in source order. On a full pass, clippy's warnings for src/ are shown
as optional tips.

Builds live in $LEARN_HOME/.cache/rust-waves/target, so an unchanged re-check compiles nothing.
Run by check.sh (cargo is on PATH by then). Env: LEARN_WORKSPACE, LEARN_EXERCISE_DIR,
LEARN_TRACK_DIR, LEARN_STAGE, LEARN_HOME, NO_COLOR / LEARN_FORCE_COLOR, WAVES_TIMEOUT (seconds).
Python 3.8+, stdlib only.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
from dataclasses import dataclass
from itertools import takewhile
from pathlib import Path
from typing import Dict, List, Optional, Tuple

DEFAULT_TIMEOUT_S = 120
BUILD_TIMEOUT_S = 900
MAX_ERROR_LINES = 60
MAX_TIPS = 6
MAX_PRINTED = 5

# The modules each stage's checks use, in the order its README introduces them.
MODULES = {
    "01-lexer": ["lexer"],
    "02-header": ["error", "header"],
    "03-values": ["trace", "value"],
    "04-queries": ["query"],
    "05-cli": ["cli", "load", "output"],
    "06-fast": ["fast"],
}

PANIC = re.compile(r"^thread '[^']*'(?: \(\d+\))? panicked at (.+):(\d+):(\d+):$")
RESULT = re.compile(r"^test (\S+) \.\.\. (ok|FAILED|ignored)\b")
SECTION = re.compile(r"^---- (\S+) stdout ----$")
TEST_FN = re.compile(r"#\[test\]\s*(?:#\[[^\]]*\]\s*)*(?:pub\s+)?fn\s+(\w+)")
ASSERT_CMP = re.compile(r"^assertion `left (==|!=) right` failed(?:: (.*))?$")
ERROR_AT = re.compile(r"^\s*--> (\S+?):\d+:\d+")
ANSI = re.compile(r"\x1b\[[0-9;]*m")
BACKTRACE_NOTE = "note: run with `RUST_BACKTRACE"

COLORS = {"green": (169, 220, 118), "red": (255, 97, 136), "yellow": (255, 216, 102), "gray": (114, 112, 114)}


@dataclass(frozen=True)
class Style:
    enabled: bool

    def paint(self, text: str, color: str) -> str:
        if not self.enabled:
            return text
        r, g, b = COLORS[color]
        return f"\033[38;2;{r};{g};{b}m{text}\033[0m"


@dataclass(frozen=True)
class Stage:
    number: int
    dir: Path

    @property
    def name(self) -> str:
        return self.dir.name.split("-", 1)[1]

    @property
    def target(self) -> str:
        return f"stage{self.number}_{self.name}"

    def checks(self) -> List[str]:
        return TEST_FN.findall((self.dir / "tests" / f"{self.target}.rs").read_text())


@dataclass(frozen=True)
class Outcome:
    name: str
    passed: bool
    detail: str = ""
    printed: Tuple[str, ...] = ()


@dataclass(frozen=True)
class TestRun:
    stdout: str
    stderr: str
    timed_out: bool
    crashed: bool


# ── setup ────────────────────────────────────────────────────────────────────


def color_enabled() -> bool:
    if os.environ.get("NO_COLOR"):
        return False
    if os.environ.get("LEARN_FORCE_COLOR"):
        return True
    return sys.stdout.isatty()


def stages() -> List[Stage]:
    """Stages 1..N, from the track's order and LEARN_STAGE (or the exercise dir's position)."""
    exercise = Path(os.environ["LEARN_EXERCISE_DIR"]).resolve()
    track = Path(os.environ.get("LEARN_TRACK_DIR") or exercise.parent).resolve()
    order = json.loads((track / "track.json").read_text())["order"]
    stage = os.environ.get("LEARN_STAGE")
    last = int(stage) if stage and stage.isdigit() else order.index(exercise.name) + 1
    return [Stage(i + 1, track / name) for i, name in enumerate(order[:last])]


def refresh_support(all_stages: List[Stage], workspace: Path) -> None:
    """Copy the read-only files of stages 1..N into the workspace, writing only on change."""
    for stage in all_stages:
        meta = json.loads((stage.dir / "exercise.json").read_text())
        for rel in meta.get("support", []):
            src, dst = stage.dir / rel, workspace / rel
            data = src.read_bytes()
            if dst.is_file() and dst.read_bytes() == data:
                continue
            dst.parent.mkdir(parents=True, exist_ok=True)
            dst.write_bytes(data)


def declared_modules(workspace: Path) -> Dict[str, bool]:
    """Module name -> whether it's `pub`, for each `mod name;` line in src/lib.rs."""
    text = re.sub(r"//[^\n]*|/\*.*?\*/", "", (workspace / "src" / "lib.rs").read_text(), flags=re.DOTALL)
    found = re.findall(r"(?<![\w:])(pub(\([^)]*\))?\s+)?mod\s+(\w+)\s*[;{]", text)
    return {name: bool(public) and not restricted for public, restricted, name in found}


def missing_module(stage: Stage, all_stages: List[Stage], declared: Dict[str, bool]) -> Optional[str]:
    """Why this stage's checks can't build yet, if a module they need isn't declared."""
    for earlier in all_stages[: stage.number]:
        for module in MODULES.get(earlier.dir.name, []):
            if module not in declared:
                return f"src/lib.rs doesn't declare `pub mod {module};` yet: add that line (it's in a comment there)"
            if not declared[module]:
                return f"src/lib.rs declares `mod {module};`: make it `pub mod {module};`, the checks use it from outside"
    return None


def relative(text: str, roots: List[Path]) -> str:
    for root in sorted(roots, key=lambda p: len(str(p)), reverse=True):
        text = text.replace(f"{root}/", "")
    return text


def cargo_env(home: Path, *, quiet_warnings: bool, color: bool) -> Dict[str, str]:
    ignored = {"RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_BUILD_RUSTFLAGS", "CARGO_TARGET_DIR"}
    env = {k: v for k, v in os.environ.items() if k not in ignored}
    env["CARGO_TARGET_DIR"] = str(home / ".cache" / "rust-waves" / "target")
    env["CARGO_TERM_COLOR"] = "always" if color else "never"
    if quiet_warnings:
        env["RUSTFLAGS"] = "-Awarnings"  # errors only while compiling; warnings come back as tips
    return env


def _run(cmd: List[str], cwd: Path, env: Dict[str, str], timeout: int) -> subprocess.CompletedProcess:
    return subprocess.run(
        cmd, cwd=cwd, env=env, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=timeout
    )


# ── build ────────────────────────────────────────────────────────────────────


def build(targets: List[str], workspace: Path, env: Dict[str, str]) -> Tuple[Dict[str, str], str]:
    """({test target: its executable} for the targets that built, cargo's rendered diagnostics)."""
    cmd = ["cargo", "test", "--offline", "--quiet", "--no-run", "--no-fail-fast", "--message-format=json-render-diagnostics"]
    for target in targets:
        cmd += ["--test", target]
    proc = _run(cmd, workspace, env, BUILD_TIMEOUT_S)
    built: Dict[str, str] = {}
    for line in proc.stdout.splitlines():
        try:
            message = json.loads(line)
        except ValueError:
            continue
        target = message.get("target") or {}
        if message.get("reason") == "compiler-artifact" and message.get("executable") and target.get("name") in targets:
            built[target["name"]] = message["executable"]
    return built, proc.stderr


def show_compile_errors(output: str, roots: List[Path], style: Style) -> None:
    lines = relative(output, roots).rstrip().splitlines()
    print("\n".join(lines[:MAX_ERROR_LINES]))
    if len(lines) > MAX_ERROR_LINES:
        more = len(lines) - MAX_ERROR_LINES
        print(style.paint(f"… {more} more lines: run `cargo test` in the workspace, or read them in nvim", "gray"))


def compile_hint(output: str, roots: List[Path]) -> str:
    plain = (ANSI.sub("", relative(line, roots)) for line in output.splitlines())
    first = next((m.group(1) for m in map(ERROR_AT.match, plain) if m), "")
    if first.startswith("tests/"):
        return (
            "doesn't compile yet: the first error is in a test, where the checks use your code; "
            "make your names, visibility and signatures fit the README's interface"
        )
    where = f" in {first}" if first else ""
    return f"doesn't compile yet: fix the first error above{where} (nvim: ]d next diagnostic · <leader>ce explains it)"


# ── run and explain ──────────────────────────────────────────────────────────


def _text(output: object) -> str:
    if isinstance(output, bytes):
        return output.decode("utf-8", errors="replace")
    return output if isinstance(output, str) else ""


def run_tests(exe: str, workspace: Path, timeout: int) -> TestRun:
    env = {**os.environ, "RUST_BACKTRACE": "0"}
    try:
        proc = _run([exe, "--color", "never"], workspace, env, timeout)
    except subprocess.TimeoutExpired as exc:
        return TestRun(_text(exc.stdout), _text(exc.stderr), timed_out=True, crashed=False)
    return TestRun(proc.stdout, proc.stderr, timed_out=False, crashed=proc.returncode not in (0, 101))


def parse(stdout: str) -> Tuple[Dict[str, str], Dict[str, List[str]]]:
    """libtest's report → ({test: ok|FAILED|ignored}, {failed test: its captured output})."""
    statuses: Dict[str, str] = {}
    sections: Dict[str, List[str]] = {}
    current: Optional[str] = None
    for line in stdout.splitlines():
        header = SECTION.match(line)
        if header:
            current = header.group(1)
            sections[current] = []
        elif current is not None and line == "failures:":
            current = None
        elif current is not None:
            sections[current].append(line)
        else:
            result = RESULT.match(line)
            if result:
                statuses[result.group(1)] = result.group(2)
    return statuses, sections


def explain(message: List[str], where: str) -> str:
    first = message[0] if message else ""
    if first.startswith(("not yet implemented", "not implemented")):
        return f"not implemented yet: replace the todo!() at {where}"
    compared = ASSERT_CMP.match(first)
    if compared:
        values = {line.split(":", 1)[0].strip(): line.split(":", 1)[1].strip() for line in message[1:] if ":" in line}
        got, want = values.get("left", "?"), values.get("right", "?")
        core = f"expected {want}, got {got}" if compared.group(1) == "==" else f"expected anything but {want}"
        return f"{compared.group(2)}: {core}" if compared.group(2) else core
    text = " ".join(line.strip() for line in message if line.strip()) or "panicked"
    return f"panicked at {where}: {text}" if where.startswith("src/") else text


def failure_detail(section: List[str], roots: List[Path]) -> Tuple[str, Tuple[str, ...]]:
    for i, line in enumerate(section):
        panic = PANIC.match(line)
        if panic:
            where = f"{relative(panic.group(1), roots)}:{panic.group(2)}:{panic.group(3)}"
            message = list(takewhile(lambda l: not l.startswith(BACKTRACE_NOTE) and not PANIC.match(l), section[i + 1 :]))
            printed = tuple(l for l in section[:i] if l.strip())
            return explain(message, where), printed
    return "failed", tuple(l for l in section if l.strip())


def outcomes(names: List[str], run: TestRun, roots: List[Path], timeout: int) -> List[Outcome]:
    statuses, sections = parse(run.stdout)
    results = []
    for name in names + sorted(n for n in statuses if n not in names):
        status, section = statuses.get(name), sections.get(name, [])
        if status == "ok":
            results.append(Outcome(name, True))
        elif status == "FAILED" and section:
            detail, printed = failure_detail(section, roots)
            results.append(Outcome(name, False, detail, printed))
        elif status == "FAILED":
            problem = "crash" if run.crashed else "hang"
            results.append(Outcome(name, False, f"failed (its details were lost: fix the {problem} first)"))
        elif status == "ignored":
            results.append(Outcome(name, False, "ignored: remove its #[ignore]"))
        elif run.timed_out:
            results.append(Outcome(name, False, f"still running after {timeout}s: an infinite loop, or threads waiting on each other?"))
        elif run.crashed:
            results.append(Outcome(name, False, "never finished: the checks crashed (see below)"))
        else:
            results.append(Outcome(name, False, "didn't run"))
    return results


def report(stage: Stage, results: List[Outcome], style: Style, crash: str = "") -> None:
    print(style.paint(f"stage {stage.number} · {stage.name}", "gray"))
    for result in results:
        if result.passed:
            print(f"  {style.paint('✓', 'green')} {result.name}")
            continue
        print(f"  {style.paint('✗', 'red')} {result.name}: {result.detail}")
        for line in result.printed[:MAX_PRINTED]:
            print(style.paint(f"      │ {line}", "gray"))
    if crash:
        print(style.paint("  the checks crashed:", "red"))
        print("\n".join(f"    {line}" for line in crash.strip().splitlines()[-5:]))


# ── clippy tips ──────────────────────────────────────────────────────────────


def clippy_tips(workspace: Path, home: Path, roots: List[Path]) -> List[str]:
    env = cargo_env(home, quiet_warnings=False, color=False)
    cmd = ["cargo", "clippy", "--offline", "--quiet", "--message-format=short"]
    try:
        proc = _run(cmd, workspace, env, BUILD_TIMEOUT_S)
    except (OSError, subprocess.TimeoutExpired):
        return []  # tips are a bonus: never fail a passing stage over them
    lines = relative(proc.stderr, roots).splitlines()
    return [l for l in lines if l.startswith("src/") and (": warning: " in l or ": error: " in l)]


def show_tips(tips: List[str], style: Style) -> None:
    if not tips:
        return
    print(style.paint(f"\n  clippy has {len(tips)} tip{'s' if len(tips) != 1 else ''} (optional: it already passes)", "yellow"))
    for tip in tips[:MAX_TIPS]:
        print(f"    {tip}")
    if len(tips) > MAX_TIPS:
        print(f"    … and {len(tips) - MAX_TIPS} more")
    print(style.paint("  `cargo clippy` in the workspace explains each one; nvim shows them inline on save", "gray"))


# ── main ─────────────────────────────────────────────────────────────────────


def main() -> int:
    style = Style(color_enabled())
    if not os.environ.get("LEARN_EXERCISE_DIR"):
        print(f"{style.paint('✗', 'red')} LEARN_EXERCISE_DIR is not set: run this via `learn check`")
        return 2
    workspace = Path(os.environ.get("LEARN_WORKSPACE") or os.getcwd()).resolve()
    home = Path(os.environ.get("LEARN_HOME") or Path.home() / "learn").resolve()
    all_stages = stages()
    if not (workspace / "src" / "lib.rs").is_file():
        print(f"{style.paint('✗', 'red')} src/lib.rs is missing: restore it, or start this stage again")
        return 1
    refresh_support(all_stages, workspace)
    roots = [workspace, all_stages[-1].dir.parent, home / ".cache" / "rust-waves"]
    declared = declared_modules(workspace)
    blocked = {s.target: missing_module(s, all_stages, declared) for s in all_stages}
    buildable = [s.target for s in all_stages if not blocked[s.target]]
    built: Dict[str, str] = {}
    errors = ""
    if buildable:
        try:
            built, errors = build(buildable, workspace, cargo_env(home, quiet_warnings=True, color=style.enabled))
        except subprocess.TimeoutExpired:
            print(f"{style.paint('✗', 'red')} cargo took over {BUILD_TIMEOUT_S}s to build the checks")
            return 1
    if any(t not in built for t in buildable):
        show_compile_errors(errors, roots, style)
        print()
    try:
        timeout = max(1, int(os.environ.get("WAVES_TIMEOUT", DEFAULT_TIMEOUT_S)))
    except ValueError:
        timeout = DEFAULT_TIMEOUT_S
    passed = total = 0
    for stage in all_stages:
        names = stage.checks()
        crash = ""
        if blocked[stage.target]:
            results = [Outcome(n, False, blocked[stage.target] or "") for n in names]
        elif stage.target not in built:
            hint = compile_hint(errors, roots)
            results = [Outcome(n, False, hint) for n in names]
        else:
            run = run_tests(built[stage.target], workspace, timeout)
            results = outcomes(names, run, roots, timeout)
            crash = relative(run.stderr, roots) if run.crashed else ""
        report(stage, results, style, crash)
        passed += sum(r.passed for r in results)
        total += len(results)
    print(f"\n  {passed}/{total} checks passing")
    if total and passed == total:
        show_tips(clippy_tips(workspace, home, roots), style)
        return 0
    return 1


if __name__ == "__main__":
    sys.exit(main())
