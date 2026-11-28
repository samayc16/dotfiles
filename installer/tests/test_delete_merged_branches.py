""".github/ci/delete-merged-branches.sh against a real (local, bare) origin: a push to main deletes
the branches it merged, and keeps every branch with work of its own or that only starts from main."""

import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / ".github" / "ci" / "delete-merged-branches.sh"
ZEROS = "0" * 40

# Rejects deleting the branch named "locked", as a protected branch would.
LOCKED_HOOK = """#!/bin/sh
while read -r old new ref; do
  [ "$ref" = refs/heads/locked ] && [ "$new" = 0000000000000000000000000000000000000000 ] && exit 1
done
exit 0
"""


class DeleteMergedBranches(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp)
        self.env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        self.env.update(
            GIT_CONFIG_GLOBAL=os.devnull,
            GIT_CONFIG_NOSYSTEM="1",
            GIT_AUTHOR_NAME="t",
            GIT_AUTHOR_EMAIL="t@e",
            GIT_COMMITTER_NAME="t",
            GIT_COMMITTER_EMAIL="t@e",
        )
        self.origin = self.tmp / "origin.git"
        self.git(self.tmp, "init", "-q", "--bare", str(self.origin))
        self.git(self.origin, "symbolic-ref", "HEAD", "refs/heads/main")
        self.work = self.tmp / "work"
        self.git(self.tmp, "clone", "-q", str(self.origin), str(self.work))
        self.git(self.work, "checkout", "-q", "-b", "main")
        self.base = self.commit("base")
        self.git(self.work, "push", "-q", "origin", "main")

    def git(self, cwd: Path, *args: str) -> str:
        done = subprocess.run(["git", *args], cwd=cwd, env=self.env, check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE, universal_newlines=True)
        return done.stdout.strip()

    def commit(self, message: str) -> str:
        self.git(self.work, "commit", "-q", "--allow-empty", "-m", message)
        return self.git(self.work, "rev-parse", "HEAD")

    def branch(self, name: str, start: str, commits: int = 1) -> str:
        """Push branch `name`: `commits` new commits on top of `start`."""
        self.git(self.work, "checkout", "-q", "-B", name, start)
        for n in range(commits):
            self.commit("%s %d" % (name, n))
        self.git(self.work, "push", "-q", "origin", "HEAD:refs/heads/" + name)
        return self.git(self.work, "rev-parse", "HEAD")

    def push_main(self, sha: str) -> tuple:
        before = self.git(self.origin, "rev-parse", "main")
        self.git(self.work, "push", "-q", "origin", sha + ":refs/heads/main")
        return before, sha

    def run_script(self, before: str, after: str) -> subprocess.CompletedProcess:
        """As CI runs it: in a fresh clone of main at `after`."""
        ci = self.tmp / "ci"
        shutil.rmtree(ci, ignore_errors=True)
        self.git(self.tmp, "clone", "-q", str(self.origin), str(ci))
        self.git(ci, "checkout", "-q", after)
        env = dict(self.env, BEFORE=before, AFTER=after)
        return subprocess.run(["bash", str(SCRIPT)], cwd=ci, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, universal_newlines=True)

    def branches(self) -> set:
        out = self.git(self.origin, "for-each-ref", "--format=%(refname)", "refs/heads")
        return {ref[len("refs/heads/"):] for ref in out.splitlines()}

    def test_deletes_what_the_push_merged_and_keeps_the_rest(self) -> None:
        self.branch("fresh", self.base, commits=0)  # just started from main: nothing of its own yet
        self.branch("wip", self.base)  # never merged
        self.branch("first", self.base)
        second = self.branch("second", "first")  # built on first: merging second merges both
        self.branch("ahead", second)  # merged, then a commit main doesn't have
        result = self.run_script(*self.push_main(second))
        self.assertEqual(result.returncode, 0, result.stdout)
        self.assertEqual(self.branches(), {"main", "fresh", "wip", "ahead"})
        self.assertIn("deleted first", result.stdout)
        self.assertIn("deleted second", result.stdout)

    def test_a_branch_merged_locally_with_a_merge_commit(self) -> None:
        feature = self.branch("feature", self.base)
        self.git(self.work, "checkout", "-q", "-B", "main", self.base)
        self.commit("main moved on")
        self.git(self.work, "merge", "-q", "--no-ff", "--no-edit", feature)
        result = self.run_script(*self.push_main(self.git(self.work, "rev-parse", "HEAD")))
        self.assertEqual(result.returncode, 0, result.stdout)
        self.assertEqual(self.branches(), {"main"})

    def test_a_new_or_rewritten_main_deletes_only_branches_at_its_tip(self) -> None:
        self.branch("older", self.base, commits=0)
        tip = self.branch("feature", self.base)
        self.push_main(tip)
        for before in (ZEROS, "1" * 40):  # main was created, or its old tip is gone (a forced push)
            self.branch("feature", tip, commits=0)
            result = self.run_script(before, tip)
            self.assertEqual(result.returncode, 0, result.stdout)
            self.assertEqual(self.branches(), {"main", "older"})

    def test_a_push_that_merged_nothing_deletes_nothing(self) -> None:
        self.branch("wip", self.base)
        self.git(self.work, "checkout", "-q", "-B", "main", self.base)
        result = self.run_script(*self.push_main(self.commit("straight to main")))
        self.assertEqual(result.returncode, 0, result.stdout)
        self.assertEqual(result.stdout, "")
        self.assertEqual(self.branches(), {"main", "wip"})

    def test_a_branch_it_cant_delete_fails_the_run_after_the_others_go(self) -> None:
        hook = self.origin / "hooks" / "pre-receive"
        hook.write_text(LOCKED_HOOK)
        hook.chmod(0o755)
        self.branch("locked", self.base)
        tip = self.branch("other", "locked")
        result = self.run_script(*self.push_main(tip))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("could not delete locked", result.stdout)
        self.assertEqual(self.branches(), {"main", "locked"})


if __name__ == "__main__":
    unittest.main()
