"""Project tracks (learn/PROJECT-TRACKS.md): loading, the one shared workspace, and `learn check` in it."""

from __future__ import annotations

import json
import os
import unittest
from unittest import mock

from tests.support import PROJECT, ProjectHome, last_json, write_json
from learnlib import tracks


class ProjectLoadTest(ProjectHome):
    def test_stages_load_as_numbered_project_exercises(self) -> None:
        track = tracks.find_track(tracks.load_all(), PROJECT)
        self.assertEqual(track.kind, "project")
        self.assertEqual([ex.slug for ex in track.exercises], ["01-add", "02-mul", "03-sub"])
        self.assertEqual({ex.kind for ex in track.exercises}, {"project"})
        self.assertEqual([ex.extra["stage"] for ex in track.exercises], [1, 2, 3])
        self.assertEqual({ex.extra["track_dir"] for ex in track.exercises}, {self.track_dir})

    def test_a_stage_that_only_extends_earlier_files_loads(self) -> None:
        sub = tracks.resolve(tracks.load_all(), f"{PROJECT}/03-sub")
        self.assertEqual((sub.files, sub.open), ((), "lib/calc.sh"))

    def test_a_broken_stage_takes_the_track_out_rather_than_leave_a_gap(self) -> None:
        (self.stage("02-mul") / "exercise.json").write_text("{not json")
        with mock.patch.object(tracks.ui, "warn") as warn:
            found = tracks.find_track(tracks.load_all(), PROJECT)
        self.assertIsNone(found)
        self.assertTrue(any("02-mul" in str(call) for call in warn.call_args_list), warn.call_args_list)

    def test_paths_learn_keeps_for_itself_are_refused(self) -> None:
        meta = json.loads((self.stage("01-add") / "exercise.json").read_text())
        write_json(self.stage("01-add") / "exercise.json", {**meta, "support": ["tests/stage1.sh", ".learn.json", ".learn/x"]})
        with mock.patch.object(tracks.ui, "warn") as warn:
            add = tracks.resolve(tracks.load_all(), f"{PROJECT}/01-add")
        self.assertEqual(add.extra["support"], ("tests/stage1.sh",))
        warn.assert_called_once()

    def test_the_format_track_beside_it_is_unchanged(self) -> None:
        demo = tracks.find_track(tracks.load_all(), "demo")
        self.assertEqual(demo.kind, "format")
        self.assertNotIn("stage", demo.exercises[0].extra)


class SharedWorkspaceTest(ProjectHome):
    def test_every_stage_opens_the_same_workspace(self) -> None:
        first, second = self.start_stage("01-add"), self.start_stage("02-mul")
        self.assertEqual({first["workspace"], second["workspace"]}, {str(self.pws)})
        self.assertEqual((second["open"], second["files"], second["readme"]), ("lib/mul.sh", ["lib/mul.sh"], "README.md"))
        self.assertFalse((self.home / "workspace" / PROJECT / "01-add").exists())

    def test_starting_a_later_stage_brings_the_earlier_stages_files(self) -> None:
        self.start_stage("03-sub")
        self.assertEqual((self.pws / "lib/calc.sh").read_text(), (self.stage("01-add") / "lib/calc.sh").read_text())
        self.assertEqual((self.pws / "lib/mul.sh").read_text(), (self.stage("02-mul") / "lib/mul.sh").read_text())
        for n in (1, 2, 3):
            self.assertTrue((self.pws / f"tests/stage{n}.sh").is_file(), n)

    def test_learner_files_are_never_overwritten(self) -> None:
        self.start_stage("01-add")
        (self.pws / "lib/calc.sh").write_text("mine\n")
        for slug in ("02-mul", "03-sub", "01-add"):
            self.start_stage(slug)
            self.assertEqual((self.pws / "lib/calc.sh").read_text(), "mine\n", slug)
        self.learn("check", cwd=self.pws)
        self.assertEqual((self.pws / "lib/calc.sh").read_text(), "mine\n")

    def test_support_files_are_refreshed_and_the_latest_stage_wins(self) -> None:
        self.start_stage("02-mul")
        assert_sh = self.pws / "tests/assert.sh"
        self.assertEqual(assert_sh.read_text(), (self.stage("02-mul") / "tests/assert.sh").read_text())
        assert_sh.write_text("tampered\n")
        (self.pws / "tests/stage1.sh").write_text("tampered\n")
        self.learn("check", cwd=self.pws)
        self.assertEqual(assert_sh.read_text(), (self.stage("02-mul") / "tests/assert.sh").read_text())
        self.assertEqual((self.pws / "tests/stage1.sh").read_text(), (self.stage("01-add") / "tests/stage1.sh").read_text())

    def test_unchanged_support_files_are_not_rewritten(self) -> None:
        self.start_stage("02-mul")
        assert_sh = self.pws / "tests/assert.sh"
        os.utime(str(assert_sh), (1_000_000, 1_000_000))
        self.start_stage("02-mul")  # stage 1 lists it too: refreshed once, with stage 2's copy
        self.assertEqual(assert_sh.stat().st_mtime, 1_000_000)

    def test_readme_is_the_current_stage_and_docs_hold_every_stage_so_far(self) -> None:
        self.start_stage("02-mul")
        self.assertEqual((self.pws / "README.md").read_text(), (self.stage("02-mul") / "README.md").read_text())
        self.assertEqual(sorted(p.name for p in (self.pws / "docs").iterdir()), ["01-add.md", "02-mul.md"])
        self.assertEqual((self.pws / "docs/01-add.md").read_text(), (self.stage("01-add") / "README.md").read_text())

    def test_the_marker_names_the_current_stage(self) -> None:
        self.start_stage("01-add")
        self.start_stage("02-mul")
        marker = json.loads((self.pws / ".learn.json").read_text())
        self.assertEqual((marker["track"], marker["slug"], marker["stage"]), (PROJECT, "02-mul", 2))

    def test_no_language_server_config_is_invented_for_a_project(self) -> None:
        self.start_stage("01-add")
        self.assertEqual(sorted(p.name for p in self.pws.iterdir() if p.is_file()), [".learn.json", "README.md"])


class ProjectCheckTest(ProjectHome):
    def test_check_runs_in_the_workspace_with_the_stage_in_its_environment(self) -> None:
        self.start_stage("02-mul")
        dump = self.home / "env.txt"
        (self.stage("02-mul") / "check.sh").write_text(f'{{ env; echo "PWD_IS=$(pwd -P)"; }} > "{dump}"\nexit 1\n')
        self.learn("check", cwd=self.pws / "lib")
        env = dict(line.split("=", 1) for line in dump.read_text().splitlines() if "=" in line)
        self.assertEqual(env["LEARN_STAGE"], "2")
        self.assertEqual(env["LEARN_TRACK_DIR"], str(self.track_dir))
        self.assertEqual(env["LEARN_EXERCISE_DIR"], str(self.stage("02-mul")))
        self.assertEqual(env["LEARN_WORKSPACE"], str(self.pws))
        self.assertEqual(env["LEARN_HOME"], str(self.home))
        self.assertEqual(env["PWD_IS"], str(self.pws))

    def test_format_exercises_get_no_stage_variables(self) -> None:
        ws = self.start("01-ex")
        dump = self.home / "env.txt"
        (self.tracks_dir / "demo/01-ex/check.sh").write_text(f'env > "{dump}"\nexit 1\n')
        self.learn("check", cwd=ws)
        names = {line.split("=", 1)[0] for line in dump.read_text().splitlines()}
        self.assertFalse(names & {"LEARN_STAGE", "LEARN_TRACK_DIR"})

    def test_check_inside_the_workspace_targets_the_current_stage(self) -> None:
        self.start_stage("01-add")
        self.start_stage("02-mul")
        _, out = self.learn("check", cwd=self.pws / "tests")
        self.assertIn(f"checking {PROJECT}/02-mul", out)

    def test_a_stage_runs_the_checks_of_every_stage_so_far(self) -> None:
        self.pass_stage("01-add")
        self.start_stage("02-mul")
        code, out = self.learn("check", cwd=self.pws)
        self.assertEqual(code, 1, out)
        self.assertIn("✓ s1.add", out)
        self.assertIn("✗ s2.mul", out)

    def test_checking_before_changing_anything_is_not_an_attempt(self) -> None:
        self.start_stage("01-add")
        code, out = self.learn("check", cwd=self.pws)
        self.assertEqual(code, 1, out)
        self.assertIn("not counted", out)
        self.assertEqual(self.entry(f"{PROJECT}/01-add")["attempts"], 0)

    def test_a_stage_browsed_early_still_gets_a_free_first_peek(self) -> None:
        self.start_stage("02-mul")  # a look ahead (the nvim picker opens locked stages too)
        self.pass_stage("01-add")  # lib/calc.sh changes after that look
        self.start_stage("02-mul")
        code, out = self.learn("check", cwd=self.pws)
        self.assertEqual(code, 1, out)
        self.assertIn("not counted", out)
        self.assertEqual(self.entry(f"{PROJECT}/02-mul")["attempts"], 0)

    def test_coming_back_to_a_stage_does_not_forget_the_edits_made_in_it(self) -> None:
        self.start_stage("01-add")
        (self.pws / "lib/calc.sh").write_text("add() { echo 4; }\n")
        self.start_stage("02-mul")  # a look ahead, then back
        self.learn("prev", "--print", cwd=self.pws)
        code, out = self.learn("check", cwd=self.pws)
        self.assertEqual(code, 1, out)
        self.assertNotIn("not counted", out)
        self.assertEqual(self.entry(f"{PROJECT}/01-add")["attempts"], 1)

    def test_a_peek_at_a_stage_that_only_extends_files_is_free_too(self) -> None:
        self.pass_stage("01-add")
        self.pass_stage("02-mul")
        self.start_stage("03-sub")
        code, out = self.learn("check", cwd=self.pws)
        self.assertEqual(code, 1, out)
        self.assertIn("not counted", out)
        self.take_reference("03-sub")
        code, out = self.learn("check", cwd=self.pws)
        self.assertEqual(code, 0, out)
        self.assertEqual(self.entry(f"{PROJECT}/03-sub")["stars"], 3)


class UnlockTest(ProjectHome):
    def test_a_stage_unlocks_when_the_one_before_passes(self) -> None:
        code, out = self.learn("start", f"{PROJECT}/02-mul", "--print")
        self.assertEqual(code, 3, out)
        self.pass_stage("01-add")
        self.start_stage("02-mul", force=False)
        code, _ = self.learn("start", f"{PROJECT}/03-sub", "--print")
        self.assertEqual(code, 3)

    def test_giving_up_unlocks_the_next_stage(self) -> None:
        self.start_stage("01-add")
        self.learn("giveup", cwd=self.pws)
        self.start_stage("02-mul", force=False)

    def test_next_waits_for_the_current_stage_then_moves_on(self) -> None:
        self.start_stage("01-add")
        code, out = self.learn("next", PROJECT, "--print", cwd=self.pws)
        self.assertNotEqual(code, 0)
        self.assertIn("catchup", out)
        self.assertFalse(any(line.startswith("{") for line in out.splitlines()), out)
        self.take_reference("01-add")
        self.learn("check", cwd=self.pws)
        code, out = self.learn("next", PROJECT, "--print", cwd=self.pws)
        self.assertEqual(code, 0, out)
        self.assertEqual(last_json(out)["key"], f"{PROJECT}/02-mul")


class ProjectDisplayTest(ProjectHome):
    def test_dashboard_tracks_and_list_show_the_current_stage(self) -> None:
        self.pass_stage("01-add")
        self.start_stage("02-mul")
        for args in ((), ("tracks",), ("list", PROJECT)):
            code, out = self.learn(*args)
            self.assertEqual(code, 0, out)
            self.assertIn("stage 2/3", out, args)
        _, listing = self.learn("list", PROJECT)
        row = next(line for line in listing.splitlines() if "Multiply" in line)
        self.assertIn("▸", row)

    def test_a_project_not_started_yet_says_how_many_stages_it_has(self) -> None:
        _, out = self.learn("tracks")
        line = next(line for line in out.splitlines() if line.lstrip().startswith(PROJECT))
        self.assertIn("3 stages", line)

    def test_status_reports_the_kind_and_the_current_stage(self) -> None:
        self.start_stage("01-add")
        code, out = self.learn("status", cwd=self.pws / "lib")
        self.assertEqual(code, 0, out)
        status = last_json(out)
        mini = next(t for t in status["tracks"] if t["slug"] == PROJECT)
        demo = next(t for t in status["tracks"] if t["slug"] == "demo")
        self.assertEqual((mini["kind"], mini["stage"]), ("project", 1))
        self.assertEqual((demo["kind"], demo["stage"]), ("format", None))
        self.assertEqual(status["current"], f"{PROJECT}/01-add")


if __name__ == "__main__":
    unittest.main()
