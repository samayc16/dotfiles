"""Project tracks: `learn solution`, `learn catchup`, `learn reset` and completion on a shared workspace."""

from __future__ import annotations

import json
import unittest
from pathlib import Path

from tests.support import PROJECT, ProjectHome, last_json

MUL, SUB = f"{PROJECT}/02-mul", f"{PROJECT}/03-sub"


class SolutionTest(ProjectHome):
    def solution_paths(self) -> list:
        code, out = self.learn("solution", "--paths", cwd=self.pws)
        self.assertEqual(code, 0, out)
        return out.split()

    def test_solution_is_locked_until_the_stage_passes(self) -> None:
        self.start_stage("01-add")
        code, out = self.learn("solution", cwd=self.pws)
        self.assertEqual(code, 3, out)

    def test_solution_shows_only_the_learner_files_the_stage_adds(self) -> None:
        self.pass_stage("01-add")
        self.pass_stage("02-mul")
        self.assertEqual(self.solution_paths(), [str(self.stage("02-mul") / "solution/lib/mul.sh")])

    def test_a_stage_that_extends_a_file_shows_that_file(self) -> None:
        for slug in ("01-add", "02-mul", "03-sub"):
            self.pass_stage(slug)
        self.assertEqual(self.solution_paths(), [str(self.stage("03-sub") / "solution/lib/calc.sh")])
        _, out = self.learn("solution", cwd=self.pws)
        self.assertIn("sub()", out)
        self.assertNotIn("mul()", out)


class CatchupTest(ProjectHome):
    def backups(self) -> list:
        root = self.pws / ".learn" / "backup"
        return sorted(root.iterdir()) if root.is_dir() else []

    def test_catchup_saves_my_files_copies_the_reference_and_caps_the_stage(self) -> None:
        self.pass_stage("01-add")
        self.start_stage("02-mul")
        reference_calc = (self.pws / "lib/calc.sh").read_text()
        (self.pws / "lib/calc.sh").write_text(reference_calc + "# my note\n")
        (self.pws / "lib/mul.sh").write_text("mul() { echo nope; }\n")
        code, out = self.learn("catchup", cwd=self.pws)
        self.assertEqual(code, 0, out)

        (backup,) = self.backups()
        self.assertRegex(backup.name, r"^02-mul-\d{8}-\d{6}")
        self.assertEqual((backup / "lib/mul.sh").read_text(), "mul() { echo nope; }\n")
        self.assertEqual((backup / "lib/calc.sh").read_text(), reference_calc + "# my note\n")
        for rel in ("lib/calc.sh", "lib/mul.sh"):
            self.assertEqual((self.pws / rel).read_text(), (self.stage("02-mul") / "solution" / rel).read_text())
        self.assertIn(str(Path(".learn") / "backup" / backup.name), out)
        self.assertTrue(self.entry(MUL)["gave_up"])

        code, out = self.learn("check", cwd=self.pws)
        self.assertEqual(code, 0, out)
        self.assertEqual(self.entry(MUL)["stars"], 1)
        self.start_stage("03-sub", force=False)

    def test_catchup_unlocks_the_next_stage_without_a_check(self) -> None:
        self.start_stage("01-add")
        self.learn("catchup", cwd=self.pws)
        code, out = self.learn("next", PROJECT, "--print", cwd=self.pws)
        self.assertEqual(code, 0, out)
        self.assertEqual(last_json(out)["key"], MUL)

    def test_files_already_like_the_reference_need_no_backup(self) -> None:
        self.pass_stage("01-add")
        self.learn("catchup", cwd=self.pws)
        self.assertEqual(self.backups(), [])

    def test_each_catchup_keeps_its_own_backup(self) -> None:
        self.start_stage("01-add")
        for attempt in ("one", "two"):
            (self.pws / "lib/calc.sh").write_text(f"{attempt}\n")
            code, out = self.learn("catchup", cwd=self.pws)
            self.assertEqual(code, 0, out)
        self.assertEqual([(b / "lib/calc.sh").read_text() for b in self.backups()], ["one\n", "two\n"])

    def test_catchup_with_a_key_prepares_that_stage_from_anywhere(self) -> None:
        code, out = self.learn("catchup", MUL)
        self.assertEqual(code, 0, out)
        self.assertEqual((self.pws / "lib/mul.sh").read_text(), (self.stage("02-mul") / "solution/lib/mul.sh").read_text())
        self.assertEqual(self.learn("check", cwd=self.pws)[0], 0)
        code, out = self.learn("next", PROJECT, "--print", cwd=self.pws)
        self.assertEqual(last_json(out)["key"], SUB)

    def test_catching_up_an_earlier_stage_says_the_workspace_moved_back(self) -> None:
        self.pass_stage("01-add")
        self.start_stage("02-mul")
        code, out = self.learn("catchup", f"{PROJECT}/01-add", cwd=self.pws)
        self.assertEqual(code, 0, out)
        self.assertIn("was on stage 2", out)
        self.assertEqual(json.loads((self.pws / ".learn.json").read_text())["slug"], "01-add")

    def test_catchup_is_only_for_project_tracks(self) -> None:
        ws = self.start("01-ex")
        code, out = self.learn("catchup", cwd=ws)
        self.assertEqual(code, 2, out)
        self.assertIn("giveup", out)
        self.assertEqual((ws / "answer.txt").read_text(), "starter\n")
        self.assertFalse(self.entry("demo/01-ex")["gave_up"])


class ResetTest(ProjectHome):
    def test_resetting_a_stage_clears_its_score_and_keeps_the_code(self) -> None:
        self.pass_stage("01-add")
        self.pass_stage("02-mul")
        code, out = self.learn("reset", MUL, "--yes")
        self.assertEqual(code, 0, out)
        self.assertFalse(self.entry(MUL)["passed"])
        self.assertTrue(self.entry(f"{PROJECT}/01-add")["passed"])
        self.assertEqual((self.pws / "lib/mul.sh").read_text(), (self.stage("02-mul") / "solution/lib/mul.sh").read_text())
        self.assertIn("kept", out)

    def test_resetting_the_track_deletes_its_workspace_and_every_stage(self) -> None:
        self.pass_stage("01-add")
        self.solve("01-ex")
        code, out = self.learn("reset", PROJECT, "--yes")
        self.assertEqual(code, 0, out)
        self.assertFalse(self.pws.exists())
        self.assertFalse(self.entry(f"{PROJECT}/01-add")["passed"])
        self.assertTrue(self.entry("demo/01-ex")["passed"])

    def test_a_format_track_still_resets_one_exercise_at_a_time(self) -> None:
        code, out = self.learn("reset", "demo", "--yes")
        self.assertEqual(code, 2, out)


class CompletionTest(ProjectHome):
    def test_catchup_completes_project_stages_and_reset_project_tracks(self) -> None:
        _, stages = self.learn("_complete", "stages")
        self.assertEqual([line.split(":")[0] for line in stages.splitlines()], [f"{PROJECT}/01-add", MUL, SUB])
        _, projects = self.learn("_complete", "projects")
        self.assertEqual([line.split(":")[0] for line in projects.splitlines()], [PROJECT])

    def test_help_lists_catchup(self) -> None:
        _, out = self.learn("--help")
        self.assertIn("catchup", out)


if __name__ == "__main__":
    unittest.main()
