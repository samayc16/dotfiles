# Writing a project track

A project track is one program grown over several stages (see `tracks/_planned/README.md` for
why, and the stage README template). This is the contract between a track and `learn`.

## Layout

```
tracks/<slug>/
  track.json          "kind": "project", "order": [stage dirs]
  _lib/               shared check script and helpers (optional)
  01-<stage>/
    exercise.json
    README.md         the stage README (9 sections, narrow pane)
    check.sh          runs the checks of stages 1..N
    <starter files>   at their paths in the project, e.g.
                      01-model/include/vtb/fifo_model.hpp
    <support files>   read-only, at their paths in the project,
                      e.g. 01-model/tests/stage1/test_fifo.cpp
    solution/         the whole project after this stage: the
                      reference version of every learner file
                      of stages 1..N, at the same paths
  02-<stage>/ …
```

## exercise.json

```
{
  "title": "...", "difficulty": 1-5, "xp": N,
  "concepts": ["..."],
  "files": ["learner files this stage adds"],
  "support": ["read-only files this stage adds"],
  "open": "the file to open first",
  "check": "check.sh",
  "hints": ["4 hints, from a nudge to a near-answer"]
}
```

- **files**: copied into the workspace only when missing, so a learner's code is never
  overwritten. A file an earlier stage added and this stage extends is not listed again;
  the README says to edit it. A stage that only extends files has `"files": []`.
- **open**: may name an earlier stage's file (the one this stage extends). Defaults to the
  first of `files`, else `README.md`.
- **support**: tests, fixtures, build files the learner doesn't edit. Refreshed on every start
  and check, so a fixed test reaches everyone. A later stage may ship a newer copy of an
  earlier stage's support file at the same path: stage N gets the copy of the latest stage up
  to N. Files are rewritten only when their content changed, with the source's mode.
- **Editor config** is the track's: `learn` writes no `compile_flags.txt` or
  `pyrightconfig.json` into a project. Ship `.clangd`, `hie.yaml` or the like as support files.
- **hints**: same style as the koans: (1) where to look, (2) the approach, (3) the same shape on
  other data, (4) a near-answer.

## The workspace

One per track: `~/learn/workspace/<slug>/`, laid out like a repository.

- **Starting stage N** copies the missing learner files of stages 1..N, refreshes the support
  files of stages 1..N, writes stage N's README as `README.md` and every stage's README so far
  as `docs/<stage>.md`, and records stage N as current (in `.learn.json`). `learn check <key>`
  and `learn catchup <key>` prepare their stage the same way, so it becomes current too; a
  plain `learn check` anywhere in the workspace checks the current stage.
- **`.learn/`** is learn's own: `started/<stage>.json` (the learner files when the stage was
  first opened once unlocked: a failing check before anything changed isn't counted as an
  attempt) and `backup/` (what `learn catchup` replaced). Builds and checks ignore it, and no
  `files` or `support` path may start with `.learn` (learn drops it with a warning).
- **A broken stage** (a missing dir, an unreadable `exercise.json`) takes the whole track out of
  `learn`, with a warning: every later stage builds on it, and `verify.py` then fails.
- **check.sh** runs with the working directory at the workspace and:
  - `LEARN_WORKSPACE`: the project root
  - `LEARN_EXERCISE_DIR`: this stage's directory in the track
  - `LEARN_TRACK_DIR`: the track's directory
  - `LEARN_STAGE`: N, counting from 1
  - `LEARN_HOME`

  It runs the checks of stages 1..N and exits 0 only if all pass. Each check prints one line,
  `✓ name` or `✗ name: what failed`, then the detail. A missing toolchain exits 127 with what
  to install.
- **Build output** goes under `build/` (or the tool's own, e.g. `target/`), never next to the
  sources, so a rebuild is `rm -rf build`.

## Learner commands

- **Unlocking**: stage N+1 opens once stage N is passed or given up (`learn giveup`,
  `learn catchup`); `--force` opens any stage. `learn next` only moves forward.
- `learn solution` (after passing or giving up): the reference for this stage's learner files:
  the ones it adds, and the earlier ones it changes (those whose `solution/` copy differs from
  the previous stage's).
- `learn catchup [key]` (`<leader>lC`): gives up the stage (it can still earn ★) and copies its
  whole `solution/` into the workspace, after saving the learner's versions of the files that
  differ under `.learn/backup/<stage>-<YYYYmmdd-HHMMSS>/`. The copies are fresh writes, so a
  build sees them as new. The next stage then starts from working code; to start stage N from
  the reference, catch up stage N-1, then `learn next`. Catching up an earlier stage than the
  current one moves the workspace back to it, with a warning.
- `learn reset <track>/<stage>` clears that stage's progress (stars, XP, attempts, hints,
  give-up) and keeps the workspace, since later stages build on its code.
  `learn reset <track>` deletes the workspace (code, docs, backups) and every stage's progress.

## Verification

`python3 tracks/_tools/verify.py <slug> --require` walks the stages in order in one throwaway
`LEARN_HOME`, through the real CLI: start stage N, `learn check` must fail on the starter (with
the checks running, not a crash), copy in `solution/` of stage N, `learn check` must pass. So
every stage's starter fails, every reference passes, and stage N's reference keeps stages
1..N-1 passing. CI runs it for every track.

"The checks running" means the starter's output has a `✗ name` line from `check.sh`; a
traceback, a timeout or a silent failure is a problem in the track. `verify.py <slug> <stage>`
verifies one stage, started on the previous stage's reference. `LEARN_TRACKS_DIR=<dir>`
points both `verify.py` and `learn` at a tracks folder other than `learn/tracks`.

## Toolchain

Everything builds offline from what `install.sh` (and `learn/fetch.sh`) install. Versions the
checks need are stated in `PLAN.md`; `check.sh` checks them and says what to install.
