"""tracks/_tools/verify.py on a project track: the stages walked in order in one LEARN_HOME."""

from __future__ import annotations

import importlib.util
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from tests.support import PROJECT, REPO, copy_project

VERIFY = REPO / "learn" / "tracks" / "_tools" / "verify.py"


def load_verify():
    spec = importlib.util.spec_from_file_location("verify", str(VERIFY))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)  # type: ignore[union-attr]
    return module


class StarterVerdictTest(unittest.TestCase):
    """What a project stage's starter check must look like; learn's own lines don't count."""

    def setUp(self) -> None:
        self.verify = load_verify()

    def problem(self, code: int, output: str):
        return self.verify.starter_problem(self.verify.Result(code, output))

    def test_a_failing_check_line_is_a_verdict(self) -> None:
        self.assertIsNone(self.problem(1, "✓ s1.add\n✗ s2.mul: got 0\n\n ✗ Not yet (attempt 1)."))

    def test_learns_own_lines_are_not_a_verdict(self) -> None:
        self.assertIn("clear verdict", self.problem(1, "boom\n\n ✗ Not yet: nothing has changed since you started stage 1"))

    def test_a_check_that_timed_out_is_a_problem(self) -> None:
        out = "› checking mini/01-add …\n✗ check timed out after 900s (infinite loop?)\n\n ✗ Not yet (attempt 1)."
        self.assertIn("timed out", self.problem(1, out))


class VerifyProjectTest(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.track_dir = copy_project(self.root / "tracks")

    def verify(self, *args: str) -> subprocess.CompletedProcess:
        env = {k: v for k, v in os.environ.items() if k not in ("LEARN_HOME", "LEARN_FORCE_COLOR")}
        env["LEARN_TRACKS_DIR"] = str(self.root / "tracks")
        proc = subprocess.run(
            [sys.executable, str(VERIFY), PROJECT, "--require", *args],
            cwd=str(self.root),
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            universal_newlines=True,
            timeout=300,
        )
        self.assertNotIn("Traceback", proc.stdout)
        return proc

    def test_a_sound_project_track_verifies(self) -> None:
        proc = self.verify()
        self.assertEqual(proc.returncode, 0, proc.stdout)
        for slug in ("01-add", "02-mul", "03-sub"):
            self.assertIn(f"✔ {slug}", proc.stdout)
        self.assertIn("all 3 stages verified", proc.stdout)

    def test_a_starter_that_already_passes_is_caught(self) -> None:
        shutil.copyfile(str(self.track_dir / "02-mul/solution/lib/mul.sh"), str(self.track_dir / "02-mul/lib/mul.sh"))
        proc = self.verify()
        self.assertEqual(proc.returncode, 1, proc.stdout)
        self.assertIn("✘ 02-mul: the untouched starter PASSES", proc.stdout)
        self.assertIn("✔ 03-sub", proc.stdout)

    def test_a_reference_that_fails_is_caught(self) -> None:
        (self.track_dir / "01-add/solution/lib/calc.sh").write_text("add() { echo 0; }\n")
        proc = self.verify()
        self.assertEqual(proc.returncode, 1, proc.stdout)
        self.assertIn("✘ 01-add: the reference solution FAILS", proc.stdout)

    def test_a_later_reference_that_breaks_an_earlier_stage_is_caught(self) -> None:
        (self.track_dir / "03-sub/solution/lib/calc.sh").write_text("sub() { echo $(($1 - $2)); }\n")
        proc = self.verify()
        self.assertEqual(proc.returncode, 1, proc.stdout)
        self.assertIn("✘ 03-sub: the reference solution FAILS", proc.stdout)
        self.assertIn("✗ s1.add", proc.stdout)

    def test_a_starter_failing_without_running_the_checks_is_caught(self) -> None:
        (self.track_dir / "01-add/check.sh").write_text("echo 'oops'\nexit 1\n")
        proc = self.verify()
        self.assertEqual(proc.returncode, 1, proc.stdout)
        self.assertIn("✘ 01-add: the starter fails without a clear verdict", proc.stdout)

    def test_one_stage_can_be_verified_on_its_own(self) -> None:
        proc = self.verify("03-sub")
        self.assertEqual(proc.returncode, 0, proc.stdout)
        self.assertIn("✔ 03-sub", proc.stdout)
        self.assertNotIn("✔ 01-add", proc.stdout)

    def test_a_reused_home_starts_the_walk_afresh(self) -> None:
        home = self.root / "home"
        self.assertEqual(self.verify("--home", str(home)).returncode, 0)
        proc = self.verify("--home", str(home))
        self.assertEqual(proc.returncode, 0, proc.stdout)


if __name__ == "__main__":
    unittest.main()
